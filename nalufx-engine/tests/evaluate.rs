// SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Out-of-sample forecast error (`nalufx_engine::evaluate`), through its
//! public interface.

use nalufx_engine::evaluate::{evaluate_forecasts, EvaluationPlan};
use nalufx_engine::AllocationError;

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
    let mut series: Vec<f64> = (0..30).map(|i| [1.0, 5.0, 2.0][i % 3] + 0.1 * i as f64).collect();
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
    let plan =
        |first_origin, step| EvaluationPlan { horizon: 5, first_origin, step, seasonal: vec![] };
    assert!(matches!(
        evaluate_forecasts(&series, &plan(10, 0)),
        Err(AllocationError::InvalidParameter(_))
    ));
    assert!(matches!(
        evaluate_forecasts(&series, &plan(26, 5)),
        Err(AllocationError::InvalidParameter(_))
    ));
    let zero_horizon = EvaluationPlan { horizon: 0, ..plan(10, 5) };
    assert_eq!(evaluate_forecasts(&series, &zero_horizon), Err(AllocationError::InvalidHorizon));
    let constant = vec![3.0; 30];
    assert_eq!(evaluate_forecasts(&constant, &plan(10, 5)), Err(AllocationError::InvalidData));
    let short = EvaluationPlan { horizon: 2, first_origin: 1, step: 1, seasonal: vec![] };
    assert!(matches!(
        evaluate_forecasts(&series, &short),
        Err(AllocationError::InvalidParameter(_))
    ));
}
