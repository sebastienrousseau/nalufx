# Architecture

NaluFX is a Cargo workspace of five crates around one rule: **numbers
come from deterministic maths, words come from language models.** The
engine computes every figure; a language model only writes the
narrative about figures it is given, and its reply must match a schema.

## Crates

```text
                 nalufx-cli  (the `nalufx` command, TUI)
                /     |      \
               v      v       v
      nalufx-api  nalufx-core  |
        |    \      |    \     |
        |     \     |     \    |
        v      v    v      v   v
   nalufx-llms      nalufx-engine
   (words)          (numbers: no I/O, no async)
```

| Crate | Role | Depends on |
| --- | --- | --- |
| `nalufx-engine` | Forecasts with 95% prediction intervals (AutoETS, MSTL), covariance estimation, allocation (`Allocator` trait: equal weight, min-variance, mean-variance, risk parity, HRP; QP solved with clarabel), walk-forward backtests, input validation. Pure functions: no I/O, no async runtime, no randomness without a seed. | none in the workspace |
| `nalufx-llms` | One `LlmProvider` trait. Adapters: native Anthropic and Gemini, one OpenAI-compatible adapter, and local AI command-line tools (Claude Code, Codex, Antigravity). Versioned prompt templates, retries with backoff, schema-checked reports. | none in the workspace |
| `nalufx-core` | The library facade (crate name `nalufx`): data models, CSV and live price fetching, and the example services. Re-exports the engine's validation macros. | engine, llms |
| `nalufx-api` | The HTTP server (axum, tower): `/v1/forecast`, `/v1/allocate`, `/v1/report`, `/metrics`, `/healthz`, `/readyz`, `/openapi.json`. Hashed API keys, per-key rate limits, body, timeout and concurrency limits, problem+json errors, tracing, Prometheus metrics, and a replayable audit log (`AuditSink` trait). | engine, llms |
| `nalufx-cli` | The `nalufx` command: `allocate`, `forecast`, `backtest`, `report`, `ai`, `methods`, `providers`, `serve`, `config`, `tui`. | api, core, engine, llms |

`fuzz/` holds four cargo-fuzz targets (`allocate`, `api_requests`,
`csv_returns`, `report_text`).

## One request, end to end

`POST /v1/allocate` with a returns matrix:

1. **Edge** (`nalufx-api`): tower layers assign a request ID, enforce the
   body limit (1 MiB), the timeout and the concurrency limit, and open a
   tracing span.
2. **Authentication**: the bearer key is hashed with SHA-256 and compared
   in constant time with the configured hashes; then the key's rate limit
   applies. A failure is a `401` or `429` problem.
3. **Validation**: the JSON body is parsed into typed input; sizes and
   values are checked (`400` or `413` on failure).
4. **Computation** (`nalufx-engine`): the covariance is estimated and the
   chosen `Allocator` solves for weights under the constraints. An
   infeasible or degenerate problem is a typed error, returned as `422`,
   never a substitute value.
5. **Record**: the response is written, the audit sink stores the input,
   its SHA-256, the engine version and the output, so the call can be
   replayed bit for bit, and metrics are updated.

`/v1/report` adds one step after 4: the computed figures go to the
configured API provider (`nalufx-llms`), whose reply must match the
report schema or the call fails with a `502`. The server never runs a
local AI tool ([ADR 0006](adr/0006-reports-through-local-ai-tools.md)).

## Trust boundaries

| Boundary | Control |
| --- | --- |
| HTTP caller to server | API keys, limits, validation; TLS terminated by a proxy in front of the server, which listens on loopback by default ([runbook](runbook.md#terminate-tls-in-front-of-it)) |
| Server to language model provider | HTTPS with verified certificates; the reply is schema-checked and never used as a number |
| CLI to local AI tool | Empty scratch directory, cleared environment, tool's own tools off, time limit (ADR 0006) |
| Build to release | Signed tags, SLSA provenance, SBOMs and checksums for every asset |

## Extension points

Code outside this repository extends NaluFX at six points, recorded in
[ADR 0008](adr/0008-extension-points.md) and each implemented from the
separate `extension-tests` crate, which uses only the public API:

- `Allocator` (nalufx-engine): a new allocation method, run through the
  engine's checks, estimation and stress testing;
- `StressPlan` (nalufx-engine): a stress policy as data, read from TOML
  or JSON;
- `LlmProvider` (nalufx-llms): another model provider;
- `report::generate_with` (nalufx-llms): a report from a prompt template
  of one's own, held to the same schema;
- `AuditSink` (nalufx-api): where audit records go, for example a SIEM;
- `Authenticator` (nalufx-api): who may call the server, for example a
  single sign-on proxy; API keys are the default.

## Decisions

Architecture decisions are recorded in [`docs/adr/`](adr/).
