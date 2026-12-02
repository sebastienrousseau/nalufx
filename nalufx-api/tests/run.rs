// SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
// SPDX-License-Identifier: MIT OR Apache-2.0

//! `run`, the server's whole life: logging and span export start, the
//! server cannot open its audit log, says so, and shuts the exporter
//! down. Its own test binary, because logging starts once per process.

use nalufx_api::config::ApiConfig;
use nalufx_api::run::run;
use std::net::SocketAddr;

#[tokio::test]
async fn an_audit_log_that_cannot_be_opened_stops_the_server_and_says_why() {
    // A collector nobody listens on: spans are exported, and at shutdown
    // the flush may fail, which is logged, not fatal.
    std::env::set_var("OTEL_EXPORTER_OTLP_ENDPOINT", "http://127.0.0.1:9");
    let dir = tempfile::tempdir().unwrap();
    let config = ApiConfig {
        addr: SocketAddr::from(([127, 0, 0, 1], 0)),
        audit_log: Some(dir.path().join("no-such-dir").join("audit.jsonl")),
        ..ApiConfig::with_keys(vec![[0u8; 32]])
    };
    let err = run(config).await.expect_err("the audit log cannot be opened");
    assert!(err.contains("audit"), "{err}");
}
