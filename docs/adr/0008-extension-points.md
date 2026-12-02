# 8. Extension points for code outside this repository

- Status: Accepted
- Date: 2026-12-02
- Release: v0.0.23

## Context

[ADR 0007](0007-the-buyer-is-corporate-treasury.md) makes the paying
buyer a corporate treasury team, and keeps any paid tier out of this
repository: it would be a separate product built on the open crates.
That only works if the open crates let an outside crate add what a
treasury function needs (sign-in, an audit trail where the company keeps
evidence, its own report wording and stress policies) without a fork.

Three seams existed (`Allocator`, `LlmProvider`, `AuditSink`), but two
needs had none. Sign-in was hard-wired to API keys inside the server's
middleware, and the report prompt was compiled in with no way to supply
another.

## Decision

These are NaluFX's extension points. Each is public, documented, and
implemented from a separate crate, `extension-tests`, which uses only
the public API, so a change that makes one unimplementable from outside
fails to compile there.

| Need | Extension point | Crate |
| --- | --- | --- |
| A new allocation method | `allocate::Allocator`, run through the engine's checks, estimation and stress testing | `nalufx-engine` |
| A stress policy (buckets, scenarios) | `stress::StressPlan`, plain data read from TOML or JSON | `nalufx-engine` |
| Another language-model provider | `provider::LlmProvider` | `nalufx-llms` |
| A report in its own words | `report::generate_with` with a `prompt::Prompt` template; the reply is held to the same schema and checks, and the report records the template's name and version | `nalufx-llms` |
| Where the audit trail goes | `audit::AuditSink`, through `AppState::with_audit` | `nalufx-api` |
| Who may call the server | `auth::Authenticator`, returning a `Principal`, through `AppState::with_authenticator`; API keys stay the default | `nalufx-api` |

## Consequences

- **A sign-in seam.** An authenticator sees the request's headers, may
  call out (it is asynchronous), and returns the caller's id or a
  refusal. The id keys the rate limits and is what traces and audit
  lines record, so a seat can be counted from the audit trail. When an
  authenticator is set, API keys are not consulted: it is the one door.
- **Stability.** Until v0.1.0, breaking changes stay allowed (decision
  D10), but a change to an extension point is listed under Breaking in
  the CHANGELOG and must keep `extension-tests` compiling, or change it
  in the same commit. From v0.1.0 they follow SemVer; for
  `nalufx-engine`, cargo-semver-checks already holds them to it.
- **What is not an extension point.** Internal types the server builds
  on (`AppState` fields other than through its `with_*` methods, the
  middleware stack, the routes) may change without notice.
- **No paid code here.** Implementations of these traits for a paid tier
  (OIDC sign-in and roles, SIEM sinks, signed evidence packs) live in
  their own product; this repository carries only the seams and the
  tests that keep them open.
