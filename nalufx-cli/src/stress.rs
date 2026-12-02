// SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
// SPDX-License-Identifier: MIT OR Apache-2.0

//! `nalufx stress`: a TOML plan of liquidity buckets and scenarios, run
//! by the engine, shown as tables or JSON.

use crate::cli::StressArgs;
use crate::commands::{check_allocation, constraints, estimator, json, kebab, table};
use crate::error::CliError;
use crate::input;
use comfy_table::{Cell, CellAlignment};
use nalufx_engine::allocate::{by_name, AllocationInput};
use nalufx_engine::stress::{run, Exposure, StressPlan, StressReport};
use std::path::Path;

/// `nalufx stress`.
pub(crate) async fn stress(args: &StressArgs) -> Result<String, CliError> {
    check_allocation(args.method, args.risk_aversion, &args.bounds, args.source.assets.len())?;
    let plan = read_plan(&args.scenarios)?;
    let (assets, returns) = input::returns(&args.source).await?;
    let input = AllocationInput {
        assets,
        returns,
        constraints: constraints(&args.bounds),
        estimator: estimator(args.bounds.estimator),
    };
    let allocator = by_name(args.method.engine_name(), args.risk_aversion)?;
    let report = run(allocator.as_ref(), &input, &plan)?;
    Ok(if args.json { json(&report)? } else { tables(&report) })
}

/// Reads and parses a plan; unknown keys are errors, so a typo is not
/// silently a scenario without its stress.
pub(crate) fn read_plan(path: &Path) -> Result<StressPlan, CliError> {
    let text = std::fs::read_to_string(path).map_err(|e| {
        CliError::input(
            format!("cannot read {}: {e}", path.display()),
            "pass --scenarios PATH to a TOML plan",
        )
    })?;
    toml::from_str(&text).map_err(|e| {
        CliError::input(
            format!("{} is not a stress plan: {}", path.display(), e.message()),
            "see nalufx-cli/data/sample-scenarios.toml for the layout",
        )
    })
}

/// The risk table, then the weights table, then the assumptions.
fn tables(r: &StressReport) -> String {
    format!(
        "{}\n{}\n{} allocation; expected drawdown over {} days of a driftless random walk with \
         each portfolio's volatility, an approximation for comparing scenarios; past data only.",
        risk_table(r),
        weights_table(r),
        kebab(&r.method),
        r.horizon_days
    )
}

fn risk_table(r: &StressReport) -> String {
    let drawdown = format!("Drawdown {}d", r.horizon_days);
    let mut t =
        table(&["Scenario", "Portfolio", "Volatility/yr", &drawdown, "Liquid", "Shortfall"]);
    let _ = t.add_row(risk_row("none", "held", &r.baseline));
    for s in &r.scenarios {
        let _ = t.add_row(risk_row(&s.scenario.name, "held", &s.held));
        match (&s.rebalanced, &s.rebalance_error) {
            (Some(e), _) => {
                let _ = t.add_row(risk_row("", "rebalanced", e));
            },
            (None, error) => {
                let why = error.as_deref().unwrap_or("no weights meet the constraints");
                let _ =
                    t.add_row(vec![Cell::new(""), Cell::new(format!("cannot rebalance: {why}"))]);
            },
        }
    }
    t.to_string()
}

fn risk_row(scenario: &str, portfolio: &str, e: &Exposure) -> Vec<Cell> {
    let pct = |v: f64| Cell::new(format!("{:.2}%", v * 100.0)).set_alignment(CellAlignment::Right);
    let maybe = |v: Option<f64>| v.map_or_else(|| Cell::new("-"), pct);
    vec![
        Cell::new(scenario),
        Cell::new(portfolio),
        pct(e.annualised_volatility),
        pct(e.expected_drawdown),
        maybe(e.liquid),
        maybe(e.shortfall),
    ]
}

/// Today's weights and each scenario's rebalanced weights, one row per asset.
fn weights_table(r: &StressReport) -> String {
    let mut header = vec!["Asset".to_string(), "Today".to_string()];
    header.extend(r.scenarios.iter().map(|s| s.scenario.name.clone()));
    let mut t = table(&header.iter().map(String::as_str).collect::<Vec<_>>());
    for (i, asset) in r.assets.iter().enumerate() {
        let pct =
            |v: f64| Cell::new(format!("{:.2}%", v * 100.0)).set_alignment(CellAlignment::Right);
        let mut row = vec![Cell::new(asset), pct(r.baseline.weights[i])];
        row.extend(
            r.scenarios.iter().map(|s| {
                s.rebalanced.as_ref().map_or_else(|| Cell::new("-"), |e| pct(e.weights[i]))
            }),
        );
        let _ = t.add_row(row);
    }
    t.to_string()
}
