// SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The `normalise` middleware on its own, without the request-id layer
//! the app puts in front of it: what it does with no request id, and
//! with an informational status.

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use axum::routing::get;
use nalufx_api::problem::{REQUEST_ID, normalise};
use tower::ServiceExt;

fn router() -> Router {
    Router::new()
        .route("/switch", get(|| async { StatusCode::SWITCHING_PROTOCOLS }))
        .route("/ok", get(|| async { "fine" }))
        .layer(axum::middleware::from_fn(normalise))
}

/// An error with no request id is still a problem, and carries no id.
#[tokio::test]
async fn an_error_without_a_request_id_is_a_problem_without_one() {
    let r = router().oneshot(Request::get("/missing").body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(r.status(), StatusCode::NOT_FOUND);
    assert_eq!(r.headers()[header::CONTENT_TYPE], "application/problem+json");
    assert!(r.headers().get(REQUEST_ID).is_none());
}

/// Informational and successful responses pass through untouched, with
/// the request id echoed when there is one.
#[tokio::test]
async fn informational_and_successful_responses_pass_through() {
    let r = router().oneshot(Request::get("/switch").body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(r.status(), StatusCode::SWITCHING_PROTOCOLS);
    let request = Request::get("/ok").header(REQUEST_ID, "req-1").body(Body::empty()).unwrap();
    let r = router().oneshot(request).await.unwrap();
    assert_eq!(r.status(), StatusCode::OK);
    assert_eq!(r.headers()[REQUEST_ID], "req-1");
}
