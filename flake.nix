# SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
# SPDX-License-Identifier: MIT OR Apache-2.0

# NaluFX for Nix: the `nalufx` CLI and the `nalufx-api` server, built from
# source with the locked dependencies, with their manpages and shell
# completions.
#
#   nix run github:sebastienrousseau/nalufx -- --version
#   nix profile install github:sebastienrousseau/nalufx/v0.0.22
{
  description = "NaluFX: cash-flow forecasts and constrained, deterministic allocations";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs =
    { self, nixpkgs }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
        "x86_64-darwin"
        "aarch64-darwin"
      ];
      forAllSystems = f: nixpkgs.lib.genAttrs systems (system: f nixpkgs.legacyPackages.${system});
      workspace = builtins.fromTOML (builtins.readFile ./Cargo.toml);
    in
    {
      packages = forAllSystems (pkgs: rec {
        nalufx = pkgs.rustPlatform.buildRustPackage {
          pname = "nalufx";
          inherit (workspace.workspace.package) version;
          src = self;
          cargoLock.lockFile = ./Cargo.lock;
          cargoBuildFlags = [
            "-p"
            "nalufx-cli"
            "-p"
            "nalufx-api"
          ];
          # The test suite runs in CI on every change (and offline with
          # `cargo test --workspace --locked --offline`); it is not rerun here.
          doCheck = false;
          # rustls uses aws-lc-rs; as nixpkgs does, link it against the
          # nixpkgs AWS-LC (found through pkg-config) instead of its vendored copy.
          nativeBuildInputs = [
            pkgs.installShellFiles
            pkgs.pkg-config
          ];
          buildInputs = [ pkgs.aws-lc ];
          postInstall = ''
            cargo run --offline --locked -q -p xtask -- dist dist
            installManPage dist/man/man1/*.1
            installShellCompletion --cmd nalufx \
              --bash dist/completions/nalufx.bash \
              --zsh dist/completions/_nalufx \
              --fish dist/completions/nalufx.fish
          '';
          meta = {
            description = "Cash-flow forecasts and constrained, deterministic allocations";
            homepage = "https://sebastienrousseau.com/nalufx/";
            license = with pkgs.lib.licenses; [
              mit
              asl20
            ];
            mainProgram = "nalufx";
          };
        };
        default = nalufx;
      });
    };
}
