//! Build-from-Empty rich Google Docs API v2 bundle generator (`#32`).
//!
//! Emits bottom-up inserts at index `1` (exact `[1, 1 + len)` ranges certified by
//! `styled_span_in_insert_ok`), Kix non-adjacent-table guards, Sub-batch `1A -> 1B` table specs,
//! and typed Phase 2 `DocImageOp` placements with SHA-256 content-addressed `blobs`.

mod blocks;
mod tables;

use std::collections::BTreeMap;

use frisket_kernel::patch::{
    MAX_CHUNK_BYTES, chunk_window_ok, image_body_slot_safe, image_table_cell_slot_safe,
    styled_span_in_insert_ok,
};
use frisket_model::diag::{Diagnostic, Severity};
use frisket_model::layout::{AssetMap, KitSpec, PlacedDoc};
use frisket_model::patch::{
    DocImageOp, DocParaStyle, DocStyledRun, DocTextOp, EncodedBlob, ImageTargetSlot,
    LineSpacingPct, NewTableSpec, PATCH_SCHEMA_V2, PatchBundle,
};
use frisket_model::sha256::{format_fig_tag, sha256_hex};

use crate::b64::encode_b64;
use crate::docs_styles::{normal_para_style, sub_to_pt};
use crate::myers::utf16_len;

pub(super) enum EmittedElement {
    Para {
        text: String,
        para_style: DocParaStyle,
        runs: Vec<DocStyledRun>,
        bullet: Option<bool>,
    },
    Table(NewTableSpec),
}

pub(super) struct PendingImage {
    pub frisket_key: String,
    pub src: String,
    pub slot: ImageTargetSlot,
    pub width_pt: i32,
    pub height_pt: i32,
    pub alt_desc: String,
}

/// Builds a complete **Build-from-Empty** `frisket.patch/v2` bundle populating a blank Google Doc
/// in-place (`PAGELESS`, Document Outline headings, kit fonts, colored chips, callouts, code/math
/// cards, proportional tables, and `3×` PNG figures).
#[must_use]
pub fn build_empty_doc_bundle(
    doc: &PlacedDoc,
    assets: &AssetMap,
    document_id: &str,
    base_revision_id: &str,
    tab_id: Option<String>,
    pageless: bool,
) -> (PatchBundle, Vec<Diagnostic>) {
    let mut elements: Vec<EmittedElement> = Vec::new();
    let mut pending_imgs: Vec<PendingImage> = Vec::new();
    let mut table_ordinal = 0u32;
    let kit = &doc.kit;

    for block in &doc.blocks {
        blocks::lower_block(
            &block.kind,
            kit,
            &mut elements,
            &mut pending_imgs,
            &mut table_ordinal,
        );
    }
    if matches!(elements.last(), Some(EmittedElement::Table(_))) {
        elements.push(spacer_para(kit));
    }

    let expected_children = u32::try_from(elements.len().saturating_add(1)).unwrap_or(1);
    let mut text_ops = vec![DocTextOp::UpdateDocStyle {
        pageless,
        margin_top_pt: sub_to_pt(kit.page.margin_y_sub),
        margin_bottom_pt: sub_to_pt(kit.page.margin_y_sub),
        margin_left_pt: sub_to_pt(kit.page.margin_x_sub),
        margin_right_pt: sub_to_pt(kit.page.margin_x_sub),
        page_bg_hex: Some(kit.palette.paper_hex.clone()),
    }];

    for elem in elements.into_iter().rev() {
        emit_element_at_one(elem, &mut text_ops);
    }

    let mut diags = Vec::new();
    let (image_ops, blobs) = finalize_images(pending_imgs, assets, expected_children, &mut diags);

    let bundle = PatchBundle {
        schema: PATCH_SCHEMA_V2.to_owned(),
        document_id: document_id.to_owned(),
        base_revision_id: base_revision_id.to_owned(),
        tab_id,
        strict: true,
        ops: Vec::new(),
        text_ops,
        image_ops,
        blobs,
        expected_body_children: Some(expected_children),
    };
    (bundle, diags)
}

fn emit_element_at_one(elem: EmittedElement, text_ops: &mut Vec<DocTextOp>) {
    match elem {
        EmittedElement::Para {
            mut text,
            para_style,
            runs,
            bullet,
        } => {
            text.push('\n');
            let len = utf16_len(&text);
            let end = 1u32.saturating_add(len);
            text_ops.push(DocTextOp::InsertText { index: 1, text });
            text_ops.push(DocTextOp::StyleParagraph {
                start: 1,
                end,
                style: para_style,
            });
            if let Some(ordered) = bullet {
                text_ops.push(DocTextOp::SetBullets {
                    start: 1,
                    end,
                    ordered,
                    remove: false,
                });
            }
            for run in runs {
                let rs = 1u32.saturating_add(run.start_offset);
                let re = 1u32.saturating_add(run.end_offset);
                if styled_span_in_insert_ok(1, len, rs, re) {
                    text_ops.push(DocTextOp::StyleText {
                        start: rs,
                        end: re,
                        style: run.style,
                    });
                }
            }
        }
        EmittedElement::Table(mut spec) => {
            spec.insert_index = 1;
            text_ops.push(DocTextOp::InsertNewTable { spec });
        }
    }
}

fn finalize_images(
    pending_imgs: Vec<PendingImage>,
    assets: &AssetMap,
    expected_children: u32,
    diags: &mut Vec<Diagnostic>,
) -> (Vec<DocImageOp>, BTreeMap<String, EncodedBlob>) {
    let mut blobs: BTreeMap<String, EncodedBlob> = BTreeMap::new();
    let mut image_ops = Vec::new();
    for img in pending_imgs {
        let Some(png) = assets.pngs.get(&img.src) else {
            continue;
        };
        if !check_slot_safe(&img.slot, expected_children, img.width_pt, img.height_pt) {
            diags.push(Diagnostic {
                code: "C007".to_owned(),
                severity: Severity::Error,
                message: format!(
                    "invalid Phase 2 image target slot for `{}`",
                    img.frisket_key
                ),
                span: None,
                fixes: Vec::new(),
            });
            continue;
        }
        let sha = sha256_hex(png);
        let b64 = encode_b64(png);
        let total = u32::try_from(b64.len()).unwrap_or(u32::MAX);
        if total > 0 && !chunk_window_ok(0, total.min(MAX_CHUNK_BYTES), total, MAX_CHUNK_BYTES) {
            diags.push(Diagnostic {
                code: "C007".to_owned(),
                severity: Severity::Error,
                message: format!("encoded PNG `{}` exceeds 64 MiB bundle limit", img.src),
                span: None,
                fixes: Vec::new(),
            });
            continue;
        }
        blobs.entry(sha.clone()).or_insert_with(|| EncodedBlob {
            mime: "image/png".to_owned(),
            base64: b64,
            byte_len: u32::try_from(png.len()).unwrap_or(u32::MAX),
        });
        image_ops.push(DocImageOp {
            alt_title: format_fig_tag(&img.frisket_key, &sha),
            frisket_key: img.frisket_key,
            blob_sha256: sha,
            slot: img.slot,
            width_pt: img.width_pt,
            height_pt: img.height_pt,
            alt_desc: img.alt_desc,
        });
    }
    (image_ops, blobs)
}

fn check_slot_safe(slot: &ImageTargetSlot, children: u32, w: i32, h: i32) -> bool {
    match slot {
        ImageTargetSlot::BodyParagraph { child_index, .. } => {
            image_body_slot_safe(*child_index, children, true, w, h)
        }
        ImageTargetSlot::TableCellParagraph {
            table_child_index,
            row,
            col,
            cell_child_index,
            ..
        } => image_table_cell_slot_safe(
            *table_child_index,
            children,
            true,
            *row,
            row.saturating_add(1),
            *col,
            col.saturating_add(1),
            *cell_child_index,
            1,
            true,
            w,
            h,
        ),
    }
}

pub(super) fn spacer_para(kit: &KitSpec) -> EmittedElement {
    let mut p = normal_para_style(kit);
    p.space_below_pt_x10 = 0;
    p.line_spacing_pct = LineSpacingPct::lit::<50>();
    EmittedElement::Para {
        text: String::new(),
        para_style: p,
        runs: Vec::new(),
        bullet: None,
    }
}

pub(super) fn ensure_table_guard(elements: &mut Vec<EmittedElement>, kit: &KitSpec) {
    if elements.is_empty() || matches!(elements.last(), Some(EmittedElement::Table(_))) {
        elements.push(spacer_para(kit));
    }
}
