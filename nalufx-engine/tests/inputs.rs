// SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Unusable input is an error, never a substitute value: each public
//! entry point refuses what it cannot compute from, and says why.

use nalufx_engine::AllocationError;
use nalufx_engine::allocate::{AllocationInput, Constraints, by_name};
use nalufx_engine::backtest::{BacktestConfig, run};
use nalufx_engine::covariance::CovarianceEstimator;
use nalufx_engine::forecast::forecast_seasonal;
use nalufx_engine::horizon::inverse_volatility;
use nalufx_engine::linalg::{cholesky, solve_spd, symmetric_eigenvalues};
use nalufx_engine::screening::screen;
use ndarray::{Array2, array};

fn returns() -> Array2<f64> {
    array![[0.01, 0.02], [0.03, -0.01], [-0.02, 0.01], [0.00, 0.02], [0.01, -0.02]]
}

fn names(n: usize) -> Vec<String> {
    (0..n).map(|i| format!("A{i}")).collect()
}

#[test]
fn inverse_volatility_refuses_what_it_cannot_weight() {
    assert_eq!(inverse_volatility(&[]), Err(AllocationError::EmptyInput));
    assert_eq!(inverse_volatility(&[1.0, f64::NAN]), Err(AllocationError::InvalidData));
    assert_eq!(inverse_volatility(&[1.0, f64::INFINITY]), Err(AllocationError::InvalidData));
    assert_eq!(inverse_volatility(&[1.0, -0.5]), Err(AllocationError::InvalidData));
    assert_eq!(inverse_volatility(&[1.0, 0.0]), Err(AllocationError::ZeroVolatility));
    // So small that its inverse overflows: zero for any practical purpose.
    assert_eq!(inverse_volatility(&[1.0, 1e-310]), Err(AllocationError::ZeroVolatility));
}

#[test]
fn screening_refuses_mismatched_or_undefined_inputs() {
    let three_columns = array![[0.01, 0.02, 0.0], [0.03, -0.01, 0.0]];
    assert_eq!(
        screen(&names(2), &[1.0, 2.0], &three_columns, 0.0),
        Err(AllocationError::InputMismatch)
    );
    assert_eq!(
        screen(&names(2), &[1.0, 2.0], &returns(), f64::NAN),
        Err(AllocationError::InvalidData)
    );
}

#[test]
fn a_seasonal_forecast_needs_real_periods() {
    let data: Vec<f64> = (0..40).map(f64::from).collect();
    for periods in [&[][..], &[1][..], &[5, 1][..]] {
        assert!(
            matches!(
                forecast_seasonal(&data, periods, 3),
                Err(AllocationError::InvalidParameter(_))
            ),
            "{periods:?}"
        );
    }
}

#[test]
fn linear_algebra_refuses_the_wrong_shapes_and_values() {
    let rectangular = Array2::<f64>::zeros((2, 3));
    assert_eq!(cholesky(&rectangular), Err(AllocationError::InvalidData));
    assert_eq!(symmetric_eigenvalues(&rectangular), Err(AllocationError::InvalidData));
    assert_eq!(
        symmetric_eigenvalues(&array![[1.0, f64::NAN], [f64::NAN, 1.0]]),
        Err(AllocationError::InvalidData)
    );
    let identity = array![[1.0, 0.0], [0.0, 1.0]];
    assert_eq!(
        solve_spd(&identity, array![1.0, 2.0, 3.0].view()),
        Err(AllocationError::InputMismatch)
    );
}

#[test]
fn allocation_refuses_names_that_do_not_match_the_columns() {
    let input = AllocationInput {
        assets: names(3),
        returns: returns(),
        constraints: Constraints::default(),
        estimator: CovarianceEstimator::LedoitWolf,
    };
    for method in ["equal_weight", "min_variance", "hrp"] {
        let allocator = by_name(method, None).expect("a known method");
        assert_eq!(allocator.allocate(&input), Err(AllocationError::InputMismatch), "{method}");
    }
}

#[test]
fn a_matrix_that_is_not_positive_definite_has_no_cholesky_factor() {
    assert!(cholesky(&array![[1.0, 2.0], [2.0, 1.0]]).is_err());
    assert!(cholesky(&array![[0.0, 0.0], [0.0, 1.0]]).is_err());
}

#[test]
fn a_covariance_already_at_its_target_is_not_shrunk() {
    // Two uncorrelated assets with the same variance: the sample
    // covariance is already the scaled identity Ledoit-Wolf shrinks to.
    let r = array![[1.0, 1.0], [1.0, -1.0], [-1.0, 1.0], [-1.0, -1.0]];
    let m = CovarianceEstimator::LedoitWolf.estimate(&r).unwrap();
    assert_eq!(m.shrinkage, Some(0.0));
}

#[test]
fn bounds_that_are_not_numbers_are_refused() {
    for (max_weight, min_weight) in [(f64::NAN, 0.0), (1.0, f64::NAN), (f64::INFINITY, 0.0)] {
        let c = Constraints { max_weight, min_weight };
        assert!(matches!(c.check(2), Err(AllocationError::InvalidParameter(_))), "{c:?}");
    }
}

#[test]
fn screening_keeps_the_assets_at_or_above_the_cutoff() {
    let (kept, columns) = screen(&names(2), &[0.4, 0.6], &returns(), 0.5).unwrap();
    assert_eq!(kept, vec!["A1".to_string()]);
    assert_eq!(columns.column(0).to_vec(), returns().column(1).to_vec());
}

#[test]
fn risk_parity_refuses_an_asset_with_no_variance() {
    let input = AllocationInput {
        assets: names(2),
        returns: array![[0.01, 0.0], [0.03, 0.0], [-0.02, 0.0], [0.00, 0.0]],
        constraints: Constraints::default(),
        estimator: CovarianceEstimator::Sample,
    };
    let rp = by_name("risk_parity", None).expect("risk parity");
    assert_eq!(rp.allocate(&input), Err(AllocationError::ZeroVolatility));
}

#[test]
fn a_backtest_of_flat_returns_has_a_sharpe_ratio_of_zero() {
    // No movement at all: no volatility, so the ratio is defined as 0
    // rather than divided by zero.
    let flat = Array2::<f64>::zeros((6, 2));
    let method = by_name("equal_weight", None).expect("equal weight");
    let config =
        BacktestConfig { lookback: 2, rebalance_every: 2, cost_bps: 0.0, periods_per_year: 252.0 };
    let report = run(
        method.as_ref(),
        &names(2),
        &flat,
        Constraints::default(),
        CovarianceEstimator::Sample,
        config,
    )
    .unwrap();
    assert_eq!(report.annualised_volatility, 0.0);
    assert_eq!(report.sharpe, 0.0);
}

#[test]
fn a_backtest_that_loses_everything_reports_minus_one_hundred_percent() {
    // Both assets fall 100% in the fourth period: the value reaches zero,
    // the weights cannot drift through it, and the annual return is -100%
    // rather than the NaN a fractional power of zero growth would give.
    let crash = array![[0.01, 0.02], [0.02, 0.01], [0.01, -0.01], [-1.0, -1.0], [0.0, 0.0]];
    let method = by_name("equal_weight", None).expect("equal weight");
    let config =
        BacktestConfig { lookback: 2, rebalance_every: 3, cost_bps: 0.0, periods_per_year: 252.0 };
    let report = run(
        method.as_ref(),
        &names(2),
        &crash,
        Constraints::default(),
        CovarianceEstimator::Sample,
        config,
    )
    .unwrap();
    assert_eq!(report.annualised_return, -1.0);
    assert_eq!(report.max_drawdown, 1.0);
}

#[test]
fn hrp_refuses_an_asset_with_no_variance() {
    let input = AllocationInput {
        assets: names(2),
        returns: array![[0.01, 0.0], [0.03, 0.0], [-0.02, 0.0], [0.00, 0.0]],
        constraints: Constraints::default(),
        estimator: CovarianceEstimator::Sample,
    };
    let hrp = by_name("hrp", None).expect("hrp");
    assert_eq!(hrp.allocate(&input), Err(AllocationError::ZeroVolatility));
}

#[test]
fn a_backtest_refuses_costs_and_calendars_that_are_not_numbers() {
    let method = by_name("equal_weight", None).expect("equal weight");
    let base =
        BacktestConfig { lookback: 2, rebalance_every: 1, cost_bps: 10.0, periods_per_year: 252.0 };
    let bad = [
        BacktestConfig { cost_bps: f64::NAN, ..base },
        BacktestConfig { cost_bps: -1.0, ..base },
        BacktestConfig { periods_per_year: 0.0, ..base },
        BacktestConfig { periods_per_year: f64::INFINITY, ..base },
    ];
    for config in bad {
        let r = run(
            method.as_ref(),
            &names(2),
            &returns(),
            Constraints::default(),
            CovarianceEstimator::Sample,
            config,
        );
        assert!(matches!(r, Err(AllocationError::InvalidParameter(_))), "{config:?}: {r:?}");
    }
}
