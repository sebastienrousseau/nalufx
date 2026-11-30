# 5. Publishing to crates.io

- Status: Proposed
- Date: 2026-11-29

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

## Proposed decision

Option 2. The engine is a pure library ([ADR 0001](0001-a-pure-engine-crate.md))
with stable gates today; the CLI and API change faster.

## Consequences, if accepted

- `nalufx-engine` gets `publish = true`, trusted publishing from the
  release workflow, and a semver check against the last published
  version as a required job.
- The README install path leads with crates.io for the library.
- This record moves to Accepted, with the date, when the owner decides.
