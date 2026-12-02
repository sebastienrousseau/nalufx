// SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The server's whole life, as the `nalufx-api` binary: logging and span
//! export start, then a setting that cannot work stops it, with the
//! reason. Each run is a process of its own with its own environment,
//! so nothing here changes the test process's environment.

use std::path::Path;
use std::process::{Command, Output};

/// Runs `nalufx-api` in `dir` with an API key, a free port and `env`.
fn server(dir: &Path, env: &[(&str, &str)]) -> Output {
    let key_hash = "a".repeat(64);
    Command::new(env!("CARGO_BIN_EXE_nalufx-api"))
        .current_dir(dir)
        .env("HOME", dir)
        .env_remove("NALUFX_CONFIG")
        .env_remove("ANTHROPIC_API_KEY")
        .env("NALUFX_API_KEY_SHA256", &key_hash)
        .env("NALUFX_ADDR", "127.0.0.1:0")
        .envs(env.iter().copied())
        .output()
        .expect("nalufx-api runs")
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

/// A collector nobody listens on: spans are exported, and at shutdown
/// the flush may fail, which is logged, not fatal.
#[test]
fn an_audit_log_that_cannot_be_opened_stops_the_server_and_says_why() {
    let dir = tempfile::tempdir().unwrap();
    let audit = dir.path().join("no-such-dir").join("audit.jsonl");
    let o = server(
        dir.path(),
        &[
            ("OTEL_EXPORTER_OTLP_ENDPOINT", "http://127.0.0.1:9"),
            ("NALUFX_AUDIT_LOG", audit.to_str().unwrap()),
        ],
    );
    assert!(!o.status.success());
    assert!(stderr(&o).contains("the audit log"), "{}", stderr(&o));
}

#[test]
fn a_language_model_without_its_key_stops_the_server() {
    let dir = tempfile::tempdir().unwrap();
    let o = server(
        dir.path(),
        &[("NALUFX_LLM_PROVIDER", "anthropic"), ("NALUFX_LLM_MODEL", "claude-sonnet-5-5")],
    );
    assert!(!o.status.success());
    assert!(stderr(&o).contains("ANTHROPIC_API_KEY"), "{}", stderr(&o));
}
