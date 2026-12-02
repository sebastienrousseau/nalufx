// SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
// SPDX-License-Identifier: MIT OR Apache-2.0

//! # nalufx-api
//!
//! The NaluFX HTTP API on axum and tower: `POST /v1/forecast`,
//! `POST /v1/allocate` and `POST /v1/report` behind bearer API keys and
//! per-key rate limits, with `GET /healthz` and `GET /readyz` open.
//! Every error is RFC 9457 problem details with a stable type URI and the
//! request id, and the contract is OpenAPI 3.1, generated from this code
//! and committed as `openapi.json`. Every request is traced, counted in
//! Prometheus metrics at `GET /metrics`, and allocations can be written
//! to an append-only audit log.

#![cfg_attr(all(coverage_nightly, test), feature(coverage_attribute))]
pub mod app;
pub mod audit;
pub mod auth;
pub mod config;
pub mod config_file;
pub mod key_hash;
pub mod metrics;
pub mod openapi;
pub mod problem;
pub mod routes;
pub mod run;
pub mod server;
pub mod telemetry;
