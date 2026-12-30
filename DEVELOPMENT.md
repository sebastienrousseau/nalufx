# Developing NaluFX

How to set up, run every CI gate on your machine and find your way
around. [CONTRIBUTING.md](CONTRIBUTING.md) says what a change must meet.

## Setup

- Rust 1.92 or later (`rust-version` in [`Cargo.toml`](Cargo.toml)). The
  branch coverage figure and fuzzing need the nightly toolchain.
- Or open the repository in its devcontainer.

## Running the gate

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
python3 scripts/dependency-gate.py
cargo deny check && cargo audit && cargo vet --locked
```

## Tests

- Each crate keeps its integration tests in its own `tests/` folder;
  `extension-tests/` checks the extension points from outside.
- `fuzz/fuzz_targets/` holds the fuzz targets; `make fuzz` runs each for
  60 seconds.
- `make bench` runs the allocation benchmarks.

## Releases

Every release is one pull request from `feat/v<next>` into `main`. A signed
tag then starts [`release.yml`](.github/workflows/release.yml).
[docs/packaging.md](docs/packaging.md) covers what it ships, and
[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) how the crates fit together.
