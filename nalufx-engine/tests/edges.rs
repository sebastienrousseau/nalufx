// SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The engine's guards, each reached through the public interface: what
//! a malformed input, an extreme value or a faulty custom allocator gets.

use nalufx_engine::AllocationError;
use nalufx_engine::allocate::{
    AllocationInput, Allocator, Constraints, EqualWeight, GroupMinimum, Hrp, MinVariance,
    RiskParity, Solution, by_name,
};
use nalufx_engine::backtest::{BacktestConfig, run as backtest};
use nalufx_engine::covariance::{CovarianceEstimator, Moments};
use nalufx_engine::evaluate::{EvaluationPlan, evaluate_forecasts};
use nalufx_engine::linalg::cholesky;
use nalufx_engine::stress::{Bucket, Outflow, Scenario, StressPlan, run as stress};
use ndarray::{Array1, Array2, array};

fn moments(covariance: Array2<f64>) -> Moments {
    let n = covariance.nrows();
    Moments { mean: Array1::zeros(n), covariance, shrinkage: None }
}

fn empty() -> Moments {
    moments(Array2::zeros((0, 0)))
}

#[test]
fn methods_given_no_assets_say_so() {
    let c = Constraints::default();
    assert_eq!(EqualWeight.solve(&empty(), &c), Err(AllocationError::EmptyInput));
    assert_eq!(Hrp.solve(&empty(), &c), Err(AllocationError::EmptyInput));
}

/// An infinite or zero variance reaches no weights: HRP and risk parity
/// check the moments they are handed, not only those they estimate.
#[test]
fn methods_given_unusable_variances_say_so() {
    let c = Constraints::default();
    let infinite = moments(array![[f64::INFINITY, 0.0], [0.0, 1.0]]);
    let zero = moments(array![[0.0, 0.0], [0.0, 0.0]]);
    assert_eq!(Hrp.solve(&infinite, &c), Err(AllocationError::ZeroVolatility));
    assert_eq!(RiskParity.solve(&infinite, &c), Err(AllocationError::ZeroVolatility));
    assert_eq!(RiskParity.solve(&zero, &c), Err(AllocationError::ZeroVolatility));
    let one_zero = moments(array![[1.0, 0.0], [0.0, 0.0]]);
    assert_eq!(RiskParity.solve(&one_zero, &c), Err(AllocationError::ZeroVolatility));
}

/// Returns so large their variance overflows are refused, not allocated.
#[test]
fn returns_whose_variance_overflows_are_refused() {
    let input = AllocationInput {
        assets: vec!["A".into(), "B".into()],
        returns: array![[1e200, 0.01], [-1e200, -0.01], [1e200, 0.02]],
        constraints: Constraints::default(),
        estimator: CovarianceEstimator::Sample,
    };
    for method in ["equal_weight", "min_variance", "hrp"] {
        let r = by_name(method, None).unwrap().allocate(&input);
        assert_eq!(r, Err(AllocationError::ZeroVolatility), "{method}");
    }
}

#[test]
fn an_allocation_prints_its_weights_and_diagnostics() {
    let input = AllocationInput {
        assets: vec!["BOND".into(), "STOCK".into()],
        returns: array![[0.001, 0.02], [0.002, -0.01], [-0.001, 0.015], [0.0, -0.02]],
        constraints: Constraints::default(),
        estimator: CovarianceEstimator::Sample,
    };
    let text = MinVariance.allocate(&input).unwrap().to_string();
    assert!(text.starts_with("min_variance allocation\n  BOND: "), "{text}");
    assert!(text.contains("shrinkage none"), "{text}");
    assert!(!text.contains("projected"), "{text}");
}

/// Ledoit-Wolf leaves a covariance already of the target's shape alone:
/// equal variances and no correlation (no distance to the target), and
/// a sample whose every period has the same outer product (no sampling
/// variance to shrink away).
#[test]
fn ledoit_wolf_does_not_shrink_what_needs_no_shrinking() {
    let on_target = array![[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]];
    let m = CovarianceEstimator::LedoitWolf.estimate(&on_target).unwrap();
    assert_eq!(m.shrinkage, Some(0.0));
    let no_noise = array![[1.0, 1.0], [-1.0, -1.0], [1.0, 1.0], [-1.0, -1.0]];
    let m = CovarianceEstimator::LedoitWolf.estimate(&no_noise).unwrap();
    assert_eq!(m.shrinkage, Some(0.0));
}

#[test]
fn cholesky_refuses_a_matrix_that_is_not_finite() {
    assert_eq!(cholesky(&array![[f64::NAN, 0.0], [0.0, 1.0]]), Err(AllocationError::InvalidData));
    assert_eq!(
        cholesky(&array![[1.0, 0.0], [0.0, f64::INFINITY]]),
        Err(AllocationError::InvalidData)
    );
}

/// A backtest with one period after the lookback has no volatility to
/// measure, and says 0 rather than dividing by zero.
#[test]
fn a_single_period_backtest_has_zero_volatility() {
    let returns = array![[0.01, 0.02], [0.02, -0.01], [-0.01, 0.01], [0.005, 0.0]];
    let config = BacktestConfig { lookback: 3, rebalance_every: 1, ..BacktestConfig::default() };
    let assets = vec!["A".to_string(), "B".to_string()];
    let r = backtest(
        &EqualWeight,
        &assets,
        &returns,
        Constraints::default(),
        CovarianceEstimator::Sample,
        config,
    )
    .unwrap();
    assert_eq!((r.periods, r.annualised_volatility, r.sharpe), (1, 0.0, 0.0));
}

/// A level shift below the interval is counted as missed, and a series
/// whose steps overflow cannot scale MASE.
#[test]
fn forecast_checks_count_misses_and_refuse_overflow() {
    let mut series: Vec<f64> =
        (0..40).map(|i| 100.0 + 0.1 * f64::from(i) + f64::from(i % 5)).collect();
    for v in &mut series[30..] {
        *v -= 500.0;
    }
    let plan = EvaluationPlan { horizon: 5, first_origin: 30, step: 5, seasonal: vec![5] };
    let e = evaluate_forecasts(&series, &plan).unwrap();
    // The origin before the drop misses all five days; the one after it,
    // having seen the drop, covers them.
    assert_eq!(e.model.coverage, Some(0.5), "{e:?}");
    let huge: Vec<f64> = (0..20).map(|i| if i % 2 == 0 { 1.7e308 } else { -1.7e308 }).collect();
    let plan = EvaluationPlan::halfway(20, 2, vec![]);
    assert_eq!(evaluate_forecasts(&huge, &plan), Err(AllocationError::InvalidData));
}

fn returns_3() -> AllocationInput {
    AllocationInput {
        assets: vec!["A".into(), "B".into(), "C".into()],
        returns: array![
            [0.01, 0.02, -0.01],
            [0.02, -0.01, 0.01],
            [-0.01, 0.01, 0.02],
            [0.0, 0.015, -0.005],
            [0.005, -0.02, 0.01]
        ],
        constraints: Constraints::default(),
        estimator: CovarianceEstimator::Sample,
    }
}

fn plan(scenarios: Vec<Scenario>) -> StressPlan {
    StressPlan {
        buckets: vec![
            Bucket { name: "cash".into(), days: 1, min_weight: 0.0, assets: vec!["A".into()] },
            Bucket {
                name: "rest".into(),
                days: 9,
                min_weight: 0.0,
                assets: vec!["B".into(), "C".into()],
            },
        ],
        scenarios,
        horizon_days: 5,
    }
}

fn scenario(name: &str) -> Scenario {
    Scenario { name: name.into(), ..Scenario::default() }
}

fn invalid(p: StressPlan) -> String {
    match stress(&EqualWeight, &returns_3(), &p) {
        Err(AllocationError::InvalidParameter(m)) => m,
        other => panic!("expected InvalidParameter, got {other:?}"),
    }
}

/// Stresses that are not numbers, or out of range, are refused by name.
#[test]
fn stresses_that_are_not_numbers_are_refused() {
    let share = |s: f64| Scenario { outflow: Some(Outflow { share: s, days: 1 }), ..scenario("o") };
    assert!(invalid(plan(vec![share(f64::NAN)])).contains("(0, 1]"));
    assert!(invalid(plan(vec![share(0.0)])).contains("(0, 1]"));
    let vol = Scenario { volatility: Some(f64::INFINITY), ..scenario("v") };
    assert!(invalid(plan(vec![vol])).contains("volatility"));
    let corr = Scenario { correlation: Some(f64::NAN), ..scenario("c") };
    assert!(invalid(plan(vec![corr])).contains("correlation"));
}

/// With one asset there is no pair to correlate; any correlation in
/// (-1, 1) is accepted and changes nothing.
#[test]
fn one_asset_takes_any_correlation_and_ignores_it() {
    let input = AllocationInput {
        assets: vec!["A".into()],
        returns: array![[0.01], [0.02], [-0.01]],
        constraints: Constraints::default(),
        estimator: CovarianceEstimator::Sample,
    };
    let p = StressPlan {
        buckets: vec![],
        scenarios: vec![Scenario { correlation: Some(-0.5), ..scenario("c") }],
        horizon_days: 5,
    };
    let r = stress(&EqualWeight, &input, &p).unwrap();
    assert_eq!(r.scenarios[0].held.expected_drawdown, r.baseline.expected_drawdown);
}

/// A bucket without a minimum may lose every asset to a freeze.
#[test]
fn a_bucket_without_a_minimum_may_be_frozen_whole() {
    let p = plan(vec![Scenario { frozen: vec!["A".into()], ..scenario("cash frozen") }]);
    let r = stress(&EqualWeight, &returns_3(), &p).unwrap();
    let rebalanced = r.scenarios[0].rebalanced.as_ref().expect("B and C are still free");
    assert_eq!(rebalanced.weights[0], 0.0);
}

/// A custom allocator that returns weights which are not numbers.
#[derive(Debug)]
struct Broken;

impl Allocator for Broken {
    fn name(&self) -> &'static str {
        "broken"
    }
    fn params(&self) -> serde_json::Value {
        serde_json::json!({})
    }
    fn solve(&self, m: &Moments, _: &Constraints) -> Result<Solution, AllocationError> {
        let n = m.mean.len();
        Ok(Solution {
            weights: vec![f64::NAN; n],
            solver_status: "x".into(),
            iterations: 0,
            projected: false,
        })
    }
    fn solve_with_groups(
        &self,
        m: &Moments,
        c: &Constraints,
        _: &[GroupMinimum],
    ) -> Result<Solution, AllocationError> {
        self.solve(m, c)
    }
}

/// A custom allocator that ignores bucket minimums.
#[derive(Debug)]
struct Careless;

impl Allocator for Careless {
    fn name(&self) -> &'static str {
        "careless"
    }
    fn params(&self) -> serde_json::Value {
        serde_json::json!({})
    }
    fn solve(&self, m: &Moments, c: &Constraints) -> Result<Solution, AllocationError> {
        EqualWeight.solve(m, c)
    }
    fn solve_with_groups(
        &self,
        m: &Moments,
        c: &Constraints,
        _: &[GroupMinimum],
    ) -> Result<Solution, AllocationError> {
        self.solve(m, c)
    }
}

/// The stress module does not trust a custom allocator: weights that are
/// not numbers, or that leave a bucket below its minimum, are errors.
#[test]
fn faulty_custom_allocators_are_caught() {
    let p = plan(vec![]);
    let r = stress(&Broken, &returns_3(), &p);
    assert!(matches!(r, Err(AllocationError::SolverFailed(m)) if m.contains("broken")));
    let mut p = plan(vec![]);
    p.buckets[0].min_weight = 0.5;
    let r = stress(&Careless, &returns_3(), &p);
    assert!(matches!(r, Err(AllocationError::Infeasible(m)) if m.contains("cash")));
}

/// A series near 1e200 is finite, but AutoETS's forecast of it overflows:
/// the engine says so rather than returning infinities.
#[test]
fn a_forecast_that_overflows_is_an_error_not_infinity() {
    use nalufx_engine::forecast::forecast_time_series;
    for scale in [1e200, 1e300] {
        let s: Vec<f64> =
            (0..30_u32).map(|i| scale * (1.0 + 0.5 * (f64::from(i * 7 % 5) - 2.0))).collect();
        match forecast_time_series(&s, 3) {
            Err(AllocationError::ForecastingError(m)) => assert!(m.contains("not finite"), "{m}"),
            other => panic!("{scale:e}: expected a forecasting error, got {other:?}"),
        }
    }
}

/// Covariances with scales four orders of magnitude apart, from a fixed
/// generator: on some (the third here), a full Newton step would make a
/// weight negative, and the line search shortens it. Every one still
/// reaches equal risk contributions.
#[test]
fn risk_parity_reaches_equal_risk_when_newton_must_shorten_its_step() {
    let mut state: u64 = 7;
    let mut u = move || {
        state =
            state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (state >> 11) as f64 / (1u64 << 53) as f64
    };
    for case in 0..4 {
        let n = 3 + case % 4;
        let a = Array2::from_shape_fn((n, n), |_| u() - 0.5);
        let mut c = a.t().dot(&a);
        for i in 0..n {
            c[[i, i]] += 1e-3 * (1.0 + 100.0 * u());
        }
        let scales: Vec<f64> = (0..n).map(|_| 10f64.powf(4.0 * u() - 2.0)).collect();
        let c = Array2::from_shape_fn((n, n), |(i, j)| c[[i, j]] * scales[i] * scales[j]);
        let w = RiskParity.solve(&moments(c.clone()), &Constraints::default()).unwrap().weights;
        let w = Array1::from(w);
        let contributions = &w * &c.dot(&w);
        let mean = contributions.mean().unwrap();
        for rc in &contributions {
            assert!((rc - mean).abs() <= 1e-8 * mean, "case {case}: {contributions:?}");
        }
    }
}

/// A nearly singular covariance with scales eight orders of magnitude
/// apart, from a fixed generator (the 205th draw): Newton reaches the
/// rounding floor before its 1e-12 tolerance, stops improving, and the
/// answer is accepted at the looser stall tolerance. The risk
/// contributions are still equal to within it.
#[test]
fn risk_parity_accepts_a_stalled_newton_at_the_rounding_floor() {
    let mut state: u64 = 11;
    let mut u = move || {
        state =
            state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (state >> 11) as f64 / (1u64 << 53) as f64
    };
    let mut stalled = None;
    for case in 0..=204 {
        let n = 3 + case % 6;
        let a = Array2::from_shape_fn((n, n), |_| u() - 0.5);
        let mut c = a.t().dot(&a);
        let tiny = 10f64.powf(-12.0 * u());
        for i in 0..n {
            c[[i, i]] += tiny;
        }
        let scales: Vec<f64> = (0..n).map(|_| 10f64.powf(8.0 * u() - 4.0)).collect();
        stalled = Some(Array2::from_shape_fn((n, n), |(i, j)| c[[i, j]] * scales[i] * scales[j]));
    }
    let c = stalled.unwrap();
    let w = Array1::from(
        RiskParity.solve(&moments(c.clone()), &Constraints::default()).unwrap().weights,
    );
    let contributions = &w * &c.dot(&w);
    let mean = contributions.mean().unwrap();
    for rc in &contributions {
        assert!((rc - mean).abs() <= 1e-6 * mean, "{contributions:?}");
    }
}
