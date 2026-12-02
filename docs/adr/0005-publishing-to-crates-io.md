# 5. Publishing to crates.io

- Status: Accepted
- Date: 2026-11-29 (proposed); 2026-12-02 (accepted by the owner)
- Release: v0.0.21

## Context

No NaluFX crate is on crates.io: every manifest has `publish = false`.
The 2026-11-26 plan published only once every quality category met its
bar. A crates.io page is the cheapest way for Rust users to find and
adopt the engine, but a published API is a promise: after a release,
breaking it needs a new version, and a published version can only be
yanked, not withdrawn.

## Options

1. Publish nothing until every category meets its bar.
2. Publish `nalufx-engine` alone once its correctness, performance and
   documentation bars hold, with trusted publishing and
   `cargo-semver-checks`; publish the CLI and the API later.
3. Never publish; ship binaries only.

## Decision

Option 2, accepted by the owner on 2026-12-02. The engine is a pure
library ([ADR 0001](0001-a-pure-engine-crate.md)) with stable gates
today; the CLI and API change faster.

## Consequences

- `nalufx-engine` is publishable (its `publish = false` is gone), with
  its own README, licences and docs.rs link. The CLI, the API and the
  rest keep `publish = false`.
- Publishing happens when a GitHub release is published, after its
  draft is checked, never on a tag push: `.github/workflows/crates.yml`,
  with trusted publishing (no stored token), switched on by the
  repository variable `CRATES_IO_TRUSTED_PUBLISHING` once the crate's
  first version is up and its trusted publisher is set on crates.io.
- CI's `Semver (nalufx-engine)` job runs `cargo-semver-checks` against
  the last published version, and a publish dry run on every change.
- The README install path leads with crates.io for the library.
