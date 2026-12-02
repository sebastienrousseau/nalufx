// SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Who may call the API, and how often.
//!
//! By default a caller presents a bearer API key. An embedding crate can
//! replace that check with its own [`Authenticator`] (single sign-on,
//! for example), through [`crate::app::AppState::with_authenticator`];
//! rate limits, tracing and the audit trail then use the [`Principal`]
//! it returns.
//!
//! Keys are held only as hashes, each tagged with its algorithm
//! ([`crate::key_hash`]). A presented key is hashed and compared with
//! every stored hash in constant time, without stopping at a match, so
//! the comparison does not reveal how much of a key was right or which
//! stored key it was. Each key has a token bucket, and
//! `/v1/report` a second, smaller one, because every call costs provider
//! tokens.

use crate::app::AppState;
use crate::key_hash::{Presented, find};
use crate::problem::Problem;
use axum::extract::{Request, State};
use axum::http::HeaderMap;
use axum::http::{HeaderValue, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use governor::clock::{Clock, DefaultClock};
use governor::{DefaultKeyedRateLimiter, Quota, RateLimiter};
use sha2::{Digest, Sha256};
use std::future::Future;
use std::num::NonZeroU32;
use std::pin::Pin;
use std::sync::Arc;

/// The path whose calls also count against the report limit.
pub const REPORT_PATH: &str = "/v1/report";

/// The SHA-256 hash of a key, as `NALUFX_API_KEY_SHA256` stores it.
#[must_use]
pub fn hash_key(key: &str) -> [u8; 32] {
    Sha256::digest(key.as_bytes()).into()
}

/// The id of the caller that made a request, for the handlers: an API
/// key's id (see [`crate::telemetry::key_id`]) or an [`Authenticator`]'s
/// [`Principal::id`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyId(pub String);

/// A caller an [`Authenticator`] accepted.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Principal {
    /// A stable id for the caller, such as a user or service account. It
    /// keys the rate limits and is recorded in traces and audit lines, so
    /// it should not be a secret.
    pub id: String,
}

impl Principal {
    /// A caller with this id.
    #[must_use]
    pub fn new(id: impl Into<String>) -> Self {
        Self { id: id.into() }
    }
}

/// Why an [`Authenticator`] refused a request: the detail of the 401
/// problem the caller receives, so it must not reveal a secret.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal(pub String);

/// What [`Authenticator::authenticate`] returns.
pub type AuthFuture<'a> = Pin<Box<dyn Future<Output = Result<Principal, Refusal>> + Send + 'a>>;

/// Decides who a request comes from. An extension point: the default is
/// the bearer API keys in [`crate::config::ApiConfig::key_hashes`].
///
/// It sees only the request's headers, before the body is read, and runs
/// for every protected route (`/v1/*` and `/metrics`).
pub trait Authenticator: Send + Sync + std::fmt::Debug {
    /// The caller, or why the request is refused (answered with 401).
    fn authenticate<'a>(&'a self, headers: &'a HeaderMap) -> AuthFuture<'a>;
}

/// The per-caller token buckets, keyed by the caller's id (an API key's
/// id or a [`Principal::id`]), which is not a secret.
#[derive(Debug)]
pub struct Limits {
    general: DefaultKeyedRateLimiter<String>,
    report: DefaultKeyedRateLimiter<String>,
}

impl Limits {
    /// Buckets refilling at these rates per key per minute; a key may
    /// spend a whole minute's allowance at once.
    #[must_use]
    pub fn per_minute(general: u32, report: u32) -> Self {
        let quota = |n: u32| Quota::per_minute(NonZeroU32::new(n).unwrap_or(NonZeroU32::MIN));
        Self {
            general: RateLimiter::keyed(quota(general)),
            report: RateLimiter::keyed(quota(report)),
        }
    }

    /// `None` if the caller's call may go ahead, or the seconds to wait.
    #[must_use]
    pub fn check(&self, caller: &str, report: bool) -> Option<u64> {
        let caller = caller.to_owned();
        let wait = |limiter: &DefaultKeyedRateLimiter<String>| {
            limiter.check_key(&caller).err().map(|not_until| {
                let secs = not_until.wait_time_from(DefaultClock::default().now()).as_secs_f64();
                (secs.ceil() as u64).max(1)
            })
        };
        wait(&self.general).or_else(|| if report { wait(&self.report) } else { None })
    }
}

/// Middleware: rejects a request whose caller is not accepted (401) or
/// over its caller's rate (429 with `Retry-After`).
pub async fn authenticate(
    State(state): State<Arc<AppState>>,
    mut request: Request,
    next: Next,
) -> Response {
    let principal = match &state.authenticator {
        Some(custom) => custom.authenticate(request.headers()).await,
        None => api_key(&state, request.headers()),
    };
    let principal = match principal {
        Ok(principal) => principal,
        Err(Refusal(detail)) => return unauthorized(&detail),
    };
    let _ = tracing::Span::current().record("key_id", principal.id.as_str());
    let over = state.limits.check(&principal.id, request.uri().path() == REPORT_PATH);
    let _ = request.extensions_mut().insert(KeyId(principal.id));
    if let Some(seconds) = over {
        let detail = format!("this key is over its rate limit; retry in {seconds} s");
        return Problem::new(StatusCode::TOO_MANY_REQUESTS, detail)
            .retry_after(seconds)
            .into_response();
    }
    next.run(request).await
}

/// The default check: a bearer API key matching a stored hash, named by
/// the key's id.
fn api_key(state: &AppState, headers: &HeaderMap) -> Result<Principal, Refusal> {
    let key = bearer(headers)
        .ok_or_else(|| Refusal("send an API key as `Authorization: Bearer <key>`".into()))?;
    find(&state.config.key_hashes, &Presented::new(key))
        .map(Principal::new)
        .ok_or_else(|| Refusal("the API key is not valid".into()))
}

/// The bearer token, if the request has one.
fn bearer(headers: &HeaderMap) -> Option<&str> {
    let value = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    let (scheme, token) = value.split_once(' ')?;
    (scheme.eq_ignore_ascii_case("bearer") && !token.trim().is_empty()).then(|| token.trim())
}

/// A 401 problem with the `WWW-Authenticate` challenge.
fn unauthorized(detail: &str) -> Response {
    let mut response = Problem::new(StatusCode::UNAUTHORIZED, detail).into_response();
    let _ =
        response.headers_mut().insert(header::WWW_AUTHENTICATE, HeaderValue::from_static("Bearer"));
    response
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::*;

    #[test]
    fn a_key_hashes_to_its_sha256() {
        // printf %s test | sha256sum
        assert_eq!(
            hex::encode(hash_key("test")),
            "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08"
        );
    }

    #[test]
    fn a_key_over_its_rate_is_told_how_long_to_wait() {
        let limits = Limits::per_minute(2, 1);
        assert_eq!(limits.check("k", false), None);
        assert_eq!(limits.check("k", false), None);
        assert!(limits.check("k", false).is_some_and(|s| (1..=60).contains(&s)));
        // Another key has its own bucket.
        assert_eq!(limits.check("other", false), None);
    }

    #[test]
    fn reports_have_their_own_smaller_bucket() {
        let limits = Limits::per_minute(100, 1);
        assert_eq!(limits.check("k", true), None);
        assert!(limits.check("k", true).is_some());
        assert_eq!(limits.check("k", false), None, "the general bucket still has room");
    }
}
