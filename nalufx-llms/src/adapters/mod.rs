//! The provider adapters: two native APIs, one OpenAI-compatible one,
//! and the AI command-line tools installed on this machine.

pub mod anthropic;
pub mod cli;
pub mod gemini;
pub mod openai_compatible;
