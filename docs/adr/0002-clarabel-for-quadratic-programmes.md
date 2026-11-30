# 2. Clarabel for quadratic programmes

- Status: Accepted
- Date: 2026-11-27
- Release: v0.0.6

## Context

Minimum-variance and mean-variance allocation are quadratic programmes
with a budget constraint, a per-asset cap and an optional floor. They
need a solver that is deterministic, reports its status honestly, and
fits a dependency-light, memory-safe Rust build that compiles on Linux,
macOS and Windows without a system library.

## Decision

Use [clarabel](https://clarabel.org) 0.11, an interior-point conic
solver written in Rust (Apache-2.0), with its default features, so no
external BLAS or MKL is linked. Risk parity uses Newton's method on the
convex log-barrier form and HRP needs no solver; both are in the engine.

## Consequences

- Each allocation records the solver's status and iterations in its
  diagnostics; an infeasible or failed solve is an error (`422` from the
  API), never a guess.
- The solver is a pure Rust dependency covered by `cargo vet`,
  `cargo deny` and `cargo audit` like any other.
- A 20-asset, 250-day allocation stays far under the 50 ms p95 budget
  the `performance` CI job holds.
