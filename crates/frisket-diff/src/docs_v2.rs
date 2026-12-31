//! Structural Google Docs v2 reconciler (`#32`, `#36`): multi-tab selection (`C006`),
//! suggesting-mode refusal (`C003`), named-style paragraph & typed-table alignment, exact server
//! Kix UTF-16 sub-paragraph/per-cell Myers diff, full-mask styling, SHA-256 image deduplication,
//! and Build-from-Empty fallback when the live tab is blank.

use frisket_kernel::patch::{
    comment_anchor_survives, descending_hunks_disjoint, protected_boundary_safe,
    styled_span_in_insert_ok,
};
use frisket_model::diag::{Diagnostic, Severity};
use frisket_model::layout::{AssetMap, PlacedDoc};
use frisket_model::patch::{
    DocTextOp, DocTextStyle, LiveDocBlock, LiveSnapshot, PATCH_SCHEMA_V2, PatchBundle,
};

use crate::docs_empty::build_empty_doc_bundle;
use crate::docs_styles::body_text_style;
use crate::docs_v2_align::{
    align_paragraphs, align_tables, collect_target_paragraphs, collect_target_tables,
    extract_live_paragraphs, extract_live_tables,
};
use crate::docs_v2_images::diff_images;
use crate::myers::{Utf16Hunk, diff_segment_utf16, utf16_len};

/// Reconciles `target` against a `v2` [`LiveSnapshot`] (multi-tab, exact Kix coordinates,
/// SHA-256 image dedup). Returns a kernel-certified `frisket.patch/v2` bundle and diagnostics.
#[must_use]
pub fn diff_doc_v2(
    live: &LiveSnapshot,
    target: &PlacedDoc,
    assets: &AssetMap,
    tab_override: Option<&str>,
) -> (PatchBundle, Vec<Diagnostic>) {
    let mut diags = Vec::new();
    let resolved_tab = resolve_tab_id(live, tab_override, &mut diags);

    if live.has_suggestions {
        diags.push(Diagnostic {
            code: "C003".to_owned(),
            severity: Severity::Error,
            message: "live Google Doc contains unaccepted Suggesting-mode edits; accept or reject them before syncing".to_owned(),
            span: None,
            fixes: Vec::new(),
        });
    }

    if is_blank_tab(live) {
        let (bundle, empty_diags) = build_empty_doc_bundle(
            target,
            assets,
            &live.document_id,
            &live.revision_id,
            resolved_tab,
            true,
        );
        diags.extend(empty_diags);
        return (bundle, diags);
    }

    let doc_len = live.body_end_index.max(2);
    let mut hunks: Vec<(Utf16Hunk, DocTextStyle)> = Vec::new();
    let kit = &target.kit;
    let base_style = body_text_style(kit);

    // 1. Align prose & heading paragraphs by `named_style` anchors (immune to eyebrow/caption shifts).
    let target_paras = collect_target_paragraphs(target, kit);
    let live_paras = extract_live_paragraphs(&live.blocks);
    for (lp, tp) in align_paragraphs(&live_paras, &target_paras) {
        let old_trimmed = lp.text.trim_end_matches('\n');
        let boundary = lp.end_index.saturating_sub(1);
        for hunk in diff_segment_utf16(lp.start_index, old_trimmed, &tp.text) {
            if hunk.end > hunk.start
                && !protected_boundary_safe(hunk.start, hunk.end, boundary, doc_len)
            {
                diags.push(refused_delete(&hunk, boundary, "a paragraph"));
                continue;
            }
            check_comment_safety(live, &hunk, &tp.text, &mut diags);
            hunks.push((hunk, tp.style.clone()));
        }
    }

    // 2. Align all table-backed blocks (`[meta]`, callout, code, math, pipe table, figure-grid) by
    //    compatible `(rows, cols)` in document order and Myers-diff cell text.
    let target_tables = collect_target_tables(target, kit);
    let live_tables = extract_live_tables(&live.blocks);
    for (lt, tt) in align_tables(&live_tables, &target_tables) {
        for lc in lt.cells {
            let Some(new_txt) = tt.cells.get(&(lc.row, lc.col)) else {
                continue;
            };
            let para_start = lc
                .paragraphs
                .first()
                .map_or(lc.start_index, |p| p.start_index);
            let para_end = lc.paragraphs.first().map_or(lc.end_index, |p| p.end_index);
            let old_trimmed = lc.text.trim_end_matches('\n');
            let cell_boundary = para_end.saturating_sub(1);
            for hunk in diff_segment_utf16(para_start, old_trimmed, new_txt) {
                if hunk.end > hunk.start
                    && !protected_boundary_safe(hunk.start, hunk.end, cell_boundary, doc_len)
                {
                    let place = format!(
                        "row {}, column {} of a table",
                        lc.row.saturating_add(1),
                        lc.col.saturating_add(1)
                    );
                    diags.push(refused_delete(&hunk, cell_boundary, &place));
                    continue;
                }
                check_comment_safety(live, &hunk, new_txt, &mut diags);
                hunks.push((hunk, base_style.clone()));
            }
        }
    }

    // Sort all hunks strictly descending and certify pairwise disjointness via Lean-proved kernel.
    let text_ops = lower_sorted_hunks(hunks, doc_len, &mut diags);

    // 3. Content-addressed Phase 2 image diff (elide unchanged 3x PNGs by SHA-256).
    let (image_ops, blobs) = diff_images(live, target, assets, &mut diags);

    let bundle = PatchBundle {
        schema: PATCH_SCHEMA_V2.to_owned(),
        document_id: live.document_id.clone(),
        base_revision_id: live.revision_id.clone(),
        tab_id: resolved_tab,
        strict: true,
        ops: Vec::new(),
        text_ops,
        image_ops,
        blobs,
        expected_body_children: u32::try_from(live.blocks.len()).ok(),
    };
    (bundle, diags)
}

/// `C003`: an edit that would delete the end of the paragraph it is in. Google Docs refuses it, and
/// leaving it out in silence would lose it.
fn refused_delete(hunk: &Utf16Hunk, boundary: u32, place: &str) -> Diagnostic {
    Diagnostic {
        code: "C003".to_owned(),
        severity: Severity::Error,
        message: format!(
            "the edit in {place} would delete [{}, {}), past the end of its paragraph at {boundary}: join the paragraphs there in the live document, take a new snapshot and reconcile again",
            hunk.start, hunk.end
        ),
        span: None,
        fixes: Vec::new(),
    }
}

fn lower_sorted_hunks(
    mut hunks: Vec<(Utf16Hunk, DocTextStyle)>,
    doc_len: u32,
    diags: &mut Vec<Diagnostic>,
) -> Vec<DocTextOp> {
    hunks.sort_by(|a, b| {
        b.0.start
            .cmp(&a.0.start)
            .then_with(|| b.0.end.cmp(&a.0.end))
    });
    let mut text_ops = Vec::new();
    let mut prev: Option<(u32, u32)> = None;
    for (hunk, style) in hunks {
        if let Some((ps, pe)) = prev
            && !descending_hunks_disjoint(ps, pe, hunk.start, hunk.end, doc_len)
        {
            diags.push(Diagnostic {
                code: "C007".to_owned(),
                severity: Severity::Error,
                message: format!(
                    "overlapping descending hunks [{ps},{pe}) and [{},{})",
                    hunk.start, hunk.end
                ),
                span: None,
                fixes: Vec::new(),
            });
            continue;
        }
        prev = Some((hunk.start, hunk.end));
        if hunk.end > hunk.start {
            text_ops.push(DocTextOp::DeleteRange {
                start: hunk.start,
                end: hunk.end,
            });
        }
        let ins_len = utf16_len(&hunk.insert);
        if ins_len > 0 {
            let ins_end = hunk.start.saturating_add(ins_len);
            text_ops.push(DocTextOp::InsertText {
                index: hunk.start,
                text: hunk.insert,
            });
            if styled_span_in_insert_ok(hunk.start, ins_len, hunk.start, ins_end) {
                text_ops.push(DocTextOp::StyleText {
                    start: hunk.start,
                    end: ins_end,
                    style,
                });
            }
        }
    }
    text_ops
}

fn resolve_tab_id(
    live: &LiveSnapshot,
    tab_override: Option<&str>,
    diags: &mut Vec<Diagnostic>,
) -> Option<String> {
    let Some(req) = tab_override else {
        return live.tab_id.clone();
    };
    if let Some(found) = live
        .available_tabs
        .iter()
        .find(|t| t.tab_id == req || t.title == req)
    {
        return Some(found.tab_id.clone());
    }
    if live.tab_id.as_deref() == Some(req) {
        return Some(req.to_owned());
    }
    diags.push(Diagnostic {
        code: "C006".to_owned(),
        severity: Severity::Error,
        message: format!("requested tab `{req}` not found in live snapshot available_tabs"),
        span: None,
        fixes: Vec::new(),
    });
    None
}

fn is_blank_tab(live: &LiveSnapshot) -> bool {
    if live.blocks.is_empty() {
        return live.plain_text.trim().is_empty();
    }
    live.blocks.iter().all(|b| match b {
        LiveDocBlock::Paragraph {
            text,
            inline_images,
            ..
        } => text.trim().is_empty() && inline_images.is_empty(),
        LiveDocBlock::Other { .. } => true,
        LiveDocBlock::Table { .. } => false,
    })
}

fn check_comment_safety(
    live: &LiveSnapshot,
    hunk: &Utf16Hunk,
    new_text: &str,
    diags: &mut Vec<Diagnostic>,
) {
    if hunk.end <= hunk.start {
        return;
    }
    for c in &live.comments {
        if c.resolved || c.quoted_text.is_empty() {
            continue;
        }
        if let Some(byte_idx) = live.plain_text.find(&c.quoted_text) {
            let a_start = live.plain_text.get(..byte_idx).map_or(0, utf16_len);
            let a_end = a_start.saturating_add(utf16_len(&c.quoted_text));
            if !comment_anchor_survives(hunk.start, hunk.end, a_start, a_end)
                && !new_text.contains(&c.quoted_text)
            {
                diags.push(Diagnostic {
                    code: "C001".to_owned(),
                    severity: Severity::Error,
                    message: format!(
                        "edit removes text anchored by unresolved comment {} ({}): {:?}",
                        c.id, c.author, c.quoted_text
                    ),
                    span: None,
                    fixes: Vec::new(),
                });
            }
        }
    }
}
