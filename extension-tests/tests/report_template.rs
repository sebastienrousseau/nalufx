// SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Extension points: a language-model provider written outside
//! nalufx-llms (`LlmProvider`), and a report prompt template of one's
//! own (`report::generate_with`), such as a treasury evidence pack.

use async_trait::async_trait;
use nalufx_llms::error::LlmError;
use nalufx_llms::prompt::{Prompt, PromptId};
use nalufx_llms::provider::{ChatRequest, ChatResponse, LlmProvider, TokenUsage};
use nalufx_llms::report::{self, ReportInput};
use std::sync::Mutex;

/// A provider that answers with a fixed report and keeps what it was asked.
#[derive(Debug, Default)]
struct Recorded {
    asked: Mutex<Vec<ChatRequest>>,
}

const REPLY: &str = r#"{"summary":"Bonds lead the allocation.","rationale":["They are the calmest asset."],"risks":["Rising rates."],"disclaimer":"For research and analysis only; not investment advice."}"#;

#[async_trait]
impl LlmProvider for Recorded {
    fn name(&self) -> &'static str {
        "recorded"
    }

    fn model(&self) -> &str {
        "fixed"
    }

    fn base_url(&self) -> &str {
        "http://127.0.0.1:1"
    }

    async fn complete(&self, request: &ChatRequest) -> Result<ChatResponse, LlmError> {
        self.asked.lock().unwrap().push(request.clone());
        Ok(ChatResponse {
            text: REPLY.into(),
            usage: TokenUsage { input_tokens: 10, output_tokens: 20 },
            model: "fixed".into(),
            provider: "recorded".into(),
        })
    }
}

/// A committee's evidence-pack template: its own words, the same schema.
const EVIDENCE_PACK: &str = "---
name: treasury_evidence_pack
version: 3
---

## System

You write the evidence pack a treasury committee files with each
allocation. Answer with one JSON object matching this schema:
{{schema}}

## User

Portfolio: {{portfolio}}

Computed figures, to be quoted exactly:
{{facts}}

Policy notes from the treasurer: {{context}}
";

fn input() -> ReportInput {
    ReportInput {
        portfolio: "Operating cash".into(),
        facts: serde_json::json!({"method": "min_variance", "weights": [0.8, 0.2]}),
        context: "Keep a month of payroll liquid.".into(),
    }
}

#[tokio::test]
async fn a_report_can_come_from_an_outside_template_and_provider() {
    let provider = Recorded::default();
    let template = Prompt::parse(EVIDENCE_PACK).unwrap();
    let report = report::generate_with(&provider, &input(), &template).await.unwrap();
    assert_eq!(report.prompt, PromptId { name: "treasury_evidence_pack".into(), version: 3 });
    assert_eq!(report.provider, "recorded");
    assert_eq!(report.report.summary, "Bonds lead the allocation.");
    let asked = provider.asked.lock().unwrap();
    let system = asked[0].system.as_deref().unwrap();
    assert!(system.contains("treasury committee") && system.contains("\"summary\""), "{system}");
    let user = &asked[0].messages[0].content;
    assert!(user.contains("80.00%") && user.contains("a month of payroll"), "{user}");
}

#[tokio::test]
async fn a_template_cannot_ask_for_a_value_the_report_does_not_have() {
    let template = Prompt::parse(&EVIDENCE_PACK.replace("{{context}}", "{{password}}")).unwrap();
    let err = report::generate_with(&Recorded::default(), &input(), &template).await.unwrap_err();
    assert!(matches!(&err, LlmError::Config(m) if m.contains("password")), "{err}");
}
