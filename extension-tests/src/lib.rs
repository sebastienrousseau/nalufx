// SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The tests in `tests/` implement every NaluFX extension point
//! ([ADR 0008](https://github.com/sebastienrousseau/nalufx/blob/main/docs/adr/0008-extension-points.md))
//! from this separate crate, using only the public API of the crates
//! that define them: if one of them stops being implementable from
//! outside, these tests stop compiling. The crate itself is empty.
