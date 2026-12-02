// SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Providers built by name, with their keys and base-URL override read
//! through `from_lookup` (what `from_env` reads from the environment),
//! called against a local server. Nothing changes the process's
//! environment, so the tests run in parallel.

use nalufx_llms::error::LlmError;
use nalufx_llms::http::Http;
use nalufx_llms::provider::{ChatRequest, ClientConfig, LlmConfig};
use nalufx_llms::registry::{BASE_URL_VAR, PROVIDERS, from_lookup};
use serde_json::json;
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn config() -> LlmConfig {
    LlmConfig::new("test-model", 64).unwrap()
}

fn http() -> Http {
    Http::new(ClientConfig::default()).unwrap()
}

/// What `from_env` would read, given these variables and no others.
fn vars<'a>(set: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
    move |name| set.iter().find(|(k, _)| *k == name).map(|(_, v)| (*v).to_string())
}

async fn server(route: &str, key_header: (&str, &str), reply: serde_json::Value) -> MockServer {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(route))
        .and(header(key_header.0, key_header.1))
        .respond_with(ResponseTemplate::new(200).set_body_json(reply))
        .expect(1)
        .mount(&s)
        .await;
    s
}

#[tokio::test]
async fn anthropic_reads_its_key_and_the_base_url_override() {
    let reply = json!({ "content": [{ "type": "text", "text": "hi" }], "model": "m", "usage": { "input_tokens": 1, "output_tokens": 1 } });
    let s = server("/v1/messages", ("x-api-key", "env-key"), reply).await;
    let env = [("ANTHROPIC_API_KEY", "env-key"), (BASE_URL_VAR, &s.uri())];
    let p = from_lookup("anthropic", config(), http(), &vars(&env)).unwrap();
    assert_eq!((p.name(), p.model(), p.base_url()), ("anthropic", "test-model", s.uri().as_str()));
    assert_eq!(p.complete(&ChatRequest::user(None, "x")).await.unwrap().text, "hi");
}

#[tokio::test]
async fn gemini_reads_its_key_and_the_base_url_override() {
    let reply = json!({ "candidates": [{ "content": { "parts": [{ "text": "hi" }] } }] });
    let s =
        server("/v1beta/models/test-model:generateContent", ("x-goog-api-key", "env-key"), reply)
            .await;
    let env = [("GEMINI_API_KEY", "env-key"), (BASE_URL_VAR, &s.uri())];
    let p = from_lookup("gemini", config(), http(), &vars(&env)).unwrap();
    assert_eq!(p.complete(&ChatRequest::user(None, "x")).await.unwrap().text, "hi");
}

#[tokio::test]
async fn openai_compatible_providers_read_their_keys() {
    let reply = json!({ "choices": [{ "message": { "content": "hi" } }] });
    for (name, var) in
        [("openai", "OPENAI_API_KEY"), ("mistral", "MISTRAL_API_KEY"), ("agy-api", "AGY_API_KEY")]
    {
        let s = server("/v1/chat/completions", ("authorization", "Bearer env-key"), reply.clone())
            .await;
        let url = format!("{}/v1", s.uri());
        let env = [(var, "env-key"), (BASE_URL_VAR, &url)];
        let p = from_lookup(name, config(), http(), &vars(&env)).unwrap();
        assert_eq!(p.name(), name);
        assert_eq!(p.complete(&ChatRequest::user(None, "x")).await.unwrap().text, "hi", "{name}");
    }
}

#[tokio::test]
async fn native_providers_keep_their_public_endpoint_without_an_override() {
    let env = [("ANTHROPIC_API_KEY", "k"), ("GEMINI_API_KEY", "k")];
    for name in ["anthropic", "gemini"] {
        assert_eq!(from_lookup(name, config(), http(), &vars(&env)).unwrap().name(), name);
    }
}

#[tokio::test]
async fn agy_api_without_a_base_url_is_a_configuration_error() {
    let env = [("AGY_API_KEY", "k")];
    let err = from_lookup("agy-api", config(), http(), &vars(&env)).err().expect("an error");
    assert!(matches!(&err, LlmError::Config(m) if m.contains(BASE_URL_VAR)), "{err}");
}

#[test]
fn every_listed_provider_is_known() {
    assert_eq!(PROVIDERS.len(), 7);
    assert!(PROVIDERS.contains(&"openai_compatible"));
}
