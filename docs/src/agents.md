# Agents (MCP)

`nalufx mcp` is a [Model Context Protocol](https://modelcontextprotocol.io)
server on standard input and output. An agent's MCP client starts it as
a program; for example, in Claude Code:

```shell
claude mcp add nalufx -- nalufx mcp
```

or in any client's JSON configuration:

```json
{ "mcpServers": { "nalufx": { "command": "nalufx", "args": ["mcp"] } } }
```

## Tools

| Tool | Takes | Returns |
| --- | --- | --- |
| `allocate` | `data` (asset names and returns) and an optional `setup` (method, risk aversion, bounds, estimator) | The weights, the method's parameters and the solver's diagnostics |
| `forecast` | `history`, optional `days` (1 to 366) and `seasonal` cycle lengths | The point forecast with its 95% interval |
| `backtest` | `data`, optional `methods`, `lookback`, `rebalance`, `cost_bps` and `setup` | One walk-forward report per method |
| `stress` | `data`, `setup` and a `plan` of buckets and scenarios, as in [Methods](methods.md#stress-scenarios-and-liquidity-buckets) | Each scenario for the held and the rebalanced portfolio |
| `explain` | a `topic`: a method, `forecast`, `backtest` or `stress` | What it does, what its figures mean and where it falls short |

Every tool is read-only and declares JSON Schemas for its input and its
output, and every result is structured content that validates against
the output schema. Every number comes from the same engine as the
command line: `allocate` over MCP and `nalufx allocate` give the same
weights for the same input.

## Limits

- Data travels inline in the call; the server never reads a path it is
  given, so an agent cannot point it at a file.
- One call may send at most 500 assets, 10,000 periods or series
  values, and 50 scenarios.
- Unusable input (a ragged returns matrix, bounds no weights can meet,
  an unknown asset in a plan, a misspelt argument) is a tool error that
  says what is wrong, so the calling model can correct it.
- The server writes nothing but MCP messages to standard output, and
  stops when its input closes.

## Validation

CI runs [passmcp](https://github.com/sebastienrousseau/passmcp) 0.0.10
against `nalufx mcp` on every change (`MCP (passmcp)`), and fails on any
failed finding. It scores the server 99 of 100. Its one remaining
advisory is the size of the tool catalogue, about 3,700 tokens; the
schemas are already compacted (no per-value enum prose or format
annotations, no descriptions in output schemas), and the `stress` tool's
plan is a structure an agent needs described to call correctly.
