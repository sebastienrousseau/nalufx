// SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
// SPDX-License-Identifier: MIT OR Apache-2.0

//! `nalufx mcp`, end to end: a JSON-RPC client on the binary's standard
//! input and output, as an agent's MCP client would drive it.

use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

struct Session {
    child: Child,
    stdin: Option<ChildStdin>,
    stdout: BufReader<ChildStdout>,
    next_id: u64,
}

impl Session {
    /// Starts `nalufx mcp` and completes the handshake.
    fn start() -> (Self, Value) {
        let dir = tempfile::tempdir().unwrap();
        let mut child = Command::new(env!("CARGO_BIN_EXE_nalufx"))
            .arg("mcp")
            .current_dir(dir.path())
            .env("HOME", dir.path())
            .env_remove("NALUFX_CONFIG")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("nalufx mcp starts");
        let stdin = child.stdin.take().unwrap();
        let stdout = BufReader::new(child.stdout.take().unwrap());
        let mut s = Self { child, stdin: Some(stdin), stdout, next_id: 1 };
        let info = s.request(
            "initialize",
            json!({
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": { "name": "nalufx-test", "version": "0" }
            }),
        );
        s.send(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
        (s, info)
    }

    fn send(&mut self, message: &Value) {
        let stdin = self.stdin.as_mut().expect("the session is open");
        writeln!(stdin, "{message}").unwrap();
        stdin.flush().unwrap();
    }

    /// Sends a request and returns its response; every line the server
    /// writes must be a JSON-RPC message.
    fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.next_id;
        self.next_id += 1;
        self.send(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        loop {
            let mut line = String::new();
            assert!(self.stdout.read_line(&mut line).unwrap() > 0, "the server closed");
            let message: Value = serde_json::from_str(&line).expect("stdout carries JSON only");
            assert_eq!(message["jsonrpc"], "2.0", "{message}");
            if message["id"] == id {
                return message;
            }
        }
    }

    /// Calls a tool and returns its result (or protocol error) message.
    fn call(&mut self, tool: &str, arguments: Value) -> Value {
        self.request("tools/call", json!({ "name": tool, "arguments": arguments }))
    }
}

impl Drop for Session {
    /// Ends the session as a client does, by closing the server's input,
    /// and waits for it to exit on its own (which also lets it write its
    /// coverage profile); kills it only if it has not gone in 10 seconds.
    fn drop(&mut self) {
        drop(self.stdin.take());
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while std::time::Instant::now() < deadline {
            if let Ok(Some(_)) = self.child.try_wait() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The sample returns as the `data` argument.
fn sample_returns() -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("data/sample-returns.csv");
    let text = std::fs::read_to_string(path).unwrap();
    let mut lines = text.lines();
    let assets: Vec<&str> = lines.next().unwrap().split(',').collect();
    let rows: Vec<Vec<f64>> =
        lines.map(|l| l.split(',').map(|x| x.parse().unwrap()).collect()).collect();
    json!({ "assets": assets, "returns": rows })
}

/// A successful call's structured result, checked against its text twin.
fn structured(response: &Value) -> &Value {
    let result = &response["result"];
    assert_eq!(result["isError"], false, "{response}");
    let text = result["content"][0]["text"].as_str().expect("a text block");
    let parsed: Value = serde_json::from_str(text).expect("the text is the same JSON");
    assert_eq!(&parsed, &result["structuredContent"]);
    &result["structuredContent"]
}

/// A tool error's message.
fn tool_error(response: &Value) -> String {
    assert_eq!(response["result"]["isError"], true, "{response}");
    response["result"]["content"][0]["text"].as_str().unwrap().to_string()
}

#[test]
fn the_handshake_names_the_server_its_tools_and_the_disclaimer() {
    let (_s, info) = Session::start();
    let result = &info["result"];
    assert_eq!(result["serverInfo"]["name"], "nalufx");
    assert_eq!(result["serverInfo"]["version"], env!("CARGO_PKG_VERSION"));
    assert!(result["capabilities"]["tools"].is_object(), "{info}");
    assert!(result["instructions"].as_str().unwrap().contains("not investment advice"));
}

#[test]
fn every_tool_declares_compact_schemas_and_read_only_annotations() {
    let (mut s, _) = Session::start();
    let list = s.request("tools/list", json!({}));
    let tools = list["result"]["tools"].as_array().unwrap();
    let mut names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
    names.sort_unstable();
    assert_eq!(names, ["allocate", "backtest", "explain", "forecast", "stress"]);
    for t in tools {
        assert_eq!(t["inputSchema"]["type"], "object", "{}", t["name"]);
        assert_eq!(t["outputSchema"]["type"], "object", "{}", t["name"]);
        assert_eq!(t["annotations"]["readOnlyHint"], true, "{}", t["name"]);
        assert_eq!(t["annotations"]["openWorldHint"], false, "{}", t["name"]);
        let text = t.to_string();
        assert!(!text.contains("\"format\""), "{}: format annotations", t["name"]);
        assert!(!text.contains("\"oneOf\""), "{}: enum prose", t["name"]);
    }
    // The catalogue's size, which every client pays on every call.
    let bytes: usize = tools.iter().map(|t| t.to_string().len()).sum();
    assert!(bytes < 16_000, "the catalogue grew to {bytes} bytes");
}

#[test]
fn allocate_matches_the_command_line_and_is_deterministic() {
    let (mut s, _) = Session::start();
    let args = json!({ "data": sample_returns(), "setup": { "method": "risk_parity", "max_weight": 0.4 } });
    let first = s.call("allocate", args.clone());
    let a = structured(&first);
    let weights: Vec<f64> =
        a["weights"].as_array().unwrap().iter().map(|w| w.as_f64().unwrap()).collect();
    assert!((weights.iter().sum::<f64>() - 1.0).abs() < 1e-9);
    assert!(weights.iter().all(|w| *w <= 0.4 + 1e-12));
    assert_eq!(a["method"], "risk_parity");
    assert_eq!(&s.call("allocate", args)["result"], &first["result"], "same input, same output");
    // The command line computes the same weights.
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("data/sample-returns.csv");
    let o = Command::new(env!("CARGO_BIN_EXE_nalufx"))
        .args(["allocate", "--file", file.to_str().unwrap(), "--method", "risk-parity"])
        .args(["--max-weight", "0.4", "--json"])
        .output()
        .unwrap();
    let cli: Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(cli["weights"], a["weights"]);
}

#[test]
fn forecast_backtest_stress_and_explain_answer() {
    let (mut s, _) = Session::start();
    let weekly: Vec<f64> = (0..40)
        .map(|i| 100.0 + f64::from(i) * 0.5 + [0.0, 3.0, 1.0, -2.0, 6.0][i as usize % 5])
        .collect();
    let f = s.call("forecast", json!({ "history": weekly, "days": 5, "seasonal": [5] }));
    let f = structured(&f);
    assert_eq!(f["point"].as_array().unwrap().len(), 5);
    assert_eq!(f["level"], 0.95);

    let plain = s.call(
        "forecast",
        json!({ "history": [100.0, 101.5, 101.0, 102.5, 103.0, 102.0, 104.0, 105.5] }),
    );
    assert_eq!(structured(&plain)["point"].as_array().unwrap().len(), 6, "six days by default");

    let all =
        s.call("backtest", json!({ "data": sample_returns(), "lookback": 250, "rebalance": 63 }));
    assert_eq!(structured(&all)["reports"].as_array().unwrap().len(), 5, "every method by default");

    let b = s.call(
        "backtest",
        json!({ "data": sample_returns(), "methods": ["equal_weight", "hrp"], "setup": { "max_weight": 0.4 } }),
    );
    let reports = structured(&b)["reports"].as_array().unwrap().clone();
    assert_eq!(reports.len(), 2);
    assert_eq!(reports[1]["method"], "hrp");

    let plan = json!({
        "buckets": [
            { "name": "operating", "days": 1, "min_weight": 0.1, "assets": ["BOND"] },
            { "name": "reserve", "days": 5, "assets": ["CREDIT", "GOLD"] },
            { "name": "strategic", "days": 30, "assets": ["EQUITY", "SMALL"] }
        ],
        "scenarios": [{ "name": "credit frozen", "frozen": ["CREDIT"], "outflow": { "share": 0.5, "days": 5 } }]
    });
    let st = s.call(
        "stress",
        json!({ "data": sample_returns(), "setup": { "max_weight": 0.4 }, "plan": plan }),
    );
    let st = structured(&st);
    assert_eq!(st["scenarios"][0]["rebalanced"]["weights"][1], 0.0, "CREDIT is frozen");
    assert_eq!(st["horizon_days"], 21);

    for topic in [
        "equal_weight",
        "min_variance",
        "mean_variance",
        "risk_parity",
        "hrp",
        "forecast",
        "backtest",
        "stress",
    ] {
        let e = s.call("explain", json!({ "topic": topic }));
        let text = structured(&e)["text"].as_str().unwrap().to_string();
        assert!(text.ends_with("not investment advice."), "{topic}: {text}");
    }
}

#[test]
fn unusable_input_is_a_tool_error_that_says_why() {
    let (mut s, _) = Session::start();
    let ragged = json!({ "data": { "assets": ["A", "B"], "returns": [[0.01, 0.02], [0.01]] } });
    assert!(tool_error(&s.call("allocate", ragged)).contains("row 1 has 1 values for 2 assets"));
    let many: Vec<String> = (0..501).map(|i| format!("A{i}")).collect();
    let too_many = json!({ "data": { "assets": many, "returns": [] } });
    assert!(tool_error(&s.call("allocate", too_many)).contains("more than the 500"));
    let infeasible = json!({ "data": sample_returns(), "setup": { "max_weight": 0.1 } });
    assert!(tool_error(&s.call("allocate", infeasible)).contains("cannot reach a budget of 1"));
    let short = json!({ "history": [1.0, 2.0, 3.0], "seasonal": [5] });
    assert!(tool_error(&s.call("forecast", short)).contains("two cycles"));
    let long_horizon = json!({ "history": [1.0, 2.0, 3.0], "days": 400 });
    assert!(tool_error(&s.call("forecast", long_horizon)).contains("1 to 366"));
    let bad_plan = json!({ "data": sample_returns(), "plan": { "scenarios": [{ "name": "x", "frozen": ["OIL"] }] } });
    assert!(tool_error(&s.call("stress", bad_plan)).contains("OIL"));
}

/// Arguments that do not match the schema come back as a tool error
/// naming the problem, which the calling model can read and correct
/// (the MCP specification's advice for input validation), and the
/// session carries on.
#[test]
fn malformed_arguments_are_tool_errors_and_the_session_continues() {
    let (mut s, _) = Session::start();
    let typo = tool_error(&s.call("explain", json!({ "topik": "hrp" })));
    assert!(typo.contains("unknown field `topik`, expected `topic`"), "{typo}");
    let wrong_type = tool_error(&s.call("forecast", json!({ "history": "1,2,3" })));
    assert!(wrong_type.contains("history") || wrong_type.contains("sequence"), "{wrong_type}");
    let unknown = s.call("trade", json!({}));
    assert!(unknown["error"].is_object() || unknown["result"]["isError"] == true, "{unknown}");
    // Still serving.
    let e = s.call("explain", json!({ "topic": "hrp" }));
    assert!(structured(&e)["text"].as_str().unwrap().contains("López de Prado"));
}
