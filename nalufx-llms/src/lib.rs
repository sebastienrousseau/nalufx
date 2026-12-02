// SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
// SPDX-License-Identifier: MIT OR Apache-2.0

//! # nalufx-llms
//!
//! One [`LlmProvider`](provider::LlmProvider) trait with typed requests and
//! replies, four adapters, and schema-checked narrative reports.
//!
//! - [`adapters::anthropic`]: Anthropic's Messages API.
//! - [`adapters::gemini`]: Google's Gemini `generateContent` API.
//! - [`adapters::openai_compatible`]: everything that speaks OpenAI's chat
//!   completions: OpenAI, Mistral, Ollama, Agy's API and Llama servers.
//! - [`adapters::cli`]: the AI command-line tools on this machine (Claude
//!   Code, Codex, Antigravity), with their user's own sign-in, no key.
//!
//! Every provider shares one HTTP client ([`http::Http`]) with connect and
//! request timeouts, and retries a timeout, a transport failure, `429` or
//! a `5xx` with exponential backoff and jitter, honouring `Retry-After`.
//! An API provider's model is always the caller's choice: the library has
//! no default. A command-line tool uses its own default model.
//!
//! Language models write words only. [`report::generate`] hands one the
//! computed figures and a JSON Schema, and rejects any reply that does not
//! match it.
#![cfg_attr(all(coverage_nightly, test), feature(coverage_attribute))]
#![doc(
    html_favicon_url = "https://kura.pro/nalufx/images/favicon.ico",
    html_logo_url = "https://kura.pro/nalufx/images/logos/nalufx.svg",
    html_root_url = "https://docs.rs/nalufx"
)]
#![crate_name = "nalufx_llms"]
#![crate_type = "lib"]

pub mod adapters;
pub mod error;
pub mod http;
pub mod prompt;
pub mod provider;
pub mod registry;
pub mod report;
pub mod secret;
