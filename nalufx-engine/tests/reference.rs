// SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Every allocator against an independent implementation.
//!
//! `tests/fixtures/allocator_reference.json` holds weights computed by
//! `allocator_reference.py` with algorithms the engine does not use (an
//! exact KKT enumeration for the quadratic programmes and the projection,
//! cyclical coordinate descent for risk parity, scipy's clustering for
//! HRP), on returns both sides build bit for bit from the same LCG.

use nalufx_engine::allocate::{by_name, AllocationInput, Constraints, METHODS};
use nalufx_engine::covariance::CovarianceEstimator;
use ndarray::Array2;
use serde_json::Value;

/// How far each method may differ from its reference, per weight, with
/// what was measured on 2026-12-02 against numpy 2.5.5 and scipy 1.18.1:
///
/// - Equal weight, risk parity and HRP agree to rounding (at most 4e-16).
/// - The quadratic programmes: clarabel's interior point stops near the
///   optimum, the reference is exact; at most 2.4e-7 apart. Before the
///   problem was rescaled (see `solve_qp`) they were up to 4.8e-3 apart.
fn tolerance(method: &str) -> f64 {
    match method {
        "equal_weight" | "risk_parity" | "hrp" => 1e-12,
        _ => 1e-6,
    }
}

fn lcg(seed: u64) -> impl FnMut() -> f64 {
    let mut state = seed;
    move || {
        state =
            state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (state >> 11) as f64 / (1u64 << 53) as f64 - 0.5
    }
}

/// `one_factor_50x5` in the reference script.
fn one_factor_50x5() -> Array2<f64> {
    let mut uniform = lcg(20_261_127);
    let mut x = Array2::zeros((50, 5));
    for mut row in x.rows_mut() {
        let market = uniform();
        for (j, r) in row.iter_mut().enumerate() {
            *r = 0.02 * (0.3 + 0.3 * j as f64) * market + 0.01 * uniform();
        }
    }
    x
}

/// `synthetic` in the reference script and in `tests/support`.
fn synthetic(assets: usize, days: usize) -> Array2<f64> {
    let mut uniform = lcg(20_261_127);
    let mut x = Array2::zeros((days, assets));
    for mut row in x.rows_mut() {
        let market = 0.02 * uniform();
        for (j, r) in row.iter_mut().enumerate() {
            let beta = 0.2 + 1.2 * j as f64 / assets as f64;
            *r = 0.0003 + beta * market + 0.02 * uniform();
        }
    }
    x
}

fn dataset(name: &str) -> Array2<f64> {
    match name {
        "one_factor_50x5" => one_factor_50x5(),
        "synthetic_250x8" => synthetic(8, 250),
        other => panic!("unknown dataset {other}"),
    }
}

fn reference() -> Value {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/allocator_reference.json");
    let text = std::fs::read_to_string(path).expect("the reference file is readable");
    serde_json::from_str(&text).expect("the reference file is JSON")
}

fn floats(v: &Value) -> Vec<f64> {
    v.as_array().expect("an array").iter().map(|x| x.as_f64().expect("a number")).collect()
}

/// The datasets are the ones the reference saw.
#[test]
fn the_datasets_match_the_reference_bit_for_bit() {
    let r = reference();
    for (name, first) in r["first_values"].as_object().expect("first_values") {
        assert_eq!(dataset(name)[[0, 0]], first.as_f64().expect("a number"), "{name}");
    }
}

/// The comparisons that fail, as text, so one run shows all of them.
fn mismatches(case: &Value) -> Vec<String> {
    let name = case["dataset"].as_str().expect("dataset");
    let returns = dataset(name);
    let constraints = Constraints {
        min_weight: case["min_weight"].as_f64().expect("min_weight"),
        max_weight: case["max_weight"].as_f64().expect("max_weight"),
    };
    let input = AllocationInput {
        assets: (0..returns.ncols()).map(|i| format!("A{i}")).collect(),
        returns,
        constraints,
        estimator: CovarianceEstimator::Sample,
    };
    let mut failures = Vec::new();
    for method in METHODS {
        let ours = by_name(method, None).expect("a known method").allocate(&input);
        let ours = ours.unwrap_or_else(|e| panic!("{name} {method}: {e}")).weights;
        let theirs = floats(&case["weights"][method]);
        let worst = ours.iter().zip(&theirs).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
        if worst > tolerance(method) {
            failures.push(format!(
                "{name} [{}, {}] {method}: off by {worst:.1e}\n  ours   {ours:?}\n  theirs {theirs:?}",
                constraints.min_weight, constraints.max_weight
            ));
        }
    }
    failures
}

#[test]
fn every_method_matches_its_independent_reference() {
    let r = reference();
    let cases = r["cases"].as_array().expect("cases");
    assert!(cases.len() >= 4);
    let failures: Vec<String> = cases.iter().flat_map(mismatches).collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
