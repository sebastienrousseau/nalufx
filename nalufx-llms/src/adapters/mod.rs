// SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The provider adapters: two native APIs, one OpenAI-compatible one,
//! and the AI command-line tools installed on this machine.

pub mod anthropic;
pub mod cli;
pub mod gemini;
pub mod openai_compatible;
