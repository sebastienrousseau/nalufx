# Configuration

Settings come from three layers, each overriding the one before
([ADR 0004](https://github.com/sebastienrousseau/nalufx/blob/main/docs/adr/0004-configuration-layering.md)):

1. a `nalufx.toml` file: `--config PATH`, or `NALUFX_CONFIG`, or for the
   command line `~/.config/nalufx/nalufx.toml` (`%APPDATA%\nalufx` on
   Windows);
2. environment variables (`NALUFX_*`);
3. command-line flags.

Unknown keys and wrong types in the file are refused, naming the key.
Provider API keys are read only from the environment, never from the
file.

`nalufx config check` shows every setting the server would run with and
where each came from, with API keys shown only as ids:

```sh
nalufx config check --config nalufx.toml
```

Every server setting, its environment variable and its default are listed
in the `nalufx_api::config` documentation (`cargo doc --open -p nalufx-api`).
The ones most deployments set:

| Variable | Default | Meaning |
| --- | --- | --- |
| `NALUFX_API_KEY_SHA256` | (required) | The accepted API keys, as hashes: `sha256:<hex>`, `sha512:<hex>`, or bare hex for SHA-256 |
| `NALUFX_ADDR` | `127.0.0.1:8080` | The listen address |
| `NALUFX_LLM_PROVIDER`, `NALUFX_LLM_MODEL` | unset | The provider and model for `/v1/report` |
| `NALUFX_RATE_PER_MINUTE` | `600` | Requests per key per minute |
| `NALUFX_AUDIT_LOG` | unset | A file to append one JSON line to per allocation and report |
