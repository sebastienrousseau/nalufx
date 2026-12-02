// SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
// SPDX-License-Identifier: MIT OR Apache-2.0

//! `nalufx mcp`: a Model Context Protocol server on standard input and
//! output, so an agent can forecast, allocate, backtest and stress with
//! NaluFX's engine. Every number in a result comes from the engine; the
//! server writes nothing else to standard output.
//!
//! Each tool declares its input and output JSON Schemas and returns its
//! result as structured content. Unusable input or a calculation with no
//! answer is a tool error with the reason, not a protocol error.

mod explain;
pub mod params;
mod schema;

use crate::error::CliError;
use nalufx_engine::allocate::Allocation;
use nalufx_engine::backtest::{run, BacktestConfig, BacktestReport};
use nalufx_engine::forecast::{forecast_seasonal, forecast_time_series, IntervalForecast};
use nalufx_engine::stress::StressReport;
use params::{
    capped, method_names, AllocateParams, BacktestParams, ExplainParams, ForecastParams,
    StressParams, MAX_PERIODS, MAX_SCENARIOS,
};
use rmcp::handler::server::{router::tool::ToolRouter, wrapper::Parameters};
use rmcp::model::{Implementation, ServerCapabilities, ServerConfig};
use rmcp::schemars::{self, JsonSchema};
use rmcp::{tool, tool_handler, tool_router, Json, ServerHandler, ServiceExt};
use serde::Serialize;

/// The disclaimer every NaluFX output carries.
pub const DISCLAIMER: &str = "Research and analysis only; not investment advice.";

/// What the server tells an agent at the handshake.
const INSTRUCTIONS: &str = "NaluFX forecasts cash flows and allocates across assets with \
    deterministic methods: the same input always gives the same output. Pass data inline: \
    returns as fractions, one row per period, oldest first. Call `explain` for what a method \
    or figure means. Research and analysis only; not investment advice.";

/// Several methods' backtests, side by side.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Backtests {
    /// One report per method, in the order asked for.
    pub reports: Vec<BacktestReport>,
}

/// A topic's explanation.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Explanation {
    /// The explanation, ending with the disclaimer.
    pub text: String,
}

/// The server: its tools and nothing else.
#[derive(Clone, Debug)]
pub struct Nalufx {
    tool_router: ToolRouter<Self>,
}

impl Default for Nalufx {
    fn default() -> Self {
        Self::new()
    }
}

#[tool_router(router = tool_router)]
impl Nalufx {
    /// A server with every tool.
    #[must_use]
    pub fn new() -> Self {
        let mut tool_router = Self::tool_router();
        for route in tool_router.map.values_mut() {
            schema::compact(&mut route.attr);
        }
        Self { tool_router }
    }

    /// Weights across assets by one method, within bounds.
    #[tool(
        name = "allocate",
        description = "Weights across assets from their periodic returns, by one method within \
                       per-asset bounds, with the diagnostics that reproduce them.",
        annotations(
            title = "Allocate",
            read_only_hint = true,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn allocate(
        &self,
        Parameters(p): Parameters<AllocateParams>,
    ) -> Result<Json<Allocation>, String> {
        let input = p.setup.input(p.data)?;
        let allocator = p.setup.allocator()?;
        allocator.allocate(&input).map(Json).map_err(|e| e.to_string())
    }

    /// A series' next days with a 95% prediction interval.
    #[tool(
        name = "forecast",
        description = "The next days of a series (such as daily net cash flows) with a 95% \
                       prediction interval: AutoETS, or MSTL when cycle lengths are given.",
        annotations(
            title = "Forecast",
            read_only_hint = true,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn forecast(
        &self,
        Parameters(p): Parameters<ForecastParams>,
    ) -> Result<Json<IntervalForecast>, String> {
        capped("values", p.history.len(), MAX_PERIODS)?;
        let days = usize::from(p.days.unwrap_or(6));
        if !(1..=366).contains(&days) {
            return Err(format!("days must be 1 to 366, not {days}"));
        }
        let periods: Vec<usize> = p.seasonal.iter().map(|&s| usize::from(s)).collect();
        let forecast = if periods.is_empty() {
            forecast_time_series(&p.history, days)
        } else {
            forecast_seasonal(&p.history, &periods, days)
        };
        forecast.map(Json).map_err(|e| e.to_string())
    }

    /// Walk-forward backtests of one or more methods.
    #[tool(
        name = "backtest",
        description = "Walk-forward backtests of allocation methods, net of trading costs: \
                       annual return, volatility, Sharpe ratio, maximum drawdown and turnover. \
                       Past results only.",
        annotations(
            title = "Backtest",
            read_only_hint = true,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn backtest(
        &self,
        Parameters(p): Parameters<BacktestParams>,
    ) -> Result<Json<Backtests>, String> {
        let config = BacktestConfig {
            lookback: usize::from(p.lookback.unwrap_or(120)),
            rebalance_every: usize::from(p.rebalance.unwrap_or(21)),
            cost_bps: p.cost_bps.unwrap_or(10.0),
            periods_per_year: 252.0,
        };
        let names = method_names(&p.methods);
        let input = p.setup.input(p.data)?;
        let reports = names
            .into_iter()
            .map(|name| {
                let allocator = nalufx_engine::allocate::by_name(name, None)?;
                run(
                    allocator.as_ref(),
                    &input.assets,
                    &input.returns,
                    input.constraints,
                    input.estimator,
                    config,
                )
            })
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        Ok(Json(Backtests { reports }))
    }

    /// Stress scenarios and liquidity buckets.
    #[tool(
        name = "stress",
        description = "Stress scenarios (volatility multiplied, correlations set, assets \
                       frozen, an outflow within some days) and liquidity buckets with minimum \
                       shares: each scenario's volatility, expected drawdown and liquidity \
                       shortfall, for the portfolio held and the one rebalanced to.",
        annotations(
            title = "Stress",
            read_only_hint = true,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn stress(
        &self,
        Parameters(p): Parameters<StressParams>,
    ) -> Result<Json<StressReport>, String> {
        capped("scenarios", p.plan.scenarios.len(), MAX_SCENARIOS)?;
        let input = p.setup.input(p.data)?;
        let allocator = p.setup.allocator()?;
        nalufx_engine::stress::run(allocator.as_ref(), &input, &p.plan)
            .map(Json)
            .map_err(|e| e.to_string())
    }

    /// What a method, the forecast, backtests or stress tests mean.
    #[tool(
        name = "explain",
        description = "What an allocation method, the forecast, backtests or stress tests do, \
                       what their figures mean and where they fall short.",
        annotations(
            title = "Explain",
            read_only_hint = true,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn explain(&self, Parameters(p): Parameters<ExplainParams>) -> Json<Explanation> {
        Json(Explanation { text: explain::explain(p.topic) })
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for Nalufx {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(
                Implementation::new("nalufx", env!("CARGO_PKG_VERSION")).with_title("NaluFX"),
            )
            .with_instructions(INSTRUCTIONS)
    }
}

/// Serves MCP on standard input and output until the client disconnects.
///
/// # Errors
///
/// A [`CliError`] if the handshake fails or the session ends abnormally.
pub async fn serve() -> Result<(), CliError> {
    let failed = |e: String| CliError::Runtime {
        message: format!("the MCP session failed: {e}"),
        hint: Some("run nalufx mcp from an MCP client, which speaks on its standard input".into()),
    };
    let service =
        Nalufx::new().serve(rmcp::transport::stdio()).await.map_err(|e| failed(e.to_string()))?;
    let _ = service.waiting().await.map_err(|e| failed(e.to_string()))?;
    Ok(())
}
