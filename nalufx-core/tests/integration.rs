// SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Integration tests for `nalufx-core`.
//!
//! This tree previously sat at the repository root, where the virtual
//! workspace manifest meant cargo never built it and none of these
//! tests ran.

/// This module contains the tests for the `api` module.
pub mod api;

/// This module contains the tests for the `utils` module.
pub mod utils;
