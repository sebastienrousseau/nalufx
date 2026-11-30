// SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The AI command-line tool provider against stand-in scripts: time
//! limits, missing programs and failures, with no real tool.
#![cfg(unix)]

use nalufx_llms::adapters::cli::{AiCli, AiTool};
use nalufx_llms::error::LlmError;
use nalufx_llms::provider::{ChatRequest, LlmProvider};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::time::Duration;
use tokio::sync::{Mutex, MutexGuard};

/// One test at a time: a script being written while another test forks
/// leaks its open file into that child, and running it then fails with
/// "Text file busy".
async fn serial() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::const_new(());
    LOCK.lock().await
}

fn script(dir: &tempfile::TempDir, body: &str) -> PathBuf {
    let path = dir.path().join("tool");
    std::fs::write(&path, format!("#!/bin/sh\n/bin/cat > /dev/null\n{body}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

fn request() -> ChatRequest {
    ChatRequest::user(Some("system"), "prompt")
}

#[tokio::test]
async fn a_reply_comes_back_with_the_tools_name_and_model() {
    let _serial = serial().await;
    let dir = tempfile::tempdir().unwrap();
    let out = r#"{"is_error":false,"result":"hello","usage":{"input_tokens":1,"output_tokens":2},"modelUsage":{"claude-x":{}}}"#;
    let cli = AiCli::with_program(AiTool::Claude, script(&dir, &format!("echo '{out}'")), None);
    let r = cli.complete(&request()).await.unwrap();
    assert_eq!(
        (r.text.as_str(), r.provider.as_str(), r.model.as_str()),
        ("hello", "claude", "claude-x")
    );
}

#[tokio::test]
async fn a_tool_past_its_time_limit_is_stopped() {
    let _serial = serial().await;
    let dir = tempfile::tempdir().unwrap();
    let cli = AiCli::with_program(AiTool::Agy, script(&dir, "sleep 30"), None)
        .with_timeout(Duration::from_millis(300));
    let start = std::time::Instant::now();
    let err = cli.complete(&request()).await.unwrap_err();
    assert!(matches!(err, LlmError::Transport { timeout: true, provider: "agy", .. }), "{err}");
    assert!(start.elapsed() < Duration::from_secs(5), "{:?}", start.elapsed());
}

#[tokio::test]
async fn a_program_that_cannot_start_is_a_transport_error() {
    let _serial = serial().await;
    let cli = AiCli::with_program(AiTool::Codex, "/nonexistent/codex".into(), None);
    let err = cli.complete(&request()).await.unwrap_err();
    assert!(matches!(&err, LlmError::Transport { timeout: false, .. }), "{err}");
    assert!(err.to_string().contains("/nonexistent/codex"), "{err}");
}

#[tokio::test]
async fn a_failure_with_only_standard_error_says_what_it_wrote() {
    let _serial = serial().await;
    let dir = tempfile::tempdir().unwrap();
    let cli = AiCli::with_program(
        AiTool::Claude,
        script(&dir, "echo 'Please run claude login' >&2; exit 1"),
        None,
    );
    let err = cli.complete(&request()).await.unwrap_err();
    assert_eq!(
        err,
        LlmError::Tool { provider: "claude", message: "Please run claude login".to_string() }
    );
}

#[tokio::test]
async fn an_empty_reply_is_an_error() {
    let _serial = serial().await;
    let dir = tempfile::tempdir().unwrap();
    let cli = AiCli::with_program(
        AiTool::Agy,
        script(&dir, r#"echo '{"status":"SUCCESS","response":"  "}'"#),
        None,
    );
    let err = cli.complete(&request()).await.unwrap_err();
    assert!(matches!(&err, LlmError::Tool { message, .. } if message.contains("empty")), "{err}");
}

#[tokio::test]
async fn the_tool_runs_in_an_empty_directory_of_its_own() {
    let _serial = serial().await;
    let dir = tempfile::tempdir().unwrap();
    let seen = dir.path().join("seen");
    let body = format!(
        "pwd > '{}'; ls -A >> '{}'; echo '{{\"status\":\"SUCCESS\",\"response\":\"ok\"}}'",
        seen.display(),
        seen.display()
    );
    let cli = AiCli::with_program(AiTool::Agy, script(&dir, &body), None);
    let _ = cli.complete(&request()).await.unwrap();
    let text = std::fs::read_to_string(&seen).unwrap();
    let mut lines = text.lines();
    let cwd = lines.next().unwrap();
    assert!(cwd.contains("nalufx-ai-"), "{cwd}");
    assert_eq!(lines.next(), None, "the directory was not empty: {text}");
    assert!(!std::path::Path::new(cwd).exists(), "{cwd} was left behind");
}

#[tokio::test]
async fn the_tool_sees_only_the_variables_it_needs() {
    let _serial = serial().await;
    // A secret of the caller's, such as an API key, never reaches the tool;
    // what it needs to find its sign-in and the network does.
    // No other test in this binary reads this variable.
    std::env::set_var("NALUFX_TEST_SECRET", "leaked");
    let dir = tempfile::tempdir().unwrap();
    let seen = dir.path().join("env");
    let body = format!(
        "/usr/bin/env > '{}'; echo '{{\"status\":\"SUCCESS\",\"response\":\"ok\"}}'",
        seen.display()
    );
    let cli = AiCli::with_program(AiTool::Agy, script(&dir, &body), None);
    let _ = cli.complete(&request()).await.unwrap();
    let env = std::fs::read_to_string(&seen).unwrap();
    let names: Vec<&str> = env.lines().filter_map(|l| l.split('=').next()).collect();
    assert!(!names.contains(&"NALUFX_TEST_SECRET"), "{env}");
    assert!(names.contains(&"PATH") && names.contains(&"HOME"), "{env}");
}

/// The names of the variables a stand-in `tool` saw.
async fn seen_vars(tool: AiTool, reply: &str) -> Vec<String> {
    let dir = tempfile::tempdir().unwrap();
    let seen = dir.path().join("env");
    let body = format!("/usr/bin/env > '{}'; echo '{reply}'", seen.display());
    let cli = AiCli::with_program(tool, script(&dir, &body), None);
    let _ = cli.complete(&request()).await.unwrap();
    let env = std::fs::read_to_string(&seen).unwrap();
    env.lines().filter_map(|l| l.split('=').next()).map(String::from).collect()
}

#[tokio::test]
async fn claude_code_on_bedrock_keeps_its_aws_sign_in() {
    // Claude Code set up for Amazon Bedrock signs in with AWS variables;
    // without the switch, or for another tool, they stay behind.
    let _serial = serial().await;
    let claude = r#"{"is_error":false,"result":"ok","modelUsage":{"m":{}}}"#;
    let agy = r#"{"status":"SUCCESS","response":"ok"}"#;
    std::env::set_var("AWS_SECRET_ACCESS_KEY", "aws-secret");
    std::env::set_var("AWS_REGION", "eu-west-1");
    let without = seen_vars(AiTool::Claude, claude).await;
    std::env::set_var("CLAUDE_CODE_USE_BEDROCK", "1");
    let with = seen_vars(AiTool::Claude, claude).await;
    let other = seen_vars(AiTool::Agy, agy).await;
    for name in ["CLAUDE_CODE_USE_BEDROCK", "AWS_SECRET_ACCESS_KEY", "AWS_REGION"] {
        std::env::remove_var(name);
    }
    assert!(!without.iter().any(|n| n.starts_with("AWS_")), "{without:?}");
    for name in ["CLAUDE_CODE_USE_BEDROCK", "AWS_SECRET_ACCESS_KEY", "AWS_REGION"] {
        assert!(with.iter().any(|n| n == name), "{name} missing: {with:?}");
    }
    assert!(!other.iter().any(|n| n.starts_with("AWS_") || n.starts_with("CLAUDE_")), "{other:?}");
}
