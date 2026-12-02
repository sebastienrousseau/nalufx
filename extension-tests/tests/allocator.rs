// SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Extension point: an allocation method written outside the engine
//! (`nalufx_engine::allocate::Allocator`) runs through the engine's own
//! input checks, covariance estimation and stress testing.

use nalufx_engine::AllocationError;
use nalufx_engine::allocate::{AllocationInput, Allocator, Constraints, Solution};
use nalufx_engine::covariance::{CovarianceEstimator, Moments};
use nalufx_engine::stress::{self, Scenario, StressPlan};
use ndarray::array;

/// Inverse-volatility weights: a method the engine does not ship.
#[derive(Debug)]
struct InverseVolatility;

impl Allocator for InverseVolatility {
    fn name(&self) -> &'static str {
        "inverse_volatility"
    }

    fn params(&self) -> serde_json::Value {
        serde_json::json!({})
    }

    fn solve(
        &self,
        moments: &Moments,
        _constraints: &Constraints,
    ) -> Result<Solution, AllocationError> {
        let inverse: Vec<f64> = moments.covariance.diag().iter().map(|v| 1.0 / v.sqrt()).collect();
        let total: f64 = inverse.iter().sum();
        Ok(Solution {
            weights: inverse.iter().map(|w| w / total).collect(),
            solver_status: "closed form".into(),
            iterations: 0,
            projected: false,
        })
    }
}

fn input() -> AllocationInput {
    AllocationInput {
        assets: vec!["BONDS".into(), "STOCKS".into()],
        returns: array![
            [0.001, 0.012],
            [0.002, -0.010],
            [-0.001, 0.015],
            [0.001, -0.004],
            [0.000, 0.008],
            [0.001, -0.006]
        ],
        constraints: Constraints::default(),
        estimator: CovarianceEstimator::Sample,
    }
}

#[test]
fn an_outside_method_allocates_through_the_engine() {
    let allocation = InverseVolatility.allocate(&input()).unwrap();
    assert_eq!(allocation.method, "inverse_volatility");
    assert!((allocation.weights.iter().sum::<f64>() - 1.0).abs() < 1e-12);
    assert!(allocation.weights[0] > allocation.weights[1], "bonds are calmer: {allocation:?}");
}

#[test]
fn the_engine_still_checks_an_outside_methods_input() {
    let mut bad = input();
    let _ = bad.assets.pop();
    assert!(matches!(InverseVolatility.allocate(&bad), Err(AllocationError::InputMismatch)));
}

#[test]
fn an_outside_method_can_be_stress_tested() {
    let plan = StressPlan {
        buckets: vec![],
        scenarios: vec![Scenario {
            name: "volatility doubled".into(),
            volatility: Some(2.0),
            ..Default::default()
        }],
        horizon_days: 21,
    };
    let report = stress::run(&InverseVolatility, &input(), &plan).unwrap();
    assert_eq!(report.scenarios.len(), 1);
}
