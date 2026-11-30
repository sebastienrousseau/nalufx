# 4. Configuration layering

- Status: Accepted
- Date: 2026-11-28
- Release: v0.0.13

## Context

The server was configured only by environment variables, which suits a
container but not a person running `nalufx serve`, and gave no way to see
which value was in effect or where it came from. Secrets must not end up
in a file that gets committed or shared.

## Decision

Settings come from three layers, each overriding the one before: a
`nalufx.toml` file (`--config PATH`, `NALUFX_CONFIG`, or
`~/.config/nalufx/nalufx.toml` for the CLI), then environment variables,
then command-line flags. Unknown keys and wrong types in the file are
refused, naming the key. Provider API keys are read from the environment
only, never from the file. `nalufx config check` shows each setting,
where it came from, and keys only as ids.

## Consequences

- One file can describe a deployment, and the environment can still
  override any setting at run time.
- A blank environment variable no longer hides the file's value
  (fixed in v0.0.13).
- The server refuses an AI tool's name as its provider when it reads the
  configuration (ADR 0006).
