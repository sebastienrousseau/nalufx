# The HTTP API

`nalufx-api` (or `nalufx serve`) serves the engine over HTTP. Its contract
is an OpenAPI 3.1 document, served at `/openapi.json` and kept in the
repository as `nalufx-api/openapi.json`.

| Route | Key | What it does |
| --- | --- | --- |
| `POST /v1/forecast` | yes | A forecast with its 95% interval |
| `POST /v1/allocate` | yes | An allocation with its diagnostics |
| `POST /v1/report` | yes | A narrative report about an allocation, from the configured API provider |
| `GET /metrics` | yes | Prometheus metrics |
| `GET /healthz`, `GET /readyz` | no | Liveness and readiness |
| `GET /`, `GET /openapi.json` | no | The index and the contract |

Send the key as `Authorization: Bearer <key>`:

```sh
curl -s localhost:8080/v1/allocate \
  -H "Authorization: Bearer $KEY" -H 'Content-Type: application/json' \
  -d '{"assets": ["BOND", "EQUITY"], "returns": [[0.001, 0.004], [0.002, -0.003], [0.000, 0.006]], "method": "min_variance"}'
```

Every error is `application/problem+json` with a `request_id`: `400`
for unusable input, `401` without a valid key, `408` past the timeout,
`413` over 1 MiB, `422` when the maths has no answer, `429` over a key's
rate (with `Retry-After`), and `502`, `503` or `504` when the language
model fails. Requests are limited to 500 assets, 10,000 points, a
366-day horizon and 4 seasonal periods.

The server speaks plain HTTP on loopback by default. Put a TLS-terminating
proxy in front of it before exposing it: see [Operations](operations.md).
