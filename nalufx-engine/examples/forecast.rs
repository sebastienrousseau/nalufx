// SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Forecasts a week of daily net cash flows with a 95% interval, with
//! and without the 5-day cycle the series has.
//!
//! Offline, on the synthetic cash flows in `nalufx-cli/data`:
//! `cargo run -p nalufx-engine --example forecast`.

use nalufx_engine::forecast::{IntervalForecast, forecast_seasonal, forecast_time_series};

/// The sample file: `day,net_cash_flow`, one row per day.
const CASH: &str = include_str!("../../nalufx-cli/data/sample-cash.csv");

fn print(title: &str, f: &IntervalForecast) {
    println!("{title}");
    for day in 0..f.point.len() {
        println!(
            "  day {}: {:8.2}  (95%: {:8.2} to {:8.2})",
            day + 1,
            f.point[day],
            f.lower[day],
            f.upper[day]
        );
    }
}

fn main() -> Result<(), nalufx_engine::AllocationError> {
    let history: Vec<f64> = CASH
        .lines()
        .skip(1)
        .filter_map(|line| line.split(',').nth(1))
        .map(|v| v.trim().parse().expect("a number"))
        .collect();
    print("AutoETS, no cycle:", &forecast_time_series(&history, 5)?);
    print("MSTL with a 5-day cycle:", &forecast_seasonal(&history, &[5], 5)?);
    Ok(())
}
