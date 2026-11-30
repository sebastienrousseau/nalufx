// SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Allocates across five assets with every method, no asset over 40%.
//!
//! Offline, on the synthetic returns in `nalufx-cli/data`:
//! `cargo run -p nalufx-engine --example allocate`.

use nalufx_engine::allocate::{by_name, AllocationInput, Constraints, METHODS};
use nalufx_engine::covariance::CovarianceEstimator;
use ndarray::Array2;

/// The sample file: a header naming the assets, then one row per day.
const RETURNS: &str = include_str!("../../nalufx-cli/data/sample-returns.csv");

/// The asset names and the returns matrix from a CSV of plain numbers.
fn parse(csv: &str) -> (Vec<String>, Array2<f64>) {
    let mut lines = csv.lines();
    let assets: Vec<String> =
        lines.next().unwrap_or_default().split(',').map(str::to_string).collect();
    let rows: Vec<f64> = lines
        .flat_map(|line| line.split(',').map(|v| v.trim().parse::<f64>().expect("a number")))
        .collect();
    let n = assets.len();
    let returns = Array2::from_shape_vec((rows.len() / n, n), rows).expect("whole rows");
    (assets, returns)
}

fn main() -> Result<(), nalufx_engine::AllocationError> {
    let (assets, returns) = parse(RETURNS);
    let input = AllocationInput {
        assets: assets.clone(),
        returns,
        constraints: Constraints { max_weight: 0.4, min_weight: 0.0 },
        estimator: CovarianceEstimator::LedoitWolf,
    };
    println!("{:<14} {}", "method", assets.join("    "));
    for name in METHODS {
        let allocation = by_name(name, None)?.allocate(&input)?;
        let weights: Vec<String> =
            allocation.weights.iter().map(|w| format!("{:6.2}%", w * 100.0)).collect();
        println!("{name:<14} {}", weights.join(" "));
    }
    Ok(())
}
