// SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The AI command-line tools nalufx can run, how each is called, and how
//! each one's output is read.

use crate::provider::TokenUsage;
use serde_json::Value;
use std::path::{Path, PathBuf};

/// The variable that sets Claude Code up to run through Amazon Bedrock.
const BEDROCK_SWITCH: &str = "CLAUDE_CODE_USE_BEDROCK";

/// What Claude Code on Amazon Bedrock signs in with: the AWS region,
/// profile, credentials and files, a Bedrock API key, and its own
/// Bedrock settings.
pub const BEDROCK_VARS: [&str; 12] = [
    "AWS_REGION",
    "AWS_DEFAULT_REGION",
    "AWS_PROFILE",
    "AWS_CONFIG_FILE",
    "AWS_SHARED_CREDENTIALS_FILE",
    "AWS_ACCESS_KEY_ID",
    "AWS_SECRET_ACCESS_KEY",
    "AWS_SESSION_TOKEN",
    "AWS_BEARER_TOKEN_BEDROCK",
    "ANTHROPIC_BEDROCK_BASE_URL",
    "CLAUDE_CODE_SKIP_BEDROCK_AUTH",
    "ANTHROPIC_MODEL",
];

/// An AI command-line tool, run with its user's own sign-in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AiTool {
    /// Claude Code, `claude`.
    Claude,
    /// OpenAI's Codex CLI, `codex`.
    Codex,
    /// Google's Antigravity CLI, `agy`.
    Agy,
}

/// How a tool is called: its arguments, and what goes to standard input.
pub(super) struct Invocation {
    pub(super) args: Vec<String>,
    pub(super) stdin: Option<String>,
}

/// What a tool replied.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Reply {
    pub(super) text: String,
    pub(super) model: Option<String>,
    pub(super) usage: TokenUsage,
}

impl AiTool {
    /// Every tool, in the order nalufx prefers them when several are
    /// installed and none is chosen.
    pub const ALL: [Self; 3] = [Self::Claude, Self::Codex, Self::Agy];

    /// The provider name, which is also the command's name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Codex => "codex",
            Self::Agy => "agy",
        }
    }

    /// The product's name, for people.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Claude => "Claude Code",
            Self::Codex => "Codex",
            Self::Agy => "Antigravity",
        }
    }

    /// The environment variables this tool reads for its own sign-in and
    /// settings, kept beside [`super::PASSED_VARS`]. An API key the tool
    /// would prefer to the user's sign-in (`ANTHROPIC_API_KEY`,
    /// `OPENAI_API_KEY`) is not among them: a report runs on the
    /// subscription, as the user chose.
    #[must_use]
    pub const fn own_vars(self) -> &'static [&'static str] {
        match self {
            Self::Claude => &["CLAUDE_CONFIG_DIR", "CLAUDE_CODE_OAUTH_TOKEN", BEDROCK_SWITCH],
            Self::Codex => &["CODEX_HOME"],
            Self::Agy => &[],
        }
    }

    /// The variables of the cloud sign-in this tool is set up for, kept
    /// too: for Claude Code with `CLAUDE_CODE_USE_BEDROCK` set, the AWS
    /// region and credentials it reaches Amazon Bedrock with. `is_set`
    /// says whether a variable is set.
    #[must_use]
    pub fn cloud_vars(self, is_set: impl Fn(&str) -> bool) -> &'static [&'static str] {
        if self == Self::Claude && is_set(BEDROCK_SWITCH) {
            &BEDROCK_VARS
        } else {
            &[]
        }
    }

    /// The tool with this provider name.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.name() == name)
    }

    /// Where the command is on `PATH`, if it is installed.
    #[must_use]
    pub fn find(self) -> Option<PathBuf> {
        let path = std::env::var_os("PATH")?;
        std::env::split_paths(&path).find_map(|dir| executable(&dir, self.name()))
    }

    /// The installed tools, in [`AiTool::ALL`]'s order.
    #[must_use]
    pub fn installed() -> Vec<(Self, PathBuf)> {
        Self::ALL.into_iter().filter_map(|t| t.find().map(|p| (t, p))).collect()
    }

    /// The arguments for one prompt, with no tools, no saved session and,
    /// unless `model` is given, the tool's own default model.
    pub(super) fn invocation(self, system: &str, prompt: &str, model: Option<&str>) -> Invocation {
        let mut args: Vec<String> = match self {
            Self::Claude => {
                ["-p", "--output-format", "json", "--tools", "", "--no-session-persistence"]
                    .map(String::from)
                    .to_vec()
            },
            Self::Codex => [
                "exec",
                "--ephemeral",
                "--skip-git-repo-check",
                "-s",
                "read-only",
                "--color",
                "never",
                "--json",
            ]
            .map(String::from)
            .to_vec(),
            Self::Agy => ["--output-format", "json", "--mode", "plan"].map(String::from).to_vec(),
        };
        if let Some(m) = model {
            args.extend(["--model".to_string(), m.to_string()]);
        }
        let joined = format!("{system}\n\n{prompt}");
        match self {
            Self::Claude => {
                args.extend(["--system-prompt".to_string(), system.to_string()]);
                Invocation { args, stdin: Some(prompt.to_string()) }
            },
            Self::Codex => {
                args.push("-".to_string());
                Invocation { args, stdin: Some(joined) }
            },
            // Antigravity reads its prompt from the argument only.
            Self::Agy => {
                args.extend(["-p".to_string(), joined]);
                Invocation { args, stdin: None }
            },
        }
    }

    /// The reply in the tool's output, or the tool's own error message.
    pub(super) fn parse(self, stdout: &str) -> Result<Reply, String> {
        match self {
            Self::Claude => claude(stdout),
            Self::Codex => codex(stdout),
            Self::Agy => agy(stdout),
        }
    }
}

/// The command `name` in `dir`, if it is there; on Windows with each of
/// `PATHEXT`'s extensions too.
fn executable(dir: &Path, name: &str) -> Option<PathBuf> {
    let exts = std::env::var("PATHEXT").ok().filter(|_| cfg!(windows)).unwrap_or_default();
    std::iter::once(String::new())
        .chain(exts.split(';').filter(|e| !e.is_empty()).map(str::to_lowercase))
        .map(|ext| dir.join(format!("{name}{ext}")))
        .find(|p| p.is_file())
}

/// A JSON number as a token count.
fn tokens(v: &Value, key: &str) -> u32 {
    v.get(key).and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok()).unwrap_or(0)
}

/// `claude -p --output-format json`: one object with `result`.
fn claude(stdout: &str) -> Result<Reply, String> {
    let v: Value = serde_json::from_str(stdout.trim()).map_err(|e| format!("not JSON: {e}"))?;
    let text = v.get("result").and_then(Value::as_str).unwrap_or_default().to_string();
    if v.get("is_error").and_then(Value::as_bool).unwrap_or(false) {
        return Err(if text.is_empty() { "failed".to_string() } else { text });
    }
    let u = v.get("usage").cloned().unwrap_or(Value::Null);
    let input = ["input_tokens", "cache_creation_input_tokens", "cache_read_input_tokens"]
        .iter()
        .map(|k| tokens(&u, k))
        .fold(0u32, u32::saturating_add);
    let model =
        v.get("modelUsage").and_then(Value::as_object).and_then(|m| m.keys().next().cloned());
    let usage = TokenUsage { input_tokens: input, output_tokens: tokens(&u, "output_tokens") };
    Ok(Reply { text, model, usage })
}

/// `codex exec --json`: one event per line; the last agent message is
/// the reply, and an error event, with no reply, is the tool's error.
fn codex(stdout: &str) -> Result<Reply, String> {
    let mut reply = Reply { text: String::new(), model: None, usage: TokenUsage::default() };
    let mut error = None;
    for event in stdout.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()) {
        codex_event(&event, &mut reply, &mut error);
    }
    match error {
        Some(message) if reply.text.is_empty() => Err(message),
        _ => Ok(reply),
    }
}

/// One Codex event into the reply so far, or the error.
fn codex_event(event: &Value, reply: &mut Reply, error: &mut Option<String>) {
    let item = event.get("item").cloned().unwrap_or(Value::Null);
    match event.get("type").and_then(Value::as_str) {
        Some("item.completed") if item.get("type") == Some(&"agent_message".into()) => {
            reply.text = item.get("text").and_then(Value::as_str).unwrap_or_default().into();
        },
        Some("error") => *error = event.get("message").and_then(Value::as_str).map(String::from),
        Some("turn.completed") => {
            let u = event.get("usage").cloned().unwrap_or(Value::Null);
            reply.usage = TokenUsage {
                input_tokens: tokens(&u, "input_tokens"),
                output_tokens: tokens(&u, "output_tokens"),
            };
        },
        _ => {},
    }
}

/// `agy --output-format json`: one object with `status` and `response`.
fn agy(stdout: &str) -> Result<Reply, String> {
    let v: Value = serde_json::from_str(stdout.trim()).map_err(|e| format!("not JSON: {e}"))?;
    let status = v.get("status").and_then(Value::as_str).unwrap_or("no status");
    let text = v.get("response").and_then(Value::as_str).unwrap_or_default().to_string();
    if status != "SUCCESS" {
        let error = v.get("error").and_then(Value::as_str).map(String::from);
        return Err(error.unwrap_or(if text.is_empty() { status.to_string() } else { text }));
    }
    let u = v.get("usage").cloned().unwrap_or(Value::Null);
    let usage = TokenUsage {
        input_tokens: tokens(&u, "input_tokens"),
        output_tokens: tokens(&u, "output_tokens"),
    };
    Ok(Reply { text, model: None, usage })
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::*;

    // Shapes as the tools printed them (Claude Code 2.1, Codex 0.170,
    // Antigravity 1.5), trimmed.
    const CLAUDE_OK: &str = r#"{"type":"result","subtype":"success","is_error":false,"result":"OK","usage":{"input_tokens":2,"cache_creation_input_tokens":4160,"cache_read_input_tokens":0,"output_tokens":4},"modelUsage":{"claude-opus-5-5":{"inputTokens":2}}}"#;
    const CODEX_OK: &str = r#"{"type":"thread.started","thread_id":"t"}
{"type":"turn.started"}
{"type":"item.completed","item":{"id":"item_0","type":"agent_message","text":"OK"}}
{"type":"turn.completed","usage":{"input_tokens":16804,"cached_input_tokens":13696,"output_tokens":5}}"#;
    const CODEX_FAILED: &str = r#"{"type":"thread.started","thread_id":"t"}
{"type":"item.completed","item":{"id":"item_0","type":"error","message":"Model metadata for `gpt-5.5` not found."}}
{"type":"error","message":"The 'gpt-5.5' model is not supported when using Codex with a ChatGPT account."}
{"type":"turn.failed","error":{"message":"The 'gpt-5.5' model is not supported when using Codex with a ChatGPT account."}}"#;
    const AGY_OK: &str = r#"{"conversation_id":"c","status":"SUCCESS","response":"OK\n","num_turns":1,"usage":{"input_tokens":10405,"output_tokens":137}}"#;

    #[test]
    fn a_failure_with_no_words_still_says_what_failed() {
        let claude = r#"{"type":"result","is_error":true,"result":""}"#;
        assert_eq!(AiTool::Claude.parse(claude).unwrap_err(), "failed");
        let agy = r#"{"status":"QUOTA_EXCEEDED","response":""}"#;
        assert_eq!(AiTool::Agy.parse(agy).unwrap_err(), "QUOTA_EXCEEDED");
        let agy_said = r#"{"status":"ERROR","response":"Sign in again."}"#;
        assert_eq!(AiTool::Agy.parse(agy_said).unwrap_err(), "Sign in again.");
    }

    #[test]
    fn a_codex_error_it_recovered_from_is_not_a_failure() {
        let recovered = r#"{"type":"error","message":"Reconnecting..."}
{"type":"item.completed","item":{"id":"item_0","type":"agent_message","text":"OK"}}
{"type":"turn.completed","usage":{"input_tokens":3,"output_tokens":1}}"#;
        assert_eq!(AiTool::Codex.parse(recovered).map(|r| r.text), Ok("OK".to_string()));
    }

    #[test]
    fn claude_reads_the_result_the_model_and_every_input_token() {
        let r = AiTool::Claude.parse(CLAUDE_OK).unwrap();
        assert_eq!((r.text.as_str(), r.model.as_deref()), ("OK", Some("claude-opus-5-5")));
        assert_eq!(r.usage, TokenUsage { input_tokens: 4162, output_tokens: 4 });
    }

    #[test]
    fn a_claude_error_is_its_own_message() {
        let out = r#"{"type":"result","subtype":"success","is_error":true,"result":"Not logged in · Please run /login"}"#;
        assert_eq!(AiTool::Claude.parse(out).unwrap_err(), "Not logged in · Please run /login");
    }

    #[test]
    fn codex_reads_the_agent_message_and_its_usage() {
        let r = AiTool::Codex.parse(CODEX_OK).unwrap();
        assert_eq!((r.text.as_str(), r.model), ("OK", None));
        assert_eq!(r.usage, TokenUsage { input_tokens: 16804, output_tokens: 5 });
    }

    #[test]
    fn a_codex_error_is_its_own_message() {
        let e = AiTool::Codex.parse(CODEX_FAILED).unwrap_err();
        assert_eq!(
            e,
            "The 'gpt-5.5' model is not supported when using Codex with a ChatGPT account."
        );
    }

    #[test]
    fn agy_reads_the_response() {
        let r = AiTool::Agy.parse(AGY_OK).unwrap();
        assert_eq!(r.text, "OK\n");
        assert_eq!(r.usage, TokenUsage { input_tokens: 10405, output_tokens: 137 });
    }

    #[test]
    fn an_agy_failure_says_why() {
        let out = r#"{"status":"ERROR","error":"quota exhausted","response":""}"#;
        assert_eq!(AiTool::Agy.parse(out).unwrap_err(), "quota exhausted");
        assert_eq!(AiTool::Agy.parse(r#"{"status":"CANCELLED"}"#).unwrap_err(), "CANCELLED");
    }

    #[test]
    fn output_that_is_not_json_is_an_error() {
        assert!(AiTool::Claude.parse("Error: boom").unwrap_err().starts_with("not JSON"));
        assert!(AiTool::Agy.parse("").is_err());
    }

    #[test]
    fn no_tool_gets_tools_or_keeps_a_session() {
        let claude = AiTool::Claude.invocation("sys", "hi", None);
        assert!(claude.args.windows(2).any(|w| w == ["--tools", ""]), "{:?}", claude.args);
        assert!(claude.args.contains(&"--no-session-persistence".into()));
        assert_eq!(claude.stdin.as_deref(), Some("hi"));
        let codex = AiTool::Codex.invocation("sys", "hi", None);
        assert!(codex.args.windows(2).any(|w| w == ["-s", "read-only"]));
        assert!(codex.args.contains(&"--ephemeral".into()));
        assert_eq!(codex.stdin.as_deref(), Some("sys\n\nhi"));
        let agy = AiTool::Agy.invocation("sys", "hi", None);
        assert!(agy.args.windows(2).any(|w| w == ["--mode", "plan"]));
        assert_eq!(agy.args.last().map(String::as_str), Some("sys\n\nhi"));
        assert!(agy.stdin.is_none());
    }

    #[test]
    fn the_default_model_is_the_tools_own() {
        for tool in AiTool::ALL {
            assert!(!tool.invocation("s", "p", None).args.contains(&"--model".into()), "{tool:?}");
            let chosen = tool.invocation("s", "p", Some("m")).args;
            assert!(chosen.windows(2).any(|w| w == ["--model", "m"]), "{tool:?}");
        }
    }

    #[test]
    fn names_round_trip() {
        for tool in AiTool::ALL {
            assert_eq!(AiTool::from_name(tool.name()), Some(tool));
        }
        assert_eq!(AiTool::from_name("anthropic"), None);
    }
}
