// SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
// SPDX-License-Identifier: MIT OR Apache-2.0

//! `nalufx report` with an AI command-line tool, and `nalufx ai`: the
//! real binary, with stand-in `claude`, `codex` and `agy` scripts on a
//! `PATH` of their own, so no real tool, account or network is used.
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const REPORT: &str = r#"{"summary":"Bonds lead the allocation.","rationale":["Lowest volatility."],"risks":["Rates may rise."],"disclaimer":"Research only, not advice."}"#;

/// A home, a `PATH` and an allocation for one test.
struct Machine {
    dir: tempfile::TempDir,
}

impl Machine {
    fn new() -> Self {
        let m = Self { dir: tempfile::tempdir().unwrap() };
        std::fs::create_dir(m.bin()).unwrap();
        let sample = Path::new(env!("CARGO_MANIFEST_DIR")).join("data/sample-returns.csv");
        let out = m.nalufx(&["allocate", "--file", sample.to_str().unwrap(), "--json"]);
        assert!(out.status.success());
        std::fs::write(m.allocation(), out.stdout).unwrap();
        m
    }

    fn bin(&self) -> PathBuf {
        self.dir.path().join("bin")
    }

    fn allocation(&self) -> PathBuf {
        self.dir.path().join("allocation.json")
    }

    fn config(&self) -> PathBuf {
        self.dir.path().join("nalufx").join("nalufx.toml")
    }

    /// A stand-in tool that records its arguments and standard input, then
    /// prints `stdout` and exits with `code`.
    fn tool(&self, name: &str, stdout: &str, code: i32) {
        let reply = self.dir.path().join(format!("{name}.out"));
        std::fs::write(&reply, stdout).unwrap();
        let args = self.dir.path().join(format!("{name}.args"));
        let input = self.dir.path().join(format!("{name}.stdin"));
        let script = format!(
            "#!/bin/sh\nprintf '%s\\n' \"$@\" > '{}'\n/bin/cat > '{}'\n/bin/cat '{}'\nexit {code}\n",
            args.display(),
            input.display(),
            reply.display()
        );
        let path = self.bin().join(name);
        std::fs::write(&path, script).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn args(&self, name: &str) -> Vec<String> {
        let text = std::fs::read_to_string(self.dir.path().join(format!("{name}.args"))).unwrap();
        text.lines().map(String::from).collect()
    }

    fn ran(&self, name: &str) -> bool {
        self.dir.path().join(format!("{name}.args")).exists()
    }

    fn nalufx(&self, args: &[&str]) -> Output {
        let mut c = Command::new(env!("CARGO_BIN_EXE_nalufx"));
        let _ = c
            .args(args)
            .current_dir(self.dir.path())
            .env("PATH", self.bin())
            .env("HOME", self.dir.path())
            .env("XDG_CONFIG_HOME", self.dir.path())
            .stdin(Stdio::null());
        for (name, _) in std::env::vars() {
            if name.starts_with("NALUFX_") || name.ends_with("_API_KEY") {
                let _ = c.env_remove(name);
            }
        }
        c.output().unwrap()
    }

    fn report(&self) -> Output {
        self.nalufx(&["report", "--from", self.allocation().to_str().unwrap()])
    }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn claude_reply(result: &str) -> String {
    serde_json::json!({
        "type": "result", "subtype": "success", "is_error": false, "result": result,
        "usage": {"input_tokens": 10, "output_tokens": 20},
        "modelUsage": {"claude-opus-5-5": {}}
    })
    .to_string()
}

fn codex_reply(message: &str) -> String {
    let item = serde_json::json!({"type": "item.completed", "item": {"type": "agent_message", "text": message}});
    format!(
        "{{\"type\":\"thread.started\"}}\n{item}\n{{\"type\":\"turn.completed\",\"usage\":{{\"input_tokens\":5,\"output_tokens\":6}}}}\n"
    )
}

#[test]
fn with_one_tool_installed_a_report_needs_no_setup() {
    let m = Machine::new();
    m.tool("claude", &claude_reply(REPORT), 0);
    let o = m.report();
    assert!(o.status.success(), "{}", text(&o.stderr));
    let out = text(&o.stdout);
    assert!(out.contains("Bonds lead the allocation."), "{out}");
    assert!(out.contains("claude") && out.contains("claude-opus-5-5"), "{out}");
    // No tools, no saved session, and the tool's own default model.
    let args = m.args("claude");
    assert!(args.windows(2).any(|w| w == ["--tools", ""]), "{args:?}");
    assert!(args.contains(&"--no-session-persistence".to_string()), "{args:?}");
    assert!(!args.contains(&"--model".to_string()), "{args:?}");
    let prompt = std::fs::read_to_string(m.dir.path().join("claude.stdin")).unwrap();
    assert!(prompt.contains("JSON object only"), "{prompt}");
}

#[test]
fn with_no_tool_installed_the_error_says_what_to_install() {
    let m = Machine::new();
    let o = m.report();
    assert_eq!(o.status.code(), Some(3));
    let err = text(&o.stderr);
    assert!(err.contains("no AI tool is installed"), "{err}");
    assert!(err.contains("Claude Code") && err.contains("Codex") && err.contains("Antigravity"));
}

#[test]
fn with_several_and_no_terminal_the_first_is_used_and_said() {
    let m = Machine::new();
    m.tool("claude", &claude_reply(REPORT), 0);
    m.tool("codex", &codex_reply(REPORT), 0);
    let o = m.report();
    assert!(o.status.success(), "{}", text(&o.stderr));
    assert!(m.ran("claude") && !m.ran("codex"));
    assert!(text(&o.stderr).contains("using Claude Code"), "{}", text(&o.stderr));
    assert!(!m.config().exists(), "a choice made without asking was saved");
}

#[test]
fn ai_use_saves_the_choice_and_reports_follow_it() {
    let m = Machine::new();
    m.tool("claude", &claude_reply(REPORT), 0);
    m.tool("codex", &codex_reply(REPORT), 0);
    let o = m.nalufx(&["ai", "use", "codex"]);
    assert!(o.status.success(), "{}", text(&o.stderr));
    assert!(text(&o.stdout).contains("Codex"), "{}", text(&o.stdout));
    let saved = std::fs::read_to_string(m.config()).unwrap();
    assert!(saved.contains("tool = \"codex\""), "{saved}");

    let o = m.report();
    assert!(o.status.success(), "{}", text(&o.stderr));
    assert!(m.ran("codex") && !m.ran("claude"));
    let args = m.args("codex");
    assert!(args.windows(2).any(|w| w == ["-s", "read-only"]), "{args:?}");

    let shown = text(&m.nalufx(&["ai"]).stdout);
    assert!(shown.contains("Codex") && shown.contains("Antigravity"), "{shown}");
}

#[test]
fn a_tool_that_is_not_installed_cannot_be_chosen() {
    let m = Machine::new();
    let o = m.nalufx(&["ai", "use", "agy"]);
    assert_eq!(o.status.code(), Some(3));
    assert!(text(&o.stderr).contains("Antigravity (`agy`), the chosen AI tool, is not installed"));
    let o = m.nalufx(&["ai", "use", "gpt"]);
    assert!(text(&o.stderr).contains("not an AI tool"), "{}", text(&o.stderr));
}

#[test]
fn a_tools_own_error_is_shown_word_for_word() {
    let m = Machine::new();
    let failed = "{\"type\":\"error\",\"message\":\"The 'gpt-5.5' model is not supported when using Codex with a ChatGPT account.\"}\n";
    m.tool("codex", failed, 1);
    let o = m.report();
    assert_eq!(o.status.code(), Some(5), "{}", text(&o.stderr));
    let err = text(&o.stderr);
    assert!(err.contains("codex failed: The 'gpt-5.5' model is not supported"), "{err}");
    assert!(err.contains("run `codex` once"), "{err}");
}

#[test]
fn a_model_flag_reaches_the_tool() {
    let m = Machine::new();
    m.tool("agy", &serde_json::json!({"status": "SUCCESS", "response": REPORT}).to_string(), 0);
    let o = m.nalufx(&["report", "--model", "fast", "--from", m.allocation().to_str().unwrap()]);
    assert!(o.status.success(), "{}", text(&o.stderr));
    assert!(m.args("agy").windows(2).any(|w| w == ["--model", "fast"]), "{:?}", m.args("agy"));
}

#[test]
fn a_reply_off_the_schema_is_refused() {
    let m = Machine::new();
    m.tool("claude", &claude_reply("Here is your report: it looks fine."), 0);
    let o = m.report();
    assert_eq!(o.status.code(), Some(5), "{}", text(&o.stderr));
    assert!(text(&o.stderr).contains("schema"), "{}", text(&o.stderr));
}

#[test]
fn providers_lists_the_tools_first() {
    let m = Machine::new();
    m.tool("claude", &claude_reply(REPORT), 0);
    let out = text(&m.nalufx(&["providers"]).stdout);
    let claude = out.find("claude").unwrap();
    assert!(claude < out.find("anthropic").unwrap(), "{out}");
    assert!(out.contains("not installed"), "{out}");
}
