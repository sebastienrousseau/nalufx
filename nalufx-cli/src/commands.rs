// SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
// SPDX-License-Identifier: MIT OR Apache-2.0

//! What each command does. Everything is checked before anything slow
//! happens: bounds before prices are fetched, a provider's key before a
//! file is read.

use crate::ai;
use crate::cli::{
    AiArgs, AiCommand, AllocateArgs, BacktestArgs, Bounds, Cli, Command, ConfigArgs, ConfigCommand,
    Estimator, ForecastArgs, Method, ReportArgs, ServeArgs, TuiArgs,
};
use crate::error::CliError;
use crate::input;
use crate::settings;
use comfy_table::{presets::UTF8_FULL_CONDENSED, Cell, CellAlignment, Table};
use nalufx_api::config_file::ConfigFile;
use nalufx_engine::allocate::{by_name, Allocation, AllocationInput, Constraints};
use nalufx_engine::backtest::{run, BacktestConfig, BacktestReport};
use nalufx_engine::covariance::CovarianceEstimator;
use nalufx_engine::forecast::{forecast_seasonal, forecast_time_series, IntervalForecast};
use nalufx_llms::adapters::cli::AiTool;
use nalufx_llms::http::Http;
use nalufx_llms::provider::ClientConfig;
use nalufx_llms::registry::{local, PROVIDERS};
use nalufx_llms::report::{generate, Report, ReportInput};
use std::io::{IsTerminal, Write};
use std::path::Path;

/// Runs a command, writing its output to `out`.
///
/// # Errors
///
/// A [`CliError`] with its exit code and a hint.
pub async fn execute(cli: Cli, out: &mut impl Write) -> Result<(), CliError> {
    let config = ai::config_path(cli.config.as_deref());
    let text = dispatch(cli.command, config.as_deref()).await?;
    if text.is_empty() {
        return Ok(());
    }
    writeln!(out, "{text}").map_err(|e| {
        CliError::input(format!("cannot write the output: {e}"), "check the output pipe")
    })
}

/// The output of one command; empty for `serve`, which logs instead.
async fn dispatch(command: Command, config: Option<&Path>) -> Result<String, CliError> {
    match command {
        Command::Allocate(args) => allocate(&args).await,
        Command::Forecast(args) => forecast(&args),
        Command::Backtest(args) => backtest(&args).await,
        Command::Report(args) => report(&args, config).await,
        Command::Ai(args) => ai_command(args, config),
        Command::Methods | Command::Providers => Ok(listing(&command)),
        Command::Serve(args) => serve(&args, config).await,
        Command::Config(args) => config_command(args, config),
        Command::Tui(args) => tui(&args),
    }
}

/// `nalufx methods` or `nalufx providers`.
fn listing(command: &Command) -> String {
    if matches!(command, Command::Methods) {
        methods()
    } else {
        providers()
    }
}

/// `nalufx allocate`.
async fn allocate(args: &AllocateArgs) -> Result<String, CliError> {
    check_allocation(args.method, args.risk_aversion, &args.bounds, args.source.assets.len())?;
    let (assets, returns) = input::returns(&args.source).await?;
    let allocation = allocation(args.method, args.risk_aversion, &args.bounds, assets, returns)?;
    Ok(if args.json { json(&allocation)? } else { allocation_table(&allocation) })
}

/// Checks a method and its bounds for `tickers` assets (0 when not yet
/// known), before any prices are fetched.
pub(crate) fn check_allocation(
    method: Method,
    risk_aversion: Option<f64>,
    bounds: &Bounds,
    tickers: usize,
) -> Result<(), CliError> {
    let _ = by_name(method.engine_name(), risk_aversion)?;
    check_bounds(bounds, tickers)
}

/// The allocation of `returns` by `method` within `bounds`: what
/// `nalufx allocate` and `nalufx tui` both compute.
pub(crate) fn allocation(
    method: Method,
    risk_aversion: Option<f64>,
    bounds: &Bounds,
    assets: Vec<String>,
    returns: ndarray::Array2<f64>,
) -> Result<Allocation, CliError> {
    let input = AllocationInput {
        assets,
        returns,
        constraints: constraints(bounds),
        estimator: estimator(bounds.estimator),
    };
    Ok(by_name(method.engine_name(), risk_aversion)?.allocate(&input)?)
}

/// `nalufx forecast`.
fn forecast(args: &ForecastArgs) -> Result<String, CliError> {
    let forecast = forecast_series(&history(args)?, args.days, &args.seasonal)?;
    Ok(if args.json { json(&forecast)? } else { forecast_table(&forecast) })
}

/// The forecast of `history` for `days`, seasonal when `seasonal` names
/// cycle lengths: what `nalufx forecast` and `nalufx tui` both compute.
pub(crate) fn forecast_series(
    history: &[f64],
    days: u16,
    seasonal: &[u16],
) -> Result<IntervalForecast, CliError> {
    let days = usize::from(days);
    let periods: Vec<usize> = seasonal.iter().map(|p| usize::from(*p)).collect();
    Ok(if periods.is_empty() {
        forecast_time_series(history, days)?
    } else {
        forecast_seasonal(history, &periods, days)?
    })
}

/// The series to forecast, from the file or the command line.
fn history(args: &ForecastArgs) -> Result<Vec<f64>, CliError> {
    match (&args.file, &args.history) {
        (Some(path), _) => input::read_series(path, args.column.as_deref()),
        (None, Some(values)) => Ok(values.clone()),
        (None, None) => {
            Err(CliError::input("no series given", "pass --file PATH or --history 1,2,3,..."))
        },
    }
}

/// `nalufx backtest`.
async fn backtest(args: &BacktestArgs) -> Result<String, CliError> {
    check_bounds(&args.bounds, args.source.assets.len())?;
    let (assets, returns) = input::returns(&args.source).await?;
    let config = BacktestConfig {
        lookback: usize::from(args.lookback),
        rebalance_every: usize::from(args.rebalance),
        cost_bps: args.cost_bps,
        periods_per_year: 252.0,
    };
    let mut reports = Vec::new();
    for method in args.method.methods() {
        let allocator = by_name(method.engine_name(), None)?;
        reports.push(run(
            allocator.as_ref(),
            &assets,
            &returns,
            constraints(&args.bounds),
            estimator(args.bounds.estimator),
            config,
        )?);
    }
    Ok(if args.json { json(&reports)? } else { backtest_table(&reports) })
}

/// `nalufx serve`; prints nothing, since the server logs instead.
async fn serve(args: &ServeArgs, config: Option<&Path>) -> Result<String, CliError> {
    settings::serve(config, args).await?;
    Ok(String::new())
}

/// `nalufx tui`; prints nothing, since the interface drew on the
/// terminal.
fn tui(args: &TuiArgs) -> Result<String, CliError> {
    crate::tui::run(args)?;
    Ok(String::new())
}

/// `nalufx config ...`.
fn config_command(args: ConfigArgs, config: Option<&Path>) -> Result<String, CliError> {
    match args.command {
        ConfigCommand::Check { json } => settings::check(config, json),
    }
}

/// `nalufx ai ...`.
fn ai_command(args: AiArgs, config: Option<&Path>) -> Result<String, CliError> {
    match args.command {
        None => ai::show(config),
        Some(AiCommand::Use { tool }) => ai::use_tool(&tool, config),
    }
}

/// `nalufx report`.
async fn report(args: &ReportArgs, config: Option<&Path>) -> Result<String, CliError> {
    let (name, model, max_tokens) = llm_settings(args, config)?;
    let http = Http::new(ClientConfig::default())?;
    let provider = local(&name, model, max_tokens, http)?;
    let allocation = read_allocation(&args.from)?;
    if let Some(tool) = AiTool::from_name(&name).filter(|_| std::io::stderr().is_terminal()) {
        ai::note(&format!("{} is writing the report...", tool.label()));
    }
    let input = ReportInput {
        portfolio: args.portfolio.clone(),
        facts: serde_json::to_value(&allocation).unwrap_or_default(),
        context: args.context.clone(),
    };
    let report = generate(provider.as_ref(), &input).await?;
    Ok(if args.json { json(&report)? } else { report_text(&report) })
}

/// Who writes the report, its model if one is named, and the token
/// limit: `--provider` (or its variable), else the chosen AI tool
/// (`ai.tool`), else the file's `llm.provider`, else the AI tool
/// installed here.
fn llm_settings(
    args: &ReportArgs,
    config: Option<&Path>,
) -> Result<(String, Option<String>, u32), CliError> {
    let file = settings::file(config)?;
    let name = provider_name(args.provider.as_deref(), &file, config)?;
    // A tool takes a model only when one is asked for here: the file's
    // `llm.model` belongs to an API provider.
    let model = if AiTool::from_name(&name).is_some() {
        args.model.clone().filter(|m| !m.trim().is_empty())
    } else {
        flag_or_file(&args.model, &file, "NALUFX_LLM_MODEL")
    };
    let max_tokens = match args.max_tokens {
        Some(n) => n,
        None => file_max_tokens(&file)?,
    };
    Ok((name, model, max_tokens))
}

/// The report's writer: the flag, else the chosen AI tool, else the
/// file's API provider, else the AI tool installed here.
fn provider_name(
    flag: Option<&str>,
    file: &ConfigFile,
    config: Option<&Path>,
) -> Result<String, CliError> {
    if let Some(name) = flag.filter(|p| !p.trim().is_empty()) {
        return Ok(name.to_string());
    }
    match file.get("NALUFX_LLM_PROVIDER").filter(|_| ai::current(file).is_none()) {
        Some(name) => Ok(name.to_string()),
        None => Ok(ai::choose(file, config)?.name().to_string()),
    }
}

/// The flag's value, or else the file's value for `var`. A blank flag
/// counts as unset, as a blank variable does for the server.
fn flag_or_file(flag: &Option<String>, file: &ConfigFile, var: &str) -> Option<String> {
    flag.clone().filter(|v| !v.trim().is_empty()).or_else(|| file.get(var).map(str::to_string))
}

/// `llm.max_tokens` from the file, or 2048.
fn file_max_tokens(file: &ConfigFile) -> Result<u32, CliError> {
    file.get("NALUFX_LLM_MAX_TOKENS").map_or(Ok(2048), |n| {
        n.parse().map_err(|_| {
            CliError::input(
                format!("llm.max_tokens `{n}` is not a whole number"),
                "fix it in nalufx.toml",
            )
        })
    })
}

/// An allocation as `nalufx allocate --json` prints it.
fn read_allocation(from: &Path) -> Result<Allocation, CliError> {
    let text = input::read_text(from)?;
    serde_json::from_str(&text).map_err(|e| {
        CliError::input(
            format!("{}: not an allocation: {e}", from.display()),
            "pass the output of `nalufx allocate --json`",
        )
    })
}

/// Every method and what it does, as `nalufx methods` and `nalufx tui`
/// list them.
pub(crate) const METHODS: [(Method, &str); 5] = [
    (Method::EqualWeight, "1/n to every asset; the baseline every other method must beat"),
    (Method::MinVariance, "the least-variance portfolio; ignores expected returns (the default)"),
    (Method::MeanVariance, "Markowitz: return against variance, --risk-aversion (default 10)"),
    (Method::RiskParity, "each asset contributes the same share of the variance"),
    (Method::Hrp, "hierarchical risk parity; stable when assets are highly correlated"),
];

/// `nalufx methods`.
fn methods() -> String {
    let mut t = table(&["Method", "What it does"]);
    for (m, what) in METHODS {
        let _ = t.add_row(vec![Cell::new(kebab(m.engine_name())), Cell::new(what)]);
    }
    t.to_string()
}

/// `nalufx providers`: the AI tools on this machine, then the API
/// providers and their keys.
fn providers() -> String {
    let mut t = table(&["Provider", "Needs", "Ready"]);
    for tool in AiTool::ALL {
        let ready = if tool.find().is_some() { "yes" } else { "not installed" };
        let _ = t.add_row(vec![tool.name(), &format!("{}, signed in", tool.label()), ready]);
    }
    for p in PROVIDERS {
        let var = key_variable(p);
        let set = var.map_or("not needed", |v| {
            if std::env::var(v).is_ok_and(|k| !k.is_empty()) {
                "yes"
            } else {
                "no"
            }
        });
        let _ = t.add_row(vec![p, var.unwrap_or("-"), set]);
    }
    format!(
        "{t}\nAn AI tool needs no key and uses its own default model; `nalufx ai` chooses one.\n\
         API providers need --model; agy-api and openai_compatible also need \
         NALUFX_LLM_BASE_URL."
    )
}

/// The environment variable that holds a provider's key, if it needs one.
pub(crate) fn key_variable(provider: &str) -> Option<&'static str> {
    match provider {
        "anthropic" => Some("ANTHROPIC_API_KEY"),
        "gemini" => Some("GEMINI_API_KEY"),
        "openai" => Some("OPENAI_API_KEY"),
        "mistral" => Some("MISTRAL_API_KEY"),
        "agy-api" => Some("AGY_API_KEY"),
        _ => None,
    }
}

/// Rejects bounds no weights can meet, before any price is fetched. With a
/// file the asset count is only known after reading it, so the engine
/// checks again then.
fn check_bounds(bounds: &Bounds, tickers: usize) -> Result<(), CliError> {
    let c = constraints(bounds);
    if bounds.min_weight > bounds.max_weight {
        return Err(CliError::input(
            "--min-weight is above --max-weight",
            "lower --min-weight or raise --max-weight",
        ));
    }
    if tickers > 0 {
        c.check(tickers)?;
    }
    Ok(())
}

fn constraints(b: &Bounds) -> Constraints {
    Constraints { max_weight: b.max_weight, min_weight: b.min_weight }
}

const fn estimator(e: Estimator) -> CovarianceEstimator {
    match e {
        Estimator::LedoitWolf => CovarianceEstimator::LedoitWolf,
        Estimator::Sample => CovarianceEstimator::Sample,
    }
}

/// Pretty JSON.
fn json(value: &impl serde::Serialize) -> Result<String, CliError> {
    serde_json::to_string_pretty(value)
        .map_err(|e| CliError::input(format!("cannot write JSON: {e}"), "report this as a bug"))
}

/// A table with a header.
pub(crate) fn table(header: &[&str]) -> Table {
    let mut t = Table::new();
    let _ = t.load_style(UTF8_FULL_CONDENSED).set_header(header.to_vec());
    t
}

/// `min_variance` as `min-variance`, as the command line spells it.
pub(crate) fn kebab(name: &str) -> String {
    name.replace('_', "-")
}

/// An allocation as a table and a line of diagnostics.
fn allocation_table(a: &Allocation) -> String {
    let mut t = table(&["Asset", "Weight"]);
    for (asset, w) in a.assets.iter().zip(&a.weights) {
        let _ = t.add_row(vec![
            Cell::new(asset),
            Cell::new(format!("{:.2}%", w * 100.0)).set_alignment(CellAlignment::Right),
        ]);
    }
    format!("{} allocation\n{t}\n{}", kebab(&a.method), solver_line(a))
}

/// How the solver did: `nalufx allocate` and `nalufx tui` print this line.
pub(crate) fn solver_line(a: &Allocation) -> String {
    let d = &a.diagnostics;
    let shrinkage = d.shrinkage.map_or_else(|| "none".to_string(), |s| format!("{s:.3}"));
    let projected = if d.projected { "; projected onto the bounds" } else { "" };
    format!(
        "solver {} in {} iterations, covariance condition number {:.1}, shrinkage {shrinkage}{projected}",
        d.solver_status, d.iterations, d.condition_number
    )
}

/// A forecast as a table, one row per day.
fn forecast_table(f: &IntervalForecast) -> String {
    let mut t = table(&["Day", "Forecast", "Lower 95%", "Upper 95%"]);
    for day in 0..f.point.len() {
        let n = |v: f64| Cell::new(format!("{v:.2}")).set_alignment(CellAlignment::Right);
        let _ =
            t.add_row(vec![Cell::new(day + 1), n(f.point[day]), n(f.lower[day]), n(f.upper[day])]);
    }
    t.to_string()
}

/// Backtest reports side by side.
fn backtest_table(reports: &[BacktestReport]) -> String {
    let mut t =
        table(&["Method", "Return/yr", "Volatility/yr", "Sharpe", "Max drawdown", "Turnover/yr"]);
    for r in reports {
        let pct =
            |v: f64| Cell::new(format!("{:.2}%", v * 100.0)).set_alignment(CellAlignment::Right);
        let num = |v: f64| Cell::new(format!("{v:.2}")).set_alignment(CellAlignment::Right);
        let _ = t.add_row(vec![
            Cell::new(kebab(&r.method)),
            pct(r.annualised_return),
            pct(r.annualised_volatility),
            num(r.sharpe),
            pct(r.max_drawdown),
            num(r.annual_turnover),
        ]);
    }
    let c = reports.first().map(|r| r.config);
    let summary = c.map_or_else(String::new, |c| {
        format!("\n{} days after a {}-day lookback, rebalancing every {} days, {} bps per trade; past results only.", reports[0].periods, c.lookback, c.rebalance_every, c.cost_bps)
    });
    format!("{t}{summary}")
}

/// A report as plain text.
fn report_text(r: &Report) -> String {
    let rationale: String = r.report.rationale.iter().map(|p| format!("- {p}\n")).collect();
    let risks: String = r.report.risks.iter().map(|p| format!("- {p}\n")).collect();
    format!(
        "{}\n\nWhy:\n{rationale}\nRisks:\n{risks}\n{}\n\n(written by {}, prompt {} v{})",
        r.report.summary,
        r.report.disclaimer,
        writer(&r.provider, &r.model),
        r.prompt.name,
        r.prompt.version
    )
}

/// Who wrote a report: `Claude Code (claude-opus-5-5)`, `Codex (its
/// default model)`, or `anthropic claude-sonnet-5-5` for an API provider.
fn writer(provider: &str, model: &str) -> String {
    match AiTool::from_name(provider) {
        Some(tool) if model == "default" => format!("{} (its default model)", tool.label()),
        Some(tool) => format!("{} ({model})", tool.label()),
        None => format!("{provider} {model}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_report_names_its_writer_for_people() {
        assert_eq!(writer("claude", "claude-opus-5-5"), "Claude Code (claude-opus-5-5)");
        assert_eq!(writer("agy", "default"), "Antigravity (its default model)");
        assert_eq!(writer("anthropic", "claude-sonnet-5-5"), "anthropic claude-sonnet-5-5");
    }

    #[test]
    fn every_method_and_provider_is_listed() {
        let m = methods();
        for name in ["equal-weight", "min-variance", "mean-variance", "risk-parity", "hrp"] {
            assert!(m.contains(name), "{name}");
        }
        let p = providers();
        for name in PROVIDERS.into_iter().chain(AiTool::ALL.map(AiTool::name)) {
            assert!(p.contains(name), "{name}");
        }
    }

    #[test]
    fn bounds_no_weights_can_meet_are_caught_before_fetching() {
        let b = Bounds { max_weight: 0.2, min_weight: 0.0, estimator: Estimator::LedoitWolf };
        assert_eq!(check_bounds(&b, 3).unwrap_err().exit_code(), 4);
        assert!(check_bounds(&b, 0).is_ok(), "with a file the count is not known yet");
        let crossed = Bounds { max_weight: 0.2, min_weight: 0.3, estimator: Estimator::Sample };
        assert_eq!(check_bounds(&crossed, 0).unwrap_err().exit_code(), 3);
    }
}
