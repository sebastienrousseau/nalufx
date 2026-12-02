// SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Stress scenarios and liquidity buckets.
//!
//! A [`StressPlan`] names liquidity buckets (how many days each asset
//! takes to turn into cash, and the least share each bucket must hold)
//! and scenarios that combine four stresses: volatilities multiplied,
//! every correlation set to one value, assets frozen (they can be
//! neither sold nor bought), and an outflow of a share of the portfolio
//! within some days.
//!
//! [`run`] answers each scenario twice: for the portfolio held today,
//! the method's allocation on the unstressed moments; and for the
//! portfolio the method would rebalance to under the scenario, with
//! frozen assets at 0. Bucket minimums are constraints in both.
//!
//! The expected drawdown is that of a driftless random walk with the
//! portfolio's daily volatility `sigma` over the horizon of `days`:
//! `sqrt(pi / 2) * sigma * sqrt(days)` (Magdon-Ismail, Atiya, Pratap and
//! Abu-Mostafa, 2004). It is an approximation that ignores the mean
//! return and fat tails, so it compares scenarios rather than predicting
//! a loss.

use crate::allocate::{
    usable_variances, AllocationInput, Allocator, Constraints, GroupMinimum, GROUP_TOLERANCE,
};
use crate::covariance::Moments;
use crate::AllocationError;
use ndarray::{Array1, Array2};
use serde::{Deserialize, Serialize};

/// A liquidity bucket.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Bucket {
    /// The bucket's name, such as `operating`.
    pub name: String,
    /// Days its assets take to turn into cash.
    pub days: u32,
    /// The least share of the portfolio it must hold.
    #[serde(default)]
    pub min_weight: f64,
    /// Its assets, by name; every asset is in exactly one bucket.
    pub assets: Vec<String>,
}

/// An outflow: a share of the portfolio that must be paid out in cash.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Outflow {
    /// The share of the portfolio, in `(0, 1]`.
    pub share: f64,
    /// The days within which it must be paid.
    pub days: u32,
}

/// A stress scenario; every stress is optional and they combine.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Scenario {
    /// The scenario's name.
    pub name: String,
    /// Every volatility multiplied by this, such as 2 for doubled.
    pub volatility: Option<f64>,
    /// Every correlation between two assets set to this, such as 0.9.
    pub correlation: Option<f64>,
    /// Assets that can be neither sold nor bought.
    #[serde(default)]
    pub frozen: Vec<String>,
    /// Cash that must be paid out.
    pub outflow: Option<Outflow>,
}

/// Buckets, scenarios and the drawdown horizon.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct StressPlan {
    /// The liquidity buckets; none means liquidity is not assessed.
    #[serde(default)]
    pub buckets: Vec<Bucket>,
    /// The scenarios.
    pub scenarios: Vec<Scenario>,
    /// Days over which the expected drawdown is measured.
    #[serde(default = "default_horizon")]
    pub horizon_days: u32,
}

const fn default_horizon() -> u32 {
    21
}

/// Periods per year, for annualising daily volatility.
const PERIODS_PER_YEAR: f64 = 252.0;

/// One portfolio under one scenario.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Exposure {
    /// One weight per asset.
    pub weights: Vec<f64>,
    /// The annualised volatility under the scenario.
    pub annualised_volatility: f64,
    /// The expected maximum drawdown over the horizon (see the module
    /// documentation), as a positive fraction.
    pub expected_drawdown: f64,
    /// The share that can be turned into cash within the outflow's
    /// days, frozen assets excluded; `None` without an outflow.
    pub liquid: Option<f64>,
    /// How much of the outflow the liquid share cannot pay, as a share
    /// of the portfolio; `None` without an outflow.
    pub shortfall: Option<f64>,
}

/// What one scenario does to the held and the rebalanced portfolio.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ScenarioResult {
    /// The scenario as given.
    pub scenario: Scenario,
    /// Today's portfolio under the scenario.
    pub held: Exposure,
    /// The portfolio the method rebalances to under the scenario, with
    /// frozen assets at 0; `None` if no weights meet the constraints.
    pub rebalanced: Option<Exposure>,
    /// Why there is no rebalanced portfolio.
    pub rebalance_error: Option<String>,
}

/// Every scenario's results.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct StressReport {
    /// The method's name.
    pub method: String,
    /// The asset names, in the order of every weight vector.
    pub assets: Vec<String>,
    /// The drawdown horizon, in days.
    pub horizon_days: u32,
    /// The buckets the plan named.
    pub buckets: Vec<Bucket>,
    /// Today's portfolio without stress.
    pub baseline: Exposure,
    /// One entry per scenario, in the plan's order.
    pub scenarios: Vec<ScenarioResult>,
}

/// Runs every scenario of a plan.
///
/// # Errors
///
/// - [`AllocationError::InvalidParameter`] for a plan that names an
///   unknown asset, leaves an asset out of the buckets or puts it in two,
///   has an outflow without buckets, or has a stress out of range
///   (volatility not positive, correlation outside `(-1/(n-1), 1)`, an
///   outflow share outside `(0, 1]`, a horizon of 0 days).
/// - Any error from estimating the moments or from the held allocation,
///   such as [`AllocationError::Infeasible`] for buckets no weights meet.
///   A scenario whose rebalanced allocation fails reports it in
///   [`ScenarioResult::rebalance_error`] instead.
pub fn run(
    allocator: &dyn Allocator,
    input: &AllocationInput,
    plan: &StressPlan,
) -> Result<StressReport, AllocationError> {
    let n = input.assets.len();
    if n != input.returns.ncols() {
        return Err(AllocationError::InputMismatch);
    }
    let days = bucket_days(&input.assets, plan)?;
    let groups = groups(&input.assets, &plan.buckets);
    let moments = input.estimator.estimate(&input.returns)?;
    usable_variances(&moments)?;
    let held = allocate(allocator, &moments, &input.constraints, &groups)?;
    let context = Context { days: &days, horizon: plan.horizon_days };
    let held_setup = Held { weights: &held, constraints: input.constraints, groups: &groups };
    let scenarios = plan
        .scenarios
        .iter()
        .map(|s| scenario_result(allocator, &moments, &held_setup, &context, (&input.assets, s)))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(StressReport {
        method: allocator.name().to_string(),
        assets: input.assets.clone(),
        horizon_days: plan.horizon_days,
        buckets: plan.buckets.clone(),
        baseline: context.exposure(held, &moments, &[], None),
        scenarios,
    })
}

/// Today's portfolio and what it was allocated under.
struct Held<'a> {
    weights: &'a [f64],
    constraints: Constraints,
    groups: &'a [GroupMinimum],
}

/// One scenario, for the held and the rebalanced portfolio.
fn scenario_result(
    allocator: &dyn Allocator,
    moments: &Moments,
    held: &Held<'_>,
    context: &Context<'_>,
    (assets, scenario): (&[String], &Scenario),
) -> Result<ScenarioResult, AllocationError> {
    let frozen = frozen(assets, scenario)?;
    let stressed = stress(moments, scenario)?;
    let rebalanced = rebalance(allocator, &stressed, held.constraints, held.groups, &frozen);
    let (rebalanced, rebalance_error) = match rebalanced {
        Ok(w) => (Some(context.exposure(w, &stressed, &frozen, scenario.outflow)), None),
        Err(e) => (None, Some(e.to_string())),
    };
    Ok(ScenarioResult {
        scenario: scenario.clone(),
        held: context.exposure(held.weights.to_vec(), &stressed, &frozen, scenario.outflow),
        rebalanced,
        rebalance_error,
    })
}

/// What every exposure is measured with.
struct Context<'a> {
    /// Each asset's days to cash; empty without buckets.
    days: &'a [u32],
    /// The drawdown horizon.
    horizon: u32,
}

impl Context<'_> {
    fn exposure(
        &self,
        weights: Vec<f64>,
        moments: &Moments,
        frozen: &[usize],
        outflow: Option<Outflow>,
    ) -> Exposure {
        let w = Array1::from(weights.clone());
        let daily = w.dot(&moments.covariance.dot(&w)).max(0.0).sqrt();
        let liquid = outflow.map(|o| {
            (0..weights.len())
                .filter(|i| !frozen.contains(i) && self.days[*i] <= o.days)
                .map(|i| weights[i])
                .sum::<f64>()
        });
        Exposure {
            annualised_volatility: daily * PERIODS_PER_YEAR.sqrt(),
            expected_drawdown: (std::f64::consts::PI / 2.0).sqrt()
                * daily
                * f64::from(self.horizon).sqrt(),
            shortfall: outflow.zip(liquid).map(|(o, l)| (o.share - l).max(0.0)),
            liquid,
            weights,
        }
    }
}

/// Each asset's days to cash, after checking the plan against the
/// assets; empty when there are no buckets.
fn bucket_days(assets: &[String], plan: &StressPlan) -> Result<Vec<u32>, AllocationError> {
    check_plan(plan)?;
    if plan.buckets.is_empty() {
        return Ok(Vec::new());
    }
    let mut days = vec![None; assets.len()];
    for bucket in &plan.buckets {
        for name in &bucket.assets {
            let i = index(assets, name, &bucket.name)?;
            if days[i].replace(bucket.days).is_some() {
                return Err(invalid(format!("{name} is in more than one bucket")));
            }
        }
    }
    days.iter()
        .zip(assets)
        .map(|(d, name)| d.ok_or_else(|| invalid(format!("{name} is in no liquidity bucket"))))
        .collect()
}

/// The checks that need no assets.
fn check_plan(plan: &StressPlan) -> Result<(), AllocationError> {
    if plan.horizon_days == 0 {
        return Err(invalid("the drawdown horizon is 0 days".into()));
    }
    for s in &plan.scenarios {
        if let Some(o) = s.outflow {
            if plan.buckets.is_empty() {
                return Err(invalid(format!("{}: an outflow needs liquidity buckets", s.name)));
            }
            if !(o.share.is_finite() && o.share > 0.0 && o.share <= 1.0) {
                return Err(invalid(format!("{}: an outflow share must be in (0, 1]", s.name)));
            }
        }
    }
    Ok(())
}

/// The bucket minimums as group constraints, buckets without one left out.
fn groups(assets: &[String], buckets: &[Bucket]) -> Vec<GroupMinimum> {
    buckets
        .iter()
        .filter(|b| b.min_weight > 0.0)
        .map(|b| GroupMinimum {
            name: b.name.clone(),
            members: b.assets.iter().filter_map(|a| assets.iter().position(|x| x == a)).collect(),
            min_weight: b.min_weight,
        })
        .collect()
}

/// The indices of a scenario's frozen assets.
fn frozen(assets: &[String], scenario: &Scenario) -> Result<Vec<usize>, AllocationError> {
    scenario.frozen.iter().map(|name| index(assets, name, &scenario.name)).collect()
}

fn index(assets: &[String], name: &str, owner: &str) -> Result<usize, AllocationError> {
    assets
        .iter()
        .position(|a| a == name)
        .ok_or_else(|| invalid(format!("{owner} names {name}, which is not an asset")))
}

fn invalid(message: String) -> AllocationError {
    AllocationError::InvalidParameter(message)
}

/// The moments under a scenario: volatilities multiplied, then every
/// correlation set, as the scenario asks.
fn stress(moments: &Moments, scenario: &Scenario) -> Result<Moments, AllocationError> {
    let s = &moments.covariance;
    let n = s.nrows();
    check_stress(scenario, n)?;
    let k = scenario.volatility.unwrap_or(1.0);
    let sd: Vec<f64> = s.diag().iter().map(|v| v.max(0.0).sqrt()).collect();
    // The original entries, scaled: no stress gives the covariance back
    // bit for bit, and the diagonal keeps its variances exactly.
    let covariance = Array2::from_shape_fn((n, n), |(i, j)| {
        let entry = match scenario.correlation {
            Some(rho) if i != j => rho * sd[i] * sd[j],
            _ => s[[i, j]],
        };
        k * k * entry
    });
    Ok(Moments { mean: moments.mean.clone(), covariance, shrinkage: moments.shrinkage })
}

/// A volatility multiplier must be positive, and a correlation must keep
/// the matrix positive definite: `-1/(n-1) < rho < 1`.
fn check_stress(scenario: &Scenario, n: usize) -> Result<(), AllocationError> {
    let name = &scenario.name;
    if scenario.volatility.is_some_and(|k| !(k.is_finite() && k > 0.0)) {
        return Err(invalid(format!("{name}: a volatility multiplier must be positive")));
    }
    let floor = if n > 1 { -1.0 / (n as f64 - 1.0) } else { -1.0 };
    if scenario.correlation.is_some_and(|r| !(r.is_finite() && r > floor && r < 1.0)) {
        return Err(invalid(format!(
            "{name}: a correlation must be in ({floor:.3}, 1) for {n} assets"
        )));
    }
    Ok(())
}

/// The method's weights for some moments, bounds and groups.
fn allocate(
    allocator: &dyn Allocator,
    moments: &Moments,
    constraints: &Constraints,
    groups: &[GroupMinimum],
) -> Result<Vec<f64>, AllocationError> {
    let n = moments.mean.len();
    constraints.check(n)?;
    for g in groups {
        g.check(n)?;
    }
    let weights = allocator.solve_with_groups(moments, constraints, groups)?.weights;
    if !weights.iter().all(|w| w.is_finite()) {
        return Err(AllocationError::SolverFailed(format!(
            "{} produced non-finite weights",
            allocator.name()
        )));
    }
    if let Some(g) = groups.iter().find(|g| !g.met_by(&weights, GROUP_TOLERANCE)) {
        return Err(AllocationError::Infeasible(format!("bucket {} is below its minimum", g.name)));
    }
    Ok(weights)
}

/// The rebalanced weights: the method on the assets that are not
/// frozen, with each bucket's minimum met by its members that are not.
fn rebalance(
    allocator: &dyn Allocator,
    moments: &Moments,
    constraints: Constraints,
    groups: &[GroupMinimum],
    frozen: &[usize],
) -> Result<Vec<f64>, AllocationError> {
    let n = moments.mean.len();
    let free: Vec<usize> = (0..n).filter(|i| !frozen.contains(i)).collect();
    let sub_groups = free_groups(groups, &free)?;
    let weights = allocate(allocator, &subset(moments, &free), &constraints, &sub_groups)?;
    let mut full = vec![0.0; n];
    for (&i, w) in free.iter().zip(weights) {
        full[i] = w;
    }
    Ok(full)
}

/// The moments of the `free` assets alone.
fn subset(moments: &Moments, free: &[usize]) -> Moments {
    Moments {
        mean: free.iter().map(|&i| moments.mean[i]).collect(),
        covariance: Array2::from_shape_fn((free.len(), free.len()), |(a, b)| {
            moments.covariance[[free[a], free[b]]]
        }),
        shrinkage: moments.shrinkage,
    }
}

/// The groups over the `free` assets, re-indexed; an error for a group
/// with a minimum and no free member left to meet it.
fn free_groups(
    groups: &[GroupMinimum],
    free: &[usize],
) -> Result<Vec<GroupMinimum>, AllocationError> {
    groups
        .iter()
        .map(|g| {
            let members: Vec<usize> =
                g.members.iter().filter_map(|m| free.iter().position(|f| f == m)).collect();
            // Groups are only made for buckets with a minimum (see
            // `groups`), so a group left with no member cannot be met.
            if members.is_empty() {
                return Err(AllocationError::Infeasible(format!(
                    "bucket {} has no asset left that can be bought",
                    g.name
                )));
            }
            Ok(GroupMinimum { members, ..g.clone() })
        })
        .collect()
}
