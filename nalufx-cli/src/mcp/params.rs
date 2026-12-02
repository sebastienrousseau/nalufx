// SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The MCP tools' inputs: data travels inline in the call, never as a
//! path, and every size is capped, so an agent cannot make the server
//! read a file or run without bound.

use nalufx_engine::allocate::{AllocationInput, Allocator, Constraints, by_name};
use nalufx_engine::covariance::CovarianceEstimator;
use nalufx_engine::stress::StressPlan;
use ndarray::Array2;
use rmcp::schemars::{self, JsonSchema};
use serde::Deserialize;

/// The most assets one call may name.
pub const MAX_ASSETS: usize = 500;
/// The most periods of returns, or values of a series, one call may send.
pub const MAX_PERIODS: usize = 10_000;
/// The most scenarios one stress plan may hold.
pub const MAX_SCENARIOS: usize = 50;

/// An allocation method.
#[derive(Clone, Copy, Debug, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Method {
    /// 1/n each: the baseline every other method must beat.
    EqualWeight,
    /// The least variance, ignoring expected returns.
    #[default]
    MinVariance,
    /// Markowitz: expected return against variance, with a risk aversion.
    MeanVariance,
    /// Equal risk contribution from every asset.
    RiskParity,
    /// Hierarchical risk parity (López de Prado, 2016).
    Hrp,
}

impl Method {
    const fn name(self) -> &'static str {
        match self {
            Self::EqualWeight => "equal_weight",
            Self::MinVariance => "min_variance",
            Self::MeanVariance => "mean_variance",
            Self::RiskParity => "risk_parity",
            Self::Hrp => "hrp",
        }
    }
}

/// Periodic returns of some assets.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Returns {
    /// Asset names, one per column, at most 500.
    pub assets: Vec<String>,
    /// Returns as fractions (0.01 is 1%), oldest first: one row per
    /// period, one value per asset; at least 2 and at most 10,000 rows.
    pub returns: Vec<Vec<f64>>,
}

/// How weights are bounded and the covariance estimated.
#[derive(Clone, Copy, Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Setup {
    /// The method; minimum variance by default.
    #[serde(default)]
    pub method: Method,
    /// Risk aversion, for mean-variance only; 10 by default.
    pub risk_aversion: Option<f64>,
    /// The largest weight of any asset, in (0, 1]; 1 by default.
    pub max_weight: Option<f64>,
    /// The smallest weight of every asset, in [0, max_weight]; 0 by default.
    pub min_weight: Option<f64>,
    /// The covariance estimator; Ledoit-Wolf shrinkage by default.
    pub estimator: Option<CovarianceEstimator>,
}

/// `allocate`'s arguments.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AllocateParams {
    /// The returns to allocate from.
    pub data: Returns,
    /// The method, bounds and estimator.
    #[serde(default)]
    pub setup: Setup,
}

/// `forecast`'s arguments.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ForecastParams {
    /// The series, oldest first; at most 10,000 values.
    pub history: Vec<f64>,
    /// Days to forecast, 1 to 366; 6 by default.
    pub days: Option<u16>,
    /// Cycle lengths in the series, such as `[5]` for a business week; each
    /// at least 2. Empty or absent for a plain AutoETS forecast.
    #[serde(default)]
    pub seasonal: Vec<u16>,
}

/// `backtest`'s arguments.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BacktestParams {
    /// The returns to backtest on.
    pub data: Returns,
    /// The methods to test; every method by default.
    #[serde(default)]
    pub methods: Vec<Method>,
    /// Periods of history each allocation sees, at least 2; 120 by default.
    pub lookback: Option<u16>,
    /// Periods between rebalances, at least 1; 21 by default.
    pub rebalance: Option<u16>,
    /// Trading cost in basis points of the value traded; 10 by default.
    pub cost_bps: Option<f64>,
    /// The bounds and estimator (`method` and `risk_aversion` are ignored).
    #[serde(default)]
    pub setup: Setup,
}

/// `stress`'s arguments.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StressParams {
    /// The returns the scenarios stress.
    pub data: Returns,
    /// The method, bounds and estimator.
    #[serde(default)]
    pub setup: Setup,
    /// Liquidity buckets, scenarios and the drawdown horizon.
    pub plan: StressPlan,
}

/// What `explain` can describe.
#[derive(Clone, Copy, Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Topic {
    /// The equal-weight baseline.
    EqualWeight,
    /// Minimum variance.
    MinVariance,
    /// Mean-variance.
    MeanVariance,
    /// Risk parity.
    RiskParity,
    /// Hierarchical risk parity.
    Hrp,
    /// The cash-flow forecasts and their intervals.
    Forecast,
    /// Walk-forward backtests.
    Backtest,
    /// Stress scenarios and liquidity buckets.
    Stress,
}

/// `explain`'s arguments.
#[derive(Clone, Copy, Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ExplainParams {
    /// What to explain.
    pub topic: Topic,
}

/// Checks a size against its cap.
pub fn capped(what: &str, len: usize, max: usize) -> Result<(), String> {
    if len > max {
        Err(format!("{len} {what} is more than the {max} one call may send"))
    } else {
        Ok(())
    }
}

impl Returns {
    /// The returns as a matrix, after checking sizes and shape.
    pub fn matrix(self) -> Result<(Vec<String>, Array2<f64>), String> {
        capped("assets", self.assets.len(), MAX_ASSETS)?;
        capped("periods", self.returns.len(), MAX_PERIODS)?;
        let n = self.assets.len();
        if let Some(i) = self.returns.iter().position(|row| row.len() != n) {
            return Err(format!("row {i} has {} values for {n} assets", self.returns[i].len()));
        }
        let flat: Vec<f64> = self.returns.into_iter().flatten().collect();
        let rows = flat.len().checked_div(n).unwrap_or(0);
        let matrix = Array2::from_shape_vec((rows, n), flat).map_err(|e| e.to_string())?;
        Ok((self.assets, matrix))
    }
}

impl Setup {
    /// The bounds, with their defaults.
    pub fn constraints(&self) -> Constraints {
        let d = Constraints::default();
        Constraints {
            max_weight: self.max_weight.unwrap_or(d.max_weight),
            min_weight: self.min_weight.unwrap_or(d.min_weight),
        }
    }

    /// The method, with its risk aversion.
    pub fn allocator(&self) -> Result<Box<dyn Allocator>, String> {
        by_name(self.method.name(), self.risk_aversion).map_err(|e| e.to_string())
    }

    /// An allocation input from checked returns.
    pub fn input(&self, data: Returns) -> Result<AllocationInput, String> {
        let (assets, returns) = data.matrix()?;
        Ok(AllocationInput {
            assets,
            returns,
            constraints: self.constraints(),
            estimator: self.estimator.unwrap_or_default(),
        })
    }
}

/// The engine names of the methods asked for; every method if none.
pub fn method_names(methods: &[Method]) -> Vec<&'static str> {
    if methods.is_empty() {
        nalufx_engine::allocate::METHODS.to_vec()
    } else {
        methods.iter().map(|m| m.name()).collect()
    }
}
