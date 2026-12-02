// SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Euclidean projection onto the bounds with a budget of 1.

use super::Constraints;
use crate::AllocationError;

/// Projects weights onto the bounds while keeping a budget of 1.
///
/// The result is the nearest point, in Euclidean distance, whose weights
/// are within the bounds and sum to 1: `clamp(w_i - tau, min, max)` for
/// the one shift `tau` that makes them sum to 1, found by bisection.
/// Weights already within the bounds and summing to 1 come back unchanged.
///
/// # Errors
///
/// As [`Constraints::check`], and [`AllocationError::InvalidData`] for a
/// weight that is NaN or infinite.
///
/// # Examples
///
/// ```
/// use nalufx_engine::allocate::{project, Constraints};
///
/// let c = Constraints { max_weight: 0.5, min_weight: 0.0 };
/// let w = project(&[0.8, 0.15, 0.05], &c).unwrap();
/// assert_eq!(w[0], 0.5);
/// assert!((w[1] - 0.3).abs() < 1e-12 && (w[2] - 0.2).abs() < 1e-12);
/// ```
pub fn project(weights: &[f64], constraints: &Constraints) -> Result<Vec<f64>, AllocationError> {
    constraints.check(weights.len())?;
    if weights.iter().any(|x| !x.is_finite()) {
        return Err(AllocationError::InvalidData);
    }
    let bounds = (constraints.min_weight, constraints.max_weight);
    let tau = if total(weights, bounds, 0.0) == 1.0 { 0.0 } else { budget_shift(weights, bounds) };
    Ok(weights.iter().map(|w| (w - tau).clamp(bounds.0, bounds.1)).collect())
}

/// The sum of `clamp(w_i - tau, min, max)`; it falls as `tau` rises.
fn total(weights: &[f64], (lo, hi): (f64, f64), tau: f64) -> f64 {
    weights.iter().map(|w| (w - tau).clamp(lo, hi)).sum()
}

/// The shift `tau` at which [`total`] is 1, by bisection between the
/// shift that puts every weight at the cap (`n * max >= 1`) and the one
/// that puts every weight at the floor (`n * min <= 1`).
fn budget_shift(weights: &[f64], (lo, hi): (f64, f64)) -> f64 {
    /// Bisection steps: each halves the bracket, so 200 reach the limit
    /// of f64 resolution from any bracket a weight vector can produce.
    const STEPS: usize = 200;
    let smallest = weights.iter().copied().fold(f64::INFINITY, f64::min);
    let largest = weights.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let (mut below, mut above) = (smallest - hi, largest - lo);
    for _ in 0..STEPS {
        let mid = 0.5 * (below + above);
        if total(weights, (lo, hi), mid) > 1.0 {
            below = mid;
        } else {
            above = mid;
        }
    }
    0.5 * (below + above)
}
