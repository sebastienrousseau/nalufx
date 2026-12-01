// SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
// SPDX-License-Identifier: MIT OR Apache-2.0

//! A walk-forward backtest of every method: a 250-day lookback,
//! rebalancing every 21 days, 10 basis points per trade.
//!
//! Offline, on the synthetic returns in `nalufx-cli/data`:
//! `cargo run -p nalufx-engine --example backtest`.

use nalufx_engine::allocate::{by_name, Constraints, METHODS};
use nalufx_engine::backtest::{run, BacktestConfig};
use nalufx_engine::covariance::CovarianceEstimator;
use ndarray::Array2;

const RETURNS: &str = include_str!("../../nalufx-cli/data/sample-returns.csv");

fn main() -> Result<(), nalufx_engine::AllocationError> {
    let mut lines = RETURNS.lines();
    let assets: Vec<String> =
        lines.next().unwrap_or_default().split(',').map(str::to_string).collect();
    let values: Vec<f64> = lines
        .flat_map(|l| l.split(',').map(|v| v.trim().parse::<f64>().expect("a number")))
        .collect();
    let returns = Array2::from_shape_vec((values.len() / assets.len(), assets.len()), values)
        .expect("whole rows");
    let config = BacktestConfig {
        lookback: 250,
        rebalance_every: 21,
        cost_bps: 10.0,
        periods_per_year: 252.0,
    };
    println!(
        "{:<14} {:>9} {:>11} {:>7} {:>9}",
        "method", "return/yr", "volatility", "Sharpe", "drawdown"
    );
    for name in METHODS {
        let method = by_name(name, None)?;
        let r = run(
            method.as_ref(),
            &assets,
            &returns,
            Constraints::default(),
            CovarianceEstimator::LedoitWolf,
            config,
        )?;
        println!(
            "{name:<14} {:>8.2}% {:>10.2}% {:>7.2} {:>8.2}%",
            r.annualised_return * 100.0,
            r.annualised_volatility * 100.0,
            r.sharpe,
            r.max_drawdown * 100.0
        );
    }
    Ok(())
}
