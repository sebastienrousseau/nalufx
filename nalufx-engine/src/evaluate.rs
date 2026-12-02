// SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Out-of-sample forecast error.
//!
//! [`evaluate_forecasts`] rolls the forecast origin through a series: at
//! each origin it fits on the history before it alone, forecasts the
//! next `horizon` days, and compares them with what happened. The same
//! is done for the seasonal naive forecast (the last cycle repeated), so
//! the model's error has a benchmark it must beat.
//!
//! Errors are scaled as MASE (Hyndman and Koehler, 2006): the absolute
//! error divided by the in-sample mean absolute error of the one-cycle
//! naive forecast on the same training window. A MASE under 1 is better
//! than that naive forecast was in sample.

use crate::forecast::{
    forecast_seasonal, forecast_time_series, validate_series, IntervalForecast, FORECAST_LEVEL,
};
use crate::AllocationError;
use serde::{Deserialize, Serialize};

/// How the origin rolls through the series.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvaluationPlan {
    /// Days forecast from each origin.
    pub horizon: usize,
    /// The first origin: days of history the first fit sees.
    pub first_origin: usize,
    /// Days between origins.
    pub step: usize,
    /// Cycle lengths for the seasonal model; empty for AutoETS alone.
    pub seasonal: Vec<usize>,
}

impl EvaluationPlan {
    /// Origins from half-way through `len` days, one horizon apart, so
    /// the forecast windows do not overlap.
    #[must_use]
    pub fn halfway(len: usize, horizon: usize, seasonal: Vec<usize>) -> Self {
        Self { horizon, first_origin: len / 2, step: horizon.max(1), seasonal }
    }
}

/// The error of one forecasting method across every origin.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ForecastError {
    /// The mean absolute error, in the series' units.
    pub mae: f64,
    /// The mean absolute scaled error (see the module documentation).
    pub mase: f64,
    /// The share of actual values inside the prediction interval;
    /// `None` for a method without one.
    pub coverage: Option<f64>,
}

/// What [`evaluate_forecasts`] measured.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ForecastEvaluation {
    /// How the origin rolled.
    pub plan: EvaluationPlan,
    /// Origins evaluated.
    pub origins: usize,
    /// Forecast values compared with actual ones.
    pub forecasts: usize,
    /// The interval's nominal coverage, such as 0.95.
    pub level: f64,
    /// NaluFX's forecast: AutoETS, or MSTL when cycles are given.
    pub model: ForecastError,
    /// The seasonal naive forecast (the naive one without cycles).
    pub naive: ForecastError,
}

/// Running sums for one method.
#[derive(Default)]
struct Tally {
    abs_error: f64,
    scaled_error: f64,
    covered: usize,
}

impl Tally {
    fn add(&mut self, error: f64, scale: f64) {
        self.abs_error += error.abs();
        self.scaled_error += error.abs() / scale;
    }

    fn result(&self, count: usize, coverage: bool) -> ForecastError {
        let n = count as f64;
        ForecastError {
            mae: self.abs_error / n,
            mase: self.scaled_error / n,
            coverage: coverage.then(|| self.covered as f64 / n),
        }
    }
}

/// Measures out-of-sample forecast error by rolling origin.
///
/// # Errors
///
/// - As [`validate_series`] for the series and the horizon.
/// - [`AllocationError::InvalidParameter`] if the step is 0, or no origin
///   leaves a full horizon after it.
/// - [`AllocationError::InvalidData`] if a training window repeats its
///   last cycle exactly, so the naive error that scales MASE is 0.
/// - Any error from the forecast at an origin.
///
/// # Examples
///
/// ```
/// use nalufx_engine::evaluate::{evaluate_forecasts, EvaluationPlan};
///
/// // A straight line: the naive forecast falls further behind each day.
/// let line: Vec<f64> = (0..40).map(f64::from).collect();
/// let e = evaluate_forecasts(&line, &EvaluationPlan::halfway(40, 4, vec![])).unwrap();
/// assert_eq!(e.origins, 5);
/// assert!((e.naive.mase - 2.5).abs() < 1e-12); // (1 + 2 + 3 + 4) / 4
/// assert!(e.model.mase < 0.1); // AutoETS follows the trend
/// ```
pub fn evaluate_forecasts(
    series: &[f64],
    plan: &EvaluationPlan,
) -> Result<ForecastEvaluation, AllocationError> {
    validate_series(series, plan.horizon)?;
    let origins = origins(series.len(), plan)?;
    let (mut model, mut naive) = (Tally::default(), Tally::default());
    for &origin in &origins {
        let (train, actual) = (&series[..origin], &series[origin..origin + plan.horizon]);
        score_origin(train, actual, plan, (&mut model, &mut naive))?;
    }
    let count = origins.len() * plan.horizon;
    Ok(ForecastEvaluation {
        plan: plan.clone(),
        origins: origins.len(),
        forecasts: count,
        level: FORECAST_LEVEL,
        model: model.result(count, true),
        naive: naive.result(count, false),
    })
}

/// Forecasts from one origin and adds its errors to both tallies.
fn score_origin(
    train: &[f64],
    actual: &[f64],
    plan: &EvaluationPlan,
    (model, naive): (&mut Tally, &mut Tally),
) -> Result<(), AllocationError> {
    let cycle = plan.seasonal.iter().copied().max().unwrap_or(1);
    let scale = naive_scale(train, cycle)?;
    let forecast = fit(train, &plan.seasonal, actual.len())?;
    for (k, &y) in actual.iter().enumerate() {
        model.add(forecast.point[k] - y, scale);
        model.covered += usize::from(forecast.lower[k] <= y && y <= forecast.upper[k]);
        naive.add(seasonal_naive(train, cycle, k) - y, scale);
    }
    Ok(())
}

/// NaluFX's forecast: MSTL when cycles are given, AutoETS otherwise.
fn fit(
    train: &[f64],
    seasonal: &[usize],
    horizon: usize,
) -> Result<IntervalForecast, AllocationError> {
    if seasonal.is_empty() {
        forecast_time_series(train, horizon)
    } else {
        forecast_seasonal(train, seasonal, horizon)
    }
}

/// The seasonal naive forecast `k` days (from 0) past the end of
/// `train`: the value one cycle before that day.
fn seasonal_naive(train: &[f64], cycle: usize, k: usize) -> f64 {
    train[train.len() - cycle + k % cycle]
}

/// The origins: from the first, one step apart, each with a full horizon
/// after it.
fn origins(len: usize, plan: &EvaluationPlan) -> Result<Vec<usize>, AllocationError> {
    if plan.step == 0 {
        return Err(AllocationError::InvalidParameter("the step between origins is 0".into()));
    }
    let last = len.saturating_sub(plan.horizon);
    let origins: Vec<usize> = (plan.first_origin.max(1)..=last).step_by(plan.step).collect();
    if origins.is_empty() {
        return Err(AllocationError::InvalidParameter(format!(
            "{len} values leave no origin from {} with {} days after it",
            plan.first_origin, plan.horizon
        )));
    }
    Ok(origins)
}

/// The in-sample mean absolute error of the `cycle`-lag naive forecast.
fn naive_scale(train: &[f64], cycle: usize) -> Result<f64, AllocationError> {
    if train.len() <= cycle {
        return Err(AllocationError::InvalidParameter(format!(
            "a training window of {} values is too short for a {cycle}-day cycle",
            train.len()
        )));
    }
    let n = (train.len() - cycle) as f64;
    let scale = train.windows(cycle + 1).map(|w| (w[cycle] - w[0]).abs()).sum::<f64>() / n;
    if scale > 0.0 && scale.is_finite() {
        Ok(scale)
    } else {
        Err(AllocationError::InvalidData)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 5-day cycle on a gentle trend, with deterministic noise.
    fn weekly(len: usize) -> Vec<f64> {
        let shape = [0.0, 3.0, 1.0, -2.0, 6.0];
        (0..len)
            .map(|i| 100.0 + 0.2 * i as f64 + shape[i % 5] + 0.3 * ((i * 7 % 11) as f64 - 5.0))
            .collect()
    }

    #[test]
    fn a_line_has_a_known_naive_error() {
        let line: Vec<f64> = (0..40).map(f64::from).collect();
        let e = evaluate_forecasts(&line, &EvaluationPlan::halfway(40, 4, vec![])).unwrap();
        // Origins 20, 24, 28, 32, 36; the naive forecast is k days behind
        // on day k, and the in-sample naive error is 1.
        assert_eq!((e.origins, e.forecasts), (5, 20));
        assert!((e.naive.mae - 2.5).abs() < 1e-12 && (e.naive.mase - 2.5).abs() < 1e-12);
        assert_eq!(e.naive.coverage, None);
        assert!(e.model.mase < 0.1, "{:?}", e.model);
    }

    #[test]
    fn the_seasonal_model_beats_the_seasonal_naive_forecast_on_a_trending_cycle() {
        let series = weekly(120);
        let e = evaluate_forecasts(&series, &EvaluationPlan::halfway(120, 5, vec![5])).unwrap();
        assert_eq!(e.origins, 12);
        assert!(e.model.mase < e.naive.mase, "{e:?}");
        let coverage = e.model.coverage.unwrap();
        assert!((0.0..=1.0).contains(&coverage));
    }

    #[test]
    fn the_seasonal_naive_forecast_repeats_the_last_cycle() {
        // An exact cycle plus a step at the origin: the seasonal naive
        // error is the step, every day.
        let mut series: Vec<f64> =
            (0..30).map(|i| [1.0, 5.0, 2.0][i % 3] + 0.1 * i as f64).collect();
        for v in &mut series[24..] {
            *v += 10.0;
        }
        let plan = EvaluationPlan { horizon: 3, first_origin: 24, step: 3, seasonal: vec![3] };
        let e = evaluate_forecasts(&series, &plan).unwrap();
        assert_eq!(e.origins, 2); // 24 and 27
                                  // In sample the 3-lag naive error is 0.3 (the trend over a cycle).
                                  // Origin 24: 10.3 each day; origin 27: 0.3 each day.
        assert!((e.naive.mae - 5.3).abs() < 1e-9, "{:?}", e.naive);
    }

    #[test]
    fn evaluation_is_deterministic() {
        let series = weekly(90);
        let plan = EvaluationPlan::halfway(90, 5, vec![5]);
        assert_eq!(evaluate_forecasts(&series, &plan), evaluate_forecasts(&series, &plan));
    }

    #[test]
    fn unusable_plans_are_typed_errors() {
        let series = weekly(30);
        let plan = |first_origin, step| EvaluationPlan {
            horizon: 5,
            first_origin,
            step,
            seasonal: vec![],
        };
        assert!(matches!(
            evaluate_forecasts(&series, &plan(10, 0)),
            Err(AllocationError::InvalidParameter(_))
        ));
        assert!(matches!(
            evaluate_forecasts(&series, &plan(26, 5)),
            Err(AllocationError::InvalidParameter(_))
        ));
        let zero_horizon = EvaluationPlan { horizon: 0, ..plan(10, 5) };
        assert_eq!(
            evaluate_forecasts(&series, &zero_horizon),
            Err(AllocationError::InvalidHorizon)
        );
        let constant = vec![3.0; 30];
        assert_eq!(evaluate_forecasts(&constant, &plan(10, 5)), Err(AllocationError::InvalidData));
        let short = EvaluationPlan { horizon: 2, first_origin: 1, step: 1, seasonal: vec![] };
        assert!(matches!(
            evaluate_forecasts(&series, &short),
            Err(AllocationError::InvalidParameter(_))
        ));
    }
}
