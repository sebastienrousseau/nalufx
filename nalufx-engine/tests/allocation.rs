// SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Every allocation method, held to the same contract: invariants under
//! random input, typed errors on infeasible bounds, determinism, and a
//! golden backtest on the checked-in fixture.

use nalufx_engine::AllocationError;
use nalufx_engine::allocate::{AllocationInput, Allocator, Constraints, METHODS, by_name};
use nalufx_engine::backtest::{BacktestConfig, run};
use nalufx_engine::covariance::CovarianceEstimator;
use nalufx_engine::forecast::{IntervalForecast, forecast_seasonal, forecast_time_series};
use ndarray::Array2;
use proptest::prelude::*;

const FIXTURE: &str = include_str!("fixtures/assets_500.csv");

/// The 5 assets and 500 days of `tests/fixtures/assets_500.csv`.
fn fixture() -> (Vec<String>, Array2<f64>) {
    let mut lines = FIXTURE.lines();
    let assets: Vec<String> = lines.next().unwrap_or("").split(',').map(str::to_string).collect();
    let rows: Vec<Vec<f64>> =
        lines.map(|l| l.split(',').map(|x| x.parse().expect("a number")).collect()).collect();
    let flat: Vec<f64> = rows.iter().flatten().copied().collect();
    let returns = Array2::from_shape_vec((rows.len(), assets.len()), flat).expect("a full matrix");
    (assets, returns)
}

fn input(returns: Array2<f64>, constraints: Constraints) -> AllocationInput {
    let assets = (0..returns.ncols()).map(|i| format!("A{i}")).collect();
    AllocationInput { assets, returns, constraints, estimator: CovarianceEstimator::LedoitWolf }
}

fn method(name: &str) -> Box<dyn Allocator> {
    by_name(name, None).expect("a known method")
}

#[test]
fn infeasible_bounds_are_a_typed_error_for_every_method() {
    let (_, returns) = fixture();
    let capped = Constraints { max_weight: 0.15, min_weight: 0.0 };
    let floored = Constraints { max_weight: 1.0, min_weight: 0.25 };
    for name in METHODS {
        for c in [capped, floored] {
            let result = method(name).allocate(&input(returns.clone(), c));
            assert!(matches!(result, Err(AllocationError::Infeasible(_))), "{name}: {result:?}");
        }
    }
}

#[test]
fn every_method_records_how_it_was_produced() {
    let (assets, returns) = fixture();
    for name in METHODS {
        let a = method(name)
            .allocate(&AllocationInput {
                assets: assets.clone(),
                returns: returns.clone(),
                constraints: Constraints::default(),
                estimator: CovarianceEstimator::LedoitWolf,
            })
            .expect("the fixture allocates");
        assert_eq!(a.method, name);
        assert_eq!(a.assets, assets);
        assert_eq!(a.params["estimator"], "ledoit_wolf");
        assert!(a.diagnostics.condition_number >= 1.0, "{name}");
        assert!(a.diagnostics.shrinkage.is_some(), "{name}");
    }
}

#[test]
fn methods_beyond_equal_weight_lower_the_volatility_of_a_calm_mix() {
    // BOND is far calmer than SMALL: every risk-based method holds more of it.
    let (assets, returns) = fixture();
    let bond = assets.iter().position(|a| a == "BOND").unwrap();
    let small = assets.iter().position(|a| a == "SMALL").unwrap();
    for name in ["min_variance", "risk_parity", "hrp"] {
        let w =
            method(name).allocate(&input(returns.clone(), Constraints::default())).unwrap().weights;
        assert!(w[bond] > w[small], "{name}: {w:?}");
    }
}

/// Each method's backtest on the fixture is a golden file in
/// `tests/fixtures/golden/`. A change to any figure fails here; after
/// reviewing it, run with `UPDATE_GOLDEN=1` to record the new report.
#[test]
fn backtests_match_their_golden_reports() {
    let (assets, returns) = fixture();
    let constraints = Constraints { max_weight: 0.4, min_weight: 0.0 };
    let config = BacktestConfig::default();
    let mut changed = Vec::new();
    for name in METHODS {
        let report = run(
            method(name).as_ref(),
            &assets,
            &returns,
            constraints,
            CovarianceEstimator::LedoitWolf,
            config,
        )
        .expect("the fixture backtests");
        let json = serde_json::to_string_pretty(&report).expect("a report serialises") + "\n";
        let path = format!("{}/tests/fixtures/golden/{name}.json", env!("CARGO_MANIFEST_DIR"));
        if std::env::var("UPDATE_GOLDEN").is_ok() {
            std::fs::write(&path, &json).expect("the golden file is writable");
        } else if std::fs::read_to_string(&path).ok().as_deref() != Some(json.as_str()) {
            changed.push(name);
        }
    }
    assert!(
        changed.is_empty(),
        "backtest reports changed for {changed:?}; review, then UPDATE_GOLDEN=1"
    );
}

#[test]
fn a_weekly_cycle_is_forecast_as_a_cycle() {
    let cycle = [0.0, 40.0, 10.0, -20.0, 60.0];
    let data: Vec<f64> = (0..60).map(|i| 1000.0 + i as f64 + cycle[i % 5]).collect();
    let forecast = forecast_seasonal(&data, &[5], 5).expect("a seasonal series forecasts");
    let peak = forecast.point.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).unwrap().0;
    // Day 60 is position 0 of the cycle, so the peak (position 4) is the 5th day.
    assert_eq!(peak, 4, "{:?}", forecast.point);
    assert!(
        forecast
            .lower
            .iter()
            .zip(&forecast.point)
            .zip(&forecast.upper)
            .all(|((l, p), u)| l <= p && p <= u)
    );
}

#[test]
fn a_seasonal_series_too_short_for_two_cycles_is_rejected() {
    let data = vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0];
    assert!(matches!(forecast_seasonal(&data, &[5], 2), Err(AllocationError::InvalidParameter(_))));
}

#[test]
fn a_constant_series_forecasts_flat_with_a_zero_width_interval() {
    // A long constant run sent AutoETS into subnormal arithmetic: seconds
    // per request, and points like 1e-322 instead of 0.
    for value in [0.0, 7.0] {
        let data = vec![value; 9_999];
        let flat = IntervalForecast {
            level: 0.95,
            point: vec![value; 3],
            lower: vec![value; 3],
            upper: vec![value; 3],
        };
        assert_eq!(forecast_time_series(&data, 3).expect("a constant series forecasts"), flat);
        assert_eq!(forecast_seasonal(&data, &[5], 3).expect("a constant series forecasts"), flat);
    }
}

#[test]
fn a_nearly_constant_series_forecasts_its_mean_within_its_range() {
    // Variation below a millionth of the level also sent AutoETS into
    // seconds per request; such a series is answered as flat, with its
    // observed range as the interval.
    let data: Vec<f64> = (0..9_999).map(|i| 7.0 + 1e-9 * f64::from(i % 3) - 1e-9).collect();
    let mean = data.iter().sum::<f64>() / data.len() as f64;
    let band = IntervalForecast {
        level: 0.95,
        point: vec![mean; 2],
        lower: vec![7.0 - 1e-9; 2],
        upper: vec![7.0 + 1e-9; 2],
    };
    assert_eq!(forecast_time_series(&data, 2).expect("a flat series forecasts"), band);
    assert_eq!(forecast_seasonal(&data, &[5], 2).expect("a flat series forecasts"), band);
}

#[test]
fn a_series_that_varies_is_fitted_not_flattened() {
    // Variation of a thousandth of the level is real signal.
    let data: Vec<f64> = (0..200).map(|i| 7.0 + 7e-3 * f64::from(i % 5)).collect();
    let f = forecast_time_series(&data, 2).expect("a series forecasts");
    assert!(f.upper[0] - f.lower[0] > 0.0, "{f:?}");
    let max = data.iter().copied().fold(f64::MIN, f64::max);
    assert!(f.upper[0] != max || f.lower[0] != 7.0, "the band was the observed range: {f:?}");
}

/// A case proptest found (CI, 2026-12-04): 5 assets over 37 days, the
/// first three flat for two days, with floors at 0.189 that leave only
/// 0.056 of the budget free. Mean-variance stopped at the solver's
/// iteration limit instead of returning feasible weights.
#[test]
fn mean_variance_solves_a_tight_floor_found_by_proptest() {
    let rows: Vec<Vec<f64>> = include_str!("fixtures/mean_variance_tight_floor.csv")
        .lines()
        .map(|l| l.split(',').map(|x| x.parse().expect("a number")).collect())
        .collect();
    let flat: Vec<f64> = rows.iter().flatten().copied().collect();
    let returns = Array2::from_shape_vec((rows.len(), 5), flat).expect("a full matrix");
    let c =
        Constraints { max_weight: 0.895_731_536_363_495_7, min_weight: 0.188_736_208_716_589_42 };
    for name in METHODS {
        let a = method(name)
            .allocate(&input(returns.clone(), c))
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        let total: f64 = a.weights.iter().sum();
        assert!((total - 1.0).abs() <= 1e-9, "{name}: sum {total}");
        for w in &a.weights {
            assert!(*w >= c.min_weight - 1e-12 && *w <= c.max_weight + 1e-12, "{name}: {w}");
        }
    }
}

/// Proptest cases per property: 10,000, or `PROPTEST_CASES` if set.
fn cases() -> u32 {
    std::env::var("PROPTEST_CASES").ok().and_then(|v| v.parse().ok()).unwrap_or(10_000)
}

/// A returns matrix of 2 to 8 assets over 30 to 80 periods, each asset
/// with its own scale so the covariance is not near the identity.
fn returns() -> impl Strategy<Value = Array2<f64>> {
    (2usize..=8, 30usize..=80).prop_flat_map(|(n, t)| {
        (prop::collection::vec(-1.0f64..1.0, n * t), prop::collection::vec(0.002f64..0.03, n))
            .prop_map(move |(z, scale)| {
                Array2::from_shape_fn((t, n), |(i, j)| z[i * n + j] * scale[j])
            })
    })
}

/// Bounds that some weights over `n` assets satisfy.
fn constraints(n: usize) -> impl Strategy<Value = Constraints> {
    let nf = n as f64;
    (0.0f64..1.0, 0.0f64..1.0).prop_map(move |(a, b)| {
        let max_weight = 1.0 / nf + a * (1.0 - 1.0 / nf);
        Constraints { max_weight, min_weight: b * (1.0 / nf).min(max_weight) }
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(cases()))]

    /// Every weight is within its bounds (so non-negative and under the
    /// cap) and they sum to 1 within 1e-9, for every method.
    #[test]
    fn every_method_meets_the_bounds_and_the_budget(
        (r, c) in returns().prop_flat_map(|r| { let n = r.ncols(); (Just(r), constraints(n)) })
    ) {
        for name in METHODS {
            match method(name).allocate(&input(r.clone(), c)) {
                Ok(a) => {
                    let total: f64 = a.weights.iter().sum();
                    prop_assert!((total - 1.0).abs() <= 1e-9, "{}: sum {}", name, total);
                    for w in &a.weights {
                        prop_assert!(*w >= 0.0 && *w >= c.min_weight - 1e-12 && *w <= c.max_weight + 1e-12,
                            "{}: {} outside [{}, {}]", name, w, c.min_weight, c.max_weight);
                    }
                }
                Err(e) => prop_assert!(false, "{} failed on feasible input: {}", name, e),
            }
        }
    }

    /// The same input gives bit-identical weights.
    #[test]
    fn every_method_is_deterministic(r in returns()) {
        for name in METHODS {
            let first = method(name).allocate(&input(r.clone(), Constraints::default())).map(|a| a.weights);
            let second = method(name).allocate(&input(r.clone(), Constraints::default())).map(|a| a.weights);
            prop_assert_eq!(first, second, "{}", name);
        }
    }
}

/// Equal correlations tie every HRP distance. Rounding noise in the last
/// bits must not decide the cluster order: near-ties break towards the
/// lowest index, as exact ones do.
#[test]
fn hrp_is_not_moved_by_rounding_noise_on_tied_correlations() {
    use nalufx_engine::allocate::Hrp;
    use nalufx_engine::covariance::Moments;
    let sd = [0.004, 0.006, 0.011, 0.015, 0.009];
    let cov = |noise: f64| {
        Array2::from_shape_fn((5, 5), |(i, j)| {
            let rho = if i == j { 1.0 } else { 0.9 * (1.0 + noise * ((i * 5 + j) % 7) as f64) };
            rho * sd[i] * sd[j]
        })
    };
    let weights = |c: Array2<f64>| {
        let m = Moments { mean: ndarray::Array1::zeros(5), covariance: c, shrinkage: None };
        Hrp.solve(&m, &Constraints::default()).expect("HRP solves").weights
    };
    let exact = weights(cov(0.0));
    for noise in [1e-15, -1e-15, 3e-16] {
        let noisy = weights(cov(noise));
        for (a, b) in exact.iter().zip(&noisy) {
            assert!((a - b).abs() < 1e-12, "noise {noise}: {noisy:?} against {exact:?}");
        }
    }
}
