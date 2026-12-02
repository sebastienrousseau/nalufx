# Dependency decisions

AGENTS.md §11: a new third-party dependency needs the maintainer's
explicit approval of that named crate, recorded here with the reason.

| Date | Crate | Lockfile gains | Why not in-house | Decision |
| --- | --- | --- | --- | --- |
| 2026-11-28 | `toml` 1.2.3 (`std`, `parse`, `serde`; no defaults) in nalufx-api | 6: `toml`, `toml_parser`, `toml_datetime`, `toml_writer`, `serde_spanned`, `winnow`, all published by Ed Page (toml-rs); no RustSec advisories | A TOML parser is a parser of untrusted input with a long spec; the toml-rs stack is the ecosystem's reference and is trusted by the Mozilla, ISRG and Bytecode Alliance audit sets | Approved by the maintainer. cargo-vet exemptions, as for the other unaudited crates. |
| 2026-11-28 | `petitcarnets` 0.0.7 (default `bubbles` feature) in nalufx-cli | 1: `petitcarnets`, which has no dependencies; published by the maintainer | A terminal UI runtime (raw mode, input decoding, a diffing renderer, terminal restore on every exit) plus list, table, text input, spinner and help components is a library of its own; petitcarnets is that library, maintained by the same person, and `nalufx tui` is its planned dogfood (its milestone v0.0.8) | Approved by the maintainer. A cargo-vet exemption, as for the other unaudited crates. |
| 2026-11-28 | `petitcarnets` 0.0.7 to 0.0.8, pinned exactly (`=0.0.8`) | None new: still no dependencies | 0.0.8 fixes the five findings `nalufx tui` reported, among them the test harness drawing a task's frame late; its `Style` emphasis setters and stored callbacks change shape, so the pin keeps a later 0.0.x from breaking the build unseen | The approved dependency's next version. The cargo-vet exemption moves to 0.0.8. |
| 2026-11-29 | `petitcarnets` 0.0.8 to 0.0.9, pinned exactly (`=0.0.9`) | None new: still no dependencies | 0.0.9 sets terminal modes at once (no hang on a frozen terminal), reads `/dev/tty` with `select` on macOS, refuses a second `Program::run` in one process, and marks its public types `#[non_exhaustive]`; the crate carries SLSA provenance, which `gh attestation verify` checked on the downloaded `.crate` | The approved dependency's next version. The cargo-vet exemption moves to 0.0.9. |
| 2026-11-30 | `clap_mangen` 0.3.4 and `clap_complete` 4.6.12, pinned exactly, in the new `xtask` crate only (never in a shipped binary) | 3: `clap_mangen`, `clap_complete`, `roff` (the man-page writer clap_mangen uses); all MIT OR Apache-2.0, published by the clap maintainers; no RustSec advisories | Manpages and completions must follow the real clap definitions; generating them from `Cli::command()` is what these crates do, and hand-written roff or completion scripts would drift | Approved by the maintainer on 2026-11-30. cargo-vet exemptions, as for the other unaudited crates. |
| 2026-12-02 | `rmcp` 3.12.0, pinned exactly (`=3.12.0`; features `server`, `macros`, `transport-io`, no defaults) in nalufx-cli, for `nalufx mcp` | 8: `rmcp`, `rmcp-macros` (Apache-2.0, the Model Context Protocol project's official Rust SDK), `pastey` (MIT OR Apache-2.0), `jiff`, `jiff-core`, `jiff-static` (Unlicense OR MIT, by Andrew Gallant), `unicode-general-category` (Apache-2.0), `unicode-normalization` (MIT OR Apache-2.0 AND Unicode-3.0); the last five are unconditional dependencies of rmcp, so no feature trims them; no RustSec advisories | The MCP protocol (JSON-RPC framing, the handshake and its version negotiation, tool listing with JSON Schemas, cancellation, structured results) is a specification that moves; the official SDK tracks it, and a hand-written server would drift from it. `schemars`, which rmcp uses for the schemas, was already in the tree through nalufx-llms; nalufx-engine now names it too, behind an optional `schema` feature, adding nothing to the lockfile | Approved by the maintainer on 2026-12-02 (plan WP-X3). cargo-vet: two crates covered by imported audits, six exemptions, as for the other unaudited crates. |

## Build images and inputs

Packaging (decision D2, option B, 2026-12-02) builds on outside images and
one Nix input. None of them ends up in a crate's dependency tree; each is
pinned so a build cannot change under us unseen. The three images were
approved by name by the maintainer on 2026-12-02.

| Date | Image or input | Pinned to | Used by | Why |
| --- | --- | --- | --- | --- |
| 2026-12-02 | `docker.io/library/rust:1.99-alpine` | index digest `sha256:44819b27be4c97b0e4d7203bd2e02c4820f97700211b6a37fb4c246a2de59383` | build stage of `pkg/container/Containerfile` | The official Rust image on musl, so the server builds statically; not shipped |
| 2026-12-02 | `gcr.io/distroless/static-debian12:nonroot` | index digest `sha256:afa5c872c891853ca7fcf1f12c3edb23f7eeef36189728842dd51042ff57f7ab` | runtime base of the `nalufx-api` image | No shell or package manager, a non-root user, CA certificates and time zones only |
| 2026-12-02 | `docker.io/nixos/nix` | index digest `sha256:746280551ddc1c72177d1a597c05eacac86dfaa18d5d649bf86411278bcd5470` | CI job `Nix flake` | Runs Nix on a runner without installing it through a third-party action |
| 2026-12-02 | `nixpkgs` (`nixos-unstable`) | the revision in `flake.lock` | `flake.nix` | The Rust toolchain and build helpers for the flake; a newer revision comes in a reviewed `flake.lock` change |
