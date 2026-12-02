# Quick start

Install the command line from the repository (pre-built archives are on
the [releases page](https://github.com/sebastienrousseau/nalufx/releases)):

```sh
cargo install --git https://github.com/sebastienrousseau/nalufx --tag v0.0.20 nalufx-cli
```

Then, from a checkout of the repository, allocate across the five assets
in the sample returns file, with no asset over 40%:

```sh
nalufx allocate --file nalufx-cli/data/sample-returns.csv --method risk-parity --max-weight 0.4
```

```text
risk-parity allocation
┌────────┬────────┐
│ Asset  ┆ Weight │
╞════════╪════════╡
│ BOND   ┆ 40.00% │
│ CREDIT ┆ 23.37% │
│ EQUITY ┆ 10.29% │
│ SMALL  ┆  8.15% │
│ GOLD   ┆ 18.19% │
└────────┴────────┘
solver converged in 7 iterations, covariance condition number 66.1, shrinkage 0.010; projected onto the bounds
```

Compare every method on the same data, net of trading costs:

```sh
nalufx backtest --file nalufx-cli/data/sample-returns.csv
```

Forecast a cash-flow series with a five-day cycle, with a 95% interval:

```sh
nalufx forecast --file nalufx-cli/data/sample-cash.csv --column net_cash_flow --seasonal 5
```

Add `--json` to any command for output a script can read, and `--help`
for every option. `nalufx methods` lists the allocation methods; the
next chapter says what each one computes.
