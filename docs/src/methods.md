# Methods

Every method works on a returns matrix: one row per period, one column
per asset. Every allocation is long-only, sums to 1, and honours a cap
(`--max-weight`) and a floor (`--min-weight`) on each asset. Each result
records the method, its parameters and the solver's diagnostics.

In the formulas, `w` is the vector of weights, `S` the covariance matrix
and `mu` the vector of mean returns.

## Covariance

| Estimator | What it computes |
| --- | --- |
| `ledoit-wolf` (default) | The sample covariance shrunk towards `m I`, where `m` is the average variance, by the intensity that minimises the expected squared error (Ledoit and Wolf, 2004). Stable when there are few periods per asset. |
| `sample` | The unbiased sample covariance, normalised by `T - 1`. |

## Allocation

| Method | What it computes |
| --- | --- |
| `equal-weight` | `w_i = 1 / n`. Ignores the data; the baseline every other method must beat. |
| `min-variance` (default) | Minimise `w' S w`, subject to the budget and the bounds. A quadratic programme solved with clarabel. Ignores expected returns. |
| `mean-variance` | Maximise `mu' w - (lambda / 2) w' S w`, subject to the budget and the bounds, with risk aversion `lambda` (`--risk-aversion`, default 10). Sensitive to noise in `mu`: out of sample it often trails equal weight. |
| `risk-parity` | Equal risk contribution: `w_i (S w)_i` is the same for every asset. Solved by Newton's method on `min 0.5 y' S y - (1/n) sum(ln y_i)`, then `w = y / sum(y)` (Spinu, 2013). |
| `hrp` | Hierarchical risk parity (López de Prado, 2016): cluster the assets by single linkage on correlation distance `sqrt((1 - rho) / 2)`, reorder, then split the order in half recursively, giving each half a share inversely proportional to its variance. Inverts no matrix. |

Risk parity and HRP have no native form for bounds, so weights that break
one are projected onto the bounds afterwards, and the diagnostics say so.

## Forecasting

| Command | Model |
| --- | --- |
| `nalufx forecast` | AutoETS: the best non-seasonal exponential smoothing model by AICc. Multiplicative-trend models are left out, so the search is deterministic. |
| `nalufx forecast --seasonal P` | MSTL: the series is decomposed into one or more seasonal cycles of length `P` and a trend, which AutoETS forecasts. Needs at least two full cycles of history. |

Every forecast has a 95% prediction interval. A series that varies by no
more than a millionth of its level is answered directly: its mean, with
its observed range as the interval.

## Backtesting

`nalufx backtest` runs a walk-forward test: at each rebalance a method
sees only the trailing lookback periods, the weights drift with returns
between rebalances, and each rebalance pays its turnover times the cost.
It reports the compound annual growth rate, annualised volatility, the
Sharpe ratio (zero risk-free rate), the maximum drawdown and the annual
turnover.

## Model reports

`nalufx backtest --report DIR` also writes `model-report.md` and
`model-report.json`: every method's walk-forward results with its
Sharpe ratio, return and volatility against equal weight's. Given a
cash-flow file (`--cash`, with `--cash-column` and `--seasonal`), it
adds the forecast's out-of-sample error: from half-way through the
series, at every `--horizon` days, the forecast is fitted on the days
up to then alone and compared with the next `--horizon` days. The error
is reported as the mean absolute error and as MASE, the absolute error
over the in-sample error of the seasonal naive forecast (the last cycle
repeated), next to the same figures for that naive forecast itself; and
as the share of actual values inside the 95% interval.

```shell
nalufx backtest --file nalufx-cli/data/sample-returns.csv --max-weight 0.4 \
  --report out/ --cash nalufx-cli/data/sample-cash.csv --seasonal 5
```

Every release attaches this report on the synthetic sample data as
`nalufx-model-report.md` and `.json`, computed by the released Linux
binary; its title says the data is synthetic.

## Reference checks

Each allocator is compared with an independent implementation in
`nalufx-engine/tests/reference.rs`: an exact solution of the quadratic
programmes by enumerating the active bounds, cyclical coordinate
descent for risk parity, and López de Prado's published HRP procedure
on scipy's clustering. Minimum variance and mean-variance agree with
the exact optimum to within 1e-6 per weight; the others to rounding.

## Stress scenarios and liquidity buckets

`nalufx stress --scenarios plan.toml` reads a plan of liquidity buckets
and scenarios ([sample](https://github.com/sebastienrousseau/nalufx/blob/main/nalufx-cli/data/sample-scenarios.toml)).

- A **bucket** gives its assets the days they take to turn into cash,
  and may set the least share of the portfolio it must hold. Every
  asset is in exactly one bucket. The minimums are constraints:
  minimum variance and mean-variance solve them in their own quadratic
  programme; the other methods move to the nearest weights that meet
  them.
- A **scenario** combines any of: `volatility`, a multiplier on every
  volatility; `correlation`, the value every pair's correlation is set
  to (between `-1/(n-1)` and 1, exclusive); `frozen`, assets that can
  be neither sold nor bought; and `outflow`, a `share` of the portfolio
  to pay out within `days`.

Each scenario is answered twice: for the portfolio held today (the
method's allocation without stress) and for the one the method would
rebalance to under the scenario, with frozen assets at 0. For each it
reports the annualised volatility, the expected drawdown over
`horizon_days` (21 by default), and, given an outflow, the share that is
liquid within its days (frozen assets excluded) and the shortfall. A
rebalance no weights can meet, such as a bucket minimum when every
asset in the bucket is frozen, is reported instead of failing the plan.

The expected drawdown is that of a driftless random walk with the
portfolio's daily volatility `σ` over `T` days, `sqrt(π/2)·σ·sqrt(T)`
(Magdon-Ismail, Atiya, Pratap and Abu-Mostafa, 2004). It ignores the
mean return and fat tails: use it to compare scenarios, not to predict
a loss.

