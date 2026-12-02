// SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
// SPDX-License-Identifier: MIT OR Apache-2.0

//! `nalufx backtest`: walk-forward backtests, as a table, JSON or a model
//! report.

use crate::cli::BacktestArgs;
use crate::commands::{check_bounds, constraints, estimator, json, kebab, table};
use crate::error::CliError;
use crate::input;
use crate::model_report;
use comfy_table::{Cell, CellAlignment};
use nalufx_engine::allocate::by_name;
use nalufx_engine::backtest::{BacktestConfig, BacktestReport, run};

/// `nalufx backtest`.
pub(crate) async fn backtest(args: &BacktestArgs) -> Result<String, CliError> {
    check_bounds(&args.bounds, args.source.assets.len())?;
    let (assets, returns) = input::returns(&args.source).await?;
    let reports = backtests(args, &assets, &returns)?;
    let note = match &args.report.dir {
        Some(dir) => {
            let setup = (constraints(&args.bounds), estimator(args.bounds.estimator));
            model_report::write_for_backtest(args, (&assets, &returns), setup, &reports, dir)?
        },
        None => String::new(),
    };
    Ok(if args.json { json(&reports)? } else { backtest_table(&reports) + &note })
}

/// One walk-forward backtest per method asked for.
fn backtests(
    args: &BacktestArgs,
    assets: &[String],
    returns: &ndarray::Array2<f64>,
) -> Result<Vec<BacktestReport>, CliError> {
    let config = BacktestConfig {
        lookback: usize::from(args.lookback),
        rebalance_every: usize::from(args.rebalance),
        cost_bps: args.cost_bps,
        periods_per_year: 252.0,
    };
    let (c, e) = (constraints(&args.bounds), estimator(args.bounds.estimator));
    args.method
        .methods()
        .into_iter()
        .map(|method| {
            let allocator = by_name(method.engine_name(), None)?;
            Ok(run(allocator.as_ref(), assets, returns, c, e, config)?)
        })
        .collect()
}

/// Backtest reports side by side.
fn backtest_table(reports: &[BacktestReport]) -> String {
    let mut t =
        table(&["Method", "Return/yr", "Volatility/yr", "Sharpe", "Max drawdown", "Turnover/yr"]);
    for r in reports {
        let pct =
            |v: f64| Cell::new(format!("{:.2}%", v * 100.0)).set_alignment(CellAlignment::Right);
        let num = |v: f64| Cell::new(format!("{v:.2}")).set_alignment(CellAlignment::Right);
        let _ = t.add_row(vec![
            Cell::new(kebab(&r.method)),
            pct(r.annualised_return),
            pct(r.annualised_volatility),
            num(r.sharpe),
            pct(r.max_drawdown),
            num(r.annual_turnover),
        ]);
    }
    let c = reports.first().map(|r| r.config);
    let summary = c.map_or_else(String::new, |c| {
        format!("\n{} days after a {}-day lookback, rebalancing every {} days, {} bps per trade; past results only.", reports[0].periods, c.lookback, c.rebalance_every, c.cost_bps)
    });
    format!("{t}{summary}")
}
