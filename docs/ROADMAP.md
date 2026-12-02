# Roadmap

What NaluFX plans to ship next, release by release. Dates are targets,
not promises; the [CHANGELOG](../CHANGELOG.md) records what shipped.
Each release is one pull request from `feat/v<version>` into `main`.

| Release | Theme | What it adds | Target |
| --- | --- | --- | --- |
| 0.0.16 | Reports through your AI tool | `nalufx report` with Claude Code, Codex or Antigravity, signed in as you, with a recorded trust boundary ([ADR 0006](adr/0006-reports-through-local-ai-tools.md)) | 2026-11 |
| 0.0.17 | Documentation and contributors | Architecture, governance, contributing and roadmap documents; ADRs for earlier decisions; a user manual with link checking; examples that run offline in CI | 2026-12 |
| 0.0.18 | Repository standard | Makefile, manpages and shell completions; MSRV and benchmark-regression CI jobs; REUSE compliance; release archives named by version with two more Linux targets | 2026-12 |
| 0.0.19 | Evidence | Model reports (out-of-sample forecast error, per-method risk and return) attached to every release; independent reference checks for each allocator | 2027-01 |
| 0.0.20 | Scenarios and agents | Stress scenarios and liquidity buckets; an MCP server for agents | 2027-01 |
| 0.0.21 | Publication | `nalufx-engine` on crates.io with trusted publishing and semver checks ([ADR 0005](adr/0005-publishing-to-crates-io.md)); the manual on GitHub Pages; Rust edition 2024; the paying buyer recorded ([ADR 0007](adr/0007-the-buyer-is-corporate-treasury.md)) | 2026-12 |
| 0.0.22 | Packaging | A container image for `nalufx-api` on ghcr.io, a Homebrew formula and a Nix flake, each built and checked in CI ([docs/packaging.md](packaging.md)); deb, rpm and AUR not packaged, with the reasons | 2026-12 |
| 0.0.23 | Extension points | Sign-in (`Authenticator`) and report templates (`generate_with`) join the allocator, provider, stress-plan and audit-sink seams; all six documented and implemented from an outside crate ([ADR 0008](adr/0008-extension-points.md)); the docs lint, the API reference on the website, AGENTS.md, pre-commit and a devcontainer | 2026-12 |

## Open needs

- **A second maintainer.** With one maintainer the project cannot have
  two-person review, and its bus factor is 1 (see
  [GOVERNANCE.md](../GOVERNANCE.md)).
- **An independent security review** of the HTTP API and the AI-tool
  path.
- **Windows support for `nalufx tui`**, which waits on a Windows backend
  in petitcarnets.

## Not planned

A graphical interface, order execution or broker connectivity, and
anything that reads as investment advice.
