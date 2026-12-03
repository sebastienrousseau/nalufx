# AGENTS.md

Instructions for AI coding agents working in this repository. People
should read [CONTRIBUTING.md](CONTRIBUTING.md) first; everything here
agrees with it and points to it.

## What NaluFX is

A Rust workspace that forecasts cash flows and allocates cash across
assets with deterministic, constrained optimisers, and has language
models write the narrative, never the numbers
([ADR 0003](docs/adr/0003-numbers-from-maths-words-from-models.md)).

| Crate | Role | Rules |
| --- | --- | --- |
| `nalufx-engine` | The maths: forecasts, covariance, allocation, backtests, stress | No I/O, no async, no randomness without a seed; published on crates.io, so its public API is checked by cargo-semver-checks |
| `nalufx-llms` | Language-model providers and AI command-line tools | Words only; a model's output is never a figure |
| `nalufx-core` | Data loading and reports (`nalufx` library) | |
| `nalufx-api` | The HTTP server | Every input validated and bounded; keys hashed; nothing secret in logs |
| `nalufx-cli` | The `nalufx` command, its TUI and the MCP server | |
| `xtask` | Manpages and completions | Never shipped |

[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) has the crate graph, one
request end to end, and the trust boundaries.

## Commands

```sh
make check        # format, clippy, tests, docs, complexity, licences: the CI core
make test         # the workspace tests
cargo test -p nalufx-engine --test allocation   # one test file
python3 scripts/complexity-gate.py              # complexity ceilings
python3 scripts/check-versions.py               # install lines name the current version
python3 scripts/check-readme.py                 # README keeps the portfolio template's heading order
```

`make help` lists every target. The full gate is in
[CONTRIBUTING.md](CONTRIBUTING.md#running-the-gate-locally).

## Rules that CI enforces

- `cargo fmt`, and `cargo clippy -D warnings` with no new `allow`.
- Rustdoc with warnings denied: no broken or private intra-doc links.
- Complexity per function: cyclomatic at most 10, cognitive at most 15,
  Halstead difficulty at most 30, at most 60 lines; at most 500 lines per
  file. The baseline (`scripts/complexity-baseline.json`) is empty: keep
  it so.
- Coverage: at least 90% of lines and 95% of branches (the branch figure
  is measured with the nightly toolchain).
  Test modules carry `#[cfg_attr(coverage_nightly, coverage(off))]`.
- Golden outputs (backtests, stress, model reports) change only with a
  reviewed update and a reason in the commit.
- Every file has an SPDX header or a `REUSE.toml` entry.
- Spelling and Markdown pass the `Docs lint` job, and the README keeps
  the portfolio template's headings in order (`scripts/check-readme.py`).

## Rules CI cannot check

- **Determinism:** the same input gives the same output, bit for bit.
  Break ties by index, never by floating-point noise.
- **No new dependency** without the maintainer's approval of that named
  crate, recorded in [docs/dependencies.md](docs/dependencies.md).
- **Tests first:** a regression test must be seen to fail before the
  fix. Do not weaken or delete a test to make a change pass.
- **No secrets:** never print, log or commit a key; tests use stand-ins.
- **Scope:** no order execution, broker connectivity or anything that
  reads as investment advice; the research-only notice stays.
- **Paid features** do not belong here
  ([ADR 0007](docs/adr/0007-the-buyer-is-corporate-treasury.md)); this
  repository gains only the extension points an outside crate needs.

## Commits and pull requests

- Conventional Commits; every commit signed off (`git commit -s`, the
  Developer Certificate of Origin) by the person responsible for it.
- Credit an agent with an `Assisted-by:` trailer, never as a co-author
  or a second sign-off.
- Every user-visible change has a CHANGELOG entry under `[Unreleased]`.
- One release is one pull request from `feat/v<version>` into `main`.
