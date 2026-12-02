// SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
// SPDX-License-Identifier: MIT OR Apache-2.0

//! AI command-line tools as providers: Claude Code, Codex and Antigravity,
//! run on this machine with their user's own sign-in and subscription,
//! and the tool's default model unless one is chosen. No API key.
//!
//! Each prompt runs as one process in an empty scratch directory, with
//! the tool's own tools off where it has the switch (`claude --tools ""`,
//! `codex -s read-only`, `agy --mode plan`), no saved session, a time
//! limit, and only the environment variables it needs to find its
//! sign-in and reach the network ([`PASSED_VARS`]): the caller's API keys
//! and other secrets stay behind.

mod tool;

pub use tool::{AiTool, BEDROCK_VARS};

use crate::error::LlmError;
use crate::provider::{ChatRequest, ChatResponse, LlmProvider};
use async_trait::async_trait;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;
use tokio::io::AsyncWriteExt;
use tokio::process::{Child, Command};

/// How long one prompt may take: the tools start up, sign in and think.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(300);

/// The environment variables every tool keeps; all others are cleared,
/// apart from the tool's own ([`AiTool::own_vars`]) and those of the
/// cloud sign-in it is set up for ([`AiTool::cloud_vars`]).
pub const PASSED_VARS: [&str; 34] = [
    // Finding programs, the home directory and its sign-in files.
    "PATH",
    "HOME",
    "USER",
    "LOGNAME",
    "SHELL",
    "TMPDIR",
    "XDG_CONFIG_HOME",
    "XDG_DATA_HOME",
    "XDG_CACHE_HOME",
    "XDG_STATE_HOME",
    "XDG_RUNTIME_DIR",
    // The desktop keyring a sign-in may be kept in.
    "DBUS_SESSION_BUS_ADDRESS",
    // Language and terminal.
    "LANG",
    "LC_ALL",
    "LC_CTYPE",
    "TERM",
    // Proxies and certificates for reaching the tool's service.
    "HTTPS_PROXY",
    "HTTP_PROXY",
    "NO_PROXY",
    "https_proxy",
    "http_proxy",
    "no_proxy",
    "SSL_CERT_FILE",
    "SSL_CERT_DIR",
    "NODE_EXTRA_CA_CERTS",
    // Windows: the profile, temporary directory and system paths.
    "USERPROFILE",
    "APPDATA",
    "LOCALAPPDATA",
    "TEMP",
    "TMP",
    "SystemRoot",
    "PATHEXT",
    "HOMEDRIVE",
    "HOMEPATH",
];

/// The most of a failed tool's own output an error carries.
const MAX_ERROR_CHARS: usize = 600;

/// An AI command-line tool as a provider.
#[derive(Clone, Debug)]
pub struct AiCli {
    tool: AiTool,
    program: PathBuf,
    program_text: String,
    model: Option<String>,
    timeout: Duration,
}

impl AiCli {
    /// `tool` as installed on `PATH`, with its default model unless
    /// `model` names one.
    ///
    /// # Errors
    ///
    /// [`LlmError::Config`] if the tool is not installed.
    pub fn new(tool: AiTool, model: Option<String>) -> Result<Self, LlmError> {
        let program = tool.find().ok_or_else(|| {
            LlmError::Config(format!("{} (`{}`) is not installed", tool.label(), tool.name()))
        })?;
        Ok(Self::with_program(tool, program, model))
    }

    /// `tool` at `program`, for a tool off `PATH` and for tests.
    #[must_use]
    pub fn with_program(tool: AiTool, program: PathBuf, model: Option<String>) -> Self {
        let program_text = program.display().to_string();
        let model = model.filter(|m| !m.trim().is_empty());
        Self { tool, program, program_text, model, timeout: DEFAULT_TIMEOUT }
    }

    /// The same provider with another time limit.
    #[must_use]
    pub const fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// The tool.
    #[must_use]
    pub const fn tool(&self) -> AiTool {
        self.tool
    }

    /// Runs the tool once in `dir` and returns its standard output, or
    /// what it said when it failed.
    async fn run(&self, dir: &Path, request: &ChatRequest) -> Result<String, LlmError> {
        let (system, prompt) = texts(request);
        let call = self.tool.invocation(&system, &prompt, self.model.as_deref());
        let mut child = self.spawn(dir, &call.args, call.stdin.is_some())?;
        if let (Some(text), Some(mut stdin)) = (call.stdin, child.stdin.take()) {
            stdin.write_all(text.as_bytes()).await.map_err(|e| self.failed(e.to_string()))?;
        }
        let output = tokio::time::timeout(self.timeout, child.wait_with_output())
            .await
            .map_err(|_| self.timed_out())?
            .map_err(|e| self.failed(e.to_string()))?;
        self.outcome(&output)
    }

    /// Starts the tool in `dir`; it is killed if dropped before it ends.
    fn spawn(&self, dir: &Path, args: &[String], stdin: bool) -> Result<Child, LlmError> {
        let cloud = self.tool.cloud_vars(|name| std::env::var_os(name).is_some());
        let keep = PASSED_VARS.iter().chain(self.tool.own_vars()).chain(cloud);
        Command::new(&self.program)
            .args(args)
            .current_dir(dir)
            .env_clear()
            .envs(keep.filter_map(|&name| std::env::var_os(name).map(|v| (name, v))))
            .stdin(if stdin { Stdio::piped() } else { Stdio::null() })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| self.failed(format!("could not start {}: {e}", self.program_text)))
    }

    /// A finished run's standard output, or why it failed: in the tool's
    /// own format if it said, else the end of its standard error.
    fn outcome(&self, output: &std::process::Output) -> Result<String, LlmError> {
        let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
        if output.status.success() {
            return Ok(stdout);
        }
        let said = self.tool.parse(&stdout).err().filter(|m| !m.starts_with("not JSON"));
        let stderr = String::from_utf8_lossy(&output.stderr);
        Err(self.tool_error(said.unwrap_or_else(|| last_lines(&stderr, &output.status))))
    }

    /// A tool that could not run.
    fn failed(&self, message: String) -> LlmError {
        LlmError::Transport { provider: self.tool.name(), message, timeout: false }
    }

    /// A tool that ran past the time limit.
    fn timed_out(&self) -> LlmError {
        let message = format!("no reply within {} seconds", self.timeout.as_secs());
        LlmError::Transport { provider: self.tool.name(), message, timeout: true }
    }

    /// A tool that ran and said it failed, in its own words.
    fn tool_error(&self, message: String) -> LlmError {
        let message: String = message.trim().chars().take(MAX_ERROR_CHARS).collect();
        LlmError::Tool { provider: self.tool.name(), message }
    }
}

#[async_trait]
impl LlmProvider for AiCli {
    fn name(&self) -> &'static str {
        self.tool.name()
    }

    fn model(&self) -> &str {
        self.model.as_deref().unwrap_or("default")
    }

    fn base_url(&self) -> &str {
        &self.program_text
    }

    async fn complete(&self, request: &ChatRequest) -> Result<ChatResponse, LlmError> {
        let dir = Scratch::new().map_err(|e| self.failed(format!("no scratch directory: {e}")))?;
        let stdout = self.run(dir.path(), request).await?;
        let reply = self.tool.parse(&stdout).map_err(|m| self.tool_error(m))?;
        if reply.text.trim().is_empty() {
            return Err(self.tool_error("the reply was empty".to_string()));
        }
        Ok(ChatResponse {
            text: reply.text,
            usage: reply.usage,
            model: reply.model.or_else(|| self.model.clone()).unwrap_or_else(|| "default".into()),
            provider: self.tool.name().to_string(),
        })
    }
}

/// The system instructions and the conversation as one prompt.
fn texts(request: &ChatRequest) -> (String, String) {
    let mut prompt: Vec<&str> = request.messages.iter().map(|m| m.content.as_str()).collect();
    if request.json {
        prompt.push("Reply with the JSON object only, with no text around it.");
    }
    (request.system.clone().unwrap_or_default(), prompt.join("\n\n"))
}

/// The end of what a failed tool wrote to standard error, or its exit
/// status if it wrote nothing.
fn last_lines(stderr: &str, status: &std::process::ExitStatus) -> String {
    let text = stderr.trim();
    if text.is_empty() {
        return format!("exited with {status}");
    }
    let start = text.char_indices().rev().nth(MAX_ERROR_CHARS - 1).map_or(0, |(i, _)| i);
    text[start..].to_string()
}

/// An empty directory for one run, removed afterwards.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> std::io::Result<Self> {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.subsec_nanos());
        let dir = std::env::temp_dir().join(format!("nalufx-ai-{}-{nanos}", std::process::id()));
        std::fs::create_dir(&dir)?;
        Ok(Self(dir))
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::*;
    use crate::provider::{Message, Role};

    #[test]
    fn a_json_request_asks_for_the_object_only() {
        let mut r = ChatRequest::user(Some("sys"), "facts");
        r.json = true;
        let (system, prompt) = texts(&r);
        assert_eq!(system, "sys");
        assert!(prompt.starts_with("facts\n\n") && prompt.ends_with("no text around it."));
        r.messages.push(Message { role: Role::User, content: "more".into() });
        r.json = false;
        assert_eq!(texts(&r).1, "facts\n\nmore");
    }

    #[test]
    fn a_long_error_keeps_its_end() {
        let long = "x".repeat(2000) + "the reason";
        let status = std::process::ExitStatus::default();
        let tail = last_lines(&long, &status);
        assert_eq!(tail.chars().count(), MAX_ERROR_CHARS);
        assert!(tail.ends_with("the reason"));
        assert!(last_lines("  ", &status).starts_with("exited with"));
    }

    #[test]
    fn the_scratch_directory_is_empty_and_goes_away() {
        let s = Scratch::new().unwrap();
        let path = s.path().to_path_buf();
        assert_eq!(std::fs::read_dir(&path).unwrap().count(), 0);
        drop(s);
        assert!(!path.exists());
    }

    #[test]
    fn the_model_is_the_tools_default_unless_one_is_named() {
        let cli = AiCli::with_program(AiTool::Claude, "/nonexistent/claude".into(), None);
        assert_eq!((cli.model(), cli.name()), ("default", "claude"));
        let blank = AiCli::with_program(AiTool::Codex, "codex".into(), Some("  ".into()));
        assert_eq!(blank.model(), "default");
    }
}
