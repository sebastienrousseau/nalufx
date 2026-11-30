# 1. A pure engine crate

- Status: Accepted
- Date: 2026-11-27
- Release: v0.0.6

## Context

Until v0.0.5 the forecasting and allocation code sat in `nalufx-core`
beside price fetching, CSV input and report generation. Some results
depended on random stubs, and a figure could not be traced back to its
inputs. Users act on these figures, so each one must be reproducible
from its inputs alone, and anything that cannot be computed must say so.

## Decision

The maths lives in its own crate, `nalufx-engine`, with no I/O, no async
runtime and no unseeded randomness: forecasts, covariance estimation,
allocation behind one `Allocator` trait, backtesting, screening and
clustering. Every other crate calls it. Anything it cannot compute is an
`AllocationError`, never a substitute value.

## Consequences

- The same input gives the same output, bit for bit, which the audit
  log relies on to replay a call; property tests check it.
- The engine can be fuzzed and tested without a network or a runtime,
  and is the natural first crate to publish (see ADR 0005).
- Callers do the I/O: `nalufx-core`, `nalufx-api` and `nalufx-cli` read
  prices and files and pass plain data in.
