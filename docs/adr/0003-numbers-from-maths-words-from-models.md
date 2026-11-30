# 3. Numbers from maths, words from models

- Status: Accepted
- Date: 2026-11-26
- Release: v0.0.7

## Context

NaluFX writes a narrative report about each allocation with a language
model. A model can state a number that was never computed, or be steered
by text in its input (prompt injection) into changing one. A report that
mixes computed figures with generated ones cannot be trusted or audited.

## Decision

Every figure comes from the engine; a language model only writes words
about figures it is given. The model receives the computed figures and a
JSON Schema generated from `AllocationReport`, and its reply must match
that schema exactly or the call fails (`LlmError::Schema`). Investor text
reaches the model only as delimited data in the user message, never in
the system instructions. No model output is ever read as a forecast or a
weight.

## Consequences

- A report can be wrong in its prose but not in its figures, and every
  report records the prompt, provider and model that wrote it.
- `nalufx-llms/tests/injection.rs` keeps an injection corpus; a reply
  that obeys an injection is rejected.
- The same boundary applies to every provider, including a local AI
  tool (ADR 0006).
