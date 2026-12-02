// SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
// SPDX-License-Identifier: MIT OR Apache-2.0

//! `run` with a language model configured whose key is missing: the
//! server stops before it listens, and says why. Its own test binary,
//! because logging starts once per process.

use nalufx_api::config::{ApiConfig, LlmSettings};
use nalufx_api::run::run;
use std::net::SocketAddr;

#[tokio::test]
async fn a_language_model_without_its_key_stops_the_server() {
    std::env::remove_var("ANTHROPIC_API_KEY");
    let config = ApiConfig {
        addr: SocketAddr::from(([127, 0, 0, 1], 0)),
        llm: Some(LlmSettings {
            provider: "anthropic".into(),
            model: "claude-sonnet-5-5".into(),
            max_tokens: 1024,
        }),
        ..ApiConfig::with_keys(vec![[0u8; 32]])
    };
    let err = run(config).await.expect_err("the provider's key is missing");
    assert!(err.contains("ANTHROPIC_API_KEY"), "{err}");
}
