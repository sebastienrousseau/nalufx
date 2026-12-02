// SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Extension points of the HTTP API: who may call it
//! (`nalufx_api::auth::Authenticator`, here a single sign-on proxy's
//! header) and where its audit trail goes (`nalufx_api::audit::AuditSink`,
//! here a SIEM stand-in that keeps every record).

use axum::body::Body;
use axum::http::{HeaderMap, Request, StatusCode};
use http_body_util::BodyExt;
use nalufx_api::app::{AppState, app};
use nalufx_api::audit::{AuditEntry, AuditSink};
use nalufx_api::auth::{AuthFuture, Authenticator, Principal, Refusal};
use nalufx_api::config::ApiConfig;
use std::sync::{Arc, Mutex};
use tower::ServiceExt;

/// Trusts the user a sign-on proxy in front of the server names.
#[derive(Debug)]
struct SignOnProxy;

impl Authenticator for SignOnProxy {
    fn authenticate<'a>(&'a self, headers: &'a HeaderMap) -> AuthFuture<'a> {
        Box::pin(async move {
            headers
                .get("x-authenticated-user")
                .and_then(|v| v.to_str().ok())
                .map(|user| Principal::new(format!("sso:{user}")))
                .ok_or_else(|| Refusal("sign in through the company portal".into()))
        })
    }
}

/// Keeps every audit record, as a SIEM forwarder would.
#[derive(Debug, Default)]
struct Siem {
    records: Mutex<Vec<AuditEntry>>,
}

impl AuditSink for Siem {
    fn record(&self, entry: &AuditEntry) -> Result<(), String> {
        self.records.lock().unwrap().push(entry.clone());
        Ok(())
    }
}

const ALLOCATION: &str = r#"{"assets":["BONDS","STOCKS"],"returns":[[0.001,0.012],[0.002,-0.010],[-0.001,0.015],[0.001,-0.004],[0.000,0.008]],"method":"min_variance"}"#;

fn server(siem: &Arc<Siem>) -> axum::Router {
    // No API keys at all: the sign-on proxy decides who may call.
    let state = AppState::new(ApiConfig::with_keys(vec![]), None)
        .with_audit(siem.clone())
        .with_authenticator(Arc::new(SignOnProxy));
    app(state)
}

fn allocate(user: Option<&str>) -> Request<Body> {
    let mut request = Request::post("/v1/allocate").header("content-type", "application/json");
    if let Some(user) = user {
        request = request.header("x-authenticated-user", user);
    }
    request.body(Body::from(ALLOCATION)).unwrap()
}

#[tokio::test]
async fn a_signed_on_user_is_served_and_audited_by_name() {
    let siem = Arc::new(Siem::default());
    let response = server(&siem).oneshot(allocate(Some("alice"))).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let records = siem.records.lock().unwrap();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].kind, "allocation");
    assert_eq!(records[0].key_id, "sso:alice");
}

#[tokio::test]
async fn the_authenticators_refusal_is_the_callers_401() {
    let siem = Arc::new(Siem::default());
    let response = server(&siem).oneshot(allocate(None)).await.unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    let body = response.into_body().collect().await.unwrap().to_bytes();
    let body = String::from_utf8_lossy(&body);
    assert!(body.contains("company portal"), "{body}");
    assert!(siem.records.lock().unwrap().is_empty(), "nothing is audited for a refused call");
}

#[tokio::test]
async fn an_api_key_is_not_a_way_around_the_authenticator() {
    let siem = Arc::new(Siem::default());
    let request = Request::post("/v1/allocate")
        .header("content-type", "application/json")
        .header("authorization", "Bearer some-key")
        .body(Body::from(ALLOCATION))
        .unwrap();
    let response = server(&siem).oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}
