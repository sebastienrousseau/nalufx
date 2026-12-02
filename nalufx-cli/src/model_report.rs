// SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
// SPDX-License-Identifier: MIT OR Apache-2.0

//! `nalufx backtest --report DIR`: the evidence behind NaluFX's claims,
//! as `model-report.md` for people and `model-report.json` for tools.
//!
//! The report holds every method's walk-forward results against equal
//! weight and, given a cash-flow series, the forecast's out-of-sample
//! error against a naive benchmark. It records no time or machine, so
//! the same inputs and version always write the same files.

use crate::cli::{BacktestArgs, ModelReportArgs};
use crate::error::CliError;
use nalufx_engine::allocate::Constraints;
use nalufx_engine::backtest::BacktestReport;
use nalufx_engine::covariance::CovarianceEstimator;
use nalufx_engine::evaluate::{
    evaluate_forecasts, EvaluationPlan, ForecastError, ForecastEvaluation,
};
use ndarray::Array2;
use serde::Serialize;
use std::fmt::Write as _;
use std::path::Path;

/// The disclaimer every NaluFX output carries.
pub const DISCLAIMER: &str =
    "Past results on the data described; research and analysis only, not investment advice.";

/// A data set the report was computed from.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct DataSet {
    /// The file name, without its directory.
    pub file: String,
    /// The column used, for a single series.
    pub column: Option<String>,
    /// Rows used.
    pub rows: usize,
    /// The column names, for a returns matrix.
    pub assets: Vec<String>,
}

/// One method's walk-forward results and how they compare with equal
/// weight's on the same data.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct MethodResult {
    /// The backtest itself.
    #[serde(flatten)]
    pub backtest: BacktestReport,
    /// This method's Sharpe ratio minus equal weight's.
    pub sharpe_vs_equal_weight: Option<f64>,
    /// This method's annualised return minus equal weight's.
    pub return_vs_equal_weight: Option<f64>,
    /// This method's annualised volatility over equal weight's.
    pub volatility_ratio_to_equal_weight: Option<f64>,
}

/// The forecast check and the series it ran on.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ForecastSection {
    /// The cash-flow series.
    pub data: DataSet,
    /// What the rolling-origin evaluation measured.
    pub evaluation: ForecastEvaluation,
}

/// The whole report.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ModelReport {
    /// The report's title, which says what kind of data it is on.
    pub title: String,
    /// The `nalufx` version that computed it.
    pub nalufx_version: String,
    /// The disclaimer.
    pub disclaimer: String,
    /// The returns the methods were tested on.
    pub returns: DataSet,
    /// The weight bounds every method met.
    pub constraints: Constraints,
    /// How each covariance was estimated.
    pub estimator: CovarianceEstimator,
    /// One entry per method.
    pub methods: Vec<MethodResult>,
    /// The forecast check, if a cash-flow series was given.
    pub forecast: Option<ForecastSection>,
}

impl ModelReport {
    /// Assembles a report, comparing each method with equal weight when
    /// equal weight is among them.
    #[must_use]
    pub fn new(
        title: &str,
        (returns, constraints, estimator): (DataSet, Constraints, CovarianceEstimator),
        backtests: Vec<BacktestReport>,
        forecast: Option<ForecastSection>,
    ) -> Self {
        let baseline = backtests.iter().find(|r| r.method == "equal_weight").cloned();
        let methods = backtests
            .into_iter()
            .map(|backtest| {
                let b = baseline.as_ref();
                MethodResult {
                    sharpe_vs_equal_weight: b.map(|b| backtest.sharpe - b.sharpe),
                    return_vs_equal_weight: b
                        .map(|b| backtest.annualised_return - b.annualised_return),
                    volatility_ratio_to_equal_weight: b
                        .map(|b| backtest.annualised_volatility / b.annualised_volatility),
                    backtest,
                }
            })
            .collect();
        Self {
            title: title.to_string(),
            nalufx_version: env!("CARGO_PKG_VERSION").to_string(),
            disclaimer: DISCLAIMER.to_string(),
            returns,
            constraints,
            estimator,
            methods,
            forecast,
        }
    }

    /// The report as Markdown.
    #[must_use]
    pub fn markdown(&self) -> String {
        let mut md = format!(
            "# {}\n\nComputed by nalufx {}. {}\n\n## Data\n\n{}",
            self.title,
            self.nalufx_version,
            self.disclaimer,
            data_line("Returns", &self.returns)
        );
        if let Some(f) = &self.forecast {
            md.push_str(&data_line("Cash flows", &f.data));
        }
        md.push_str(&self.methods_section());
        if let Some(f) = &self.forecast {
            md.push_str(&forecast_section(&f.evaluation));
        }
        md
    }

    /// The walk-forward table.
    fn methods_section(&self) -> String {
        let mut md = String::from("\n## Allocation methods, walk-forward\n\n");
        if let Some(first) = self.methods.first() {
            let (b, c) = (&first.backtest, first.backtest.config);
            let _ = writeln!(
                md,
                "Each method is re-estimated every {} days from the previous {} days alone, \
                 over {} days, paying {} basis points on the value traded. Weights are \
                 long-only, between {} and {}; covariances are {}.\n",
                c.rebalance_every,
                c.lookback,
                b.periods,
                c.cost_bps,
                pct(self.constraints.min_weight),
                pct(self.constraints.max_weight),
                match self.estimator {
                    CovarianceEstimator::Sample => "sample covariances",
                    CovarianceEstimator::LedoitWolf => "Ledoit-Wolf shrinkage estimates",
                }
            );
        }
        md.push_str(
            "| Method | Return/yr | Volatility/yr | Sharpe | Max drawdown | Turnover/yr | Sharpe vs equal weight |\n\
             | --- | ---: | ---: | ---: | ---: | ---: | ---: |\n",
        );
        for m in &self.methods {
            let r = &m.backtest;
            let _ = writeln!(
                md,
                "| {} | {} | {} | {:.2} | {} | {:.2} | {} |",
                r.method.replace('_', "-"),
                pct(r.annualised_return),
                pct(r.annualised_volatility),
                r.sharpe,
                pct(r.max_drawdown),
                r.annual_turnover,
                m.sharpe_vs_equal_weight.map_or_else(|| "n/a".to_string(), |d| format!("{d:+.2}")),
            );
        }
        md
    }

    /// Writes `model-report.md` and `model-report.json` into `dir`,
    /// creating it if needed.
    ///
    /// # Errors
    ///
    /// A [`CliError`] if the directory or a file cannot be written.
    pub fn write(&self, dir: &Path) -> Result<(), CliError> {
        let fail = |e: std::io::Error| {
            CliError::input(
                format!("cannot write the report to {}: {e}", dir.display()),
                "pass a directory you can write to",
            )
        };
        std::fs::create_dir_all(dir).map_err(fail)?;
        let json = serde_json::to_string_pretty(self).map_err(|e| {
            CliError::input(format!("cannot write JSON: {e}"), "report this as a bug")
        })? + "\n";
        std::fs::write(dir.join("model-report.md"), self.markdown()).map_err(fail)?;
        std::fs::write(dir.join("model-report.json"), json).map_err(fail)
    }
}

/// Writes the model report for `nalufx backtest --report`, and says
/// where.
///
/// # Errors
///
/// A [`CliError`] if the cash-flow file cannot be read or checked, or the
/// report cannot be written.
pub fn write_for_backtest(
    args: &BacktestArgs,
    (assets, returns): (&[String], &Array2<f64>),
    (constraints, estimator): (Constraints, CovarianceEstimator),
    reports: &[BacktestReport],
    dir: &Path,
) -> Result<String, CliError> {
    let opts = &args.report;
    let file = args
        .source
        .file
        .as_deref()
        .map_or_else(|| format!("prices of {}", args.source.assets.join(", ")), file_name);
    let data = DataSet { file, column: None, rows: returns.nrows(), assets: assets.to_vec() };
    let forecast = match &opts.cash {
        Some(path) => Some(forecast_check(path, opts)?),
        None => None,
    };
    let title = opts.title.as_deref().unwrap_or("NaluFX model report");
    let setup = (data, constraints, estimator);
    ModelReport::new(title, setup, reports.to_vec(), forecast).write(dir)?;
    Ok(format!(
        "\nModel report written to {} (model-report.md and model-report.json).",
        dir.display()
    ))
}

/// The out-of-sample check of the forecast on a cash-flow file.
fn forecast_check(path: &Path, opts: &ModelReportArgs) -> Result<ForecastSection, CliError> {
    let series = crate::input::read_series(path, opts.cash_column.as_deref())?;
    let seasonal: Vec<usize> = opts.seasonal.iter().map(|p| usize::from(*p)).collect();
    let plan = EvaluationPlan::halfway(series.len(), usize::from(opts.horizon), seasonal);
    Ok(ForecastSection {
        data: DataSet {
            file: file_name(path),
            column: opts.cash_column.clone(),
            rows: series.len(),
            assets: Vec::new(),
        },
        evaluation: evaluate_forecasts(&series, &plan)?,
    })
}

/// A path's file name, which is all a report records of it.
fn file_name(path: &Path) -> String {
    path.file_name()
        .map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned())
}

/// A data-set line: file, size and columns.
fn data_line(label: &str, d: &DataSet) -> String {
    let column = d.column.as_ref().map_or_else(String::new, |c| format!(", column `{c}`"));
    let assets =
        if d.assets.is_empty() { String::new() } else { format!(" of {}", d.assets.join(", ")) };
    format!("- {label}: `{}`{column}, {} days{assets}.\n", d.file, d.rows)
}

/// The forecast-error section.
fn forecast_section(e: &ForecastEvaluation) -> String {
    let p = &e.plan;
    let (model, naive) = if p.seasonal.is_empty() {
        ("AutoETS".to_string(), "Naive (last value)".to_string())
    } else {
        let cycles: Vec<String> = p.seasonal.iter().map(ToString::to_string).collect();
        let longest = p.seasonal.iter().max().copied().unwrap_or(1);
        (
            format!("MSTL, cycles of {} days", cycles.join(" and ")),
            format!("Seasonal naive (the last {longest} days repeated)"),
        )
    };
    let mut md = format!(
        "\n## Cash-flow forecast, out of sample\n\n\
         At day {} and every {} days after, the forecast is fitted on the days up to then \
         alone and forecasts the next {} days: {} origins, {} forecasts compared with what \
         happened. MASE divides each absolute error by the in-sample error of \
         the naive forecast in the second row, on the same history; under 1 is better \
         than that forecast was in sample.\n\n\
         | Forecast | MAE | MASE | {:.0}% interval coverage |\n| --- | ---: | ---: | ---: |\n",
        p.first_origin,
        p.step,
        p.horizon,
        e.origins,
        e.forecasts,
        e.level * 100.0
    );
    md.push_str(&forecast_row(&model, &e.model));
    md.push_str(&forecast_row(&naive, &e.naive));
    md
}

fn forecast_row(name: &str, f: &ForecastError) -> String {
    let coverage = f.coverage.map_or_else(|| "n/a".to_string(), pct);
    format!("| {name} | {:.2} | {:.3} | {coverage} |\n", f.mae, f.mase)
}

fn pct(v: f64) -> String {
    format!("{:.2}%", v * 100.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use nalufx_engine::backtest::BacktestConfig;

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

    fn data(file: &str, column: Option<&str>, assets: &[&str]) -> DataSet {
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
            (data("r.csv", None, &["A", "B"]), Constraints::default(), CovarianceEstimator::Sample),
            vec![backtest("equal_weight", 1.0), backtest("hrp", 1.5)],
            Some(ForecastSection { data: data("c.csv", None, &[]), evaluation }),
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
        let setup = (data("r.csv", None, &[]), Constraints::default(), CovarianceEstimator::Sample);
        let md = ModelReport::new("Empty", setup, vec![], None).markdown();
        assert!(!md.contains("re-estimated"), "{md}");
    }
}
