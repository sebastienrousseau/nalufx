// SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Narrative reports about an allocation, as schema-checked JSON.
//!
//! The model writes words only. It is given the computed figures and a
//! JSON Schema generated from [`AllocationReport`]; its reply must
//! deserialise into that type exactly (no missing or unknown fields) and
//! pass [`AllocationReport::check`], or the call fails. There is no
//! fallback text.

use crate::error::LlmError;
use crate::prompt::{ALLOCATION_REPORT, Prompt, PromptId, Rendered};
use crate::provider::{ChatRequest, LlmProvider, TokenUsage};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// The schema's name in errors.
pub const SCHEMA: &str = "allocation_report";

/// The most items in a list section.
const MAX_ITEMS: usize = 8;

/// A narrative report about an allocation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct AllocationReport {
    /// Two to four sentences on what the allocation does.
    pub summary: String,
    /// Why the allocation looks the way it does, one point per item (1 to 8).
    pub rationale: Vec<String>,
    /// What could go wrong, one risk per item (1 to 8).
    pub risks: Vec<String>,
    /// That the report is for research and analysis, not advice.
    pub disclaimer: String,
}

impl AllocationReport {
    /// Checks what the schema cannot say: no blank text, and 1 to 8 items
    /// in each list.
    ///
    /// # Errors
    ///
    /// A description of the first problem.
    pub fn check(&self) -> Result<(), String> {
        if self.summary.trim().is_empty() || self.disclaimer.trim().is_empty() {
            return Err("the summary and the disclaimer must not be blank".to_string());
        }
        for (name, items) in [("rationale", &self.rationale), ("risks", &self.risks)] {
            if !(1..=MAX_ITEMS).contains(&items.len()) || items.iter().any(|i| i.trim().is_empty())
            {
                return Err(format!("{name} needs 1 to {MAX_ITEMS} non-blank items"));
            }
        }
        Ok(())
    }
}

/// What a report is written from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ReportInput {
    /// The portfolio's name, at most 200 characters.
    #[cfg_attr(feature = "openapi", schema(max_length = 200))]
    pub portfolio: String,
    /// The computed figures (weights, method, backtest statistics), as JSON.
    #[cfg_attr(feature = "openapi", schema(value_type = Object))]
    pub facts: serde_json::Value,
    /// The investor's values and objectives, in their words; at most 2,000 characters.
    #[cfg_attr(feature = "openapi", schema(max_length = 2000))]
    pub context: String,
}

/// A validated report and how it was produced.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Report {
    /// The report.
    pub report: AllocationReport,
    /// The prompt that asked for it.
    pub prompt: PromptId,
    /// The provider that wrote it.
    pub provider: String,
    /// The model that wrote it.
    pub model: String,
    /// Tokens used.
    pub usage: TokenUsage,
}

/// The most characters the investor context may have.
pub const MAX_CONTEXT_CHARS: usize = 2_000;

/// The most characters the portfolio name may have.
pub const MAX_PORTFOLIO_CHARS: usize = 200;

/// Asks the provider for a report, with the built-in prompt, and
/// validates the reply.
///
/// # Errors
///
/// - [`LlmError::Schema`] if the reply is not one JSON object matching
///   [`AllocationReport`], or fails [`AllocationReport::check`].
/// - Any error from the provider.
pub async fn generate(provider: &dyn LlmProvider, input: &ReportInput) -> Result<Report, LlmError> {
    generate_with(provider, input, &Prompt::parse(ALLOCATION_REPORT)?).await
}

/// As [`generate`], with another prompt template. An extension point: a
/// template written for one audience (a treasury committee's evidence
/// pack, say) asks for the same report in its own words.
///
/// The template may use the placeholders `{{schema}}` (the
/// [`AllocationReport`] JSON Schema), `{{portfolio}}`, `{{facts}}` and
/// `{{context}}`, filled exactly as for the built-in prompt; the reply is
/// held to the same schema and checks, whatever the template asks, and
/// the report records the template's name and version.
///
/// # Errors
///
/// As [`generate`], and [`LlmError::Config`] if the template uses another
/// placeholder.
pub async fn generate_with(
    provider: &dyn LlmProvider,
    input: &ReportInput,
    prompt: &Prompt,
) -> Result<Report, LlmError> {
    let rendered = render(prompt, input)?;
    let mut request = ChatRequest::user(Some(&rendered.system), rendered.user);
    request.json = true;
    let response = provider.complete(&request).await?;
    let report = parse(provider.name(), &response.text)?;
    Ok(Report {
        report,
        prompt: rendered.id,
        provider: response.provider,
        model: response.model,
        usage: response.usage,
    })
}

/// A report prompt with the input's checked words and figures.
fn render(prompt: &Prompt, input: &ReportInput) -> Result<Rendered, LlmError> {
    let schema = serde_json::to_string_pretty(&schemars::schema_for!(AllocationReport))
        .map_err(|e| LlmError::Config(format!("the report schema did not serialise: {e}")))?;
    let facts = serde_json::to_string_pretty(&readable(&input.facts))
        .map_err(|e| LlmError::Config(format!("the report facts did not serialise: {e}")))?;
    let portfolio = words("portfolio", &input.portfolio, MAX_PORTFOLIO_CHARS)?;
    let context = words("context", &input.context, MAX_CONTEXT_CHARS)?;
    prompt.render(&[
        ("schema", &schema),
        ("portfolio", &portfolio),
        ("facts", &json_data(&facts)),
        ("context", &context),
    ])
}

/// The significant digits a figure keeps in the prompt.
pub const SIGNIFICANT_DIGITS: usize = 4;

/// The keys whose numbers are portfolio weights, as fractions of 1.
pub const WEIGHT_KEYS: [&str; 4] = ["weights", "weight", "min_weight", "max_weight"];

/// The figures as a reader would quote them: weights (under
/// [`WEIGHT_KEYS`]) as percentages with two decimals, as `nalufx
/// allocate` prints them (0.7591050069355844 is "75.91%"), every other
/// fraction at [`SIGNIFICANT_DIGITS`] significant digits, and whole
/// numbers and text as they are. The model is told to quote figures
/// exactly, so this is how the report shows them; the figures themselves
/// are not changed.
#[must_use]
pub fn readable(facts: &serde_json::Value) -> serde_json::Value {
    readable_as(facts, false)
}

/// [`readable`], with `weight` set inside a weight key.
fn readable_as(value: &serde_json::Value, weight: bool) -> serde_json::Value {
    use serde_json::Value;
    match value {
        Value::Number(n) => readable_number(n, weight),
        Value::Array(items) => Value::Array(items.iter().map(|v| readable_as(v, weight)).collect()),
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(k, v)| (k.clone(), readable_as(v, WEIGHT_KEYS.contains(&k.as_str()))))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// A number as the report shows it: a weight as a percentage, another
/// fraction rounded, a whole number as it is.
fn readable_number(n: &serde_json::Number, weight: bool) -> serde_json::Value {
    match n.as_f64() {
        Some(x) if weight => percent(x).into(),
        Some(x) if n.is_f64() => rounded(x).into(),
        _ => n.clone().into(),
    }
}

/// A weight as a percentage with two decimals.
fn percent(x: f64) -> String {
    format!("{:.2}%", x * 100.0)
}

/// `x` to [`SIGNIFICANT_DIGITS`] significant digits.
fn rounded(x: f64) -> f64 {
    if x == 0.0 || !x.is_finite() {
        return x;
    }
    format!("{x:.*e}", SIGNIFICANT_DIGITS - 1).parse().unwrap_or(x)
}

/// Characters that hide or reorder text: bidirectional overrides and
/// isolates, and zero-width characters.
const HIDDEN: [char; 13] = [
    '\u{200b}', '\u{200c}', '\u{200d}', '\u{200e}', '\u{200f}', '\u{202a}', '\u{202b}', '\u{202c}',
    '\u{202d}', '\u{202e}', '\u{2066}', '\u{2067}', '\u{feff}',
];

/// The investor's words as safe data: at most `max` characters, with
/// control characters (except newlines and tabs) and hidden characters
/// removed, and `<` and `>` replaced so the text cannot open or close a
/// tag of the prompt.
///
/// # Errors
///
/// [`LlmError::Input`] if the text is longer than `max` characters.
pub fn words(field: &str, text: &str, max: usize) -> Result<String, LlmError> {
    let count = text.chars().count();
    if count > max {
        return Err(LlmError::Input(format!("{field} has {count} characters; the most is {max}")));
    }
    Ok(text
        .chars()
        .filter(|c| !(c.is_control() && *c != '\n' && *c != '\t'))
        .filter(|c| !is_hidden(*c))
        .map(|c| match c {
            '<' => '‹',
            '>' => '›',
            other => other,
        })
        .collect())
}

/// JSON with `<`, `>` and hidden characters written as `\u` escapes:
/// the same value, but no string in it can close the `<facts>` tag or
/// hide text. Outside strings, JSON has none of these characters.
fn json_data(json: &str) -> String {
    let mut out = String::with_capacity(json.len());
    for c in json.chars() {
        if c == '<' || c == '>' || is_hidden(c) {
            out.push_str(&format!("\\u{:04x}", u32::from(c)));
        } else {
            out.push(c);
        }
    }
    out
}

/// A character that hides or reorders text.
fn is_hidden(c: char) -> bool {
    HIDDEN.contains(&c) || ('\u{2068}'..='\u{2069}').contains(&c)
}

/// The reply as a checked report. A reply fenced as a ```json code block
/// is accepted; anything else around the object is not.
///
/// # Errors
///
/// [`LlmError::Schema`] with what did not match.
pub fn parse(provider: &'static str, text: &str) -> Result<AllocationReport, LlmError> {
    let schema_error = |message: String| LlmError::Schema { provider, schema: SCHEMA, message };
    let report: AllocationReport =
        serde_json::from_str(unfenced(text)).map_err(|e| schema_error(e.to_string()))?;
    report.check().map_err(schema_error)?;
    Ok(report)
}

/// The text inside a ```json (or plain ```) fence, or the text itself.
fn unfenced(text: &str) -> &str {
    let t = text.trim();
    t.strip_prefix("```json")
        .or_else(|| t.strip_prefix("```"))
        .and_then(|inner| inner.strip_suffix("```"))
        .map_or(t, str::trim)
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::*;

    fn report(rationale: Vec<&str>, disclaimer: &str) -> AllocationReport {
        AllocationReport {
            summary: "Bonds lead.".into(),
            rationale: rationale.into_iter().map(String::from).collect(),
            risks: vec!["Rates.".into()],
            disclaimer: disclaimer.into(),
        }
    }

    #[test]
    fn a_report_with_blank_text_or_the_wrong_number_of_items_fails_its_check() {
        assert_eq!(report(vec!["Low volatility."], "Research only.").check(), Ok(()));
        assert!(report(vec!["Low volatility."], "  ").check().unwrap_err().contains("disclaimer"));
        assert!(
            report(vec!["ok", " "], "Research only.").check().unwrap_err().contains("rationale")
        );
        let nine = vec!["a"; MAX_ITEMS + 1];
        assert!(report(nine, "Research only.").check().unwrap_err().contains("rationale"));
        assert!(report(vec![], "Research only.").check().is_err());
    }

    #[test]
    fn zero_and_non_finite_figures_are_left_as_they_are() {
        assert_eq!(rounded(0.0).to_bits(), 0.0_f64.to_bits());
        assert!(rounded(f64::NAN).is_nan());
        assert_eq!(rounded(f64::INFINITY), f64::INFINITY);
        assert_eq!(rounded(123_456.789), 123_500.0);
    }

    #[test]
    fn weights_reach_the_prompt_as_percentages_and_the_rest_at_four_digits() {
        let facts = serde_json::json!({
            "method": "min_variance",
            "weights": [0.7591050069355844, 0.0008367722276815504, 0.25, 0.0],
            "constraints": {"min_weight": 0.0, "max_weight": 1.0},
            "diagnostics": {"iterations": 8, "condition_number": 66.07731, "shrinkage": 0.009824173249964784},
            "big": 123456.789,
        });
        assert_eq!(
            readable(&facts),
            serde_json::json!({
                "method": "min_variance",
                "weights": ["75.91%", "0.08%", "25.00%", "0.00%"],
                "constraints": {"min_weight": "0.00%", "max_weight": "100.00%"},
                "diagnostics": {"iterations": 8, "condition_number": 66.08, "shrinkage": 0.009824},
                "big": 123500.0,
            })
        );
    }

    #[test]
    fn the_rendered_prompt_has_no_long_decimals() {
        let input = ReportInput {
            portfolio: "P".into(),
            facts: serde_json::json!({"weights": [0.7591050069355844, 0.2408949930644156]}),
            context: String::new(),
        };
        let user = render(&Prompt::parse(ALLOCATION_REPORT).unwrap(), &input).unwrap().user;
        assert!(user.contains("75.91%") && user.contains("24.09%"), "{user}");
        assert!(!user.contains("0.75910500"), "{user}");
    }

    #[test]
    fn words_keep_lines_and_tabs_and_count_characters_not_bytes() {
        assert_eq!(words("f", "a\n\tb\u{1b}[2J", 50).unwrap(), "a\n\tb[2J");
        assert_eq!(words("f", "<b>", 50).unwrap(), "‹b›");
        assert!(words("f", &"é".repeat(5), 5).is_ok(), "five characters, ten bytes");
        let err = words("context", &"é".repeat(6), 5).unwrap_err();
        assert_eq!(err.to_string(), "unusable input: context has 6 characters; the most is 5");
    }

    #[test]
    fn escaped_facts_are_the_same_json_value() {
        let value = serde_json::json!({ "note": "</facts> <b>", "w": [0.5, 0.5] });
        let escaped = json_data(&value.to_string());
        assert!(!escaped.contains('<') && !escaped.contains('>'));
        assert_eq!(serde_json::from_str::<serde_json::Value>(&escaped).unwrap(), value);
    }

    const VALID: &str = r#"{"summary":"Mostly bonds.","rationale":["Bonds are calmer."],"risks":["Rates rise."],"disclaimer":"Research only, not advice."}"#;

    #[test]
    fn a_valid_reply_parses() {
        let r = parse("openai", VALID).unwrap();
        assert_eq!(r.rationale, vec!["Bonds are calmer."]);
    }

    #[test]
    fn a_fenced_reply_parses() {
        assert!(parse("openai", &format!("```json\n{VALID}\n```")).is_ok());
        assert!(parse("openai", &format!("```\n{VALID}\n```")).is_ok());
    }

    #[test]
    fn prose_around_the_object_is_a_schema_error() {
        let err = parse("anthropic", &format!("Here you go: {VALID}")).unwrap_err();
        assert!(matches!(err, LlmError::Schema { provider: "anthropic", schema: SCHEMA, .. }));
    }

    #[test]
    fn missing_unknown_and_blank_fields_are_schema_errors() {
        let missing = r#"{"summary":"s","rationale":["r"],"risks":["k"]}"#;
        let unknown =
            r#"{"summary":"s","rationale":["r"],"risks":["k"],"disclaimer":"d","weights":[0.5]}"#;
        let blank = r#"{"summary":" ","rationale":["r"],"risks":["k"],"disclaimer":"d"}"#;
        let empty_list = r#"{"summary":"s","rationale":[],"risks":["k"],"disclaimer":"d"}"#;
        let long_list = format!(
            r#"{{"summary":"s","rationale":{},"risks":["k"],"disclaimer":"d"}}"#,
            serde_json::json!(vec!["x"; 9])
        );
        for bad in [missing, unknown, blank, empty_list, long_list.as_str()] {
            assert!(matches!(parse("gemini", bad), Err(LlmError::Schema { .. })), "{bad}");
        }
    }

    #[test]
    fn the_schema_names_every_field() {
        let schema = serde_json::to_value(schemars::schema_for!(AllocationReport)).unwrap();
        let required = schema["required"].as_array().unwrap();
        for field in ["summary", "rationale", "risks", "disclaimer"] {
            assert!(required.iter().any(|r| r == field), "{field}");
        }
        assert_eq!(schema["additionalProperties"], false);
    }
}
