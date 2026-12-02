// SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Building a provider by name: an API provider with its key from the
//! environment, or, on this machine only, an AI command-line tool.

use crate::adapters::anthropic::{self, Anthropic};
use crate::adapters::cli::{AiCli, AiTool};
use crate::adapters::gemini::{self, Gemini};
use crate::adapters::openai_compatible::{
    AGY, CUSTOM, Endpoint, MISTRAL, OLLAMA, OPENAI, OpenAiCompatible,
};
use crate::error::LlmError;
use crate::http::Http;
use crate::provider::{LlmConfig, LlmProvider};
use crate::secret::ApiKey;

/// The API provider names [`from_env`] accepts. [`local`] also accepts
/// each [`AiTool`]'s name.
pub const PROVIDERS: [&str; 7] =
    ["anthropic", "gemini", "openai", "mistral", "ollama", "agy-api", "openai_compatible"];

/// The environment variable that overrides a provider's base URL, and
/// supplies it for `agy-api` and `openai_compatible`.
pub const BASE_URL_VAR: &str = "NALUFX_LLM_BASE_URL";

/// Builds the named provider with `config`, reading its API key (and, if
/// set, a base URL override) from the environment or a `.env` file.
///
/// # Errors
///
/// As [`from_lookup`].
pub fn from_env(
    name: &str,
    config: LlmConfig,
    http: Http,
) -> Result<Box<dyn LlmProvider>, LlmError> {
    from_lookup(name, config, http, &env_var)
}

/// Builds the named provider with `config`, reading its API key and base
/// URL override through `get` rather than the environment, so a caller
/// (or a test) decides what it sees.
///
/// # Errors
///
/// - [`LlmError::Config`] for an unknown name or an AI tool's, a provider
///   without a base URL when [`BASE_URL_VAR`] is unset, or a bad
///   configuration.
/// - [`LlmError::MissingApiKey`] if the provider needs a key and `get`
///   has none, or an empty one.
pub fn from_lookup(
    name: &str,
    config: LlmConfig,
    http: Http,
    get: &dyn Fn(&str) -> Option<String>,
) -> Result<Box<dyn LlmProvider>, LlmError> {
    if let Some(tool) = AiTool::from_name(name) {
        return Err(LlmError::Config(format!(
            "`{name}` runs {} on this machine, for one person's own use; a server needs an API \
             provider: one of {}",
            tool.label(),
            PROVIDERS.join(", ")
        )));
    }
    let base_url = get(BASE_URL_VAR).filter(|v| !v.trim().is_empty());
    match name {
        "anthropic" => anthropic_with(base_url, config, http, get),
        "gemini" => gemini_with(base_url, config, http, get),
        other => Ok(Box::new(openai_compatible(other, base_url, config, http, get)?)),
    }
}

/// A provider for this machine: an AI command-line tool by its name, with
/// its own default model unless `model` names one, or an API provider by
/// [`from_env`], which needs `model`.
///
/// # Errors
///
/// As [`from_env`], and [`LlmError::Config`] for a tool that is not
/// installed or an API provider without a model.
pub fn local(
    name: &str,
    model: Option<String>,
    max_tokens: u32,
    http: Http,
) -> Result<Box<dyn LlmProvider>, LlmError> {
    if let Some(tool) = AiTool::from_name(name) {
        return Ok(Box::new(AiCli::new(tool, model)?));
    }
    let model = model.ok_or_else(|| {
        LlmError::Config(format!("{name} needs a model: its name at the provider"))
    })?;
    from_env(name, LlmConfig::new(model, max_tokens)?, http)
}

/// Anthropic, with its key from `get`.
fn anthropic_with(
    base_url: Option<String>,
    config: LlmConfig,
    http: Http,
    get: &dyn Fn(&str) -> Option<String>,
) -> Result<Box<dyn LlmProvider>, LlmError> {
    let key = key_from(anthropic::PROVIDER, anthropic::API_KEY_VAR, get)?;
    let adapter = Anthropic::new(http, key, config)?;
    Ok(Box::new(match base_url {
        Some(url) => adapter.with_base_url(url),
        None => adapter,
    }))
}

/// Gemini, with its key from `get`.
fn gemini_with(
    base_url: Option<String>,
    config: LlmConfig,
    http: Http,
    get: &dyn Fn(&str) -> Option<String>,
) -> Result<Box<dyn LlmProvider>, LlmError> {
    let adapter = Gemini::new(http, key_from(gemini::PROVIDER, gemini::API_KEY_VAR, get)?, config)?;
    Ok(Box::new(match base_url {
        Some(url) => adapter.with_base_url(url),
        None => adapter,
    }))
}

/// An OpenAI-compatible provider by name.
fn openai_compatible(
    name: &str,
    base_url: Option<String>,
    config: LlmConfig,
    http: Http,
    get: &dyn Fn(&str) -> Option<String>,
) -> Result<OpenAiCompatible, LlmError> {
    let endpoint = endpoint(name)?;
    let url = base_url.or_else(|| endpoint.base_url.map(str::to_string)).ok_or_else(|| {
        LlmError::Config(format!("{name} has no public endpoint: set {BASE_URL_VAR}"))
    })?;
    let key = endpoint.api_key_var.map(|var| key_from(endpoint.provider, var, get)).transpose()?;
    OpenAiCompatible::new(http, endpoint, url, key, config)
}

/// The OpenAI-compatible endpoint with this name.
fn endpoint(name: &str) -> Result<Endpoint, LlmError> {
    [OPENAI, MISTRAL, OLLAMA, AGY, CUSTOM].into_iter().find(|e| e.provider == name).ok_or_else(
        || {
            LlmError::Config(format!(
                "unknown provider `{name}`; expected one of {}",
                PROVIDERS.join(", ")
            ))
        },
    )
}

/// A provider's API key from the environment, or from a `.env` file.
///
/// # Errors
///
/// [`LlmError::MissingApiKey`] naming the variable if it is unset or empty.
pub fn api_key(provider: &'static str, variable: &'static str) -> Result<ApiKey, LlmError> {
    key_from(provider, variable, &env_var)
}

/// A provider's API key from `get`, if it gives a non-empty one.
fn key_from(
    provider: &'static str,
    variable: &'static str,
    get: &dyn Fn(&str) -> Option<String>,
) -> Result<ApiKey, LlmError> {
    get(variable)
        .filter(|v| !v.trim().is_empty())
        .map(ApiKey::new)
        .ok_or(LlmError::MissingApiKey { provider, variable })
}

/// A non-empty environment variable, loading `.env` if it is not set.
fn env_var(name: &str) -> Option<String> {
    let read = || std::env::var(name).ok().filter(|v| !v.trim().is_empty());
    read().or_else(|| dotenvy::dotenv().ok().and_then(|_| read()))
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::*;
    use crate::provider::ClientConfig;

    fn config() -> LlmConfig {
        LlmConfig::new("a-model", 256).unwrap()
    }

    fn http() -> Http {
        Http::new(ClientConfig::default()).unwrap()
    }

    #[test]
    fn an_unknown_name_is_a_configuration_error() {
        let err = from_env("magic", config(), http()).err().expect("an error");
        assert!(matches!(&err, LlmError::Config(m) if m.contains("magic")), "{err}");
    }

    #[test]
    fn every_name_maps_to_an_endpoint_or_a_native_adapter() {
        for name in PROVIDERS {
            assert!(matches!(name, "anthropic" | "gemini") || endpoint(name).is_ok(), "{name}");
        }
    }

    #[test]
    fn a_server_cannot_run_an_ai_tool() {
        for tool in AiTool::ALL {
            let err = from_env(tool.name(), config(), http()).err().expect("an error");
            assert!(matches!(&err, LlmError::Config(m) if m.contains("API provider")), "{err}");
        }
    }

    #[test]
    fn an_api_provider_on_this_machine_still_needs_a_model() {
        let err = local("ollama", None, 256, http()).err().expect("an error");
        assert!(matches!(&err, LlmError::Config(m) if m.contains("needs a model")), "{err}");
        assert!(local("ollama", Some("llama3".into()), 256, http()).is_ok());
    }

    #[test]
    fn ollama_needs_no_key_and_has_a_local_default() {
        let p = openai_compatible("ollama", None, config(), http(), &|_| None).unwrap();
        assert_eq!((p.name(), p.model()), ("ollama", "a-model"));
    }

    #[test]
    fn a_provider_without_a_public_endpoint_needs_a_base_url() {
        let err =
            openai_compatible("openai_compatible", None, config(), http(), &|_| None).unwrap_err();
        assert!(matches!(&err, LlmError::Config(m) if m.contains(BASE_URL_VAR)), "{err}");
        assert!(
            openai_compatible(
                "openai_compatible",
                Some("http://gpu:8000/v1".into()),
                config(),
                http(),
                &|_| None
            )
            .is_ok()
        );
    }

    #[test]
    fn a_missing_key_names_its_variable() {
        let err = api_key("anthropic", "NALUFX_TEST_KEY_THAT_IS_NOT_SET").unwrap_err();
        assert_eq!(
            err,
            LlmError::MissingApiKey {
                provider: "anthropic",
                variable: "NALUFX_TEST_KEY_THAT_IS_NOT_SET"
            }
        );
    }
}
