// SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
// SPDX-License-Identifier: MIT OR Apache-2.0

//! # nalufx-cli
//!
//! The `nalufx` command: allocate, forecast, backtest and report, from
//! live prices or CSV files, with a table for people and `--json` for
//! scripts. Run `nalufx --help`.

#![cfg_attr(all(coverage_nightly, test), feature(coverage_attribute))]
pub mod ai;
mod ai_file;
mod backtest;
pub mod cli;
pub mod commands;
pub mod error;
pub mod input;
pub mod mcp;
pub mod model_report;
pub mod settings;
mod stress;
pub mod tui;
