//! Pure in-memory asset parsing and `render` tool handler for `frisket mcp`.

use serde_json::{Map, Value, json};

use frisket_engine::{
    is_deck_source, render_deck_html_with_assets, render_deck_pdf_with_assets,
    render_deck_pptx_with_assets, render_source_docx_with_assets, render_source_html_with_assets,
    render_source_html_workbench, render_source_pdf_with_assets, render_source_typst_with_assets,
};
use frisket_model::base64::{decode_base64, encode_base64};
use frisket_model::layout::AssetMap;

/// Build an in-memory [`AssetMap`] from an optional MCP `files` object (`rel/path -> utf8 or base64`).
pub(crate) fn assets_from_args(args: Option<&Map<String, Value>>) -> AssetMap {
    let mut assets = AssetMap::default();
    let Some(obj) = args.and_then(|a| a.get("files")).and_then(Value::as_object) else {
        return assets;
    };
    for (key, val) in obj {
        let Some(text) = val.as_str() else {
            continue;
        };
        let norm = key.trim_start_matches("./").to_owned();
        if norm.ends_with(".toml") {
            assets.tympan_sources.insert(norm, text.as_bytes().to_vec());
        } else if norm.ends_with(".png")
            && let Some(bytes) = decode_base64(text)
        {
            assets.pngs.insert(norm, bytes);
        } else if norm.ends_with(".csv") || norm.ends_with(".json") {
            assets.figure_data.insert(norm, text.as_bytes().to_vec());
        }
    }
    assets
}

/// Handle `tools/call` for `"render"` (pure in-memory `.html`, `.typ`, `.pdf`, `.docx`, `.pptx`).
pub(crate) fn call_render(id: Value, args: Option<&Map<String, Value>>) -> Value {
    let Some(source) = args.and_then(|a| a.get("source")).and_then(Value::as_str) else {
        return rpc_err(id, -32602, "render requires string `source`");
    };
    let format = args
        .and_then(|a| a.get("format"))
        .and_then(Value::as_str)
        .unwrap_or("html")
        .to_ascii_lowercase();
    let before = args.and_then(|a| a.get("before")).and_then(Value::as_str);
    let assets = assets_from_args(args);
    let deck_mode = is_deck_source(source);

    let (payload, is_binary, mime, report) = match format.as_str() {
        "docx" => {
            let (b, r) = render_source_docx_with_assets(source, &assets);
            (
                b.map(|v| encode_base64(&v)),
                true,
                "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
                r,
            )
        }
        "pptx" => {
            let (b, r) = render_deck_pptx_with_assets(source, &assets);
            (
                b.map(|v| encode_base64(&v)),
                true,
                "application/vnd.openxmlformats-officedocument.presentationml.presentation",
                r,
            )
        }
        "pdf" => {
            let (b, r) = if deck_mode {
                render_deck_pdf_with_assets(source, &assets)
            } else {
                render_source_pdf_with_assets(source, &assets)
            };
            (b.map(|v| encode_base64(&v)), true, "application/pdf", r)
        }
        "typ" | "typst" => {
            let (t, r) = render_source_typst_with_assets(source, &assets);
            (t, false, "text/plain", r)
        }
        "html" => {
            let (h, r) = if deck_mode {
                render_deck_html_with_assets(source, &assets)
            } else if let Some(old) = before {
                render_source_html_workbench("before.md", old, source, &assets)
            } else {
                render_source_html_with_assets(source, &assets)
            };
            (h, false, "text/html", r)
        }
        other => {
            return rpc_err(
                id,
                -32602,
                &format!("unknown render format `{other}`; expected html, docx, pdf, pptx, or typ"),
            );
        }
    };

    let body = json!({
        "format": format,
        "mimeType": mime,
        "encoding": if is_binary { "base64" } else { "utf-8" },
        "ok": report.ok,
        "report": report,
        "data": payload
    });
    let text = serde_json::to_string(&body).unwrap_or_default();
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": {
            "content": [{ "type": "text", "text": text }],
            "isError": false
        }
    })
}

fn rpc_err(id: Value, code: i32, message: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": { "code": code, "message": message }
    })
}
