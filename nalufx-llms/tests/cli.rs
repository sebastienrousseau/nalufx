//! The AI command-line tool provider against stand-in scripts: time
//! limits, missing programs and failures, with no real tool.
#![cfg(unix)]

use nalufx_llms::adapters::cli::{AiCli, AiTool};
use nalufx_llms::error::LlmError;
use nalufx_llms::provider::{ChatRequest, LlmProvider};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::time::Duration;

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
    let cli = AiCli::with_program(AiTool::Codex, "/nonexistent/codex".into(), None);
    let err = cli.complete(&request()).await.unwrap_err();
    assert!(matches!(&err, LlmError::Transport { timeout: false, .. }), "{err}");
    assert!(err.to_string().contains("/nonexistent/codex"), "{err}");
}

#[tokio::test]
async fn a_failure_with_only_standard_error_says_what_it_wrote() {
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
