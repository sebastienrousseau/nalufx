// SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Minimum variance and mean-variance, as quadratic programmes solved
//! with clarabel, a pure-Rust interior-point solver.

use super::{Allocator, Constraints, GroupMinimum, Solution, project};
use crate::AllocationError;
use crate::covariance::Moments;
use clarabel::algebra::CscMatrix;
use clarabel::solver::{DefaultSettings, DefaultSolver, IPSolver, SolverStatus, SupportedConeT};
use ndarray::Array2;

/// The portfolio with the least variance: minimise `w' S w` subject to
/// the bounds and a budget of 1. Expected returns are not used.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MinVariance;

impl Allocator for MinVariance {
    fn name(&self) -> &'static str {
        "min_variance"
    }

    fn params(&self) -> serde_json::Value {
        serde_json::json!({})
    }

    fn solve(
        &self,
        moments: &Moments,
        constraints: &Constraints,
    ) -> Result<Solution, AllocationError> {
        self.solve_with_groups(moments, constraints, &[])
    }

    fn solve_with_groups(
        &self,
        moments: &Moments,
        constraints: &Constraints,
        groups: &[GroupMinimum],
    ) -> Result<Solution, AllocationError> {
        let n = moments.mean.len();
        solve_qp(&moments.covariance, &vec![0.0; n], constraints, groups)
    }
}

/// The Markowitz portfolio: maximise `mu' w - (lambda / 2) w' S w`
/// subject to the bounds and a budget of 1. A larger risk aversion
/// `lambda` moves it towards minimum variance; a smaller one towards the
/// highest-mean asset.
///
/// It depends on the estimated mean returns, which are far noisier than
/// the covariance; out of sample, plain mean-variance often trails equal
/// weight for that reason (DeMiguel, Garlappi and Uppal, 2009, "Optimal
/// versus naive diversification"). NaluFX's own backtest fixture shows
/// it: mean-variance with `lambda = 10` has a Sharpe ratio of 1.49,
/// against 1.52 for equal weight. That is the method working as
/// specified, not a solver fault; a cap, a higher risk aversion or
/// minimum variance (which ignores the means) are the usual remedies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MeanVariance {
    risk_aversion: f64,
}

impl MeanVariance {
    /// The risk aversion used when none is given.
    pub const DEFAULT_RISK_AVERSION: f64 = 10.0;

    /// A mean-variance allocator with this risk aversion.
    ///
    /// # Errors
    ///
    /// [`AllocationError::InvalidParameter`] unless `risk_aversion` is
    /// finite and positive.
    pub fn new(risk_aversion: f64) -> Result<Self, AllocationError> {
        if risk_aversion.is_finite() && risk_aversion > 0.0 {
            Ok(Self { risk_aversion })
        } else {
            Err(AllocationError::InvalidParameter(format!(
                "risk aversion must be finite and positive, not {risk_aversion}"
            )))
        }
    }

    /// The risk aversion.
    #[must_use]
    pub const fn risk_aversion(&self) -> f64 {
        self.risk_aversion
    }
}

impl Allocator for MeanVariance {
    fn name(&self) -> &'static str {
        "mean_variance"
    }

    fn params(&self) -> serde_json::Value {
        serde_json::json!({ "risk_aversion": self.risk_aversion })
    }

    fn solve(
        &self,
        moments: &Moments,
        constraints: &Constraints,
    ) -> Result<Solution, AllocationError> {
        self.solve_with_groups(moments, constraints, &[])
    }

    fn solve_with_groups(
        &self,
        moments: &Moments,
        constraints: &Constraints,
        groups: &[GroupMinimum],
    ) -> Result<Solution, AllocationError> {
        let p = &moments.covariance * self.risk_aversion;
        let q: Vec<f64> = moments.mean.iter().map(|m| -m).collect();
        solve_qp(&p, &q, constraints, groups)
    }
}

/// The weights nearest to `weights`, in Euclidean distance, that meet
/// the bounds, the budget and every group minimum.
pub(crate) fn nearest(
    weights: &[f64],
    constraints: &Constraints,
    groups: &[GroupMinimum],
) -> Result<Vec<f64>, AllocationError> {
    let n = weights.len();
    let q: Vec<f64> = weights.iter().map(|w| -w).collect();
    Ok(solve_qp(&Array2::eye(n), &q, constraints, groups)?.weights)
}

/// Minimises `0.5 w' P w + q' w` subject to `sum(w) = 1`,
/// `min <= w <= max` and, for each group, `sum(w[members]) >= minimum`.
///
/// The problem is first divided by the average of `P`'s diagonal, which
/// leaves the optimum where it is. Daily covariances are about 1e-4, and
/// unscaled the objective was so small that the solver's absolute
/// tolerances stopped it up to 5e-3 away from the optimum (found by the
/// independent reference in `tests/reference.rs`).
///
/// The solver's answer meets the constraints to its tolerance (about
/// 1e-8); it is then projected onto them exactly, which moves it by no
/// more than that tolerance.
fn solve_qp(
    p: &Array2<f64>,
    q: &[f64],
    constraints: &Constraints,
    groups: &[GroupMinimum],
) -> Result<Solution, AllocationError> {
    let n = q.len();
    let scale = problem_scale(p);
    let p = p / scale;
    let q: Vec<f64> = q.iter().map(|v| v / scale).collect();
    let (a, b) = constraint_matrix(n, constraints, groups);
    let cones =
        [SupportedConeT::ZeroConeT(1), SupportedConeT::NonnegativeConeT(2 * n + groups.len())];
    let problem = Problem { p: upper_triangle(&p), q, a, b, cones };
    let (status, iterations, x) = solve_or_retry(&problem)?;
    match status {
        SolverStatus::Solved | SolverStatus::AlmostSolved => Ok(Solution {
            weights: project(&x, constraints)?,
            solver_status: status.to_string(),
            iterations,
            projected: false,
        }),
        SolverStatus::PrimalInfeasible | SolverStatus::AlmostPrimalInfeasible => Err(
            AllocationError::Infeasible(format!("the solver found no feasible weights ({status})")),
        ),
        other => Err(AllocationError::SolverFailed(other.to_string())),
    }
}

/// A scaled problem in clarabel's form.
struct Problem {
    p: CscMatrix<f64>,
    q: Vec<f64>,
    a: CscMatrix<f64>,
    b: Vec<f64>,
    cones: [SupportedConeT<f64>; 2],
}

/// What a solve ended with: its status, iterations and weights.
type Outcome = (SolverStatus, u32, Vec<f64>);

/// Solves with full steps (0.99 of the way to the boundary, clarabel's
/// default and the fastest). On a few tight problems they cycle without
/// closing the gap until the iteration limit (tests/allocation.rs, a
/// case proptest found); a shorter step then converges. Only a stalled
/// solve is retried, so every answer that converged before is unchanged.
fn solve_or_retry(problem: &Problem) -> Result<Outcome, AllocationError> {
    let (status, iterations, x) = solve_with_step(problem, FULL_STEP)?;
    if !matches!(status, SolverStatus::MaxIterations | SolverStatus::InsufficientProgress) {
        return Ok((status, iterations, x));
    }
    let (status, retried, x) = solve_with_step(problem, SHORT_STEP)?;
    Ok((status, iterations + retried, x))
}

/// One clarabel solve, stepping `max_step_fraction` of the way to the
/// boundary.
fn solve_with_step(problem: &Problem, max_step_fraction: f64) -> Result<Outcome, AllocationError> {
    // Iterative refinement re-solves each KKT system to polish it. On
    // the scaled problem it does not change the answer beyond the
    // reference test's tolerance, and it cost a fifth of the solve time
    // (benches/allocate.rs: mean_variance 161 to 131 us on 20 assets).
    let settings = DefaultSettings {
        verbose: false,
        iterative_refinement_enable: false,
        max_step_fraction,
        ..DefaultSettings::default()
    };
    let Problem { p, q, a, b, cones } = problem;
    let mut solver = DefaultSolver::new(p, q, a, b, cones, settings)
        .map_err(|e| AllocationError::SolverFailed(e.to_string()))?;
    solver.solve();
    Ok((solver.solution.status, solver.solution.iterations, solver.solution.x))
}

/// clarabel's default step: 0.99 of the way to the cone's boundary.
const FULL_STEP: f64 = 0.99;
/// The step for a retry after a stalled solve.
const SHORT_STEP: f64 = 0.9;

/// The average of `P`'s diagonal, or 1 if that is not a positive finite
/// number (an all-zero covariance), where scaling would not help.
fn problem_scale(p: &Array2<f64>) -> f64 {
    p.diag().mean().filter(|m| m.is_finite() && *m > 0.0).unwrap_or(1.0)
}

/// The constraints as `A w + s = b` with `s` in the cones: the first row
/// is the budget (`s = 0`), then `w <= max`, `-w <= -min` and, per group,
/// `-sum(w[members]) <= -minimum` (`s >= 0`).
fn constraint_matrix(
    n: usize,
    c: &Constraints,
    groups: &[GroupMinimum],
) -> (CscMatrix<f64>, Vec<f64>) {
    let mut colptr = Vec::with_capacity(n + 1);
    let mut rowval = Vec::with_capacity(3 * n);
    let mut nzval = Vec::with_capacity(3 * n);
    for j in 0..n {
        colptr.push(rowval.len());
        rowval.extend([0, 1 + j, 1 + n + j]);
        nzval.extend([1.0, 1.0, -1.0]);
        let rows = group_rows(j, 1 + 2 * n, groups);
        nzval.extend(std::iter::repeat_n(-1.0, rows.len()));
        rowval.extend(rows);
    }
    colptr.push(rowval.len());
    let mut b = constraint_bounds(n, c);
    b.extend(groups.iter().map(|g| -g.min_weight));
    (CscMatrix::new(1 + 2 * n + groups.len(), n, colptr, rowval, nzval), b)
}

/// The rows, from `first`, of the groups asset `j` belongs to.
fn group_rows(j: usize, first: usize, groups: &[GroupMinimum]) -> Vec<usize> {
    (0..groups.len()).filter(|&g| groups[g].members.contains(&j)).map(|g| first + g).collect()
}

/// The right-hand side: the budget, then `n` caps, then `n` negated floors.
fn constraint_bounds(n: usize, c: &Constraints) -> Vec<f64> {
    std::iter::once(1.0)
        .chain(std::iter::repeat_n(c.max_weight, n))
        .chain(std::iter::repeat_n(-c.min_weight, n))
        .collect()
}

/// The upper triangle of a symmetric matrix, in compressed sparse column
/// form, as clarabel takes its quadratic term.
fn upper_triangle(p: &Array2<f64>) -> CscMatrix<f64> {
    let n = p.nrows();
    let mut colptr = Vec::with_capacity(n + 1);
    let mut rowval = Vec::new();
    let mut nzval = Vec::new();
    for j in 0..n {
        colptr.push(rowval.len());
        for i in 0..=j {
            rowval.push(i);
            nzval.push(p[[i, j]]);
        }
    }
    colptr.push(rowval.len());
    CscMatrix::new(n, n, colptr, rowval, nzval)
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::*;
    use ndarray::{Array1, array};

    fn moments(mean: Array1<f64>, covariance: Array2<f64>) -> Moments {
        Moments { mean, covariance, shrinkage: None }
    }

    /// Two uncorrelated assets with variances 1 and 4: the weights are
    /// proportional to the inverse variances, 0.8 and 0.2.
    #[test]
    fn min_variance_known_answer() {
        let m = moments(array![0.0, 0.0], array![[1.0, 0.0], [0.0, 4.0]]);
        let s = MinVariance.solve(&m, &Constraints::default()).unwrap();
        assert!(
            (s.weights[0] - 0.8).abs() < 1e-7 && (s.weights[1] - 0.2).abs() < 1e-7,
            "{:?}",
            s.weights
        );
        assert_eq!(s.solver_status, "Solved");
    }

    #[test]
    fn min_variance_respects_a_cap() {
        let m = moments(
            array![0.0, 0.0, 0.0],
            array![[1.0, 0.0, 0.0], [0.0, 4.0, 0.0], [0.0, 0.0, 9.0]],
        );
        let c = Constraints { max_weight: 0.5, min_weight: 0.0 };
        let w = MinVariance.solve(&m, &c).unwrap().weights;
        assert!(w.iter().all(|x| *x <= 0.5 && *x >= 0.0), "{w:?}");
        assert!((w[0] - 0.5).abs() < 1e-7, "{w:?}");
        // The rest is split 9:4 between variances 4 and 9: 0.5 * 9/13 and 0.5 * 4/13.
        assert!((w[1] - 0.5 * 9.0 / 13.0).abs() < 1e-6, "{w:?}");
    }

    #[test]
    fn mean_variance_tilts_towards_the_higher_mean() {
        let cov = array![[0.04, 0.0], [0.0, 0.04]];
        let m = moments(array![0.10, 0.05], cov);
        let w =
            MeanVariance::new(10.0).unwrap().solve(&m, &Constraints::default()).unwrap().weights;
        // Unconstrained optimum: w0 - w1 = (0.10 - 0.05) / (10 * 0.04 * 2) * 2 = 0.125 -> 0.5625 / 0.4375.
        assert!((w[0] - 0.5625).abs() < 1e-6 && (w[1] - 0.4375).abs() < 1e-6, "{w:?}");
    }

    #[test]
    fn mean_variance_rejects_a_bad_risk_aversion() {
        for bad in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert!(matches!(MeanVariance::new(bad), Err(AllocationError::InvalidParameter(_))));
        }
    }

    #[test]
    fn the_constraint_matrix_has_the_budget_and_both_bounds() {
        let (a, b) = constraint_matrix(2, &Constraints { max_weight: 0.7, min_weight: 0.1 }, &[]);
        assert_eq!((a.m, a.n), (5, 2));
        assert_eq!(b, vec![1.0, 0.7, 0.7, -0.1, -0.1]);
    }

    /// The scale is the average variance, and 1 where there is none to
    /// divide by, so an all-zero or broken covariance is left as it is.
    #[test]
    fn the_problem_scale_is_the_average_variance_or_one() {
        assert_eq!(problem_scale(&array![[2.0, 0.5], [0.5, 4.0]]), 3.0);
        assert_eq!(problem_scale(&Array2::zeros((2, 2))), 1.0);
        assert_eq!(problem_scale(&array![[f64::NAN, 0.0], [0.0, 1.0]]), 1.0);
    }
}
