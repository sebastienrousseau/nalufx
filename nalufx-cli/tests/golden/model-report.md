# NaluFX model report on synthetic sample data

Computed by nalufx VERSION. Past results on the data described; research and analysis only, not investment advice.

## Data

- Returns: `sample-returns.csv`, 500 days of BOND, CREDIT, EQUITY, SMALL, GOLD.
- Cash flows: `sample-cash.csv`, column `net_cash_flow`, 120 days.

## Allocation methods, walk-forward

Each method is re-estimated every 21 days from the previous 120 days alone, over 380 days, paying 10 basis points on the value traded. Weights are long-only, between 0.00% and 40.00%; covariances are Ledoit-Wolf shrinkage estimates.

| Method | Return/yr | Volatility/yr | Sharpe | Max drawdown | Turnover/yr | Sharpe vs equal weight |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| equal-weight | 13.99% | 8.85% | 1.52 | 4.93% | 1.03 | +0.00 |
| min-variance | 11.19% | 4.05% | 2.64 | 1.89% | 1.08 | +1.12 |
| mean-variance | 15.94% | 10.27% | 1.49 | 9.31% | 6.02 | -0.03 |
| risk-parity | 11.84% | 5.18% | 2.19 | 2.53% | 1.05 | +0.66 |
| hrp | 11.93% | 5.52% | 2.07 | 2.63% | 1.08 | +0.54 |

## Cash-flow forecast, out of sample

At day 60 and every 5 days after, the forecast is fitted on the days up to then alone and forecasts the next 5 days: 12 origins, 60 forecasts compared with what happened. MASE divides each absolute error by the in-sample error of the naive forecast in the second row, on the same history; under 1 is better than that forecast was in sample.

| Forecast | MAE | MASE | 95% interval coverage |
| --- | ---: | ---: | ---: |
| MSTL, cycles of 5 days | 7.36 | 0.710 | 90.00% |
| Seasonal naive (the last 5 days repeated) | 10.41 | 1.006 | n/a |
