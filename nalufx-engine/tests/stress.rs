// SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Stress scenarios and liquidity buckets: known answers for each
//! stress, bucket minimums for every method, and a golden report.

use nalufx_engine::AllocationError;
use nalufx_engine::allocate::{
    AllocationInput, Allocator, Constraints, GroupMinimum, METHODS, by_name,
};
use nalufx_engine::covariance::CovarianceEstimator;
use nalufx_engine::stress::{Bucket, Outflow, Scenario, StressPlan, StressReport, run};
use ndarray::Array2;

const FIXTURE: &str = include_str!("fixtures/assets_500.csv");

/// BOND, CREDIT, EQUITY, SMALL and GOLD over 500 days, capped at 40%.
fn input() -> AllocationInput {
    let mut lines = FIXTURE.lines();
    let assets: Vec<String> = lines.next().unwrap_or("").split(',').map(str::to_string).collect();
    let flat: Vec<f64> =
        lines.flat_map(|l| l.split(',').map(|x| x.parse::<f64>().expect("a number"))).collect();
    let returns = Array2::from_shape_vec((flat.len() / assets.len(), assets.len()), flat)
        .expect("a full matrix");
    AllocationInput {
        assets,
        returns,
        constraints: Constraints { max_weight: 0.4, min_weight: 0.0 },
        estimator: CovarianceEstimator::LedoitWolf,
    }
}

fn bucket(name: &str, days: u32, min_weight: f64, assets: &[&str]) -> Bucket {
    Bucket {
        name: name.into(),
        days,
        min_weight,
        assets: assets.iter().map(|a| (*a).to_string()).collect(),
    }
}

/// BOND is cash within a day, CREDIT and GOLD within five, the equities
/// within a month.
fn buckets(operating_min: f64) -> Vec<Bucket> {
    vec![
        bucket("operating", 1, operating_min, &["BOND"]),
        bucket("reserve", 5, 0.0, &["CREDIT", "GOLD"]),
        bucket("strategic", 30, 0.0, &["EQUITY", "SMALL"]),
    ]
}

fn scenario(name: &str) -> Scenario {
    Scenario { name: name.into(), ..Scenario::default() }
}

fn plan(scenarios: Vec<Scenario>) -> StressPlan {
    StressPlan { buckets: buckets(0.0), scenarios, horizon_days: 21 }
}

fn method(name: &str) -> Box<dyn Allocator> {
    by_name(name, None).expect("a known method")
}

fn stress_one(name: &str, s: Scenario) -> StressReport {
    run(method(name).as_ref(), &input(), &plan(vec![s])).expect("the plan runs")
}

/// A frozen asset gets weight 0 in the rebalanced portfolio, for every
/// method, and the held portfolio keeps what it had.
#[test]
fn a_frozen_asset_gets_no_weight_when_rebalancing() {
    for name in METHODS {
        let s = Scenario { frozen: vec!["CREDIT".into()], ..scenario("credit frozen") };
        let r = stress_one(name, s);
        let result = &r.scenarios[0];
        let rebalanced = result.rebalanced.as_ref().expect("four assets can be allocated");
        assert_eq!(rebalanced.weights[1], 0.0, "{name}");
        assert!((rebalanced.weights.iter().sum::<f64>() - 1.0).abs() < 1e-9, "{name}");
        assert!(rebalanced.weights.iter().all(|w| *w <= 0.4 + 1e-12), "{name}");
        assert_eq!(result.held.weights, r.baseline.weights, "{name}");
        // Freezing changes no moment: the held risk is the baseline's, exactly.
        assert_eq!(result.held.expected_drawdown, r.baseline.expected_drawdown, "{name}");
    }
}

/// Doubling every volatility doubles the held portfolio's volatility
/// and expected drawdown, and leaves risk-based weights where they were.
#[test]
fn doubled_volatility_doubles_the_held_risk() {
    let s = Scenario { volatility: Some(2.0), ..scenario("volatility doubled") };
    let r = stress_one("min_variance", s);
    let (base, held) = (&r.baseline, &r.scenarios[0].held);
    assert!((held.annualised_volatility - 2.0 * base.annualised_volatility).abs() < 1e-12);
    assert!((held.expected_drawdown - 2.0 * base.expected_drawdown).abs() < 1e-12);
    let rebalanced = &r.scenarios[0].rebalanced.as_ref().unwrap().weights;
    for (a, b) in rebalanced.iter().zip(&base.weights) {
        assert!((a - b).abs() < 1e-6, "{rebalanced:?} against {:?}", base.weights);
    }
}

/// The expected drawdown is sqrt(pi / 2) times the daily volatility
/// times the square root of the horizon.
#[test]
fn the_expected_drawdown_follows_its_formula() {
    let r = stress_one("equal_weight", scenario("none"));
    let daily = r.baseline.annualised_volatility / 252f64.sqrt();
    let expected = (std::f64::consts::PI / 2.0).sqrt() * daily * 21f64.sqrt();
    assert!((r.baseline.expected_drawdown - expected).abs() < 1e-15);
}

/// Correlations of 0.9 raise a long-only portfolio's risk.
#[test]
fn high_correlation_raises_the_held_risk() {
    let s = Scenario { correlation: Some(0.9), ..scenario("correlation 0.9") };
    let r = stress_one("risk_parity", s);
    assert!(r.scenarios[0].held.expected_drawdown > r.baseline.expected_drawdown);
}

/// The liquid share and the shortfall add up: with BOND alone liquid in
/// a day, an outflow of 60% in a day falls short by 60% less BOND.
#[test]
fn a_shortfall_is_the_outflow_less_the_liquid_share() {
    let one_day = Outflow { share: 0.6, days: 1 };
    let r = stress_one("equal_weight", Scenario { outflow: Some(one_day), ..scenario("run") });
    let held = &r.scenarios[0].held;
    assert_eq!(held.liquid, Some(0.2));
    assert!((held.shortfall.unwrap() - 0.4).abs() < 1e-12);
    // Within five days the reserve counts too: 60% liquid, no shortfall.
    let five = Outflow { share: 0.6, days: 5 };
    let r = stress_one("equal_weight", Scenario { outflow: Some(five), ..scenario("slow run") });
    assert!((r.scenarios[0].held.liquid.unwrap() - 0.6).abs() < 1e-12);
    assert_eq!(r.scenarios[0].held.shortfall, Some(0.0));
    assert_eq!(r.baseline.liquid, None);
}

/// A frozen asset is not liquid, however fast its bucket.
#[test]
fn a_frozen_asset_is_not_liquid() {
    let s = Scenario {
        frozen: vec!["BOND".into()],
        outflow: Some(Outflow { share: 0.1, days: 1 }),
        ..scenario("bond market shut")
    };
    let r = stress_one("equal_weight", s);
    assert_eq!(r.scenarios[0].held.liquid, Some(0.0));
    assert_eq!(r.scenarios[0].held.shortfall, Some(0.1));
}

/// A bucket minimum binds for every method: equal weight puts 20% in
/// BOND, and a 35% operating minimum moves it to at least 35%.
#[test]
fn a_bucket_minimum_holds_for_every_method() {
    for name in METHODS {
        let p = StressPlan { buckets: buckets(0.35), ..plan(vec![]) };
        let r = run(method(name).as_ref(), &input(), &p).expect("the plan runs");
        let w = &r.baseline.weights;
        assert!(w[0] >= 0.35 - 1e-7, "{name}: {w:?}");
        assert!((w.iter().sum::<f64>() - 1.0).abs() < 1e-9, "{name}");
        assert!(w.iter().all(|x| *x <= 0.4 + 1e-9 && *x >= -1e-12), "{name}: {w:?}");
    }
}

/// Freezing the operating bucket's only asset leaves its minimum unmet:
/// the scenario says so instead of failing the plan.
#[test]
fn a_minimum_the_free_assets_cannot_meet_is_reported() {
    let p = StressPlan {
        buckets: buckets(0.2),
        ..plan(vec![Scenario { frozen: vec!["BOND".into()], ..scenario("bond frozen") }])
    };
    let r = run(method("min_variance").as_ref(), &input(), &p).expect("the plan runs");
    let s = &r.scenarios[0];
    assert!(s.rebalanced.is_none());
    assert!(s.rebalance_error.as_deref().unwrap_or("").contains("operating"), "{s:?}");
}

#[test]
fn group_minimums_are_checked() {
    let g =
        |members: Vec<usize>, min_weight| GroupMinimum { name: "g".into(), members, min_weight };
    assert!(g(vec![0, 1], 0.5).check(2).is_ok());
    assert!(g(vec![2], 0.5).check(2).is_err());
    assert!(g(vec![0], 1.5).check(2).is_err());
    assert!(g(vec![0], f64::NAN).check(2).is_err());
    assert!(g(vec![0, 1], 0.5).met_by(&[0.3, 0.2], 0.0));
    assert!(!g(vec![0], 0.5).met_by(&[0.3, 0.7], 0.0));
}

/// Plans that cannot be run are typed errors naming the problem.
#[test]
fn unusable_plans_are_typed_errors() {
    let message = |p: StressPlan| match run(method("hrp").as_ref(), &input(), &p) {
        Err(AllocationError::InvalidParameter(m)) => m,
        other => panic!("expected InvalidParameter, got {other:?}"),
    };
    let mut missing = buckets(0.0);
    let _ = missing[2].assets.pop();
    assert!(message(StressPlan { buckets: missing, ..plan(vec![]) }).contains("SMALL"));
    let mut twice = buckets(0.0);
    twice[1].assets.push("BOND".into());
    assert!(message(StressPlan { buckets: twice, ..plan(vec![]) }).contains("more than one"));
    let mut unknown = buckets(0.0);
    unknown[0].assets.push("OIL".into());
    assert!(message(StressPlan { buckets: unknown, ..plan(vec![]) }).contains("OIL"));
    let frozen = Scenario { frozen: vec!["OIL".into()], ..scenario("f") };
    assert!(message(plan(vec![frozen])).contains("OIL"));
    let outflow = Scenario { outflow: Some(Outflow { share: 0.1, days: 1 }), ..scenario("o") };
    let no_buckets = StressPlan { buckets: vec![], ..plan(vec![outflow]) };
    assert!(message(no_buckets).contains("buckets"));
    let big = Scenario { outflow: Some(Outflow { share: 1.5, days: 1 }), ..scenario("b") };
    assert!(message(plan(vec![big])).contains("(0, 1]"));
    let corr = Scenario { correlation: Some(1.0), ..scenario("c") };
    assert!(message(plan(vec![corr])).contains("correlation"));
    let negative = Scenario { correlation: Some(-0.3), ..scenario("n") };
    assert!(message(plan(vec![negative])).contains("-0.250"));
    let vol = Scenario { volatility: Some(0.0), ..scenario("v") };
    assert!(message(plan(vec![vol])).contains("volatility"));
    assert!(message(StressPlan { horizon_days: 0, ..plan(vec![]) }).contains("horizon"));
    let mut mismatched = input();
    let _ = mismatched.assets.pop();
    let r = run(method("hrp").as_ref(), &mismatched, &plan(vec![]));
    assert_eq!(r, Err(AllocationError::InputMismatch));
}

/// The sample plan's report for every method is a golden file. A change
/// to any figure fails here; after reviewing it, run with
/// `UPDATE_GOLDEN=1` to record the new report.
#[test]
fn every_scenario_matches_its_golden_report() {
    let sample = plan(vec![
        Scenario { outflow: Some(Outflow { share: 0.3, days: 10 }), ..scenario("redemptions") },
        Scenario { volatility: Some(2.0), ..scenario("volatility doubled") },
        Scenario { correlation: Some(0.9), ..scenario("correlations at 0.9") },
        Scenario { frozen: vec!["CREDIT".into()], ..scenario("credit frozen") },
    ]);
    let sample = StressPlan { buckets: buckets(0.1), ..sample };
    let reports: Vec<StressReport> = METHODS
        .iter()
        .map(|name| run(method(name).as_ref(), &input(), &sample).expect("the plan runs"))
        .collect();
    let json = serde_json::to_string_pretty(&reports).expect("reports serialise") + "\n";
    let path = format!("{}/tests/fixtures/golden/stress.json", env!("CARGO_MANIFEST_DIR"));
    if std::env::var("UPDATE_GOLDEN").is_ok() {
        std::fs::write(&path, &json).expect("the golden file is writable");
    }
    let golden = std::fs::read_to_string(&path).expect("the golden file exists");
    assert!(golden == json, "stress reports changed; review, then UPDATE_GOLDEN=1");
}
