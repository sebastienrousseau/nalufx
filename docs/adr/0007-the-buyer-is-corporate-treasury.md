# 7. The buyer is corporate treasury

- Status: Accepted
- Date: 2026-12-02
- Release: v0.0.21

## Context

NaluFX is an open core (MIT OR Apache-2.0) with a paid tier planned
for later (decision D7, 2026-11-26). Until now the paying buyer was
undecided (D4), so nothing was built for one: the plan allowed only
the extension points already in the open crates.

The candidates were corporate treasury teams, fund administrators and
fund operations, and fintechs embedding the engine. They want
different things: a fund administrator buys per-fund audit evidence
and SSO across many clients; a fintech buys a licence or support for a
library; a treasury team buys cash forecasts and allocations it can
defend to its CFO, its auditors and its board.

## Decision

The paying buyer is **corporate treasury teams**, running NaluFX
**self-hosted**, priced **per seat** (a seat is a person who signs in
to the server or runs the tools against it).

## Consequences

- **The open core stays whole.** The engine, the CLI, the HTTP API,
  stress testing, model reports and the MCP server stay open and
  complete for one person or one team. Nothing already open becomes
  paid, and the open crates carry no licence keys, telemetry or
  phone-home (the plan's commercial lens).
- **The paid tier is built around what a treasury function needs
  beyond one person,** at the extension points the open crates
  already have:
  - sign-in and roles: SSO (OIDC) and role-based access behind the
    API's key check (`nalufx-api/src/auth.rs`), where a seat is
    counted;
  - an audit trail delivered where the company keeps evidence: audit
    sinks beyond the open file sink (`nalufx-api/src/audit.rs`), such
    as a SIEM;
  - evidence packs: signed model reports and stress-plan templates for
    a treasury policy (liquidity buckets, counterparty and FX stress),
    built from the open report and stress formats.
- **No paid code lives in this repository.** The paid tier is a
  separate product that depends on the published crates; this
  repository gains only what an outside crate needs to plug in (plan
  work package WP-X5: each extension point documented and tested from
  an outside crate).
- **Priorities follow the buyer.** Treasury workflows come first:
  cash-flow forecasting from bank and ERP exports, liquidity buckets
  and stress plans, and evidence an auditor can replay. Features that
  serve only fund administration or embedding wait.
- **Publication helps adoption, not revenue.** `nalufx-engine` on
  crates.io ([ADR 0005](0005-publishing-to-crates-io.md)) is the open
  funnel; the seat-priced tier is sold to teams that adopt the server.
