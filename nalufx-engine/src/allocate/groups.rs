// SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Minimum total weights for groups of assets, such as liquidity buckets.

use crate::AllocationError;
use serde::{Deserialize, Serialize};

/// A least total weight for a group of assets, such as a liquidity
/// bucket that must hold at least 20% of the portfolio.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GroupMinimum {
    /// The group's name, for messages.
    pub name: String,
    /// The members, as indices into the assets.
    pub members: Vec<usize>,
    /// The least total weight the members must have, in `[0, 1]`.
    pub min_weight: f64,
}

impl GroupMinimum {
    /// Checks the group against `n` assets.
    ///
    /// # Errors
    ///
    /// [`AllocationError::InvalidParameter`] if a member is not one of
    /// the `n` assets or the minimum is outside `[0, 1]`.
    pub fn check(&self, n: usize) -> Result<(), AllocationError> {
        if let Some(bad) = self.members.iter().find(|&&i| i >= n) {
            return Err(AllocationError::InvalidParameter(format!(
                "group {} names asset {bad}, but there are {n}",
                self.name
            )));
        }
        if !(self.min_weight.is_finite() && (0.0..=1.0).contains(&self.min_weight)) {
            return Err(AllocationError::InvalidParameter(format!(
                "group {} has a minimum of {}, outside [0, 1]",
                self.name, self.min_weight
            )));
        }
        Ok(())
    }

    /// Whether `weights` give the group its minimum, to within `tolerance`.
    #[must_use]
    pub fn met_by(&self, weights: &[f64], tolerance: f64) -> bool {
        self.members.iter().map(|&i| weights[i]).sum::<f64>() >= self.min_weight - tolerance
    }
}

/// How far a group may fall short of its minimum and still count as
/// meeting it: the solver's tolerance.
pub const GROUP_TOLERANCE: f64 = 1e-7;
