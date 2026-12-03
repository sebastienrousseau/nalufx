# Contributing to NaluFX

Thank you for helping. This page says how a change gets into NaluFX and
what it must meet. Questions and bug reports go to
[GitHub issues](https://github.com/sebastienrousseau/nalufx/issues);
security problems go through the private route in
[SECURITY.md](.github/SECURITY.md), never a public issue.

## How a change gets in

1. Open an issue first for anything larger than a small fix, so the
   approach is agreed before you write it. Issues labelled
   [`good first issue`](https://github.com/sebastienrousseau/nalufx/labels/good%20first%20issue)
   are small and self-contained.
2. Branch from the open release branch, `feat/v<next>` (for example
   `feat/v0.0.17`), or from `main` if none is open.
3. Open a pull request against that branch. Every release ships as one
   pull request from `feat/v<next>` into `main`.
4. CI must be green: every required check on `main` runs on your pull
   request. The maintainer reviews it against the standards below.

## Requirements for every change

### Sign-off (Developer Certificate of Origin)

Every commit must carry a `Signed-off-by:` line, added with
`git commit -s`. It certifies the
[Developer Certificate of Origin 1.1](https://developercertificate.org/):
that you wrote the change, or have the right to submit it under the
project's licence (MIT OR Apache-2.0). A pull request with an unsigned-off
commit is not merged.

Commits on `main` must also be cryptographically signed (GPG or SSH);
branch protection enforces it.

### Commit messages

[Conventional Commits](https://www.conventionalcommits.org/):
`feat(engine): …`, `fix(api): …`, `docs: …`, `build(deps): …`. Mark a
breaking change with `!` and a `BREAKING CHANGE:` footer. The body says
what changed and why.

### Coding standards

- Format with `cargo fmt` (settings in [`rustfmt.toml`](rustfmt.toml)).
- `cargo clippy --workspace --all-targets --all-features -- -D warnings`
  must be clean. Do not add `#[allow(...)]` without a comment that
  justifies that one case.
- No `unsafe` code: every crate sets `unsafe_code = "forbid"`.
- Complexity ceilings per function: cyclomatic 10, cognitive 15,
  Halstead difficulty 30, 60 lines; at most 500 lines per file.
  `scripts/complexity-gate.py` enforces them against the committed
  baseline, which may only shrink.
- Every public item has rustdoc. Errors are typed, never strings or
  panics, in library code.
- Numbers come from the engine; a language model only writes words
  (see [ADR 0006](docs/adr/0006-reports-through-local-ai-tools.md) for
  the AI-tool boundary).

### Tests (policy)

- **New behaviour comes with tests.** A new function, option, route or
  command needs a test that exercises it.
- **A bug fix comes with a regression test** that fails without the fix
  and passes with it. Say in the pull request that you saw it fail.
- Tests must be deterministic: fixed seeds, checked-in fixtures, no live
  network (live provider tests run only in the nightly `LLM live` job).
- Coverage floors are enforced in CI: `nalufx-engine` and `nalufx-llms`
  90% of lines, `nalufx-api` 85%, `nalufx-cli` 80%, the workspace 90% of
  lines and 95% of branches. Branches are measured on nightly with test
  modules left out (`#[cfg_attr(coverage_nightly, coverage(off))]` on
  every `#[cfg(test)]` module, which new ones need too), so the figure
  is of the code that ships.

### Documentation

Update the README, rustdoc and `CHANGELOG.md` (under the open version,
in [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) sections) in
the same pull request as the change.

### Dependencies

A new dependency needs an entry in
[`docs/dependencies.md`](docs/dependencies.md) and the maintainer's
approval, and must pass `cargo deny`, `cargo audit` and `cargo vet`.

## Running the gate locally

`make check` runs the core of it (`make help` lists every target);
the devcontainer in `.devcontainer/` has every tool it needs. For quick
checks before each commit, `pre-commit install` uses
`.pre-commit-config.yaml` (rustfmt, spelling, Markdown, the version
check, the README shape, REUSE). `scripts/devcontainer-check.sh` builds
the devcontainer and runs `make check` in it, as CI does. Agents should read [AGENTS.md](AGENTS.md). In
full:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --no-deps --all-features -- -D warnings
cargo test --workspace --all-features
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --all-features --workspace
python3 scripts/complexity-gate.py   # needs rust-code-analysis-cli 0.0.25
cargo deny check && cargo audit && cargo vet --locked
```

## Code review standards

The reviewer checks, in this order:

1. **Correctness:** the change does what it says, and the tests prove it
   (a regression test was seen to fail first).
2. **Security:** inputs are validated and bounded, no secret reaches a
   log or an error message, and no new trust boundary goes unrecorded.
3. **Determinism:** the same input still gives the same output, bit for
   bit, for every engine function.
4. **Compatibility:** a breaking change is marked and listed under
   Breaking in the CHANGELOG.
5. **Standards:** the requirements above, and the documentation updated.

## Conduct

Everyone taking part follows the
[Code of Conduct](.github/CODE-OF-CONDUCT.md). Governance and roles are
described in [GOVERNANCE.md](GOVERNANCE.md).
