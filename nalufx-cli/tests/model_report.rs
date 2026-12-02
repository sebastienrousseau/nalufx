// SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
// SPDX-License-Identifier: MIT OR Apache-2.0

//! `nalufx backtest --report`: the model report on the sample data, as
//! the release attaches it, checked against a golden copy.

use nalufx_cli::model_report::{DataSet, ForecastSection, ModelReport};
use nalufx_engine::allocate::Constraints;
use nalufx_engine::backtest::{BacktestConfig, BacktestReport};
use nalufx_engine::covariance::CovarianceEstimator;
use nalufx_engine::evaluate::{EvaluationPlan, ForecastError, ForecastEvaluation};
use std::path::{Path, PathBuf};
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

/// The arguments release.yml uses, writing into `out`.
fn release_report(dir: &Path, out: &Path) -> Output {
    let (returns, cash) = (data("sample-returns.csv"), data("sample-cash.csv"));
    nalufx(
        dir,
        &[
            "backtest",
            "--file",
            &returns,
            "--max-weight",
            "0.4",
            "--report",
            out.to_str().expect("a UTF-8 path"),
            "--report-title",
            "NaluFX model report on synthetic sample data",
            "--cash",
            &cash,
            "--cash-column",
            "net_cash_flow",
            "--seasonal",
            "5",
        ],
    )
}

fn golden() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/model-report.md")
}

/// The report, with the version (which changes every release) replaced.
fn normalised(markdown: &str) -> String {
    markdown.replace(&format!("nalufx {}.", env!("CARGO_PKG_VERSION")), "nalufx VERSION.")
}

/// A change to any figure fails here; after reviewing it, run with
/// `UPDATE_GOLDEN=1` to record the new report.
#[test]
fn the_sample_data_report_matches_its_golden_copy() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("report");
    let o = release_report(dir.path(), &out);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(String::from_utf8_lossy(&o.stdout).contains("Model report written to"));
    let actual = normalised(&std::fs::read_to_string(out.join("model-report.md")).unwrap());
    if std::env::var("UPDATE_GOLDEN").is_ok() {
        std::fs::write(golden(), &actual).unwrap();
    }
    let expected = std::fs::read_to_string(golden()).unwrap().replace("\r\n", "\n");
    assert_eq!(actual, expected, "the model report changed; review, then UPDATE_GOLDEN=1");
}

#[test]
fn the_json_report_carries_the_same_evidence() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("report");
    assert!(release_report(dir.path(), &out).status.success());
    let text = std::fs::read_to_string(out.join("model-report.json")).unwrap();
    let r: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(r["nalufx_version"], env!("CARGO_PKG_VERSION"));
    assert!(r["title"].as_str().unwrap().contains("synthetic"));
    assert!(r["disclaimer"].as_str().unwrap().contains("not investment advice"));
    let methods = r["methods"].as_array().unwrap();
    assert_eq!(methods.len(), 5);
    assert_eq!(methods[0]["method"], "equal_weight");
    assert_eq!(methods[0]["sharpe_vs_equal_weight"], 0.0);
    assert_eq!(r["constraints"]["max_weight"], 0.4);
    let e = &r["forecast"]["evaluation"];
    assert_eq!((e["origins"].as_u64(), e["forecasts"].as_u64()), (Some(12), Some(60)));
    assert!(e["model"]["mase"].as_f64().unwrap() < e["naive"]["mase"].as_f64().unwrap());
    assert_eq!(e["naive"]["coverage"], serde_json::Value::Null);
}

#[test]
fn without_cash_flows_the_report_has_no_forecast_section() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("r");
    let returns = data("sample-returns.csv");
    let o = nalufx(
        dir.path(),
        &["backtest", "--file", &returns, "--method", "hrp", "--report", out.to_str().unwrap()],
    );
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let md = std::fs::read_to_string(out.join("model-report.md")).unwrap();
    assert!(md.starts_with("# NaluFX model report\n"), "{md}");
    assert!(!md.contains("Cash-flow forecast"));
    // No equal weight to compare with.
    assert!(md.contains("| hrp |") && md.contains("| n/a |"), "{md}");
}

#[test]
fn report_options_need_a_report_and_a_writable_place() {
    let dir = tempfile::tempdir().unwrap();
    let (returns, cash) = (data("sample-returns.csv"), data("sample-cash.csv"));
    let o = nalufx(dir.path(), &["backtest", "--file", &returns, "--cash", &cash]);
    assert_eq!(o.status.code(), Some(2), "--cash needs --report");
    let blocker = dir.path().join("a-file");
    std::fs::write(&blocker, "").unwrap();
    let inside = blocker.join("report");
    let o =
        nalufx(dir.path(), &["backtest", "--file", &returns, "--report", inside.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(3), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(String::from_utf8_lossy(&o.stderr).contains("cannot write the report"));
}

fn backtest(method: &str, sharpe: f64) -> BacktestReport {
    BacktestReport {
        method: method.to_string(),
        params: serde_json::json!({}),
        config: BacktestConfig::default(),
        periods: 100,
        rebalances: 5,
        annualised_return: 0.1,
        annualised_volatility: 0.05,
        sharpe,
        max_drawdown: 0.02,
        annual_turnover: 1.0,
    }
}

fn data_set(file: &str, column: Option<&str>, assets: &[&str]) -> DataSet {
    DataSet {
        file: file.to_string(),
        column: column.map(str::to_string),
        rows: 40,
        assets: assets.iter().map(|a| (*a).to_string()).collect(),
    }
}

/// A forecast check without cycles names AutoETS and the plain naive
/// forecast, and a series with no column named says nothing of one.
#[test]
fn a_plain_forecast_check_names_autoets_and_the_last_value() {
    let evaluation = ForecastEvaluation {
        plan: EvaluationPlan::halfway(40, 4, vec![]),
        origins: 5,
        forecasts: 20,
        level: 0.95,
        model: ForecastError { mae: 1.0, mase: 0.5, coverage: Some(1.0) },
        naive: ForecastError { mae: 2.0, mase: 1.0, coverage: None },
    };
    let report = ModelReport::new(
        "Test",
        (data_set("r.csv", None, &["A", "B"]), Constraints::default(), CovarianceEstimator::Sample),
        vec![backtest("equal_weight", 1.0), backtest("hrp", 1.5)],
        Some(ForecastSection { data: data_set("c.csv", None, &[]), evaluation }),
    );
    let md = report.markdown();
    assert!(md.contains("| AutoETS | 1.00 | 0.500 | 100.00% |"), "{md}");
    assert!(md.contains("| Naive (last value) | 2.00 | 1.000 | n/a |"), "{md}");
    assert!(md.contains("- Cash flows: `c.csv`, 40 days.\n"), "{md}");
    assert!(md.contains("covariances are sample covariances"), "{md}");
    assert!(md.contains("| hrp |") && md.contains("| +0.50 |"), "{md}");
}

#[test]
fn without_methods_there_is_no_assumptions_line() {
    let setup = (data_set("r.csv", None, &[]), Constraints::default(), CovarianceEstimator::Sample);
    let md = ModelReport::new("Empty", setup, vec![], None).markdown();
    assert!(!md.contains("re-estimated"), "{md}");
}
