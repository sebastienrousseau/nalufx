// SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
// SPDX-License-Identifier: MIT OR Apache-2.0

//! `nalufx stress`, end to end, on the sample returns and plan.

use std::path::Path;
use std::process::{Command, Output};

fn data(file: &str) -> String {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("data").join(file).to_string_lossy().into_owned()
}

fn nalufx(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_nalufx"))
        .args(args)
        .current_dir(dir)
        .env("HOME", dir)
        .env("XDG_CONFIG_HOME", dir)
        .env("APPDATA", dir)
        .env_remove("NALUFX_CONFIG")
        .output()
        .expect("nalufx runs")
}

fn stress(dir: &Path, plan: &str, extra: &[&str]) -> Output {
    let returns = data("sample-returns.csv");
    let mut args = vec!["stress", "--file", &returns, "--scenarios", plan, "--max-weight", "0.4"];
    args.extend_from_slice(extra);
    nalufx(dir, &args)
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn the_sample_plan_prints_risk_and_weights_tables() {
    let dir = tempfile::tempdir().unwrap();
    let o = stress(dir.path(), &data("sample-scenarios.toml"), &[]);
    assert!(o.status.success(), "{}", text(&o.stderr));
    let out = text(&o.stdout);
    for name in ["redemptions", "volatility doubled", "correlations at 0.9", "credit frozen"] {
        assert!(out.contains(name), "{name}: {out}");
    }
    assert!(out.contains("Drawdown 21d") && out.contains("rebalanced"), "{out}");
    assert!(out.contains("past data only"), "{out}");
}

#[test]
fn json_carries_every_scenario_with_both_portfolios() {
    let dir = tempfile::tempdir().unwrap();
    let o = stress(dir.path(), &data("sample-scenarios.toml"), &["--method", "hrp", "--json"]);
    assert!(o.status.success(), "{}", text(&o.stderr));
    let r: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(r["method"], "hrp");
    let scenarios = r["scenarios"].as_array().unwrap();
    assert_eq!(scenarios.len(), 4);
    let frozen = &scenarios[3];
    assert_eq!(frozen["rebalanced"]["weights"][1], 0.0, "CREDIT is frozen");
    assert!(frozen["held"]["liquid"].as_f64().unwrap() < 1.0);
    assert!(r["baseline"]["weights"][0].as_f64().unwrap() >= 0.1 - 1e-7, "operating minimum");
}

#[test]
fn a_typo_in_the_plan_is_an_input_error_naming_it() {
    let dir = tempfile::tempdir().unwrap();
    let plan = dir.path().join("plan.toml");
    std::fs::write(&plan, "[[scenarios]]\nname = \"x\"\nvolatilty = 2.0\n").unwrap();
    let o = stress(dir.path(), plan.to_str().unwrap(), &[]);
    assert_eq!(o.status.code(), Some(3), "{}", text(&o.stderr));
    assert!(text(&o.stderr).contains("volatilty"), "{}", text(&o.stderr));
}

#[test]
fn a_missing_plan_or_an_impossible_one_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let o = stress(dir.path(), "no-such-plan.toml", &[]);
    assert_eq!(o.status.code(), Some(3));
    assert!(text(&o.stderr).contains("cannot read"));
    // An operating minimum of 50% on BOND alone, capped at 40%.
    let plan = dir.path().join("plan.toml");
    std::fs::write(
        &plan,
        "scenarios = []\n[[buckets]]\nname = \"operating\"\ndays = 1\nmin_weight = 0.5\nassets = [\"BOND\"]\n\
         [[buckets]]\nname = \"rest\"\ndays = 30\nassets = [\"CREDIT\", \"EQUITY\", \"SMALL\", \"GOLD\"]\n",
    )
    .unwrap();
    let o = stress(dir.path(), plan.to_str().unwrap(), &[]);
    assert_eq!(o.status.code(), Some(4), "{}", text(&o.stderr));
}
