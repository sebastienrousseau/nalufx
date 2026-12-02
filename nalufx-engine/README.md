<!-- SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau -->
<!-- SPDX-License-Identifier: MIT OR Apache-2.0 -->

# nalufx-engine

The deterministic maths behind [NaluFX](https://github.com/sebastienrousseau/nalufx):
cash-flow forecasts with prediction intervals, covariance estimation,
constrained allocation across assets, walk-forward backtests, stress
scenarios with liquidity buckets, and out-of-sample forecast checks.

The engine does no I/O and has no async runtime. The same input always
gives the same output, bit for bit, and anything that cannot be computed
is an `AllocationError`, never a substitute value.

```toml
[dependencies]
nalufx-engine = "0.0.23"
```

```rust
use nalufx_engine::allocate::{by_name, AllocationInput, Constraints};
use nalufx_engine::covariance::CovarianceEstimator;
use ndarray::array;

let input = AllocationInput {
    assets: vec!["BONDS".into(), "STOCKS".into()],
    returns: array![[0.001, 0.012], [0.002, -0.010], [-0.001, 0.015], [0.001, -0.004], [0.000, 0.008]],
    constraints: Constraints::default(),
    estimator: CovarianceEstimator::LedoitWolf,
};
let allocation = by_name("min_variance", None)?.allocate(&input)?;
assert!(allocation.weights[0] > allocation.weights[1]); // bonds are calmer
# Ok::<(), nalufx_engine::AllocationError>(())
```

## What is in it

| Module | What it does |
| --- | --- |
| `allocate` | Equal weight, minimum variance and mean-variance (exact quadratic programmes), risk parity and HRP, under per-asset bounds and group minimums |
| `covariance` | Sample and Ledoit-Wolf covariance |
| `forecast` | AutoETS and MSTL forecasts with 95% prediction intervals |
| `backtest` | Walk-forward backtests net of trading costs |
| `stress` | Stress scenarios and liquidity buckets |
| `evaluate` | Out-of-sample forecast error (MASE) against a naive benchmark |

Every allocator is checked against an independent implementation, and
every release attaches a model report on synthetic data; see the
[NaluFX repository](https://github.com/sebastienrousseau/nalufx).

## Stability

Before 0.1.0, a minor or patch version may change the API; each
change is listed in the
[CHANGELOG](https://github.com/sebastienrousseau/nalufx/blob/main/CHANGELOG.md),
and a change to computed output is listed as one. CI runs
`cargo-semver-checks` against the last published version.

Research and analysis only; not investment advice.

## Licence

MIT OR Apache-2.0, at your option.
