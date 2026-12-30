<!-- SPDX-License-Identifier: MIT OR Apache-2.0 -->

<p align="center">
  <img src="https://cloudcdn.pro/nalufx/v1/logos/nalufx.svg" alt="NaluFX logo" width="128" />
</p>

<h1 align="center">NaluFX</h1>

<p align="center">
  A Rust library and HTTP service that forecasts fund cash flows and allocates cash across a forecast horizon. Every number it returns is deterministic: the same input gives the same output, and anything it cannot compute is an explicit error.
</p>

<p align="center">
  <a href="https://github.com/sebastienrousseau/nalufx/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/sebastienrousseau/nalufx/ci.yml?branch=main&style=for-the-badge&logo=github" alt="Build" height="28" /></a>
  <a href="https://crates.io/crates/nalufx-engine"><img src="https://img.shields.io/crates/v/nalufx-engine?style=for-the-badge&color=fc8d62&logo=rust" alt="Version" height="28" /></a>
  <a href="https://sebastienrousseau.com/nalufx/api/"><img src="https://img.shields.io/badge/docs-API%20reference-555555?style=for-the-badge&logo=rust" alt="Docs" height="28" /></a>
  <a href="http://opensource.org/licenses/MIT"><img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue?style=for-the-badge" alt="License" height="28" /></a>
  <a href="https://scorecard.dev/viewer/?uri=github.com/sebastienrousseau/nalufx"><img src="https://img.shields.io/ossf-scorecard/github.com/sebastienrousseau/nalufx?style=for-the-badge&label=OpenSSF%20Scorecard&logo=openssf" alt="OpenSSF Scorecard" height="28" /></a>
  <a href="#requirements"><img src="https://img.shields.io/badge/rust-1.92%2B-93450a?style=for-the-badge&logo=rust" alt="MSRV" height="28" /></a>
  <a href="https://www.bestpractices.dev/projects/17319"><img src="https://img.shields.io/cii/level/17319?style=for-the-badge&label=OpenSSF%20Best%20Practices&logo=openssf" alt="OpenSSF Best Practices" height="28" /></a>
</p>

---

> **Research and analysis only.** NaluFX's forecasts and allocations are
> not investment recommendations or financial advice; consult a qualified
> financial advisor before making investment decisions. NaluFX is in early
> development, and its interfaces change between releases until v0.1.0.

## Contents

Getting started:

- [Install](#install): Homebrew, a container image, Nix, signed archives, crates.io, or from source
- [Requirements](#requirements): Rust 1.92, platforms
- [Quick Start](#quick-start): an allocation, a backtest and a forecast in four commands, offline

The NaluFX ecosystem:

- [The NaluFX ecosystem](#the-nalufx-ecosystem): `nalufx-engine`, `nalufx-core`, `nalufx-llms`, `nalufx-api`, `nalufx-cli`

Library reference:

- [Capabilities at a glance](#capabilities-at-a-glance): the current surface by theme
- [Ecosystem comparison](#ecosystem-comparison): what has and has not been compared
- [Benchmarks](#benchmarks): the performance budget CI holds
- [Features](#features): allocation, forecasting, backtests, stress tests, the HTTP API, the MCP server and narrative reports
- [Configuration](#configuration): the settings file and environment variables
- [Examples](#examples): runnable programs

Operational:

- [When not to use NaluFX](#when-not-to-use-nalufx): what it does not do
- [Development](#development): make targets, fuzzing, CI
- [Security](#security): reporting, posture, fuzzing
- [Documentation](#documentation): the manual, API reference and design records
- [Stability guarantees](#stability-guarantees): versioning, output stability, minimum Rust
- [License](#license)

## Install

Install the `nalufx` command and the `nalufx-api` server with Homebrew
(macOS and Linux), or run the server as a container image:

```shell
brew install sebastienrousseau/tap/nalufx
podman run --rm -p 8080:8080 -e NALUFX_API_KEY_SHA256=sha256:<hex> ghcr.io/sebastienrousseau/nalufx-api:0.0.24
```

With Nix, `nix profile install github:sebastienrousseau/nalufx/v0.0.24`. Signed,
attested archives for seven targets are on the
[releases page](https://github.com/sebastienrousseau/nalufx/releases);
[docs/packaging.md](docs/packaging.md) covers every format and how to verify
each one.
[Repology](https://repology.org/project/nalufx/versions) tracks which
distributions ship NaluFX.

The engine, the deterministic maths alone with no I/O, is published on
crates.io as [`nalufx-engine`](https://crates.io/crates/nalufx-engine)
([ADR 0005](docs/adr/0005-publishing-to-crates-io.md)):

```toml
[dependencies]
nalufx-engine = "0.0.24"
```

The rest of the library, with price fetching and reports, comes from Git:

```toml
[dependencies]
nalufx = { git = "https://github.com/sebastienrousseau/nalufx", tag = "v0.0.24", package = "nalufx-core" }
```

Or build the command line and the HTTP server from source:

```shell
cargo install --git https://github.com/sebastienrousseau/nalufx --tag v0.0.24 nalufx-cli   # the `nalufx` command
cargo install --git https://github.com/sebastienrousseau/nalufx --tag v0.0.24 nalufx-api   # the HTTP server
```

From a clone, `make install` installs both binaries with their manpages and
shell completions under `PREFIX` (default `/usr/local`), honouring `DESTDIR`.

## Requirements

- **Rust 1.92 or later** to build from source (`rust-version` in
  `Cargo.toml`). CI builds and tests on 1.92 on every change. The minimum
  rises only when a dependency needs it, and the CHANGELOG says so in the
  release that raises it.
- **Platforms:** pre-built archives for Linux (x86-64 with glibc or musl,
  Arm with glibc), macOS (Intel and Apple silicon) and Windows (x86-64 and
  Arm). `nalufx tui` runs on
  Linux and macOS; every other command runs on all three.
- Nothing else at run time: no database and no network unless you fetch
  prices or ask a language model for a report.

## Quick Start

These run offline, on the synthetic data in `nalufx-cli/data`:

```shell
nalufx allocate --file nalufx-cli/data/sample-returns.csv --method risk-parity --max-weight 0.4
nalufx backtest --file nalufx-cli/data/sample-returns.csv              # every method side by side
nalufx forecast --file nalufx-cli/data/sample-cash.csv --column net_cash_flow --seasonal 5
nalufx methods                                                         # what each method does
```

The same allocation from Rust, with `nalufx-engine`:

```rust
use nalufx_engine::allocate::{by_name, AllocationInput, Constraints};
use nalufx_engine::covariance::CovarianceEstimator;
use ndarray::array;

let input = AllocationInput {
    assets: vec!["BONDS".into(), "STOCKS".into(), "GOLD".into()],
    // One row per day, one column per asset.
    returns: array![
        [0.001, 0.012, -0.004], [0.002, -0.010, 0.006], [-0.001, 0.015, 0.001],
        [0.001, -0.004, -0.007], [0.000, 0.008, 0.002], [0.001, -0.006, 0.004],
    ],
    constraints: Constraints { max_weight: 0.6, min_weight: 0.05 },
    estimator: CovarianceEstimator::LedoitWolf,
};
let allocation = by_name("min_variance", None)?.allocate(&input)?;
println!("{allocation}");
# Ok::<(), nalufx_engine::AllocationError>(())
```

[Features](#features) covers the terminal interface, reports, the HTTP API
and the MCP server; the [manual's quick start](https://sebastienrousseau.com/nalufx/quick-start.html)
goes further.

## The NaluFX ecosystem

Five crates, each with one job; the [architecture](docs/ARCHITECTURE.md)
shows how they depend on each other and where the trust boundaries are.

| Crate | Purpose | Use it for |
| :--- | :--- | :--- |
| [`nalufx-engine`](https://crates.io/crates/nalufx-engine) | The maths: forecasts, covariance, allocation, backtests, stress tests; no I/O, no async | Embedding the numbers in your own Rust service |
| `nalufx-core` (`nalufx`) | Data loading, price fetching and reports on top of the engine | Scripts that start from CSV files or live prices |
| `nalufx-llms` | Language-model providers and AI command-line tools; words only, never figures | Narrative reports about computed results |
| `nalufx-api` | The authenticated HTTP server | A shared service for a team or other systems |
| `nalufx-cli` | The `nalufx` command, its terminal interface and the MCP server | Analysts at a terminal, and AI agents |

An outside crate can add an allocation method, a stress policy, a model
provider, a report template, an audit sink or a sign-in method without a
fork: [ADR 0008](docs/adr/0008-extension-points.md) lists these extension
points, and `extension-tests` keeps each one implementable.

## Capabilities at a glance

| Theme | What you get |
| --- | --- |
| Allocation | Equal weight, minimum variance, mean-variance, risk parity and hierarchical risk parity |
| Forecasting | AutoETS or MSTL cash flow forecasts with a 95% prediction interval |
| Evidence | Walk-forward backtests net of costs, stress scenarios, and a model report with every release |
| Interfaces | A Rust library, a command line with a terminal interface, an HTTP API and an MCP server |

## Ecosystem comparison

NaluFX has not been measured against other allocation libraries, so this
README makes no comparison. What is checked: every allocator matches an
independent implementation in the
[reference test](nalufx-engine/tests/reference.rs).

## Benchmarks

CI fails when a 20-asset, 250-day allocation takes more than 50 ms at p95
with any method, or when a benchmark is more than 10% slower than on the
base branch. Run them with `make bench`.

## Features

- **Allocation across assets** (`nalufx-engine`), each method long-only with a budget of 1, a per-asset cap and an optional floor, and each result recording its method, parameters and solver diagnostics:
  - `equal_weight`: the baseline every other method must beat.
  - `min_variance`: the least-variance portfolio, a quadratic programme solved with [clarabel][11].
  - `mean_variance`: Markowitz, `mu' w - (lambda / 2) w' S w`, with the risk aversion as a parameter. It leans on estimated mean returns, which are noisy, so out of sample it often trails equal weight (DeMiguel, Garlappi and Uppal, 2009); on the sample data its Sharpe ratio is 1.49 against equal weight's 1.52 ([model report][12]), and the report shows that rather than tuning it away.
  - `risk_parity`: equal risk contribution, by Newton's method on the convex log-barrier formulation.
  - `hrp`: hierarchical risk parity, with no matrix inversion, for near-singular covariances.
- **Covariance:** sample, or Ledoit-Wolf shrinkage towards a scaled identity (the default).
- **Backtests:** walk-forward, rebalancing on a schedule, net of a cost in basis points, reporting annualised return, volatility, Sharpe, maximum drawdown and turnover. `nalufx backtest --report DIR` writes them as a model report, each method against equal weight, with the forecast's out-of-sample error; every release attaches the [report on the synthetic sample data][12].
- **Stress scenarios and liquidity buckets:** `nalufx stress --scenarios plan.toml` runs scenarios that multiply volatilities, set every correlation, freeze assets or demand an outflow within some days, and reports each one for the portfolio held today and the one the method would rebalance to: volatility, expected drawdown and the liquidity shortfall against the outflow. Buckets (operating, reserve, strategic, or your own) give each asset its days to cash and a minimum share, solved as constraints. A [sample plan](nalufx-cli/data/sample-scenarios.toml) runs on the sample data.
- **Cash flow forecasting:** AutoETS (via [augurs][10]) for a plain series, or MSTL for weekly, monthly or other cycles; every forecast carries its 95% prediction interval. The model report measures the forecast out of sample (MASE against a seasonal naive forecast) and how often the interval held ([latest][12]).
- **Screening:** keep the assets whose score (an ESG rating you supply, for example) meets a threshold. NaluFX has no rating data of its own.
- **HTTP API** (`nalufx-api`, on axum and tower): `POST /v1/forecast`, `POST /v1/allocate` and `POST /v1/report` behind bearer API keys (stored as SHA-256 hashes, compared in constant time) and per-key rate limits, with open `GET /`, `GET /openapi.json`, `GET /healthz` and `GET /readyz`. A 30 s timeout, a concurrency limit, a 1 MiB body limit, compression, CORS denied by default, graceful shutdown on SIGTERM, and RFC 9457 problem details with a stable type URI and the request id on every error. The contract is OpenAPI 3.1, generated from the code and committed as [`nalufx-api/openapi.json`](nalufx-api/openapi.json).
- **Deterministic throughout:** the same input gives the same output, bit for bit, and anything that cannot be computed is an explicit error. A 20-asset, 250-day allocation takes well under a millisecond ([performance test](nalufx-engine/tests/perf.rs)). Every allocator is checked against an independent implementation ([reference test](nalufx-engine/tests/reference.rs)).
- **An MCP server for agents:** `nalufx mcp` serves the tools `allocate`, `forecast`, `backtest`, `stress` and `explain` on standard input and output, each with input and output JSON Schemas and structured results; data travels inline, sizes are capped, and every number comes from the engine. CI checks it with [passmcp](https://github.com/sebastienrousseau/passmcp) on every change ([manual](docs/src/agents.md)).
- **Narrative reports** (`nalufx-llms`): written by the AI tool you already use, Claude Code, Codex or Antigravity, signed in as you, with its own default model and no API key; or by an API provider: one `LlmProvider` trait with native Anthropic (Messages API) and Gemini (`generateContent`) adapters and one OpenAI-compatible adapter for OpenAI, Mistral, Ollama, Agy's API and Llama servers, whose model is yours to name. Requests share one client with 5 s connect and 60 s request timeouts, and a timeout, `429` or `5xx` is retried up to 3 times with exponential backoff and jitter, honouring `Retry-After`. The model is given the computed figures and a JSON Schema, writes words only, and a reply that does not match the schema is an error, never text. Prompts are versioned templates in `nalufx-llms/prompts/`, and every report records the prompt, provider and model that wrote it.

### The command line

`nalufx` runs every part of the engine from a terminal, from live prices or CSV files, with a table for people and `--json` for scripts. `nalufx --help`, and `--help` on any command, lists every option. With a network connection, `--assets SPY,TLT,GLD` fetches daily prices instead of `--file`. A report pipes an allocation to the AI tool you already use, which writes the narrative:

```shell
nalufx allocate --file nalufx-cli/data/sample-returns.csv --json | nalufx report --from -
nalufx ai                                                              # the AI tool reports use
```

There is nothing to set up. If Claude Code (`claude`), Codex (`codex`) or Antigravity (`agy`) is installed and signed in, `nalufx report` uses it, with your own subscription and the tool's default model. With more than one, it asks once which to use and remembers the answer; `nalufx ai` shows the choice and `nalufx ai use codex` changes it. The tool runs in an empty scratch directory with its own tools off where it has the switch, keeps no session, and sees only the environment variables it needs to find its sign-in, so your API keys stay behind. `--model` picks another of its models.

To use an API provider instead, name it and its model: `nalufx report --provider anthropic --model claude-sonnet-5-5 --from -`, with `ANTHROPIC_API_KEY` set. `nalufx providers` lists both kinds and whether each is ready. The HTTP API's `/v1/report` always uses an API provider: a server answers many callers, and an AI tool runs as one person.

Bad input is caught before anything slow happens: bounds no weights can meet before prices are fetched, a missing API key before the input is read. Every error says what to do about it. The exit codes are `0` success, `2` usage, `3` unusable input, `4` no answer (such as bounds no weights can meet), `5` a network, price feed or language model failure, and `1` anything else.

### The terminal interface

`nalufx tui` does the same allocations and forecasts interactively: choose tickers (space; `/` filters them), choose a method or forecast, and read the weights or the forecasts in a table. It runs the same code as `nalufx allocate` and `nalufx forecast`, so the weights match to the last bit, and it takes the same `--file`, `--assets`, bounds and estimator. Errors show on the screen with their hint. q or Ctrl-C quits and gives the terminal back as it was; `ACCESSIBLE=1` prints plain lines for a screen reader.

```shell
nalufx tui --file nalufx-cli/data/sample-returns.csv
nalufx tui --assets SPY,TLT,GLD --max-weight 0.6
```

It is built on [petitcarnets](https://crates.io/crates/petitcarnets), a dependency-free Rust port of Bubble Tea, and runs on Linux and macOS; on Windows it exits with an error, and the other commands work as usual.

### Backtesting a method

```rust
use nalufx_engine::allocate::{Constraints, Hrp};
use nalufx_engine::backtest::{run, BacktestConfig};
use nalufx_engine::covariance::CovarianceEstimator;

# let assets: Vec<String> = vec!["A".into(), "B".into()];
# let returns = ndarray::Array2::from_shape_fn((300, 2), |(i, j)| 0.01 * ((i * (j + 3)) as f64).sin());
let config = BacktestConfig { lookback: 120, rebalance_every: 21, cost_bps: 10.0, periods_per_year: 252.0 };
let report = run(&Hrp, &assets, &returns, Constraints::default(), CovarianceEstimator::LedoitWolf, config)?;
println!("Sharpe {:.2}, max drawdown {:.1}%", report.sharpe, report.max_drawdown * 100.0);
# Ok::<(), nalufx_engine::AllocationError>(())
```

### Writing a report

```rust,no_run
use nalufx_llms::{http::Http, provider::{ClientConfig, LlmConfig}, registry::from_env};
use nalufx_llms::report::{generate, ReportInput};
use serde_json::json;

# async fn run() -> Result<(), nalufx_llms::error::LlmError> {
// ANTHROPIC_API_KEY comes from the environment or a .env file.
let provider = from_env("anthropic", LlmConfig::new("claude-sonnet-5-5", 2048)?, Http::new(ClientConfig::default())?)?;
let report = generate(provider.as_ref(), &ReportInput {
    portfolio: "Treasury reserve".into(),
    facts: json!({ "method": "min_variance", "assets": ["BONDS", "STOCKS"], "weights": [0.82, 0.18] }),
    context: "Preserve capital; spend in six months.".into(),
}).await?;
println!("{} (prompt {} v{}, {})", report.report.summary, report.prompt.name, report.prompt.version, report.model);
# Ok(())
# }
```

### The HTTP API

Running it in production (TLS, configuration, key rotation, logs, metrics, alerts and the audit log) is in [docs/runbook.md](docs/runbook.md). The server speaks plain HTTP on `127.0.0.1:8080` by default: put a TLS-terminating proxy in front of it before exposing it.

Start the server with at least one API key, stored as its SHA-256 hash:

```shell
export NALUFX_API_KEY_SHA256="$(printf %s "$MY_KEY" | sha256sum | cut -d' ' -f1)"
nalufx-api   # listens on 127.0.0.1:8080; NALUFX_ADDR changes it
```

Then call it with the key:

```shell
curl -s localhost:8080/v1/allocate -H "authorization: Bearer $MY_KEY" -H 'content-type: application/json' -d '{
  "assets": ["BONDS", "STOCKS"],
  "returns": [[0.001, 0.012], [0.002, -0.010], [-0.001, 0.015], [0.001, -0.004], [0.000, 0.008], [0.001, -0.006]],
  "method": "risk_parity",
  "constraints": { "max_weight": 0.8 }
}'
```

| Route | Key | Body | Answer |
| --- | --- | --- | --- |
| `POST /v1/forecast` | yes | `history`, optional `horizon_days` (1 to 366, default 6) and `seasonal_periods` | The point forecast with its 95% interval |
| `POST /v1/allocate` | yes | `assets`, `returns` (one row per period), optional `method`, `risk_aversion`, `constraints`, `estimator` | The weights, method, parameters and diagnostics |
| `POST /v1/report` | yes | `portfolio`, `facts` (the computed figures), `context` | A schema-checked narrative, with its prompt, provider and model |
| `GET /` | no | | Where the contract and the health routes are |
| `GET /openapi.json` | no | | The OpenAPI 3.1 contract (the committed `nalufx-api/openapi.json`) |
| `GET /healthz` | no | | `200` while the process is up |
| `GET /readyz` | no | | `200` when the configuration is loaded and the language model's endpoint answers |

`method` is `equal_weight`, `min_variance` (the default), `mean_variance`, `risk_parity` or `hrp`. Every error is `application/problem+json` with a `type` under `https://nalufx.com/problems/` and the `request_id`: `400` for unusable input, `401` without a valid key, `408` past the timeout, `413` over 1 MiB, `422` when the maths has no answer (bounds no weights can meet, for example), `429` over a key's rate with `Retry-After`, and `502`/`503`/`504` when the language model fails. `/v1/report` needs `NALUFX_LLM_PROVIDER` and `NALUFX_LLM_MODEL` (and the provider's key); without them it answers `503`.

## Configuration

Settings come from a `nalufx.toml` file, then `NALUFX_*` environment
variables, then command-line flags, each overriding the one before
([ADR 0004](docs/adr/0004-configuration-layering.md)). The command line
reads `~/.config/nalufx/nalufx.toml` (`%APPDATA%\nalufx` on Windows) unless
`--config` or `NALUFX_CONFIG` names another file; `nalufx ai use` writes
`[ai] tool` there. Unknown keys are refused, and provider API keys are read
only from the environment.

| Variable | Default | Meaning |
| --- | --- | --- |
| `NALUFX_API_KEY_SHA256` | (required by the server) | The accepted API keys, as hashes |
| `NALUFX_ADDR` | `127.0.0.1:8080` | The server's listen address |
| `NALUFX_LLM_PROVIDER`, `NALUFX_LLM_MODEL` | unset | The provider and model for `/v1/report` |
| `NALUFX_RATE_PER_MINUTE` | `600` | Requests per key per minute |
| `NALUFX_AUDIT_LOG` | unset | A file to append one JSON line to per allocation and report |

`nalufx config check` shows every setting the server would run with and
where each came from. The [manual](https://sebastienrousseau.com/nalufx/configuration.html)
lists the rest, and the `nalufx_api::config` documentation every server
setting.

## Examples

Three small programs in `nalufx-engine/examples` show the library calls
behind the `nalufx` command. They run offline, on the synthetic data in
`nalufx-cli/data`, and CI runs every one:

```shell
cargo run -p nalufx-engine --example allocate   # every method, no asset over 40%
cargo run -p nalufx-engine --example forecast   # a week of cash flows, with and without the 5-day cycle
cargo run -p nalufx-engine --example backtest   # a walk-forward backtest of every method
```

## When not to use NaluFX

- **For investment advice.** Forecasts and allocations are for research and
  analysis; the disclaimer is in the CLI help, the API contract and every
  report.
- **To trade.** There is no order execution and no broker connectivity.
- **To have a language model compute figures.** A model writes the
  narrative about figures the engine computed; its reply must match a
  schema and is never read as a number.
- **When you want a best guess.** Bounds no weights can meet, a series too
  short for its seasonal cycle, or a solver that fails is an error, not a
  substitute value.
- **For a graphical interface.** It is a command line, a terminal
  interface, an HTTP API and libraries.
- **For `nalufx tui` on Windows**, which does not run there yet; the other
  commands do.
- **For a stable API today.** Interfaces change between releases until
  v0.1.0 (see [Stability guarantees](#stability-guarantees)).

## Development

```shell
make check        # format, clippy, tests, docs, complexity: the CI core
make test         # the workspace tests
make fuzz         # each fuzz target for 60 seconds (nightly and cargo-fuzz)
make help         # every target
```

A [devcontainer](.devcontainer/) runs `make check` as CI does, and CI
times it; a [pre-commit](.pre-commit-config.yaml) configuration runs the
formatting, spelling and Markdown checks before each commit. Every gate
(tests on stable, Rust 1.92 and nightly, coverage, complexity ceilings,
benchmarks, semver checks, supply-chain audits, the manual, this README's
shape) is a required check on `main`. [DEVELOPMENT.md](DEVELOPMENT.md)
says how to run each one, [CONTRIBUTING.md](CONTRIBUTING.md) has the workflow
and [AGENTS.md](AGENTS.md) the rules for AI coding
agents.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as below, without any additional terms or conditions. Thanks to the [Rust Reddit](https://www.reddit.com/r/rust/) community for many useful suggestions.

## Security

Report a vulnerability privately through
[a GitHub security advisory](https://github.com/sebastienrousseau/nalufx/security/advisories/new),
as [SECURITY.md](SECURITY.md) describes, not in a public issue.

- **Memory safety:** every crate forbids `unsafe` code
  (`unsafe_code = "forbid"`).
- **Resource limits:** the HTTP API bounds every input, times requests out
  after 30 s, caps bodies at 1 MiB and concurrency, and rate-limits each
  caller; API keys are stored as hashes and never logged. An AI tool
  writing a report runs in an empty directory and sees none of your API
  keys.
- **Fuzzing:** four targets (allocation, API requests, CSV returns, report
  text) run for one minute on every pull request and 30 minutes nightly;
  a crash keeps its input, which becomes a regression test. NaluFX is not
  in OSS-Fuzz.
- **Releases:** every archive has a checksum and a SLSA build-provenance
  attestation, each binary a CycloneDX SBOM, and the build is checked for
  reproducibility; SECURITY.md shows how to verify a release.

## Documentation

- [User manual](https://sebastienrousseau.com/nalufx/), published from `docs/src/` with each release (or build it with `mdbook build docs`): quick start, methods with their formulas, configuration, the HTTP API, agents (MCP), operations, and what NaluFX does not do.
- [API reference](https://sebastienrousseau.com/nalufx/api/) of every library crate, published with the manual at each release ([`nalufx-engine`](https://docs.rs/nalufx-engine) is also on docs.rs); build it locally with `cargo doc --open --workspace --lib`.
- Developer docs: [CONTRIBUTING.md](CONTRIBUTING.md), [architecture](docs/ARCHITECTURE.md) and the [decision records](docs/adr/).
- [Roadmap](docs/ROADMAP.md), [packaging](docs/packaging.md), [operations runbook](docs/runbook.md), [assurance case](docs/assurance-case.md), [governance](GOVERNANCE.md), [getting help](SUPPORT.md) and [how to cite NaluFX](CITATION.cff). More is on the [website][00].

## Stability guarantees

- **Versioning:** NaluFX follows [semantic versioning][06]. Until v0.1.0,
  any release may break the API, so there is no deprecation window yet;
  every breaking change is marked in its commit and listed under Breaking
  in the [CHANGELOG](CHANGELOG.md). From v0.1.0 the API follows SemVer.
- **The engine's API:** `cargo-semver-checks` compares `nalufx-engine`
  with its last release on crates.io in CI, so a break cannot ship
  unannounced. The extension points in
  [ADR 0008](docs/adr/0008-extension-points.md) follow the same rule.
- **Output stability:** a change to what NaluFX computes (weights,
  forecasts, backtest and stress figures, model reports) is breaking even
  when no signature moves. Golden outputs pin them, and they change only
  with a reviewed update that says why.
- **Minimum Rust:** 1.92, raised only when a dependency needs it, and
  noted in the CHANGELOG of the release that raises it.

## License

The project is licensed under the terms of both the MIT license and the Apache License (Version 2.0), at your option.

- [Apache License, Version 2.0][01]
- [MIT license][02]

[00]: https://nalufx.com
[01]: http://www.apache.org/licenses/LICENSE-2.0
[02]: http://opensource.org/licenses/MIT
[06]: http://semver.org/
[10]: https://github.com/grafana/augurs
[11]: https://clarabel.org
[12]: https://github.com/sebastienrousseau/nalufx/releases/latest/download/nalufx-model-report.md
