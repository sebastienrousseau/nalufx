# Assurance case

**Claim:** NaluFX meets its security requirements. A caller cannot obtain
another caller's access, read a secret, change a computed figure, or deny
service beyond the documented limits, and a release is what its source
says it is.

This page argues that claim in four parts: the threat model, the trust
boundaries, the secure design principles applied, and how common
implementation weaknesses are countered. Each argument names the code or
check that supports it, so the evidence can be inspected and re-run.
Where an argument is weaker, it says so.

## 1. Threat model

### What is protected

| Asset | Why it matters |
| --- | --- |
| API keys | They grant use of the API and of the operator's language-model budget. |
| Language-model provider keys and a user's AI-tool sign-in | They grant access to an account billed to someone. |
| The computed figures (forecasts, weights, backtests) | Users act on them; a wrong figure presented as right is the worst failure. |
| Service availability | The API serves many callers. |
| The release artefacts | Users run them. |

### Who might attack, and how

| Attacker | Capability | Goal |
| --- | --- | --- |
| Unauthenticated network client | Sends any HTTP request | Use the API without a key, crash it, or exhaust it |
| Authenticated caller | Has one valid key | Exceed its limits, read others' data, change figures through the report |
| Malicious text in a report's investor context | Is placed in a prompt | Make the model change figures or escape the format (prompt injection, OWASP LLM01) |
| A compromised dependency or build step | Changes code before release | Ship a tampered binary |

Out of scope, as in [SECURITY.md](../.github/SECURITY.md): an attacker
who already controls the host or holds the API keys, and the wording of a
model's prose.

## 2. Trust boundaries

The components and the calls between them are in
[ARCHITECTURE.md](ARCHITECTURE.md). Data crosses four boundaries:

| Boundary | What crosses | Control |
| --- | --- | --- |
| Network to the HTTP API | Requests from callers | TLS terminated in front (the server listens on loopback by default; [runbook](runbook.md#terminate-tls-in-front-of-it)); bearer key checked in constant time; per-key rate limits; body, size, timeout and concurrency limits; typed validation |
| API to the language-model provider | Computed figures out, prose back | HTTPS with verified certificates; the reply must match the report schema and is never read as a number |
| CLI to a local AI tool | The prompt out, prose back | Empty scratch directory, cleared environment, the tool's own tools off, no saved session, a time limit; the server never runs a tool ([ADR 0006](adr/0006-reports-through-local-ai-tools.md)) |
| Source to release | Code and dependencies | Signed commits and tags; `cargo audit`, `cargo deny`, `cargo vet`; actions pinned by commit; SLSA provenance, SBOMs and checksums; reproducible builds |

## 3. Secure design principles

| Principle | How it is applied |
| --- | --- |
| Economy of mechanism | The engine (`nalufx-engine`) does no I/O, has no async runtime and is pure functions, so the code that computes figures cannot reach the network or the disk. |
| Fail-safe defaults | The server refuses to start without an API key; CORS denies every origin unless configured; it listens on loopback; anything that cannot be computed is a typed error, never a substitute value. |
| Complete mediation | `/v1/forecast`, `/v1/allocate`, `/v1/report` and `/metrics` sit behind one authentication layer (`nalufx-api/src/app.rs`, `auth.rs`); only health, readiness, the index and the OpenAPI document are open. The API tests check that a request without a valid key is refused. |
| Open design | The code, the threat model (this page and ADR 0006) and the controls are public; security does not depend on secrecy of the design. |
| Separation of privilege | Numbers come from the engine; words come from a language model, which never sees a key and whose reply is schema-checked (decision D8). |
| Least privilege | Every workflow's token is read-only by default; only the jobs that publish (the release, the docs deploy, the Scorecard upload) are granted write permissions, each for what it publishes. The local AI tool runs with no tools and a cleared environment. |
| Least common mechanism | Each API key has its own rate-limit buckets; `/v1/report` has a second, smaller one. |
| Psychological acceptability | Errors are `application/problem+json` with a request id; `nalufx config check` shows the configuration the server would run with, keys as ids only. |
| Input validation with allowlists | Requests are parsed into typed structures; methods, providers and AI tools are closed sets; list lengths are capped (500 assets, 10,000 points, 366 days, 4 seasonal periods). |

## 4. Common weaknesses countered

| Weakness (CWE or OWASP) | Countermeasure | Evidence |
| --- | --- | --- |
| Memory-safety errors (CWE-119, CWE-416) | Safe Rust only: `unsafe_code = "forbid"` in every crate | Crate manifests; the compiler enforces it |
| Integer overflow (CWE-190) | Overflow checks in tests and fuzzing; sizes are capped before arithmetic | Fuzz targets build with debug assertions |
| Improper input validation (CWE-20) | Typed parsing and length caps; finite-number checks in the engine | `nalufx-api/tests/api.rs`; four cargo-fuzz targets (`allocate`, `api_requests`, `csv_returns`, `report_text`) run on every pull request |
| Uncontrolled resource consumption (CWE-400) | 1 MiB body limit, request timeout, concurrency limit, per-key rate limits; near-constant forecast series answered without the slow fit | API tests for 413, 429 and 408; `nalufx-engine/tests/allocation.rs` |
| Timing side channel on keys (CWE-208) | Constant-time comparison over every stored hash | `nalufx-api/src/key_hash.rs` |
| Weak or fixed credential hashing (CWE-327) | Keys are random tokens stored as SHA-256 or SHA-512, each entry tagged with its algorithm so it can be replaced | `key_hash` tests |
| Secrets in logs (CWE-532) | Keys appear only as 8-character ids; spans and log lines are scrubbed of card numbers, tokens, emails and provider keys before export | `nalufx-api/tests/otlp.rs`, `nalufx-llms/src/secret.rs` |
| Error messages revealing internals (CWE-209) | Provider errors reach clients only as their kind ("timed out", "returned HTTP 429"), never the provider's body | `routes::public_detail` and its tests |
| Prompt injection (OWASP LLM01) | Investor text is delimited data in the user message, never the system prompt; a reply that breaks the schema is rejected | `nalufx-llms/tests/injection.rs` |
| Insecure output handling (OWASP LLM02) | Model output is parsed against a JSON Schema and never used as a figure | `nalufx-llms/src/report.rs` |
| Cleartext transmission (CWE-319) | HTTPS for every outbound call; inbound TLS required in front of the server | rustls; the runbook |
| Vulnerable or tampered dependencies (CWE-1104, CWE-494) | `cargo audit`, `cargo deny`, `cargo vet` and Dependabot on every change; releases signed, attested and reproducible | Required CI checks; the `Reproducible build` workflow |

## Limits of this argument

- No independent security review has been done yet; this case is the
  maintainer's own.
- With one maintainer, no change has a second reviewer; the required CI
  checks are the only second line.
- The TLS boundary in front of the API is the operator's to set up; the
  server does not enforce it.
