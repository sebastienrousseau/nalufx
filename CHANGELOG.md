# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- `scripts/dependency-gate.py`, run by a new CI job and `make check`: the
  third-party crates, actions, images and tools may only go down from
  `scripts/dependency-baseline.json`.
- `DEVELOPMENT.md`, with the setup and every gate moved from
  `CONTRIBUTING.md`, and `.compliance.yml`, which declares tier L2.

### Changed

- `SECURITY.md`, `SUPPORT.md` and `CODE_OF_CONDUCT.md` move from
  `.github/` to the root, and the README header follows the portfolio
  template.
- rmcp 3.17.0, thiserror 2.0.24 and async-trait 0.1.95, each with a
  cargo-vet audit of the change; `taiki-e/install-action` 2.91.8.

### Fixed

- The logo, banner and favicon come from cloudcdn.pro: the old address
  returned a web page, so the README and the API docs showed none.

## [0.0.24] - 2026-12-04

### Added

- `scripts/check-readme.py`, run by the required `Docs lint` job and a
  pre-commit hook: the README's sections must be the portfolio README
  template's, in its order, with every required section and the badge
  row (build, version, docs, licence, Scorecard, minimum Rust), and no
  unfilled template token.
- A `Devcontainer` CI job (`scripts/devcontainer-check.sh`) that builds
  `.devcontainer/` from nothing and runs `make check` in it, failing if
  that takes over 30 minutes.

### Changed

- The README follows the portfolio template: contents, install,
  requirements with the minimum-Rust policy, a quick start, the crates,
  features, configuration, examples, when not to use NaluFX,
  development, security (reporting first, then posture and fuzzing),
  documentation, stability guarantees and licence. Nothing it said was
  dropped; the research-only notice stays at the top.

### Fixed

- Minimum variance and mean-variance no longer stop at the solver's
  iteration limit on some tight bounds: clarabel's full steps could
  cycle without closing the gap, so a stalled solve is retried with a
  shorter step. Answers that converged before are unchanged. Proptest
  found the case; it is now a regression test.

## [0.0.23] - 2026-12-02

### Added

- **Extension points for code outside this repository**
  ([ADR 0008](docs/adr/0008-extension-points.md)), the seams a treasury
  tier would build on (ADR 0007):
  - `nalufx_api::auth::Authenticator`: who may call the server, set with
    `AppState::with_authenticator`. It sees the request's headers and
    returns a `Principal` or a `Refusal` (the 401's detail); the
    principal's id keys the rate limits and is recorded in traces and
    audit lines. API keys stay the default.
  - `nalufx_llms::report::generate_with`: a report from a prompt template
    of one's own, held to the same schema and checks, recording the
    template's name and version.
  - A new, unpublished `extension-tests` crate implements all six
    extension points (also `Allocator`, `StressPlan`, `LlmProvider` and
    `AuditSink`) using only the public API: an inverse-volatility
    allocator, a treasury evidence-pack template, a sign-on proxy with a
    SIEM-style audit sink driving the real HTTP app, and a treasury
    stress policy read from TOML.
- `AGENTS.md` (instructions for AI coding agents), a pre-commit
  configuration (rustfmt, codespell, markdownlint, the version check and
  REUSE, all local hooks), and a devcontainer in which `make check` runs.
- **The API reference of every library crate** (`nalufx-engine`,
  `nalufx-llms`, `nalufx`, `nalufx_api`, `nalufx_cli`) is published with
  the manual at each release, at
  <https://sebastienrousseau.com/nalufx/api/>.

- **A `Docs lint` CI job**: spelling (codespell 2.4.1, `.codespellrc`),
  Markdown (markdownlint-cli2 0.18.1, `.markdownlint-cli2.jsonc`), and
  `scripts/check-versions.py`, which fails when an install line in the
  README, the quick start, the packaging guide or the engine README names
  a version older than the workspace's. It found and fixed two bare URLs,
  two bold lines standing in for headings, and stray blank lines.

### Changed

- The API's rate limits are keyed by the caller's id (an API key's id,
  or an authenticator's principal) instead of a hash of the key; each
  key still has its own buckets, and no identifier is hashed for them.
- `parse_ymd` is split into scanning and calendar conversion, so the
  complexity baseline is empty: no function is over a ceiling (#92).
- The CI `Docs` step denies rustdoc warnings (#93); two doc errors that
  it found are fixed.

### Removed

- `.github/workflows/document.yml`, a leftover that could never run and
  would have published to another project's domain (#94). The API
  reference is built with warnings denied on every push to `main` and
  every pull request (the `Docs` step), and published from the release
  tag by `pages.yml`.

## [0.0.22] - 2026-12-02

### Added

- **A container image for the server**, `ghcr.io/sebastienrousseau/nalufx-api`,
  published by a new workflow (`container.yml`) when a release is
  published. It is a static (musl) build on a distroless base, about
  11 MB, running as a non-root user with no shell, listening on
  `0.0.0.0:8080`; both base images are pinned by digest. Each image is
  smoke-tested before it is pushed (`scripts/container-smoke.sh`: health,
  a request refused without a key and answered with one, the user, no
  shell, the version label) and carries a signed build provenance
  attestation. A `Container image` CI job builds and smoke-tests it on
  every change.
- **A Homebrew formula** for the sebastienrousseau/tap tap:
  `brew install sebastienrousseau/tap/nalufx` installs both binaries, the
  manpages and the completions from the release archives on macOS and
  Linux, Arm and Intel. `release.yml` writes it from the release's
  checksums (`scripts/homebrew-formula.py`) and attaches it as `nalufx.rb`;
  a `Homebrew formula` CI job installs, tests and audits it on macOS and
  Linux.
- **A Nix flake** (`flake.nix`, nixpkgs pinned in `flake.lock`) that
  builds both binaries from source with the locked dependencies and
  installs the manpages and completions; a `Nix flake` CI job builds it.
- `docs/packaging.md`: every format, how to verify each, what is not
  packaged (deb, rpm, AUR, Windows package managers) and why, and notes
  for packagers (licence, MSRV, offline build and tests). Decision D2,
  option B.

- `.github/SUPPORT.md` (where to get help), `CITATION.cff`, issue forms
  for bugs and features (blank issues off; security reports go to the
  private advisory form), a pull-request template, and `.editorconfig`.

### Fixed

- The roadmap listed packaging under 0.0.18, which did not ship it; it is
  now the 0.0.22 row.

## [0.0.21] - 2026-12-02

### Added

- **`nalufx-engine` is ready for crates.io** (ADR 0005, accepted): its
  own README, licences, keywords and docs.rs link, and a package that
  builds on its own (`cargo publish --dry-run`, now run in CI). It is
  published when a GitHub release is published, after its draft is
  checked, by a new workflow (`crates.yml`) using trusted publishing,
  so no crates.io token is stored; the workflow stays off until the
  first version is up and the repository variable
  `CRATES_IO_TRUSTED_PUBLISHING` is set. A new CI job, `Semver
  (nalufx-engine)`, runs `cargo-semver-checks` 0.51.0 against the last
  published version. The CLI, the API and `nalufx-core` stay
  unpublished.
- **The manual is published** at <https://sebastienrousseau.com/nalufx/>,
  by a new workflow (`pages.yml`) when a release is published, so it
  describes the released version; it can also be run by hand.
- **`registry::from_lookup`** in nalufx-llms builds a provider reading
  its key and base URL through a function, so a caller decides what it
  sees; `from_env` is `from_lookup` over the environment.
- **ADR 0007: the buyer is corporate treasury,** self-hosted and
  priced per seat. The open core stays whole; a paid tier would be a
  separate product built on the open crates' extension points (sign-in
  and roles, audit sinks, report and stress templates), and no paid
  code lives in this repository. The roadmap gains that work.

### Changed

- **Every crate is on Rust edition 2024** (the MSRV stays 1.92). No
  test changes the process environment any more, which 2024 makes
  `unsafe`: the provider tests use `from_lookup`, and the tests of what
  an AI tool's process inherits run in a child process with its own
  environment.

## [0.0.20] - 2026-12-02

### Added

- **Stress scenarios and liquidity buckets** (`nalufx stress`, the
  engine's new `stress` module). A TOML plan names buckets, each with
  its assets' days to cash and an optional minimum share, and
  scenarios that combine a volatility multiplier, a correlation for
  every pair, frozen assets and an outflow within some days. Each
  scenario is reported for the portfolio held today and the one the
  method would rebalance to (frozen assets at 0): volatility, expected
  drawdown (a driftless random walk's, over 21 days by default) and
  the liquidity shortfall. `nalufx-cli/data/sample-scenarios.toml` runs
  on the sample returns; a golden report covers every method.
- **An MCP server for agents** (`nalufx mcp`, on the official Rust SDK
  `rmcp` 3.12.0). Tools `allocate`, `forecast`, `backtest`, `stress` and
  `explain`, each read-only with input and output JSON Schemas and
  structured results that validate against them. Data travels inline
  (the server reads no path it is given), one call is capped at 500
  assets, 10,000 periods and 50 scenarios, and unusable input is a tool
  error naming the problem. The schemas are compacted for clients'
  context budgets (about 3,700 tokens for the catalogue, from 5,700).
  A new CI job, `MCP (passmcp)`, runs passmcp 0.0.10 (pinned by
  SHA-256, provenance verified) against the server on every change; it
  scores 99 of 100. The engine's public types gain an optional `schema`
  feature that derives their JSON Schemas.
- **Group minimums for every allocation method**
  (`allocate::GroupMinimum`, `Allocator::solve_with_groups`). Minimum
  variance and mean-variance solve them as constraints in their own
  programme; the other methods move to the nearest weights that meet
  them. The existing `Allocator` methods are unchanged.

### Changed

- **Branch coverage is held at 95%, up from 80%.** The nightly job
  now measures the code that ships: every `#[cfg(test)]` module is
  `#[coverage(off)]` under `cfg(coverage_nightly)`, so test assertions,
  whose failing side never runs, no longer count; and the property
  tests run there with a fixed seed, so the figure is reproducible.
  New tests reach the engine's guards (no assets, unusable variances,
  overflowing returns and forecasts, a risk-parity Newton step that
  must be shortened and one that stalls at the rounding floor, faulty
  custom allocators in stress plans), the CLI's edges (standard input,
  files with no rows or no assets, keys in the environment, `serve`
  failing on its audit log), the API's middleware and readiness, and
  the TUI's filters. Conditions that could never be false, found on
  the way, are simplified with the reason in a comment: HRP's merge
  order, a Ledoit-Wolf test made redundant by `beta <= delta`, a
  negative-variance check after a sum of squares, a CSV length check
  the reader already makes, and the stress module's bucket minimum.
  Branches that only a terminal or a live price feed reaches stay
  untested and are what the remaining 5% holds.

### Fixed

- **HRP's cluster order no longer depends on rounding noise.** When
  correlations are equal, every clustering distance ties, but rounding
  leaves them differing in the last bits, and that noise rather than
  the documented lowest-index rule chose the order: a 1e-15 change in
  one correlation moved weights by 8 percentage points, and another
  platform's rounding could have done the same. Distances within a
  relative 1e-9 now count as tied. Weights on data without such ties
  are unchanged (the reference test and golden backtests still pass).

## [0.0.19] - 2026-12-02

### Added

- **Model reports**, the evidence behind NaluFX's claims. `nalufx
  backtest --report DIR` writes `model-report.md` and
  `model-report.json`: every method's walk-forward return, volatility,
  Sharpe ratio, maximum drawdown and turnover, against equal weight;
  and, given `--cash` (with `--cash-column` and `--seasonal`), the
  forecast's out-of-sample error by rolling origin: mean absolute
  error, MASE and 95% interval coverage, next to a seasonal naive
  benchmark. The engine's new `evaluate` module computes the forecast
  check. Every release now attaches the report on the synthetic
  sample data (`nalufx-model-report.md` and `.json`), computed by the
  released Linux binary, checksummed and attested like the archives;
  the README links its claims to it. On the sample cash flows, MSTL's
  MASE is 0.710 against the seasonal naive forecast's 1.006, and its
  95% interval held for 90% of the 60 out-of-sample days.
- **Independent reference checks for every allocator**
  (`nalufx-engine/tests/reference.rs`). `allocator_reference.py`
  computes each method's weights with algorithms the engine does not
  use (an exact KKT enumeration for minimum variance, mean-variance
  and the projection onto the bounds; cyclical coordinate descent for
  risk parity; scipy's clustering in López de Prado's published HRP
  procedure), on two datasets, with and without binding bounds. The
  test fails if any weight strays past a stated tolerance.

### Fixed

- **Minimum variance and mean-variance stopped short of their
  optimum**, by up to 0.5 percentage points of weight. Daily
  covariances are about 1e-4, which made the objective so small that
  clarabel's absolute tolerances ended the solve early, leaving small
  weights on assets that the optimum excludes (0.08% and 0.10% in
  the TUI's sample allocation). The problem is now rescaled before
  solving, which leaves the optimum unchanged; the weights now agree
  with the exact optimum to within 2.4e-7. Reaching it takes two more
  interior-point iterations, so clarabel's iterative refinement, which
  did not change the answer beyond the reference tolerance, is turned
  off: a 20-asset mean-variance allocation takes 131 µs, against 162 µs
  with refinement and about 134 µs before the fix.
- **HRP ordered its dendrogram differently from the published
  procedure.** When a single asset joined a merged cluster, the
  cluster with the lower-numbered asset went first rather than the
  one formed earlier, which the code's own documentation promised and
  López de Prado's procedure uses. Recursive bisection then split the
  assets in different places. On the 5-asset reference data, two
  weights moved by 4 percentage points.

### Changed

- Computed output changes for `min_variance`, `mean_variance` and
  `hrp` as a result of the two fixes. On the backtest fixture,
  minimum variance's Sharpe ratio moves from 2.632 to 2.643, HRP's
  from 2.070 to 2.068, and mean-variance's stays at 1.49.

## [0.0.18] - 2026-12-01

### Added

- **Manpages and shell completions** for `nalufx` and each subcommand,
  generated from the CLI's own definitions by `cargo run -p xtask --
  dist <dir>` (`make dist`), so they cannot drift from the real
  options. `make install` puts them in `share/man/man1` and the bash,
  zsh and fish completion directories; every release archive carries
  them under `man/` and `completions/`. The `xtask` crate is never
  published or shipped, so `clap_mangen` and `clap_complete` stay out
  of the `nalufx` binary.
- **Three examples that run offline**, in `nalufx-engine/examples`:
  `allocate` (every method under a 40% cap), `forecast` (a week of
  cash flows, with and without the 5-day cycle) and `backtest` (every
  method, walk-forward). They use the synthetic data in
  `nalufx-cli/data`, and an `Examples` CI job runs each one.

### Removed

- The ten interactive examples in `nalufx-core/examples/services`.
  They prompted on standard input, several fetched live prices or
  called a language model, and none could run in CI; the `nalufx`
  command and the three new examples cover what they showed.
- `async-trait`, `dotenvy` and `nalgebra` from `nalufx-core`, which no
  code in it used.

## [0.0.17] - 2026-11-30

### Added

- **A `Makefile`**: `check`, `test`, `bench`, `fuzz`, `docs`,
  `manual`, `sbom`, `build`, and `install`/`uninstall` honouring
  `PREFIX` and `DESTDIR`. An `Install` CI job installs into a staging
  directory, checks every file, runs the binary and uninstalls.
- **Coverage floors raised**: the workspace now needs 90% of lines
  (was 80%) and 80% of branches, the latter measured by a new nightly
  `Branch coverage` job. New tests cover what had none: rejected engine
  inputs (`nalufx-engine/tests/inputs.rs`), a total-loss and a flat
  backtest, seasonal forecasts and empty allocations through the API,
  `nalufx backtest` and `nalufx config check` as tables, `nalufx report
  --json`, report checks, and AI-tool failures with no message. Measured
  locally: 90.9% of lines, 80.1% of branches.
- **The minimum Rust version is tested.** `Test (1.92)` and
  `Test (beta)` run the whole suite on the declared minimum and on the
  coming compiler (checked locally first: the workspace builds on 1.92).
- **A benchmark-regression gate.** On every pull request, the
  allocation benchmarks run on the base branch and on the change in the
  same job; `scripts/bench-gate.py` fails when one is more than 10%
  slower with 95% confidence. A 150 µs sleep injected into the
  benchmark was seen to fail it (+48% to +358%), and the unchanged code
  to pass it (within 0.3%).
- Two more release targets: `x86_64-unknown-linux-musl`, statically
  linked, and `aarch64-unknown-linux-gnu`, built on an Arm runner. The
  release is titled `nalufx <version>`, as the published ones are.
- **Reproducible builds, checked.** A `Reproducible build` workflow
  checks the source out at two different paths, builds the `nalufx` and
  `nalufx-api` release binaries from clean in each, and fails if they
  differ by a byte. It runs on every push to `main`, weekly, and on
  pull requests that change the build inputs. Verified locally first:
  identical SHA-256 across target directories and source paths.
- **API-key hashes name their algorithm.** `NALUFX_API_KEY_SHA256`
  entries may be `sha256:<hex>` or `sha512:<hex>`; bare hex is still
  SHA-256, so existing settings work unchanged. Entries of both kinds
  can sit side by side, so keys can move to another algorithm one
  rotation at a time. `nalufx_api::key_hash` holds the parsing and the
  constant-time match; `auth::matches` is replaced by `key_hash::find`.
- `docs/ARCHITECTURE.md`: the crates, one request end to end, trust
  boundaries and extension points.
- `GOVERNANCE.md` (roles, decisions, continuity) and `docs/ROADMAP.md`.
- `CONTRIBUTING.md` rewritten for this repository: the branch flow,
  DCO sign-off, Conventional Commits, coding standards, the test
  policy, code review standards and the local gate.
- Release verification steps in `.github/SECURITY.md`, with the
  tag-signing key published in `.github/allowed_signers`.
- The runbook says how to put TLS in front of the HTTP API, which
  speaks plain HTTP on loopback by default.
- A user manual (mdBook, `docs/book.toml`): quick start, the methods
  with their formulas, configuration, the HTTP API, operations (the
  runbook, included) and what NaluFX does not do. A `Manual` CI job
  builds it and fails on any broken internal link in it or in the
  repository's Markdown (lychee, offline).
- Architecture Decision Records 0001 to 0005 in `docs/adr/`: the pure
  engine crate, clarabel for quadratic programmes, numbers from maths
  and words from models, configuration layering, and publishing to
  crates.io (proposed, awaiting the owner's decision).
- `docs/assurance-case.md`: the threat model, trust boundaries, the
  secure design principles applied and the common weaknesses countered,
  each with its evidence, and the limits of the argument.
- REUSE 3.3 compliance: SPDX copyright and licence headers on every
  source file, `REUSE.toml` for the rest, licence texts in `LICENSES/`,
  a root `LICENSE` pointer, and a `REUSE` CI job.
- README badges for the OpenSSF Best Practices badge and Scorecard, and
  links to the new documents.

### Changed

- `sha2` 0.11 (from 0.10) for API-key hashes and audit digests; the
  known-answer tests are unchanged. GitHub Actions updated:
  `taiki-e/install-action` 2.90.11, `ossf/scorecard-action` 2.6.0,
  `github/codeql-action/upload-sarif` 4.39.5, and
  `dtolnay/rust-toolchain`.

### Breaking

- Release archives are named `nalufx-<version>-<target>.tar.gz`
  (was `<target>.tar.gz`); a script that downloads by the old name must
  change. Each archive also holds the root `LICENSE`.

### Fixed

- `nalufx-core`'s package description no longer calls it a multi-LLM
  library.
- Every CI use of `dtolnay/rust-toolchain` names its toolchain, so a
  pin update can no longer swap nightly for stable (it broke the fuzz
  jobs in the Actions update).

## [0.0.16] - 2026-11-29

### Added

- **Reports from the AI tool you already use.** `nalufx report` writes
  with Claude Code (`claude`), Codex (`codex`) or Antigravity (`agy`),
  signed in as you, with your own subscription and the tool's default
  model: no API key and no model name. With one installed it is used;
  with several, `nalufx report` asks once at a terminal and remembers
  the answer (without a terminal it takes the first, and says so).
  `--model` picks another of the tool's models.
- **`nalufx ai`** shows each tool, whether it is installed and which is
  chosen; **`nalufx ai use <tool>`** chooses one. The choice is
  `[ai] tool` in `nalufx.toml` (`NALUFX_AI_TOOL`), which the server
  ignores.
- Each tool runs in an empty scratch directory, removed afterwards,
  with its own tools off where it has the switch (`claude --tools ""`,
  `codex -s read-only`, `agy --mode plan`), no saved session, and a
  five-minute limit. A tool's own error (not signed in, a model its plan
  lacks) is shown word for word, with a hint.
- `nalufx` reads `~/.config/nalufx/nalufx.toml` (`$XDG_CONFIG_HOME`,
  `%APPDATA%\nalufx` on Windows) when no `--config` or `NALUFX_CONFIG`
  names a file.
- `nalufx providers` lists the AI tools first, with whether each is
  installed.
- `nalufx-llms`: `adapters::cli::{AiCli, AiTool}`, `registry::local`
  (an AI tool or an API provider, for this machine), and
  `LlmError::Tool` for a tool that ran and failed.

### Changed

- Reports quote figures as people read them. The figures in the prompt
  are written out by code before the model sees them: weights
  (`weights`, `min_weight`, `max_weight`) as percentages with two
  decimals, as `nalufx allocate` prints them, and every other fraction
  at four significant digits. A report now reads "BOND at 75.91%"
  instead of "0.7591050069355844". Whole numbers are kept, and the
  figures themselves, `--json` output and the audit log keep full
  precision. This applies to every provider and to `/v1/report`.

- Dependencies: 86 crates in the lockfile moved to their latest
  compatible versions; `cargo vet`, `cargo deny` and `cargo audit` pass.

### Fixed

- **Flat series forecast at once.** A series that varies by no more
  than a millionth of its level (a constant one included) took seconds
  per forecast on a long run, and a run of zeros forecast points like
  `1e-322`. `forecast_time_series` and `forecast_seasonal` now answer
  it directly: its mean, with its observed range as the interval (zero
  width when it is constant). This applies to `/v1/forecast` and
  `nalufx forecast` too.

### Breaking

- The `agy` API provider is now `agy-api` (still `AGY_API_KEY` and
  `NALUFX_LLM_BASE_URL`); `agy` is the Antigravity command-line tool.
- `nalufx report` no longer needs `--provider` and `--model`: with
  neither, it uses the AI tool (above) rather than failing. An API
  provider set as `llm.provider` in the file is still used when no AI
  tool is chosen.
- `LlmError` has a new variant, `Tool`.
- `nalufx-core` no longer makes ASCII art: `utils::ascii`
  (`generate_ascii_art`, `load_standard_font`), the `macro_ascii!` macro,
  the `macros` module and `models::ascii_art_dm::AsciiArtError` are
  removed, with the `figlet-rs` dependency. Nothing in nalufx used them,
  and figlet-rs 1.0 depends on zip 0.6, which has open advisories
  (RUSTSEC-2026-0367, -0368 and others) and no fixed 0.6 release.

### Security

- The server refuses an AI tool's name as `NALUFX_LLM_PROVIDER` when it
  reads its configuration, saying why (`nalufx config check` shows it),
  and `registry::from_env` does not know the names: a server must not
  run one person's signed-in tool for its callers.
- An AI tool runs with a cleared environment: only the variables it
  needs to find its sign-in and reach the network
  (`adapters::cli::PASSED_VARS`, plus `CLAUDE_CONFIG_DIR`,
  `CLAUDE_CODE_OAUTH_TOKEN`, `CLAUDE_CODE_USE_BEDROCK` or `CODEX_HOME`
  for its own tool). API keys and other secrets in the caller's
  environment stay behind, so `ANTHROPIC_API_KEY` or `OPENAI_API_KEY`
  cannot turn a report on your subscription into one billed to an API
  account. Claude Code set up for Amazon Bedrock keeps its AWS sign-in
  (`adapters::cli::BEDROCK_VARS`), and only then.
- The trust boundary and each control's test are recorded in
  `docs/adr/0006-reports-through-local-ai-tools.md`.

## [0.0.15] - 2026-11-29

### Changed

- `nalufx tui` runs on petitcarnets 0.0.9, pinned exactly. It sets
  the terminal's modes at once instead of after output drains, so a
  frozen terminal no longer hangs it, and reads input on macOS with
  `select`. `Style::fg` is now `Style::foreground`. Windows is still
  unsupported by petitcarnets.

### Dependencies

- `petitcarnets` 0.0.8 to 0.0.9 (`=0.0.9`); its crate's SLSA provenance
  verified with `gh attestation verify`. See `docs/dependencies.md`.

## [0.0.14] - 2026-11-29

### Changed

- `nalufx tui` runs on petitcarnets 0.0.8, pinned exactly. Its tests
  check each screen as soon as the key that led to it is handled,
  where 0.0.7's test harness drew a task's frame late and the tests
  waited for it. Windows is still unsupported by petitcarnets, so
  `nalufx tui` there still exits with an error.

### Fixed

- Release archives held the whole build directory, about 210 MB each:
  they now hold `nalufx` and `nalufx-api` with the README, CHANGELOG
  and licences, about 7 MB, at the archive's root as before. The
  release build fails if anything else gets in.
- `.github/CODEOWNERS` named a team, `@sebastienrousseau/nalufx`, on a
  personal account, so no file had an owner; every file is now the
  maintainer's.
- Every CI and release job has a time limit, so a hung runner stops
  in minutes, not at GitHub's six-hour default.

### Dependencies

- `petitcarnets` 0.0.7 to 0.0.8 (`=0.0.8`); see `docs/dependencies.md`.

## [0.0.13] - 2026-11-28

### Added

- **`nalufx.toml`.** Every server setting has a key in a configuration
  file (`--config PATH` or `NALUFX_CONFIG`); environment variables
  override it. Unknown keys and wrong types are refused, and an error
  names the file's key. Provider keys stay in the environment only.
- **`nalufx serve`** runs the API server from the CLI, as `nalufx-api`
  does, with `--addr` over the file and the environment.
- **`nalufx config check`** validates the configuration, shows each
  setting and where it came from (`--json` too), says whether the
  provider's key is set, and never prints a key.
- `nalufx report` takes `llm.provider`, `llm.model` and
  `llm.max_tokens` from the file when no flag or variable sets them.
- **`nalufx tui`**, an interactive allocate and forecast: choose
  tickers from a file's columns or `--assets` (fuzzy filter with `/`),
  choose a method or forecast, and read the result in a table, with
  a spinner while it runs and a help bar. It calls the same functions
  as `nalufx allocate` and `nalufx forecast` (the weights match to the
  last bit, which a test checks). Errors show in the view with their
  hint. q and Ctrl-C quit and restore the terminal; `ACCESSIBLE=1`
  prints plain lines. It runs on Linux and macOS; on Windows, where
  petitcarnets 0.0.7 has no terminal, it exits 1 and names the
  commands to use. Built on petitcarnets 0.0.7; its screens have
  golden tests in petitcarnets' `TestProgram`, with no network.
  Known for 0.0.14: the move to petitcarnets 0.0.8, which fixes a
  frame lag the tests work around.

### Changed

- Logs through rlg 0.0.20: standard output by default
  (`NALUFX_LOG_SINK=native` for journald or os_log), each line naming
  the nalufx code that wrote it, and a W3C `traceparent` joins the
  caller's trace.
- Exit code 1 is now `CliError::Runtime`, such as a server that cannot
  start.

### Fixed

- The nightly `LLM live` workflow failed when a provider's model secret
  was not set: GitHub expands a missing secret to an empty string, which
  the tests took as set. An empty variable now skips that provider.
- A blank environment variable hid `nalufx.toml`'s value in
  `nalufx report`; a blank variable now counts as unset.

### Dependencies

- `toml` 1.2.3 (std, parse, serde) for `nalufx.toml`, with
  `toml_parser`, `toml_datetime`, `toml_writer`, `serde_spanned` and
  `winnow`; see `docs/dependencies.md`.
- `petitcarnets` 0.0.7 for `nalufx tui`, with no dependencies of its
  own.

## [0.0.12] - 2026-11-27

Observability and operations (M6): every request can be explained
after the fact, and every allocation can be reproduced.

### Added

- **Traces.** Every request runs in a `request` span (method, route,
  request id, key id, status, latency) with child spans for `forecast`,
  `allocate` (method, assets, rows, solver iterations), `report`
  (provider, model, prompt version, tokens) and each provider attempt.
  A key appears only as its id, the first 8 hex characters of its
  SHA-256.
- **Logs through RustLogs (rlg 0.0.19).** JSON lines by default
  (`NALUFX_LOG_FORMAT=text` for logfmt), each carrying the fields of
  its request plus `trace_id` and `span_id`. Every line and exported
  span is scrubbed of card numbers, tokens, emails, IP addresses and
  provider keys.
- **OpenTelemetry.** With `OTEL_EXPORTER_OTLP_ENDPOINT` set, spans go
  to the collector as OTLP traces, linked to the logs.
- **Metrics** at `GET /metrics` (behind an API key): requests and
  latency by route and status, allocation time and solver failures by
  method, and language model requests, tokens and latency by provider
  and model. CI checks the output with Prometheus's `promtool`.
- **Audit log.** With `NALUFX_AUDIT_LOG` set, one JSON line per
  allocation (canonical input and its SHA-256, engine version, method,
  parameters, weights) and per report (input hash, prompt version,
  provider, model, tokens; never the investor's words). A line replays
  through the engine to the same weights, bit for bit. A line that
  cannot be written fails the request with 503.
- **Runbook** (`docs/runbook.md`): running, configuring, key rotation,
  logs, traces, metrics, the audit log, and three alerts with what to
  do about each, shipped as Prometheus rules in `docs/alerts.yml`.
- Releases attach their signed provenance as
  `nalufx-v<version>.intoto.jsonl`, verifiable offline with
  `gh attestation verify <file> --bundle <it> --repo
  sebastienrousseau/nalufx`.

### Security

- A retry warning logged the provider's error reply, which can echo
  the prompt. It now logs the provider and attempt only.
- A failed `/v1/report` answered with the provider's reply, its
  address or the server's settings. Problems now name the provider and
  the kind of failure only.
- `/readyz`, which needs no key, named the provider's address when the
  provider did not answer. It no longer does.
- `.github/SECURITY.md` held a generic policy with no way to report a
  vulnerability, and GitHub showed it instead of the real one. The
  real policy replaces it.

### Changed

- **Breaking (library):** nalufx-llms and nalufx-core log through
  `tracing` instead of `log`.
- **Breaking:** the server logs through rlg, so log lines have rlg's
  shape (`Level`, `Timestamp`, `Description`, `Attributes`), and go to
  journald when the host has it (`RLG_FALLBACK_STDOUT=1` for standard
  output).

## [0.0.11] - 2026-11-27

The release that ships 0.0.10's code. The code is the same as 0.0.10;
only the release workflow changed.

### Fixed

- The Windows release builds failed, so 0.0.10 was tagged but never
  released. A 0.0.10 change made the build steps read `"$TARGET"`,
  which PowerShell, the default shell on Windows runners, sees as an
  empty variable. The build job now runs every step in bash.
- The release workflow now builds every target on any pull request that
  changes it, so a broken release cannot wait until a tag to show up.

## [0.0.10] - 2026-11-27

Security and supply chain (M5): every control comes with a test or a CI
job, so it cannot quietly regress. Tagged but not released: the
Windows builds failed (fixed in 0.0.11, which ships this code).

### Security

- **API keys never print.** The adapters derived `Debug` over the raw
  key, so formatting one with `{:?}` printed it. Keys are now an
  `ApiKey` (wrapping `secrecy::SecretString`): `{:?}` shows
  `[REDACTED]`, there is no `Display`, and the key is wiped from memory
  when dropped.
- **Prompt injection.** Prompt `allocation_report` v2 puts the
  portfolio name, the figures and the investor context inside
  `<portfolio>`, `<facts>` and `<investor_context>` tags and tells the
  model never to follow instructions there. Control, bidirectional and
  zero-width characters are removed, `<` and `>` cannot close a tag,
  and the words are capped at 200 and 2,000 characters. An injection
  corpus test in the OWASP LLM01 style guards it.
- **Denial of service.** Every allocation computed the covariance's
  condition number by Jacobi sweeps that never met their stopping rule
  on wide inputs: 500 assets took 66 seconds whatever the method. The
  eigenvalues now come from nalgebra: 0.1 to 0.5 seconds for 500
  assets.
- **Input limits.** The API refuses, with a 400 naming the limit, more
  than 10,000 history points or rows of returns, more than 500 assets
  and more than 4 seasonal periods. The limits are in the contract.
- **NaN weights.** Subnormal variances (returns near 1e-160) made HRP
  answer NaN weights, which JSON sends as `null`. They are now
  `ZeroVolatility`, and any method's non-finite weights are an error:
  an `Ok` always holds usable weights. Found by fuzzing.
- `unsafe` code is forbidden in every crate.

### Added

- Fuzzing: four cargo-fuzz targets in `fuzz/` (the CSV reader, the API
  request bodies through the real handlers, the allocator and the
  prompt cleaning), one minute each on every pull request and 30
  minutes each every night.
- Releases carry a CycloneDX SBOM for each binary and SLSA build
  provenance for every archive and SBOM, verified in the release job.
  Check one with `gh attestation verify <file> --repo
  sebastienrousseau/nalufx`.
- `cargo vet` in CI: 95 crates audited by Mozilla, Google, the
  Bytecode Alliance, ISRG, Zcash and Embark, the rest exempted as a
  baseline; a new dependency fails until it is reviewed.
- gitleaks scans every pushed commit for secrets.
- OpenSSF Scorecard runs weekly and on every push to `main`.
- `SECURITY.md`: private reporting through GitHub, response times and
  a 90-day disclosure limit.

### Changed

- **Breaking:** reports record prompt `allocation_report` version 2. A
  portfolio name over 200 or a context over 2,000 characters is
  refused (the new `LlmError::Input`: 400 from the API, exit code 3
  from the CLI).
- Every GitHub Action is pinned to a commit. Workflows default to a
  read-only token, and checkouts no longer keep it in `.git/config`.
- `LICENSE-APACHE` carried another project's copyright notice; both
  licences now name Sebastien Rousseau.

## [0.0.9] - 2026-11-27

The `nalufx` command line, brought forward from M7: the engine is now
usable from a terminal without writing code or running a server.

### Added

- **`nalufx`** (the `nalufx-cli` crate), with `--help` on every command:
  - `allocate`: weights by any of the five methods, within bounds.
  - `forecast`: the next days with a 95% interval, seasonal with
    `--seasonal`.
  - `backtest`: one method, or `--method all` (the default) side by side.
  - `report`: a language model's narrative about an allocation, piped
    from `allocate --json` or read from a file.
  - `methods` and `providers`: the choices, and which provider keys are
    set.
- Input from live prices (`--assets SPY,TLT,GLD`) or CSV files (`--file`),
  with synthetic sample data in `nalufx-cli/data` for trying it offline.
- A table by default and `--json` for scripts.
- Errors say what to do. Bounds no weights can meet are rejected before
  any price is fetched, and a missing API key before the input is read.
- Exit codes: `0` success, `2` usage, `3` unusable input, `4` no answer,
  `5` a network, price feed or language model failure, `1` anything
  else.
- End-to-end tests run the binary on the sample files, every error path
  included, and `report` against a local mock provider. A CI coverage
  gate holds nalufx-cli at 80% of lines (measured: 81%).

### Removed

- `POST /predict` (410 Gone in 0.0.8) is gone from the API and its
  contract.
- The interactive example menu (`cargo run --example nalufx`); the
  examples in `nalufx-core/examples/services` remain as library samples.

## [0.0.8] - 2026-11-27

The HTTP API moves to axum and tower in the `nalufx-api` crate: limits,
timeouts, authentication, rate limiting and shutdown now come from
tested middleware instead of a hand-rolled hyper loop.

### Added

- **`nalufx-api`** (library and `nalufx-api` binary): `POST /v1/forecast`,
  `POST /v1/allocate` and `POST /v1/report`, with `GET /healthz` (the
  process is up) and `GET /readyz` (configuration loaded, and the
  language model's endpoint answers if one is configured).
- **Middleware**, outermost first: request id (`x-request-id`, generated
  if absent), compression, problem details, tracing, a 30 s timeout
  (408), a concurrency limit (64 by default; excess requests wait), a
  1 MiB body limit (413), and CORS, denied unless `NALUFX_CORS_ORIGINS`
  names origins.
- **Authentication**: bearer API keys, configured only as SHA-256 hashes
  (`NALUFX_API_KEY_SHA256`) and compared in constant time against every
  stored hash. The server does not start without one. `/healthz` and
  `/readyz` are the only open routes.
- **Rate limiting** per key (token buckets): 600 requests a minute, and
  30 `/v1/report` calls a minute, each answering 429 with `Retry-After`.
- **Graceful shutdown**: SIGTERM or Ctrl-C stops accepting connections
  and drains in-flight requests for up to 25 s.
- **OpenAPI 3.1**, generated from the code with utoipa and committed as
  `nalufx-api/openapi.json`; a test fails when they differ, and CI runs
  Schemathesis 4.33.4 against it on a release build (with a stub
  language model) and fails on any 5xx.
- `GET /openapi.json` serves the committed contract, and `GET /` points
  at it and at the health routes; both are open, like `/healthz` and
  `/readyz`.
- **Problem details**: every non-2xx body is `application/problem+json`
  with a stable `type` under `https://nalufx.com/problems/` and the
  `request_id`, including the responses middleware and axum's
  extractors produce.
- Tests, in process with `tower::ServiceExt::oneshot`: a missing or
  wrong key is 401; an oversize body 413; a slow request 408 at the
  timeout; a request past the concurrency limit waits; over a key's
  rate is 429; CORS, request ids, compression and every route. A
  separate test sends the process SIGTERM with a request in flight,
  which completes with 200.

### Breaking

- `POST /predict` answers 410 Gone, pointing at `/v1/allocate`, and is
  removed in 0.0.9.
- nalufx-core no longer has an HTTP server: its `api` and `config`
  modules, the `models::cash_flow_dm` request and response types and
  the `nalufx-core` binary are removed. Install `nalufx-api` instead.
- `LlmProvider` has a new required method, `base_url`.

### Fixed

- Found by running the server: with a client sending
  `Accept-Encoding: gzip`, a problem's detail was replaced by
  "malformed problem", because compression ran inside the problem
  layer. A regression test covers it.

## [0.0.7] - 2026-11-27

nalufx-llms is rebuilt around one provider trait: seven copy-pasted
OpenAI-shaped modules give way to native Anthropic and Gemini adapters
and one OpenAI-compatible adapter, with timeouts, retries and
schema-checked reports. Language models write words only.

### Added

- `LlmProvider::complete(&ChatRequest) -> Result<ChatResponse, LlmError>`,
  with `ChatResponse { text, usage, model, provider }`.
- Adapters: `Anthropic` (Messages API: `x-api-key`, `anthropic-version`,
  `content[].text`), `Gemini` (`generateContent`: `x-goog-api-key`,
  `candidates[].content.parts[].text`), and `OpenAiCompatible` with
  presets for OpenAI, Mistral, Ollama and Agy, or any base URL (vLLM,
  llama.cpp).
- `LlmConfig`: the model, token limit and temperature are the caller's.
  There is no default model in the library.
- One shared client (`http::Http`) with 5 s connect and 60 s request
  timeouts; a timeout, transport failure, `429` or `5xx` is retried up
  to 3 attempts with exponential backoff and jitter, honouring
  `Retry-After`. A `4xx` or a malformed body is not retried.
- `registry::from_env(name, config, http)`, which builds a provider by
  name with its key from the environment or `.env`, and an optional
  `NALUFX_LLM_BASE_URL` override.
- Prompts as versioned templates in `nalufx-llms/prompts/`; every
  report records its prompt's name and version.
- `report::generate`: the model gets the computed figures and a JSON
  Schema generated with schemars from `AllocationReport`, and its reply
  must deserialise into that type exactly (no missing or unknown
  fields) and pass its checks, or it is an `LlmError::Schema`.
- Tests: a contract suite per adapter against recorded replies served by
  wiremock (request headers and body, success, a 429 with Retry-After,
  a 500 retried three times, a 400 not retried, a timeout, a malformed
  body, a reply with no text); the M3 exit gate, a valid report through
  each adapter kind and a schema error for an off-schema reply; and a
  nightly, opt-in `llm-live` workflow that calls the real providers
  when their keys and models are set as repository secrets. No other
  test reaches a provider.
- CI coverage gate for nalufx-llms at 90% of lines (measured: 98%).

### Breaking

- The `LLM` trait (returning `serde_json::Value` and `reqwest::Error`),
  the `send_*_request`, `parse_*_response` and `get_*_api_key`
  functions and the `models` module are removed; use `LlmProvider`,
  an adapter or `registry::from_env`.
- `automated_cash_allocation_svc::generate_analysis` and
  `bellwether_stock_analysis_svc::generate_analysis` take
  `&dyn LlmProvider` and return `NaluFxError` (now with `Llm` and
  `Allocation` variants) instead of `Box<dyn Error>`; the first returns
  a validated `Report`.
- `LlmError` has new variants (`Transport`, `Status`, `Schema`,
  `Config`) and `Request` is gone.

### Fixed

- The "claude" and "gemini" adapters sent OpenAI-shaped requests with a
  bearer token and read `choices[0]`, which neither API returns.
- Reports read `["choices"][0]["message"]["content"]` and became an
  empty string when it was missing.
- The prompt and the model (`gpt-3.5-turbo`, `max_tokens: 100`) were
  hard-coded.

## [0.0.6] - 2026-11-27

The maths moves into a new pure crate, `nalufx-engine`, and the interim
near-equal weights give way to constrained optimisers across assets,
each tested against a walk-forward backtest baseline.

### Added

- **nalufx-engine**, with no I/O and no async runtime: forecasting,
  covariance, allocation, backtesting, screening and clustering.
- **Allocation methods** behind one `Allocator` trait, picked by name
  (`by_name`), each long-only with a budget of 1, a per-asset cap and an
  optional floor, and each `Allocation` recording its method,
  parameters and diagnostics (solver status, iterations, condition
  number, shrinkage, whether it was projected onto the bounds):
  - `equal_weight`, the baseline.
  - `min_variance` and `mean_variance` (risk aversion as a parameter),
    quadratic programmes solved with clarabel 0.11.
  - `risk_parity`, equal risk contribution by Newton's method on the
    convex log-barrier formulation.
  - `hrp`, hierarchical risk parity (single linkage on correlation
    distance, recursive bisection), with no matrix inversion.
  Risk parity and HRP have no native form for bounds, so their weights
  are projected onto them (the nearest feasible weights) when they
  break one, and the diagnostics say so.
- **Covariance**: sample, or Ledoit-Wolf shrinkage towards a scaled
  identity (the default), with the intensity scikit-learn computes.
- **Backtests** (`backtest::run`): walk-forward on a trailing lookback,
  rebalancing on a schedule, net of a cost in basis points, reporting
  annualised return, volatility, Sharpe, maximum drawdown and turnover.
- **Seasonal forecasts** (`forecast_seasonal`): MSTL with an AutoETS
  trend, for cash flows with weekly, monthly or other cycles.
- **Screening** (`screening::screen`) of assets by a caller-supplied
  score, such as an ESG rating.
- `POST /predict` takes `assets`, a `returns` matrix, `method`,
  `risk_aversion`, `constraints`, `estimator` and `seasonal_periods`,
  and answers with the forecast and an `allocation`.
- Tests: property tests (10,000 cases) that every method's weights are
  within the bounds and sum to 1 within 1e-9, and are bit-identical on
  a second run; known answers (variances 1 and 4 give minimum-variance
  weights 0.8 and 0.2; risk parity's contributions are equal within
  1e-6); infeasible bounds give a typed error, never weights; a golden
  backtest report per method on a 5-asset, 500-day synthetic fixture.
- A CI performance budget: a 20-asset, 250-day allocation under 50 ms
  at p95, for every method (measured on the CI runner: at most 0.5 ms),
  and criterion benchmarks.
- A CI coverage gate (cargo-llvm-cov): at least 90% of nalufx-engine's
  lines and 80% of the workspace's (measured: 96% and 82%).
- Ledoit-Wolf is cross-checked against scikit-learn 1.7.2 on a 50 x 5
  matrix (shrinkage, diagonal and first row within 1e-12); the
  reference script is `nalufx-engine/tests/fixtures/ledoit_wolf_reference.py`.

### Breaking

- `/predict` allocates across assets instead of across the days of one
  series: `daily_returns` is replaced by `assets` and `returns`, and the
  response's `optimal_allocation` by `allocation`.
- The 0.0.5 single-series allocator is `nalufx_engine::horizon::allocate_over_horizon`;
  `nalufx::utils::calculations::calculate_optimal_allocation` still
  names it, and the other moved items keep their `nalufx` paths, until
  v0.1.0.

### Fixed

- `validate_positive_float` had its two error messages swapped: a
  negative number said "not a valid float", and text said "not
  positive".
- `format_currency` printed `-$0.00` for a negative value that rounds to
  zero; the sign now follows the rounded cents.
- `tests/utils/test_input.rs` tested copies of the input functions;
  they now call `read_line_from`, which `get_input` reads through.

### Changed

- The mean-variance, risk parity and ESG examples call the library: the
  mean-variance example used to return equal weights from a
  placeholder, and the ESG example gave every fund a made-up rating of
  4.5. The ESG example now takes your scores.
- `fetch_data_svc::fetch_returns` and `processing_svc::align_returns`
  build a returns matrix from several tickers.
- The README's feature list and examples match the methods that exist;
  its Rust examples run as doc tests.

### Notes

- On the fixture, mean-variance (risk aversion 10) has a lower Sharpe
  ratio than equal weight (1.49 against 1.52): estimated means are
  noisy, and plain mean-variance often trails equal weight out of
  sample (DeMiguel, Garlappi and Uppal, 2009). Minimum variance (2.63),
  risk parity (2.19) and HRP (2.07) beat it. The README and the
  `MeanVariance` docs say so.

### Dependencies

- clarabel 0.11.1 and augurs-mstl 0.10.3 (new); augurs-core and
  augurs-ets 0.10.3; criterion 0.8.2 for benchmarks. ndarray-stats,
  which nothing uses now, is removed.

## [0.0.5] - 2026-11-27

Every number NaluFX returns is now computed or an explicit error: the
random sentiment and reinforcement-learning stubs are gone, and the
same input always gives the same output.

### Breaking

- `calculate_optimal_allocation(daily_returns, num_days)` takes the
  returns and the horizon only. It returns inverse-volatility weights
  over the horizon: each day weighted by the inverse of its 95% AutoETS
  forecast interval's width, long-only, summing to 1. The K-means
  multiplier and the random factors are no longer in the formula. This
  is the interim method until the M2 optimiser: for daily returns that
  look like noise, AutoETS picks a model whose interval barely widens,
  so the weights come out close to equal.
- `forecast_time_series` returns an `IntervalForecast` (point, lower,
  upper, level) and an `AllocationError` instead of a bare point
  forecast and a `String`.
- `POST /predict` takes `historical_data` and `daily_returns` only, and
  answers `{"forecast": {...}, "optimal_allocation": [...]}`. It
  forecasts with AutoETS instead of asking OpenAI, so it needs no API
  key and makes no network call.
- Error responses are RFC 9457 problem details
  (`application/problem+json`, `ProblemDetails`), replacing
  `{"error": "..."}` (`ErrorResponse`). Input that cannot be used is
  `400`; valid input that cannot be forecast or weighted is `422`.
- `calculate_daily_returns` returns a `Result`: a zero, negative or
  non-finite close is `AllocationError::InvalidPrice` instead of an
  infinite return.
- `perform_clustering` moved to `utils::clustering` (still re-exported
  from `utils::calculations`).

### Removed

- `analyze_sentiment`, `get_sentiment_scores`,
  `train_reinforcement_learning` and `get_optimal_actions`, which
  returned random numbers, with `SentimentAnalysisError` and
  `ReinforcementLearningError`, and the report sections built on them.
- `/predict`'s substitution of six zeros for a forecast of the wrong
  length.
- `rand` from nalufx-core's dependencies.
- The README's sentiment analysis and reinforcement learning features,
  its crates.io install snippet and badges (no `nalufx` crate is
  published), and its usage examples for functions that do not exist.

### Fixed

- K-means clustering is deterministic: farthest-point seeding with
  ties to the lowest index, instead of a random k-means++ draw.
- The diversified ETF report selected the "best" ETF by average
  allocation, which is 1/n for every ETF once normalised, so the pick
  was arbitrary. It now selects the highest mean-to-deviation ratio of
  daily returns and says so. It also no longer truncates every price
  history to 8 days.
- A start price of 0 in the cash allocation report is an error instead
  of an infinite return.
- `normalize_features!` centres a constant column instead of dividing
  it into NaN, and leaves an empty matrix alone instead of panicking.
- A constant return series (all zeros included) is
  `ZeroVolatility`: its forecast interval is rounding noise, which the
  allocation used to weight by.
- The router tests call the production `read_json`, now generic over
  the body type, instead of a copy of it.

### Added

- Property tests (proptest, 10,000 cases each): the same input gives
  byte-identical allocation and forecast JSON; weights are at least 0
  and sum to 1 within 1e-9.
- A golden test: a 250-day synthetic fixture
  (`nalufx-core/tests/fixtures/`, regenerated by its script) gives the
  checked-in weights bit for bit.
- A CI complexity gate (`scripts/complexity-gate.py`): cyclomatic 10,
  cognitive 15, Halstead difficulty 30, 60 lines per function, 500 per
  file, against a committed baseline that only shrinks. Five of the six
  functions over a ceiling, and the one file, are now under; the
  remaining one is `utils::date::parse_ymd`.

### Dependencies

- hyper 1.13.0, from Dependabot (#75).
- `deny.toml` no longer allows 0BSD, NCSA and Unicode-DFS-2016, which
  no dependency uses.

## [0.0.4] - 2026-11-26

### Fixed

- `cargo deny check` passes again: `deny.toml` allows
  CDLA-Permissive-2.0, the licence of `webpki-root-certs` (Mozilla's
  root CA data), which reqwest's rustls platform verifier brings in.
- CI runs `cargo deny check` as a blocking job. The shared security
  workflow ran it with continue-on-error, so the rejected licence above
  never failed a build.

### Dependencies

- env_logger 0.11.12, from Dependabot (#73).

## [0.0.3] - 2026-11-22

### Security

- **quinn-proto 0.11.18** for RUSTSEC-2026-0338, -0340 and -0343
  (remote-triggerable panics). It sits in `Cargo.lock` through
  reqwest's optional HTTP/3 stack and no nalufx feature builds it, but
  `cargo audit` failed on the lockfile.
- **figlet-rs 0.2.0** in place of 1.0.0, which depends on zip 0.6.6
  (advised; zip 0.6 has no fixed release). 0.2.0 has no dependencies.
- pulldown-cmark 0.13.6 (RUSTSEC-2026-0414, -0433), rustls-webpki
  0.103.16 (RUSTSEC-2026-0382) and webpki-root-certs 1.0.10
  (RUSTSEC-2026-0383).
- **chrono removed** (RUSTSEC-2026-0543, unmaintained, no fixed
  release). nalufx-core now uses the `time` crate, already in the
  dependency graph through reqwest and yahoo_finance_api.
- **Slint GUI removed**, and with it pin-utils (RUSTSEC-2026-0441,
  unmaintained, reached through Slint's spin_on) and the rest of the
  Slint tree.
- `.cargo/audit.toml` is gone. Every advisory it ignored (bincode,
  paste, rustybuzz, ttf-parser, lru and the three zbus-family crates)
  came in through Slint or printpdf, and `cargo audit --deny warnings`
  passes with no ignore list.

### Removed

- **Breaking:** the `nalufx-ui` crate and its `nalufx-ui` binary, the
  Slint desktop and WebAssembly front end. It had no features of its
  own beyond the Slint shell, and Slint carried the two unmaintained
  crates above. The CI and release workflows no longer install the
  fontconfig and xkbcommon packages it needed on Linux.

### Dependencies

- lazy_static 1.5.1, hyper 1.12.0, tokio-test 0.4.6, tokio 1.53.2 and
  thiserror 2.0.21, from Dependabot (#51 to #55).
- augurs-ets 0.10.3 (#66), printpdf 0.12.9 (#68) and rand 0.10.4
  (#69), from Dependabot.
- The shared pipelines `security.yml` workflow pin moves to
  `3f9978a` (#67).
- bytes 1.12.2 in `Cargo.lock` (#71, from Dependabot).
- cookie 0.18.3 in `Cargo.lock` (RUSTSEC-2026-0594), reached through
  reqwest's cookie store.
- Workspace crates bumped to version 0.0.3.
- quinn-proto 0.11.19 (RUSTSEC-2026-0523, -0524), quinn-udp 0.5.16
  (RUSTSEC-2026-0538), url 2.5.9 (RUSTSEC-2026-0592) and rustix 1.1.6
  (RUSTSEC-2026-0486) in `Cargo.lock`.
- Removed dependencies that no code used, flagged by Cargo's
  `unused_dependencies` lint: printpdf and tokio-test from nalufx-core
  (ndarray-stats moves to its dev-dependencies, as only examples use
  it), nalufx-core from nalufx-api, nalufx-cli and nalufx-ui, and
  dotenvy, env_logger and futures from nalufx-ui. Dropping printpdf
  takes its azul-layout tree out of `Cargo.lock`.
- futures removed from nalufx-core: no code uses it, and cargo 1.100
  reports it as an unused dependency.

### Changed

- **Breaking:** date values in the nalufx-core API are
  `time::OffsetDateTime` rather than `chrono::DateTime<Utc>`:
  `utils::date::validate_date` returns one, `fetch_data_svc::fetch_data`
  takes them, and `NaluFxError::DateParseError` wraps
  `time::error::Parse`. Accepted inputs and the dates they produce are
  unchanged: a characterisation test fixes the parsing rules, and a
  differential run of two million inputs and one million timestamps
  against chrono found no difference. The new
  `utils::date::format_date` renders `YYYY-MM-DD` as chrono's
  `%Y-%m-%d` did.
- **Breaking:** `utils::ascii::load_standard_font` now returns
  `figlet_rs::FIGfont` rather than `figlet_rs::FIGlet`, and ASCII art is
  rendered at full glyph width: figlet-rs 0.2 does not smush adjacent
  glyphs.
- The MSRV stays at Rust 1.92, which slint 1.17 needed. With Slint
  gone the highest floor a dependency declares is nalgebra's 1.89; the
  MSRV is not lowered because no older toolchain is tested. Two code
  comments that still cited a 1.56 floor now say where their choices
  came from, and the README, which still said 1.56, now says 1.92.
- `deny.toml` uses the current cargo-deny schema. cargo-deny 0.20
  refused the file (`unlicensed`, `copyleft`, `allow-osi-fsf-free` and
  the licence `deny` list are gone), so `cargo deny check` could not
  run. The allow list now names the licences the old rules accepted in
  the dependency graph; the policy is unchanged.
- CI runs the shared pipelines security workflow (cargo audit, cargo
  deny, CodeQL and dependency review), as the other crates in the
  family do. cargo deny ran nowhere in CI before.
- The release workflow quotes `$GITHUB_ENV` (shellcheck SC2086).

## [0.0.2] - 2026-10-11

### Changed

- Bumped workspace crates to version 0.0.2.
- Updated dependencies: rand (0.10.3), reqwest (0.13.5), printpdf (0.12.8), yahoo_finance_api (5.0.0), hyper (1.11.1).
- Resolved security advisory RUSTSEC-2026-0285 by upgrading rustls to 0.23.45.

## [0.0.1] - 2024-05-01

### Added

- Initial release of NaluFX foreign exchange and financial analytics library.
