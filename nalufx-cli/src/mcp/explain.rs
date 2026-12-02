// SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
// SPDX-License-Identifier: MIT OR Apache-2.0

//! What `explain` says about each method and command: fixed text, so an
//! agent learns what a figure means without anything being generated.

use super::params::Topic;

/// The explanation of a topic, ending with the disclaimer.
pub(super) fn explain(topic: Topic) -> String {
    format!("{}\n\n{}", text(topic), super::DISCLAIMER)
}

const fn text(topic: Topic) -> &'static str {
    match topic {
        Topic::EqualWeight => {
            "Equal weight gives every asset 1/n. It estimates nothing, so it cannot overfit, \
             and it is the baseline every other method must beat out of sample: estimated \
             means are so noisy that optimised portfolios often trail it (DeMiguel, Garlappi \
             and Uppal, 2009)."
        },
        Topic::MinVariance => {
            "Minimum variance minimises w'Sw subject to the bounds and a budget of 1, solved \
             exactly as a quadratic programme. It ignores expected returns, which makes it the \
             most stable optimised method; it concentrates in the calmest assets, so a cap \
             (max_weight) is the usual guard."
        },
        Topic::MeanVariance => {
            "Mean-variance (Markowitz) maximises mu'w - (lambda/2) w'Sw under the bounds. A \
             larger risk aversion lambda (default 10) moves it towards minimum variance. It \
             leans on estimated mean returns, which are noisy, so out of sample it often trails \
             equal weight; a cap or a higher lambda are the usual remedies."
        },
        Topic::RiskParity => {
            "Risk parity makes every asset contribute the same share of the portfolio's \
             variance, w_i (Sw)_i equal for all i, solved by Newton's method (Spinu, 2013). It \
             uses no expected returns. Weights that break the bounds are projected onto them, \
             which leaves the contributions only approximately equal; the diagnostics say so."
        },
        Topic::Hrp => {
            "Hierarchical risk parity (López de Prado, 2016) clusters the assets by correlation, \
             orders them so similar assets sit together, and splits the budget by recursive \
             bisection in inverse proportion to each half's variance. It inverts no matrix, so \
             it stays stable when the covariance is nearly singular."
        },
        Topic::Forecast => {
            "The forecast fits AutoETS (the exponential smoothing model with the lowest AICc) \
             or, given cycle lengths, MSTL with AutoETS on the trend. Every forecast has a 95% \
             prediction interval under the fitted model. NaluFX's model report measures the \
             out-of-sample error (MASE against a seasonal naive forecast) and how often the \
             interval held; on its synthetic sample data the interval held 90% of the time."
        },
        Topic::Backtest => {
            "A walk-forward backtest re-estimates the method every `rebalance` periods from the \
             previous `lookback` periods alone, lets the weights drift in between, and charges \
             the turnover times the cost. It reports the compound annual return, annualised \
             volatility, the Sharpe ratio (zero risk-free rate), maximum drawdown and annual \
             turnover. Past results only."
        },
        Topic::Stress => {
            "A stress plan names liquidity buckets (days to cash and an optional minimum share, \
             solved as constraints) and scenarios combining a volatility multiplier, one \
             correlation for every pair, frozen assets and an outflow within some days. Each \
             scenario is reported for the portfolio held today and the one the method would \
             rebalance to: volatility, expected drawdown (a driftless random walk's, \
             sqrt(pi/2) sigma sqrt(days), for comparing scenarios rather than predicting a \
             loss) and the liquidity shortfall."
        },
    }
}
