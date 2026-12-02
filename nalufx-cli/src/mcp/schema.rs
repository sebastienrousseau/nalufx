// SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Compact tool schemas. Every client loads every tool's schemas into
//! its model's context on every call, so they carry only what choosing
//! and calling a tool needs: input schemas keep their field descriptions
//! but list an enum's values without a sentence each (`explain` has
//! those), and output schemas keep their structure without descriptions.
//! Neither keeps `format` annotations such as `double`. Arguments are
//! still checked by deserialising them, so nothing here loosens what the
//! server accepts.

use rmcp::model::{JsonObject, Tool};
use serde_json::Value;
use std::sync::Arc;

/// Compacts a tool's input and output schemas.
pub(super) fn compact(tool: &mut Tool) {
    tool.input_schema = Arc::new(object(compact_value(object_value(&tool.input_schema), true)));
    tool.output_schema = tool
        .output_schema
        .as_ref()
        .map(|o| Arc::new(object(compact_value(object_value(o), false))));
}

fn object_value(o: &JsonObject) -> Value {
    Value::Object(o.clone())
}

fn object(v: Value) -> JsonObject {
    match v {
        Value::Object(o) => o,
        _ => JsonObject::new(),
    }
}

/// One schema node, and everything under it.
fn compact_value(v: Value, keep_descriptions: bool) -> Value {
    match v {
        Value::Object(mut o) => {
            let _ = o.remove("format");
            if !keep_descriptions {
                let _ = o.remove("description");
            }
            if let Some(values) = string_constants(o.get("oneOf")) {
                let _ = o.remove("oneOf");
                let _ = o.insert("type".into(), Value::String("string".into()));
                let _ = o.insert("enum".into(), Value::Array(values));
            }
            Value::Object(
                o.into_iter().map(|(k, v)| (k, compact_value(v, keep_descriptions))).collect(),
            )
        },
        Value::Array(a) => {
            Value::Array(a.into_iter().map(|v| compact_value(v, keep_descriptions)).collect())
        },
        other => other,
    }
}

/// The values of a `oneOf` whose every branch is a string constant.
fn string_constants(one_of: Option<&Value>) -> Option<Vec<Value>> {
    one_of?
        .as_array()?
        .iter()
        .map(|branch| {
            let is_string = branch.get("type").and_then(Value::as_str) == Some("string");
            branch.get("const").filter(|c| is_string && c.is_string()).cloned()
        })
        .collect()
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::*;
    use serde_json::json;

    /// Only a `oneOf` of string constants becomes an `enum`; a mixed one,
    /// or one with a non-string constant, is kept as it is.
    #[test]
    fn only_string_constants_become_an_enum() {
        let strings = json!({ "oneOf": [{ "const": "a", "type": "string" }, { "const": "b", "type": "string" }] });
        assert_eq!(compact_value(strings, true), json!({ "type": "string", "enum": ["a", "b"] }));
        let mixed = json!({ "oneOf": [{ "const": "a", "type": "string" }, { "type": "integer" }] });
        assert_eq!(compact_value(mixed.clone(), true), mixed);
        let number = json!({ "oneOf": [{ "const": 1, "type": "string" }] });
        assert_eq!(compact_value(number.clone(), true), number);
        let typed = json!({ "oneOf": [{ "const": "a", "type": "integer" }] });
        assert_eq!(compact_value(typed.clone(), true), typed);
    }

    #[test]
    fn formats_go_and_descriptions_go_only_from_outputs() {
        let schema = json!({ "type": "number", "format": "double", "description": "d" });
        assert_eq!(
            compact_value(schema.clone(), true),
            json!({ "type": "number", "description": "d" })
        );
        assert_eq!(compact_value(schema, false), json!({ "type": "number" }));
        assert_eq!(object(json!(1)), JsonObject::new());
    }
}
