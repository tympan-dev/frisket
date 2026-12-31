//! Comment-safe live Docs & Slides reconciliation (`#18`, `#29`) and `.typ` Typst export (`#19`).

use frisket_diff::{build_empty_doc_bundle, diff_doc_v2, diff_plain_text, diff_slide_deck};
use frisket_export_gdocs::encode_patch_bundle;
use frisket_export_gslides::encode_slide_patch_bundle;
use frisket_model::diag::{Diagnostic, Report, Severity};
use frisket_model::layout::{AssetMap, PlacedDoc, PlacedKind, format_heading_plain};
use frisket_model::patch::{
    LiveSlideSnapshot, LiveSnapshot, PatchBundle, SLIDE_SNAPSHOT_SCHEMA, SLIDE_SNAPSHOT_SCHEMA_V2,
    SNAPSHOT_SCHEMA_V2, SlidePatchBundle,
};
use frisket_source::{check_semantics, emit_typst, parse_document};

use crate::{check_deck_with_assets, check_source_with_assets, tympan_bridge};

/// Emit a deterministic `.typ` Typst source file from a verified Frisket Mark document (`#19`).
#[tauten::pure]
#[must_use]
pub fn render_source_typst(src: &str) -> (Option<String>, Report) {
    let (doc_opt, mut diags) = parse_document(src);
    let Some(doc) = doc_opt else {
        return (
            None,
            Report::new("frisket".to_owned(), 0, Vec::new(), diags),
        );
    };
    diags.extend(check_semantics(&doc));
    let report = Report::new(doc.frontmatter.kit.clone(), 0, Vec::new(), diags);
    if report.ok {
        (Some(emit_typst(&doc)), report)
    } else {
        (None, report)
    }
}

/// Reconcile a Frisket Mark document against a live Google Docs snapshot (`#18`, `#32`).
#[tauten::pure]
#[must_use]
pub fn reconcile_doc_snapshot(
    live: &LiveSnapshot,
    src: &str,
    assets: &AssetMap,
) -> (Option<PatchBundle>, Option<String>, Report) {
    reconcile_doc_snapshot_for_tab(live, src, assets, None)
}

/// Reconcile a Frisket Mark document against a live Google Docs snapshot targeting an optional
/// tab id or title (`--tab`, `#32`).
#[tauten::pure]
#[must_use]
pub fn reconcile_doc_snapshot_for_tab(
    live: &LiveSnapshot,
    src: &str,
    assets: &AssetMap,
    tab_override: Option<&str>,
) -> (Option<PatchBundle>, Option<String>, Report) {
    let compiled = tympan_bridge::compile_tympan_assets(assets, "light");
    let (placed, mut report) = check_source_with_assets(src, &compiled.assets);
    let Some(doc) = placed.map(|d| d.unpaginated()) else {
        return (None, None, report);
    };
    let use_v2 = live.schema == SNAPSHOT_SCHEMA_V2
        || !live.blocks.is_empty()
        || !live.available_tabs.is_empty()
        || tab_override.is_some()
        || live.has_suggestions;
    let (bundle, diff_diags) = if use_v2 {
        diff_doc_v2(live, &doc, &compiled.assets, tab_override)
    } else {
        let target_plain = placed_doc_plain_text(&doc);
        diff_plain_text(live, &target_plain)
    };
    let mut all_diags = report.diagnostics;
    all_diags.extend(diff_diags);
    report = Report::new(report.kit, report.pages, report.reading, all_diags);
    if !report.ok {
        return (Some(bundle), None, report);
    }
    let json = encode_patch_bundle(&bundle).ok();
    (Some(bundle), json, report)
}

/// Emit a complete **Build-from-Empty** `frisket.patch/v2` JSON bundle for populating a blank
/// Google Doc in-place (`frisket reconcile --empty` / `frisket render -o out.gdoc.json`, `#32`).
#[tauten::pure]
#[must_use]
pub fn reconcile_doc_empty(
    src: &str,
    assets: &AssetMap,
    tab_id: Option<String>,
) -> (Option<PatchBundle>, Option<String>, Report) {
    let compiled = tympan_bridge::compile_tympan_assets(assets, "light");
    let (placed, mut report) = check_source_with_assets(src, &compiled.assets);
    let Some(doc) = placed.map(|d| d.unpaginated()) else {
        return (None, None, report);
    };
    let (bundle, diff_diags) = build_empty_doc_bundle(&doc, &compiled.assets, "", "", tab_id, true);
    let mut all_diags = report.diagnostics;
    all_diags.extend(diff_diags);
    report = Report::new(report.kit, report.pages, report.reading, all_diags);
    if !report.ok {
        return (Some(bundle), None, report);
    }
    let json = encode_patch_bundle(&bundle).ok();
    (Some(bundle), json, report)
}

/// Reconcile a Frisket Mark slide deck against a live Google Slides snapshot (`#29`).
#[tauten::pure]
#[must_use]
pub fn reconcile_slide_snapshot(
    live: &LiveSlideSnapshot,
    src: &str,
    assets: &AssetMap,
) -> (Option<SlidePatchBundle>, Option<String>, Report) {
    let compiled = tympan_bridge::compile_tympan_assets(assets, "light");
    let (deck, mut report) = check_deck_with_assets(src, &compiled.assets);
    let Some(placed_deck) = deck else {
        return (None, None, report);
    };
    let (bundle, diff_diags) = diff_slide_deck(live, &placed_deck, &compiled.assets);
    let mut all_diags = report.diagnostics;
    all_diags.extend(diff_diags);
    report = Report::new(report.kit, report.pages, report.reading, all_diags);
    if !report.ok {
        return (Some(bundle), None, report);
    }
    let json = encode_slide_patch_bundle(&bundle).ok();
    (Some(bundle), json, report)
}

/// Reconcile from a raw JSON snapshot file (auto-detecting `v1`/`v2` Docs vs Slides schema).
#[tauten::pure]
#[must_use]
pub fn reconcile_snapshot_json(
    snapshot_json: &str,
    src: &str,
    assets: &AssetMap,
) -> (Option<String>, Report) {
    reconcile_snapshot_json_for_tab(snapshot_json, src, assets, None)
}

/// Reconcile from a raw JSON snapshot file with an optional Docs `--tab` override (`#32`).
#[tauten::pure]
#[must_use]
pub fn reconcile_snapshot_json_for_tab(
    snapshot_json: &str,
    src: &str,
    assets: &AssetMap,
    tab_override: Option<&str>,
) -> (Option<String>, Report) {
    if snapshot_json.contains(SLIDE_SNAPSHOT_SCHEMA)
        || snapshot_json.contains(SLIDE_SNAPSHOT_SCHEMA_V2)
    {
        match serde_json::from_str::<LiveSlideSnapshot>(snapshot_json) {
            Ok(live) => {
                let (_, json, rep) = reconcile_slide_snapshot(&live, src, assets);
                (json, rep)
            }
            Err(e) => (
                None,
                bad_snapshot_report(format!("invalid slide snapshot JSON: {e}")),
            ),
        }
    } else {
        match serde_json::from_str::<LiveSnapshot>(snapshot_json) {
            Ok(live) => {
                let (_, json, rep) =
                    reconcile_doc_snapshot_for_tab(&live, src, assets, tab_override);
                (json, rep)
            }
            Err(e) => (
                None,
                bad_snapshot_report(format!("invalid doc snapshot JSON: {e}")),
            ),
        }
    }
}

fn bad_snapshot_report(message: String) -> Report {
    Report::new(
        "frisket".to_owned(),
        0,
        Vec::new(),
        vec![Diagnostic {
            code: "C005".to_owned(),
            severity: Severity::Error,
            message,
            span: None,
            fixes: Vec::new(),
        }],
    )
}

fn placed_doc_plain_text(doc: &PlacedDoc) -> String {
    let mut lines = Vec::new();
    for b in &doc.blocks {
        match &b.kind {
            PlacedKind::TitleBanner {
                title, subtitle, ..
            } => {
                lines.push(title.replace('\n', " ").trim().to_owned());
                if let Some(sub) = subtitle {
                    lines.push(sub.replace('\n', " ").trim().to_owned());
                }
            }
            PlacedKind::Heading { number, text, .. } => {
                lines.push(format_heading_plain(number, text));
            }
            PlacedKind::Paragraph { lines: pl } => {
                lines.push(
                    pl.iter()
                        .map(|l| l.text.as_str())
                        .collect::<Vec<_>>()
                        .join(" "),
                );
            }
            PlacedKind::Code { lines: cl, .. } => lines.push(cl.join("\n")),
            PlacedKind::Math { body, .. } => lines.push(body.clone()),
            PlacedKind::Callout {
                title, paragraphs, ..
            } => {
                lines.push(title.clone());
                for p in paragraphs {
                    lines.push(
                        p.iter()
                            .map(|l| l.text.as_str())
                            .collect::<Vec<_>>()
                            .join(" "),
                    );
                }
            }
            PlacedKind::List { items, .. } => {
                for item in items {
                    lines.push(
                        item.lines
                            .iter()
                            .map(|l| l.text.as_str())
                            .collect::<Vec<_>>()
                            .join(" "),
                    );
                }
            }
            _ => {}
        }
    }
    let mut text = lines.join("\n");
    if !text.ends_with('\n') {
        text.push('\n');
    }
    text
}
