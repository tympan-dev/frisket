//! Stateless JSON-RPC 2.0 MCP server over stdin/stdout (`frisket mcp`).
//!
//! Exposes six read-only, in-memory tools over `frisket-engine`:
//! - `guide`: returns `frisket guide` (docs) or `frisket guide slides` (16:9 decks)
//! - `check`: returns the verified JSON `Report` (documents or 16:9 decks, optional `--before` diff)
//! - `fix`: runs monotone auto-repair in memory and returns `{ source, changed, applied, rounds, report }`
//! - `fmt`: returns canonically formatted Strict Semantic Markdown
//! - `render`: returns checked `.html`, `.typ`, `.docx`, `.pptx`, or `.pdf` in memory
//! - `reconcile`: computes a comment-safe Google Docs/Slides `PatchBundle` against a live snapshot
//!
//! Zero files are read from or written to disk; auxiliary Tympan `.toml` diagrams and PNGs are
//! passed explicitly in the optional `files` map.

use std::io::{self, BufRead, Write};
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use frisket_engine::{
    GUIDE, GUIDE_SLIDES, HARD_MAX_ROUNDS, check_against_before, check_deck_with_assets,
    check_source_with_assets, fix_source, format_source, is_deck_source, reconcile_doc_empty,
    reconcile_snapshot_json_for_tab,
};

use crate::apps_script::{DeployMode, TargetKind, generate_bundle};
use crate::mcp_render::{assets_from_args, call_render};

const DEFAULT_PROTOCOL: &str = "2024-11-05";
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Run the stdio JSON-RPC 2.0 MCP loop until EOF, flushing each response line immediately.
pub(crate) fn serve() -> ExitCode {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = stdout.lock();
    for line_res in stdin.lock().lines() {
        let Ok(line) = line_res else {
            return ExitCode::from(2);
        };
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(reply) = handle_line(trimmed) {
            let Ok(encoded) = serde_json::to_string(&reply) else {
                continue;
            };
            if writeln!(out, "{encoded}").is_err() || out.flush().is_err() {
                return ExitCode::from(2);
            }
        }
    }
    ExitCode::SUCCESS
}

/// Handle one JSON-RPC 2.0 request or notification line (`None` for notifications).
pub(crate) fn handle_line(line: &str) -> Option<Value> {
    let req: Value = match serde_json::from_str(line) {
        Ok(v) => v,
        Err(err) => {
            return Some(rpc_error(
                Value::Null,
                -32700,
                &format!("Parse error: {err}"),
            ));
        }
    };
    let Some(obj) = req.as_object() else {
        return Some(rpc_error(Value::Null, -32600, "Invalid Request"));
    };
    let id = obj.get("id").cloned();
    let Some(method) = obj.get("method").and_then(Value::as_str) else {
        return id.map(|i| rpc_error(i, -32600, "Missing method"));
    };
    let params = obj.get("params");
    let id = id?;

    match method {
        "initialize" => {
            let proto = params
                .and_then(|p| p.get("protocolVersion"))
                .and_then(Value::as_str)
                .unwrap_or(DEFAULT_PROTOCOL);
            Some(rpc_ok(
                id,
                json!({
                    "protocolVersion": proto,
                    "capabilities": { "tools": {} },
                    "serverInfo": { "name": "frisket", "version": VERSION }
                }),
            ))
        }
        "ping" => Some(rpc_ok(id, json!({}))),
        "tools/list" => Some(rpc_ok(id, json!({ "tools": tool_definitions() }))),
        "tools/call" => Some(handle_tool_call(id, params)),
        _ => Some(rpc_error(
            id,
            -32601,
            &format!("Method not found: {method}"),
        )),
    }
}

fn handle_tool_call(id: Value, params: Option<&Value>) -> Value {
    let Some(obj) = params.and_then(Value::as_object) else {
        return rpc_error(id, -32602, "tools/call requires params object");
    };
    let Some(name) = obj.get("name").and_then(Value::as_str) else {
        return rpc_error(id, -32602, "tools/call requires string `name`");
    };
    let args = obj.get("arguments").and_then(Value::as_object);
    match name {
        "guide" => call_guide(id, args),
        "check" => call_check(id, args),
        "fix" => call_fix(id, args),
        "fmt" => call_fmt(id, args),
        "render" => call_render(id, args),
        "reconcile" => call_reconcile(id, args),
        "apps_script" => call_apps_script(id, args),
        _ => rpc_error(id, -32602, &format!("Unknown tool: {name}")),
    }
}

fn call_guide(id: Value, args: Option<&Map<String, Value>>) -> Value {
    let topic = args
        .and_then(|a| a.get("topic"))
        .and_then(Value::as_str)
        .unwrap_or("docs");
    let text = match topic {
        "" | "docs" | "documents" => GUIDE,
        "slides" | "deck" => GUIDE_SLIDES,
        other => {
            return rpc_error(
                id,
                -32602,
                &format!("unknown guide topic `{other}`; expected `docs` or `slides`"),
            );
        }
    };
    tool_text_ok(id, text.to_owned())
}

fn call_check(id: Value, args: Option<&Map<String, Value>>) -> Value {
    let Some(source) = args.and_then(|a| a.get("source")).and_then(Value::as_str) else {
        return rpc_error(id, -32602, "check requires string `source`");
    };
    let before = args.and_then(|a| a.get("before")).and_then(Value::as_str);
    let assets = assets_from_args(args);
    let (_, report) = if let Some(old) = before {
        check_against_before("before.md", old, source, &assets)
    } else if is_deck_source(source) {
        let (_, r) = check_deck_with_assets(source, &assets);
        (None, r)
    } else {
        check_source_with_assets(source, &assets)
    };
    tool_text_ok(id, serde_json::to_string(&report).unwrap_or_default())
}

fn call_fix(id: Value, args: Option<&Map<String, Value>>) -> Value {
    let Some(source) = args.and_then(|a| a.get("source")).and_then(Value::as_str) else {
        return rpc_error(id, -32602, "fix requires string `source`");
    };
    let assets = assets_from_args(args);
    let outcome = fix_source(source, &assets, HARD_MAX_ROUNDS);
    tool_text_ok(id, serde_json::to_string(&outcome).unwrap_or_default())
}

fn call_fmt(id: Value, args: Option<&Map<String, Value>>) -> Value {
    let Some(source) = args.and_then(|a| a.get("source")).and_then(Value::as_str) else {
        return rpc_error(id, -32602, "fmt requires string `source`");
    };
    let (formatted, report) = format_source(source);
    let body = json!({ "ok": formatted.is_some(), "source": formatted, "report": report });
    tool_text_ok(id, serde_json::to_string(&body).unwrap_or_default())
}

fn call_reconcile(id: Value, args: Option<&Map<String, Value>>) -> Value {
    let Some(source) = args.and_then(|a| a.get("source")).and_then(Value::as_str) else {
        return rpc_error(id, -32602, "reconcile requires string `source`");
    };
    let empty = args
        .and_then(|a| a.get("empty"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let tab = args.and_then(|a| a.get("tab")).and_then(Value::as_str);
    let assets = assets_from_args(args);
    let (patch, report) = if empty {
        if is_deck_source(source) {
            return rpc_error(
                id,
                -32602,
                "`empty: true` applies to Google Docs only; render decks to `.pptx` (`File > Import slides`) and export `slide-baseline.json` via the `apps_script` (`slides`) sidebar",
            );
        }
        let (_, json_opt, rep) = reconcile_doc_empty(source, &assets, tab.map(str::to_owned));
        (json_opt, rep)
    } else {
        let Some(snapshot) = args.and_then(|a| a.get("snapshot")).and_then(Value::as_str) else {
            return rpc_error(
                id,
                -32602,
                "reconcile requires string `snapshot` (exported via the `apps_script` sidebar) or `empty: true` (for a blank Google Doc)",
            );
        };
        reconcile_snapshot_json_for_tab(snapshot, source, &assets, tab)
    };
    let body = json!({ "ok": report.ok, "patch": patch, "report": report });
    tool_text_ok(id, serde_json::to_string(&body).unwrap_or_default())
}

fn call_apps_script(id: Value, args: Option<&Map<String, Value>>) -> Value {
    let target_str = args
        .and_then(|a| a.get("target"))
        .and_then(Value::as_str)
        .unwrap_or("docs");
    let target = match target_str {
        "docs" => TargetKind::Docs,
        "slides" => TargetKind::Slides,
        other => {
            return rpc_error(
                id,
                -32602,
                &format!("unknown apps_script target `{other}`; expected `docs` or `slides`"),
            );
        }
    };
    let mode_str = args
        .and_then(|a| a.get("mode"))
        .and_then(Value::as_str)
        .unwrap_or("standalone");
    let mode = match mode_str {
        "standalone" => DeployMode::Standalone,
        "library" => DeployMode::Library,
        "stub" => DeployMode::Stub,
        other => {
            return rpc_error(
                id,
                -32602,
                &format!(
                    "unknown apps_script mode `{other}`; expected `standalone`, `library`, or `stub`"
                ),
            );
        }
    };
    let library_id = args
        .and_then(|a| a.get("library_id"))
        .and_then(Value::as_str);
    let bundle = generate_bundle(target, mode, library_id);
    let body = json!({
        "target": target_str,
        "mode": mode_str,
        "script_filename": bundle.script_filename,
        "script_source": bundle.script_source,
        "manifest_json": bundle.manifest_json
    });
    tool_text_ok(id, serde_json::to_string(&body).unwrap_or_default())
}

fn tool_text_ok(id: Value, text: String) -> Value {
    rpc_ok(
        id,
        json!({
            "content": [{ "type": "text", "text": text }],
            "isError": false
        }),
    )
}

fn rpc_ok(id: Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

fn rpc_error(id: Value, code: i32, message: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": { "code": code, "message": message }
    })
}

fn tool_definitions() -> Value {
    json!([
        {
            "name": "guide",
            "description": "Return Frisket's compiled-in Strict Semantic Markdown authoring guide (`docs` or `slides`).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "topic": { "type": "string", "enum": ["docs", "slides"] }
                }
            }
        },
        {
            "name": "check",
            "description": "Validate a Frisket document or 16:9 slide deck against syntax, semantic, kit, and Lean-4 layout kernels.",
            "inputSchema": {
                "type": "object",
                "required": ["source"],
                "properties": {
                    "source": { "type": "string" },
                    "before": { "type": "string" },
                    "files": { "type": "object", "additionalProperties": { "type": "string" } }
                }
            }
        },
        {
            "name": "fix",
            "description": "Apply monotone tried fixes to a Frisket document in memory.",
            "inputSchema": {
                "type": "object",
                "required": ["source"],
                "properties": {
                    "source": { "type": "string" },
                    "files": { "type": "object", "additionalProperties": { "type": "string" } }
                }
            }
        },
        {
            "name": "fmt",
            "description": "Canonically format a Frisket Strict Semantic Markdown source.",
            "inputSchema": {
                "type": "object",
                "required": ["source"],
                "properties": { "source": { "type": "string" } }
            }
        },
        {
            "name": "render",
            "description": "Check and render a Frisket document or 16:9 deck in memory to html, docx, pdf, pptx, or typ.",
            "inputSchema": {
                "type": "object",
                "required": ["source"],
                "properties": {
                    "source": { "type": "string" },
                    "format": { "type": "string", "enum": ["html", "docx", "pdf", "pptx", "typ"] },
                    "before": { "type": "string" },
                    "files": { "type": "object", "additionalProperties": { "type": "string" } }
                }
            }
        },
        {
            "name": "reconcile",
            "description": "Compute a comment-safe Google Docs or Slides PatchBundle against a live JSON snapshot exported by the `@OnlyCurrentDoc` Apps Script sidebar (fetch the sidebar via `apps_script`), or populate a blank Google Doc in-place (`empty: true`).",
            "inputSchema": {
                "type": "object",
                "required": ["source"],
                "properties": {
                    "source": { "type": "string" },
                    "snapshot": { "type": "string" },
                    "empty": { "type": "boolean" },
                    "tab": { "type": "string" },
                    "files": { "type": "object", "additionalProperties": { "type": "string" } }
                }
            }
        },
        {
            "name": "apps_script",
            "description": "Return the least-privilege `@OnlyCurrentDoc` Google Docs or Slides Apps Script v2 sidebar (with one-click baseline.json snapshot export and chunked patch apply) plus its `appsscript.json` manifest.",
            "inputSchema": {
                "type": "object",
                "required": ["target"],
                "properties": {
                    "target": { "type": "string", "enum": ["docs", "slides"] },
                    "mode": { "type": "string", "enum": ["standalone", "library", "stub"] },
                    "library_id": { "type": "string" }
                }
            }
        }
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mcp_lifecycle_and_tools_roundtrip() {
        let init = handle_line(
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05"}}"#,
        )
        .expect("init reply");
        assert_eq!(init["result"]["serverInfo"]["name"], "frisket");

        // Notifications return None.
        assert!(handle_line(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#).is_none());

        let list = handle_line(r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#).expect("list");
        assert_eq!(list["result"]["tools"].as_array().map(Vec::len), Some(7));

        let guide = handle_line(
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"guide","arguments":{"topic":"slides"}}}"#,
        )
        .expect("guide");
        assert!(
            guide["result"]["content"][0]["text"]
                .as_str()
                .unwrap_or("")
                .contains("16:9")
        );

        let src = "+++\ntitle = \"MCP Smoke\"\nkit = \"executive\"\npage = \"pageless\"\n+++\n\n# Hello\n\nBody with [edge-gateway]{ service = blue }.\n";
        let render_req = json!({
            "jsonrpc": "2.0",
            "id": 4,
            "method": "tools/call",
            "params": {
                "name": "render",
                "arguments": { "source": src, "format": "docx" }
            }
        });
        let resp = handle_line(&render_req.to_string()).expect("render docx");
        let payload: Value = serde_json::from_str(
            resp["result"]["content"][0]["text"]
                .as_str()
                .unwrap_or("{}"),
        )
        .expect("payload json");
        assert_eq!(payload["ok"], true);
        assert_eq!(payload["encoding"], "base64");
        let raw_b64 = payload["data"].as_str().expect("base64 docx");
        let decoded = frisket_model::base64::decode_base64(raw_b64).expect("decoded zip");
        assert!(decoded.starts_with(b"PK\x03\x04"));

        let empty_req = json!({
            "jsonrpc": "2.0",
            "id": 5,
            "method": "tools/call",
            "params": {
                "name": "reconcile",
                "arguments": { "source": src, "empty": true, "tab": "t.0" }
            }
        });
        let empty_resp = handle_line(&empty_req.to_string()).expect("reconcile empty");
        let empty_payload: Value = serde_json::from_str(
            empty_resp["result"]["content"][0]["text"]
                .as_str()
                .unwrap_or("{}"),
        )
        .expect("empty payload");
        assert_eq!(empty_payload["ok"], true);
        let patch_str = empty_payload["patch"].as_str().expect("patch json");
        assert!(patch_str.contains("frisket.patch/v2"));
        assert!(
            patch_str.contains("\"tab_id\": \"t.0\"") || patch_str.contains("\"tab_id\":\"t.0\"")
        );

        let gas_req = json!({
            "jsonrpc": "2.0",
            "id": 6,
            "method": "tools/call",
            "params": {
                "name": "apps_script",
                "arguments": { "target": "docs", "mode": "stub", "library_id": "LIB99" }
            }
        });
        let gas_resp = handle_line(&gas_req.to_string()).expect("apps_script tool");
        let gas_payload: Value = serde_json::from_str(
            gas_resp["result"]["content"][0]["text"]
                .as_str()
                .unwrap_or("{}"),
        )
        .expect("gas payload");
        assert_eq!(gas_payload["script_filename"], "frisket-docs-stub.gs");
        assert!(
            gas_payload["script_source"]
                .as_str()
                .unwrap_or("")
                .contains("exportFrisketBaseline")
        );
        assert!(
            gas_payload["manifest_json"]
                .as_str()
                .unwrap_or("")
                .contains("LIB99")
        );
    }
}
