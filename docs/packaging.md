# Packaging

How NaluFX is distributed, and what a packager needs to know. The
formats follow decision D2 (option B, 2026-12-02): the users are
treasury teams who self-host the server and run the CLI on macOS and
Linux, so NaluFX ships a container image, a Homebrew formula and a Nix
flake, beside crates.io and the release archives.

| Format | What it installs | Where | Built and checked by |
| --- | --- | --- | --- |
| Release archives | `nalufx`, `nalufx-api`, manpages, completions, licences; seven targets | [GitHub Releases](https://github.com/sebastienrousseau/nalufx/releases) | `release.yml` (SLSA provenance, SBOMs, `SHA256SUMS`) |
| crates.io | the `nalufx-engine` library only ([ADR 0005](adr/0005-publishing-to-crates-io.md)) | [crates.io/crates/nalufx-engine](https://crates.io/crates/nalufx-engine) | `crates.yml` (trusted publishing), `Semver (nalufx-engine)` |
| Container image | `nalufx-api` on a distroless base, as a non-root user | `ghcr.io/sebastienrousseau/nalufx-api:<version>` | `container.yml` (smoke test, provenance); CI job `Container image` |
| Homebrew | `nalufx`, `nalufx-api`, manpages, completions | `brew install sebastienrousseau/tap/nalufx` | `release.yml` writes `nalufx.rb`; CI job `Homebrew formula` installs and audits it on macOS and Linux |
| Nix flake | `nalufx`, `nalufx-api`, manpages, completions, built from source | `nix profile install github:sebastienrousseau/nalufx` | CI job `Nix flake` |

## Container image

```shell
podman run --rm -p 8080:8080 \
  -e NALUFX_API_KEY_SHA256="sha256:$(printf %s "$KEY" | sha256sum | cut -d' ' -f1)" \
  ghcr.io/sebastienrousseau/nalufx-api:0.0.23
```

- Built from [`pkg/container/Containerfile`](../pkg/container/Containerfile):
  a static (musl) release build on `gcr.io/distroless/static-debian12:nonroot`.
  Both base images are pinned by the digest of their multi-arch index.
- No shell and no package manager in the image; it runs as `nonroot`.
- It listens on `0.0.0.0:8080` (`NALUFX_ADDR`); every other setting is the
  same environment variable as outside a container (see the
  [runbook](runbook.md)). Put TLS in front of it, as the runbook says.
- `linux/amd64` only for now.
- Check where an image came from:

  ```shell
  gh attestation verify oci://ghcr.io/sebastienrousseau/nalufx-api:0.0.23 \
    --repo sebastienrousseau/nalufx
  ```

## Homebrew

```shell
brew install sebastienrousseau/tap/nalufx
```

The formula installs the release archives (the same files `SHA256SUMS`
and the provenance cover), not a source build. `release.yml` writes it
from the release's checksums with
[`scripts/homebrew-formula.py`](../scripts/homebrew-formula.py) and
attaches it to the release as `nalufx.rb`; the maintainer copies it to
`Formula/nalufx.rb` in
[sebastienrousseau/homebrew-tap](https://github.com/sebastienrousseau/homebrew-tap).

## Nix

```shell
nix run github:sebastienrousseau/nalufx -- --version
nix profile install github:sebastienrousseau/nalufx/v0.0.23
```

[`flake.nix`](../flake.nix) builds both binaries from source with the
locked dependencies (`Cargo.lock`) and installs the manpages and
completions; `flake.lock` pins nixpkgs.

## Not packaged

- **deb and rpm:** no buyer has asked for them, and a distribution package
  is upkeep per distribution and release. The statically linked
  `x86_64-unknown-linux-musl` archive runs on any Linux distribution, and
  the container image covers servers.
- **AUR:** the same reasoning; an AUR package can wrap the musl archive if
  someone wants to maintain one.
- **Windows packages (winget, Scoop):** the Windows archives exist, but
  `nalufx tui` does not run on Windows yet (it waits on petitcarnets).

## For packagers

- **Licence:** MIT OR Apache-2.0, at your option; every file carries an
  SPDX header or a `REUSE.toml` entry, and the texts are in `LICENSES/`.
- **Minimum Rust:** 1.92 (`rust-version`), tested in CI; it rises only when
  a dependency needs it, noted in the CHANGELOG.
- **Offline build and tests:** `cargo build --release --locked --offline`
  and `cargo test --workspace --locked --offline` need no network once the
  dependencies are vendored (`cargo vendor`). No test calls a real model or
  price service; some start servers on loopback (`127.0.0.1`), so the
  build sandbox needs a loopback interface, but no outside network.
- **Manpages and completions:** `cargo run -p xtask -- dist <dir>` writes
  them under `<dir>/man/man1/` and `<dir>/completions/`; `make install`
  honours `PREFIX` and `DESTDIR`.
- **Verify a release:** see [SECURITY.md](../.github/SECURITY.md): the
  signed tag, `SHA256SUMS` and `gh attestation verify` for each archive.
