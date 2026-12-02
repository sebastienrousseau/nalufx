// SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The `nalufx` binary at its edges: standard input, empty files, keys
//! in the environment, and errors that have no hint to give.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

fn nalufx(dir: &Path, args: &[&str], env: &[(&str, &str)], stdin: Option<&str>) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_nalufx"));
    let _ = cmd
        .args(args)
        .current_dir(dir)
        .env("HOME", dir)
        .env("XDG_CONFIG_HOME", dir)
        .env("APPDATA", dir)
        .env_remove("NALUFX_CONFIG")
        .env_remove("NALUFX_LLM_PROVIDER")
        .env_remove("NALUFX_LLM_MODEL")
        .env_remove("ANTHROPIC_API_KEY")
        .envs(env.iter().copied())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().expect("nalufx runs");
    let mut input = child.stdin.take().unwrap();
    if let Some(text) = stdin {
        input.write_all(text.as_bytes()).unwrap();
    }
    drop(input);
    child.wait_with_output().unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// `report --from -` reads the allocation from standard input, and
/// says when what arrives is not one; no request is made.
#[test]
fn a_report_reads_its_allocation_from_standard_input() {
    let dir = tempfile::tempdir().unwrap();
    let args = ["report", "--provider", "anthropic", "--model", "m", "--from", "-"];
    let o = nalufx(dir.path(), &args, &[("ANTHROPIC_API_KEY", "sk-test")], Some("not json"));
    assert_eq!(o.status.code(), Some(3));
    assert!(text(&o.stderr).contains("-: not an allocation"), "{}", text(&o.stderr));
}

#[test]
fn a_file_with_no_rows_is_an_input_error() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("empty.csv");
    std::fs::write(&file, "A,B\n").unwrap();
    let o = nalufx(dir.path(), &["allocate", "--file", file.to_str().unwrap()], &[], None);
    assert_eq!(o.status.code(), Some(3));
    assert!(text(&o.stderr).contains("no assets or no rows"), "{}", text(&o.stderr));
}

/// An error from the maths carries no hint, and prints none.
#[test]
fn an_error_without_a_hint_prints_only_the_error() {
    let dir = tempfile::tempdir().unwrap();
    let o = nalufx(dir.path(), &["forecast", "--history", "1,2,3", "--seasonal", "5"], &[], None);
    assert_eq!(o.status.code(), Some(3));
    let err = text(&o.stderr);
    assert!(err.contains("two cycles") && !err.contains("hint:"), "{err}");
}

#[test]
fn providers_say_which_api_keys_are_set() {
    let dir = tempfile::tempdir().unwrap();
    let o = nalufx(dir.path(), &["providers"], &[("ANTHROPIC_API_KEY", "sk-test")], None);
    assert!(o.status.success(), "{}", text(&o.stderr));
    let line =
        text(&o.stdout).lines().find(|l| l.contains("anthropic")).unwrap_or_default().to_string();
    assert!(line.contains("yes"), "{line}");
}

/// The check starts the provider as the server would: without its key
/// it fails naming the variable; with it, it says the key is set.
#[test]
fn config_check_needs_the_providers_key() {
    let dir = tempfile::tempdir().unwrap();
    let key_hash = "a".repeat(64);
    let env = [
        ("NALUFX_API_KEY_SHA256", key_hash.as_str()),
        ("NALUFX_LLM_PROVIDER", "anthropic"),
        ("NALUFX_LLM_MODEL", "claude-sonnet-5-5"),
    ];
    let o = nalufx(dir.path(), &["config", "check"], &env, None);
    assert!(!o.status.success());
    assert!(text(&o.stderr).contains("ANTHROPIC_API_KEY"), "{}", text(&o.stderr));
    let with_key = [env[0], env[1], env[2], ("ANTHROPIC_API_KEY", "sk-test")];
    let o = nalufx(dir.path(), &["config", "check"], &with_key, None);
    assert!(o.status.success(), "{}", text(&o.stderr));
    assert!(
        text(&o.stdout).contains("The provider's key, ANTHROPIC_API_KEY, is set."),
        "{}",
        text(&o.stdout)
    );
}

/// A file whose only column is the date names no asset.
#[test]
fn a_file_with_only_a_date_column_names_no_asset() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("dates.csv");
    std::fs::write(&file, "date\n2026-01-01\n2026-01-02\n").unwrap();
    let o = nalufx(dir.path(), &["allocate", "--file", file.to_str().unwrap()], &[], None);
    assert_eq!(o.status.code(), Some(3));
    assert!(text(&o.stderr).contains("no assets or no rows"), "{}", text(&o.stderr));
}

/// `serve` reads its address before it fails on the missing API key.
#[test]
fn serve_without_an_api_key_fails_before_listening() {
    let dir = tempfile::tempdir().unwrap();
    let o = nalufx(dir.path(), &["serve"], &[], None);
    assert!(!o.status.success());
    assert!(text(&o.stderr).contains("NALUFX_API_KEY_SHA256"), "{}", text(&o.stderr));
}

/// With a valid configuration and no `--addr`, `serve` takes the
/// configured address, starts, and stops when its audit log cannot be
/// opened, saying why.
#[test]
fn serve_stops_when_its_audit_log_cannot_be_opened() {
    let dir = tempfile::tempdir().unwrap();
    let key_hash = "a".repeat(64);
    let audit = dir.path().join("no-such-dir").join("audit.jsonl");
    let env = [
        ("NALUFX_API_KEY_SHA256", key_hash.as_str()),
        ("NALUFX_ADDR", "127.0.0.1:0"),
        ("NALUFX_AUDIT_LOG", audit.to_str().unwrap()),
    ];
    let o = nalufx(dir.path(), &["serve"], &env, None);
    assert_eq!(o.status.code(), Some(1), "{}", text(&o.stderr));
    assert!(text(&o.stderr).contains("audit log"), "{}", text(&o.stderr));
}
