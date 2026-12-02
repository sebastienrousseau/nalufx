// SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Extension point: a stress plan is data (`nalufx_engine::stress::StressPlan`),
//! so a treasury policy's liquidity buckets and counterparty and FX
//! scenarios can be kept as a template outside NaluFX and run as they are.

use nalufx_engine::allocate::{AllocationInput, Constraints, by_name};
use nalufx_engine::covariance::CovarianceEstimator;
use nalufx_engine::stress::{self, StressPlan};
use ndarray::array;

/// A treasury policy template, in the layout `nalufx stress` reads.
const POLICY: &str = r#"
horizon_days = 10

[[buckets]]
name = "operating"
days = 1
min_weight = 0.30
assets = ["DEPOSITS"]

[[buckets]]
name = "reserve"
days = 5
assets = ["TBILLS", "CREDIT"]

[[scenarios]]
name = "counterparty failure"
frozen = ["CREDIT"]

[[scenarios]]
name = "FX shock with payroll due"
volatility = 1.5
outflow = { share = 0.25, days = 3 }
"#;

#[test]
fn a_policy_template_runs_as_a_stress_plan() {
    let plan: StressPlan = toml::from_str(POLICY).unwrap();
    let input = AllocationInput {
        assets: vec!["DEPOSITS".into(), "TBILLS".into(), "CREDIT".into()],
        returns: array![
            [0.0001, 0.0002, 0.0010],
            [0.0001, 0.0001, -0.0020],
            [0.0001, 0.0003, 0.0015],
            [0.0001, 0.0002, -0.0005],
            [0.0001, 0.0001, 0.0008],
            [0.0001, 0.0002, -0.0012]
        ],
        constraints: Constraints::default(),
        estimator: CovarianceEstimator::LedoitWolf,
    };
    let method = by_name("min_variance", None).unwrap();
    let report = stress::run(method.as_ref(), &input, &plan).unwrap();
    let names: Vec<&str> = report.scenarios.iter().map(|s| s.scenario.name.as_str()).collect();
    assert_eq!(names, ["counterparty failure", "FX shock with payroll due"]);
    assert_eq!(report.horizon_days, 10);
}

#[test]
fn a_template_with_a_misspelt_field_is_refused() {
    let misspelt = POLICY.replace("horizon_days", "horizon_dys");
    assert!(toml::from_str::<StressPlan>(&misspelt).is_err());
}
