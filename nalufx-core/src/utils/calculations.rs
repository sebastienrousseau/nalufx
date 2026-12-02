// SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Forecasting and allocation, from [`nalufx_engine`].
//!
//! The maths moved to the `nalufx-engine` crate in 0.0.6. These paths are
//! kept until v0.1.0 so code written against 0.0.5 does not break twice.

pub use nalufx_engine::clustering::perform_clustering;
pub use nalufx_engine::features::extract_features;
pub use nalufx_engine::forecast::{FORECAST_LEVEL, forecast_seasonal, forecast_time_series};
pub use nalufx_engine::horizon::{
    DEFAULT_HORIZON_DAYS, allocate_over_horizon as calculate_optimal_allocation, inverse_volatility,
};
