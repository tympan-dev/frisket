//! Integration tests for M4 live Docs/Slides reconciliation (#17, #18, #29) and M5 academic/Typst (#19).

use frisket_engine::{
    reconcile_doc_empty, reconcile_doc_snapshot, reconcile_doc_snapshot_for_tab,
    reconcile_slide_snapshot, render_source_html_with_assets, render_source_pdf_with_assets,
    render_source_typst_with_assets,
};
use frisket_model::layout::{
    AssetMap, format_figure_caption, format_heading_plain, format_subfigure_caption,
};
use frisket_model::patch::{
    DocTextOp, ImageTargetSlot, LiveCellPara, LiveComment, LiveDocBlock, LiveInlineImage,
    LiveSlideElement, LiveSlideSnapshot, LiveSnapshot, LiveTabMeta, LiveTableCell, PATCH_SCHEMA_V2,
    PatchOp, SLIDE_PATCH_SCHEMA_V2, SLIDE_SNAPSHOT_SCHEMA, SLIDE_SNAPSHOT_SCHEMA_V2,
    SNAPSHOT_SCHEMA, SNAPSHOT_SCHEMA_V2, SlidePatchOp, SlidePatchOpV2,
};

#[test]
fn live_doc_reconcile_preserves_comments_and_blocks_c001_deletion() {
    let doc = "\
+++
title = \"Order RFC\"
kit = \"frisket\"
+++

# Context

Keep reviewer clause intact while adding updated p99 target.
";
    let safe_snap = LiveSnapshot {
        schema: SNAPSHOT_SCHEMA.to_owned(),
        document_id: "doc-123".to_owned(),
        revision_id: "rev-42".to_owned(),
        tab_id: None,
        plain_text: "Order RFC\nContext\nKeep reviewer clause intact.\n".to_owned(),
        comments: vec![LiveComment {
            id: "cmt-1".to_owned(),
            author: "Alice".to_owned(),
            quoted_text: "reviewer clause".to_owned(),
            content: "Please keep this SLA".to_owned(),
            resolved: false,
        }],
        available_tabs: Vec::new(),
        body_end_index: 0,
        has_suggestions: false,
        comments_source: None,
        blocks: Vec::new(),
    };
    let (bundle, json, rep) = reconcile_doc_snapshot(&safe_snap, doc, &AssetMap::default());
    assert!(rep.ok, "safe edit should succeed: {:#?}", rep.diagnostics);
    let bundle = bundle.expect("PatchBundle");
    // Unnumbered heading must NOT receive a leading space (`#36`).
    assert!(
        !bundle.ops.iter().any(
            |op| matches!(op, PatchOp::InsertUtf16Text { text, .. } if text.contains(" Context"))
        ),
        "reconcile must not inject leading space before unnumbered heading: {:#?}",
        bundle.ops
    );
    assert!(json.expect("JSON").contains("frisket.patch/v1"));

    let unsafe_doc = "\
+++
title = \"Order RFC\"
kit = \"frisket\"
+++

# Context

Completely rewritten sentence.
";
    let (_, bad_json, bad_rep) =
        reconcile_doc_snapshot(&safe_snap, unsafe_doc, &AssetMap::default());
    assert!(!bad_rep.ok);
    assert!(bad_json.is_none());
    assert!(bad_rep.diagnostics.iter().any(|d| d.code == "C001"));
}

#[test]
fn live_slide_reconcile_replaces_image_blob_in_place_and_blocks_commented_delete() {
    let deck = "\
+++
title = \"Arch Deck\"
kit = \"frisket\"
kind = \"deck\"
+++

::: slide arch { template = figure, title = \"System Pipeline\" }
::: figure pipeline { src = \"fig/pipe.toml\", caption = \"Pipeline\" }
::: notes
Updated talking points.
:::
:::
";
    let mut assets = AssetMap::default();
    assets.tympan_sources.insert(
        "fig/pipe.toml".to_owned(),
        b"[figure]\nareas = \"a b\"\n[box.a]\nlabel = \"A\"\n[box.b]\nlabel = \"B\"\n[[edge]]\nfrom = \"a\"\nto = \"b\"\n".to_vec(),
    );

    let live = LiveSlideSnapshot {
        schema: SLIDE_SNAPSHOT_SCHEMA.to_owned(),
        presentation_id: "pres-9".to_owned(),
        revision_id: "srev-7".to_owned(),
        slide_ids: vec!["arch".to_owned()],
        elements: vec![LiveSlideElement {
            object_id: "arch-fig".to_owned(),
            slide_id: "arch".to_owned(),
            kind: "image".to_owned(),
            text: None,
            has_unresolved_comment: true,
            frisket_key: None,
            blob_sha256: None,
            rows: None,
            cols: None,
            table_cells: Vec::new(),
        }],
    };
    let (bundle, json, rep) = reconcile_slide_snapshot(&live, deck, &assets);
    assert!(
        rep.ok,
        "in-place image replace should pass: {:#?}",
        rep.diagnostics
    );
    let bundle = bundle.expect("SlidePatchBundle");
    assert!(
        bundle
            .ops
            .iter()
            .any(|op| matches!(op, SlidePatchOp::ReplaceImageBlob { object_id, .. } if object_id == "arch-fig")),
        "expected ReplaceImageBlob preserving objectId"
    );
    assert!(json.expect("JSON").contains("frisket.slide-patch/v1"));

    // Attempting to delete an element with an unresolved comment must fail with C002.
    let mut live_extra = live;
    live_extra.elements.push(LiveSlideElement {
        object_id: "stale-card".to_owned(),
        slide_id: "arch".to_owned(),
        kind: "shape".to_owned(),
        text: Some("Old".to_owned()),
        has_unresolved_comment: true,
        frisket_key: None,
        blob_sha256: None,
        rows: None,
        cols: None,
        table_cells: Vec::new(),
    });
    let (_, bad_json, bad_rep) = reconcile_slide_snapshot(&live_extra, deck, &assets);
    assert!(!bad_rep.ok);
    assert!(bad_json.is_none());
    assert!(bad_rep.diagnostics.iter().any(|d| d.code == "C002"));
}

#[test]
fn academic_two_col_pdf_numbered_math_citations_and_typst_emitter() {
    let paper = "\
+++
title = \"Verified Document Layout\"
subtitle = \"Exact integer typography across PDF, Docs, and Slides\"
kit = \"editorial\"
page = \"letter\"
columns = 2

[cite]
knuth1981 = \"Knuth & Plass, Breaking Paragraphs into Lines, 1981.\"
+++

# Introduction {#intro}

Optimal line breaking @cite:knuth1981 minimizes squared badness as shown in @eq:badness.

$$ {#eq:badness}
B = \\sum_i (w_i - M)^2
$$

# Conclusion

Two-column PDF linearizes cleanly to single-column Google Docs HTML.
";
    let (pdf, pdf_rep) = render_source_pdf_with_assets(paper, &AssetMap::default());
    assert!(pdf_rep.ok, "2-col paper failed: {:#?}", pdf_rep.diagnostics);
    assert!(pdf.expect("PDF").starts_with(b"%PDF-1.7"));

    let (html, html_rep) = render_source_html_with_assets(paper, &AssetMap::default());
    assert!(html_rep.ok);
    assert!(html.expect("HTML").contains("[1]"));

    let (typ, typ_rep) = render_source_typst_with_assets(paper, &AssetMap::default());
    assert!(typ_rep.ok);
    let typ = typ.expect("Typst source");
    assert!(typ.contains("columns: 2"));
    assert!(typ.contains("<eq-badness>"));
    assert!(typ.contains("@cite-knuth1981"));
    assert!(typ.contains("= References"));
}

#[test]
fn v2_build_from_empty_multi_tab_and_sha256_dedup_roundtrip() {
    let doc = "\
+++
title = \"Q4 Architecture\"
subtitle = \"Zero-Arial Docs API v2\"
kit = \"executive\"
page = \"pageless\"
+++

# Overview

Service [payments-api]{ service = blue } calls [ledger-db]{ service = jade } with **zero** drift.

::: callout { role = blue, title = \"Key Decision\" }
Use sub-batch 1A -> get -> 1B for new tables.
:::

::: figure arch { src = \"fig/arch.toml\", caption = \"Pipeline\" }
";
    let mut assets = AssetMap::default();
    assets.tympan_sources.insert(
        "fig/arch.toml".to_owned(),
        b"[figure]\nareas = \"a b\"\n[box.a]\nlabel = \"A\"\n[box.b]\nlabel = \"B\"\n[[edge]]\nfrom = \"a\"\nto = \"b\"\n".to_vec(),
    );

    // 1. Build-from-empty emits rich Docs API v2 bundle with UpdateDocStyle, InsertNewTable,
    //    explicit kit fonts, and content-addressed Phase 2 BodyParagraph image slot!
    let (bundle_opt, json_opt, rep) = reconcile_doc_empty(doc, &assets, Some("t.tab2".to_owned()));
    assert!(rep.ok, "empty doc build failed: {:#?}", rep.diagnostics);
    let bundle = bundle_opt.expect("PatchBundle");
    assert_eq!(bundle.schema, PATCH_SCHEMA_V2);
    assert_eq!(bundle.tab_id.as_deref(), Some("t.tab2"));
    assert!(bundle.strict);
    assert!(
        bundle
            .text_ops
            .iter()
            .any(|op| matches!(op, DocTextOp::UpdateDocStyle { pageless: true, .. }))
    );
    assert!(
        bundle
            .text_ops
            .iter()
            .any(|op| matches!(op, DocTextOp::InsertNewTable { .. }))
    );
    assert_eq!(bundle.image_ops.len(), 1);
    assert_eq!(bundle.blobs.len(), 1);
    assert!(matches!(
        bundle.image_ops[0].slot,
        ImageTargetSlot::BodyParagraph { .. }
    ));
    let fig_sha = bundle.image_ops[0].blob_sha256.clone();
    assert!(json_opt.expect("JSON").contains("frisket.patch/v2"));

    // 2. Live v2 snapshot with matching SHA-256 elides the 3x PNG blob (0 B!) and checks C006/C003.
    let live_v2 = LiveSnapshot {
        schema: SNAPSHOT_SCHEMA_V2.to_owned(),
        document_id: "doc-99".to_owned(),
        revision_id: "rev-10".to_owned(),
        tab_id: Some("t.tab2".to_owned()),
        plain_text: "Q4 Architecture\nZero-Arial Docs API v2\n1 Overview\nService payments-api calls ledger-db with zero drift.\n".to_owned(),
        comments: Vec::new(),
        available_tabs: vec![
            LiveTabMeta { tab_id: "t.0".to_owned(), title: "Summary".to_owned(), index: 0, parent_tab_id: None },
            LiveTabMeta { tab_id: "t.tab2".to_owned(), title: "Design".to_owned(), index: 1, parent_tab_id: None },
        ],
        body_end_index: 120,
        has_suggestions: false,
        comments_source: Some("currentonly".to_owned()),
        blocks: vec![
            LiveDocBlock::Paragraph {
                child_index: 0,
                start_index: 1,
                end_index: 17,
                named_style: "TITLE".to_owned(),
                bullet: false,
                text: "Q4 Architecture\n".to_owned(),
                inline_images: Vec::new(),
            },
            LiveDocBlock::Paragraph {
                child_index: 1,
                start_index: 17,
                end_index: 40,
                named_style: "SUBTITLE".to_owned(),
                bullet: false,
                text: "Zero-Arial Docs API v2\n".to_owned(),
                inline_images: Vec::new(),
            },
            LiveDocBlock::Paragraph {
                child_index: 2,
                start_index: 40,
                end_index: 49,
                named_style: "HEADING_1".to_owned(),
                bullet: false,
                text: "Overview\n".to_owned(),
                inline_images: Vec::new(),
            },
            LiveDocBlock::Paragraph {
                child_index: 3,
                start_index: 49,
                end_index: 108,
                named_style: "NORMAL_TEXT".to_owned(),
                bullet: false,
                text: "Service payments-api calls ledger-db with old drift.\n".to_owned(),
                inline_images: Vec::new(),
            },
            LiveDocBlock::Paragraph {
                child_index: 4,
                start_index: 108,
                end_index: 110,
                named_style: "NORMAL_TEXT".to_owned(),
                bullet: false,
                text: "\n".to_owned(),
                inline_images: vec![LiveInlineImage {
                    inline_object_id: "kix.img1".to_owned(),
                    utf16_index: 108,
                    alt_title: Some(format!("frisket:fig:fig/arch.toml:sha256:{fig_sha}")),
                    frisket_key: Some("fig/arch.toml".to_owned()),
                    blob_sha256: Some(fig_sha),
                }],
            },
        ],
    };
    let (inc_bundle, _, inc_rep) =
        reconcile_doc_snapshot_for_tab(&live_v2, doc, &assets, Some("Design"));
    assert!(inc_rep.ok, "{:#?}", inc_rep.diagnostics);
    let inc = inc_bundle.expect("incremental v2 bundle");
    assert_eq!(inc.tab_id.as_deref(), Some("t.tab2"));
    assert!(inc.blobs.is_empty(), "unchanged 3x PNG must send 0 bytes");
    assert!(inc.image_ops.is_empty(), "unchanged figure must be elided");
    assert!(
        inc.text_ops
            .iter()
            .any(|op| matches!(op, DocTextOp::InsertText { text, .. } if text == "zero"))
    );

    // Unknown --tab fails with C006.
    let (_, _, bad_tab_rep) =
        reconcile_doc_snapshot_for_tab(&live_v2, doc, &assets, Some("Nonexistent"));
    assert!(!bad_tab_rep.ok);
    assert!(bad_tab_rep.diagnostics.iter().any(|d| d.code == "C006"));

    // Active Suggesting-mode edits fail with C003.
    let mut sug_live = live_v2;
    sug_live.has_suggestions = true;
    let (_, _, sug_rep) = reconcile_doc_snapshot(&sug_live, doc, &assets);
    assert!(!sug_rep.ok);
    assert!(sug_rep.diagnostics.iter().any(|d| d.code == "C003"));
}

#[test]
fn v2_slides_resolves_frisket_key_to_google_object_id_and_elides_unchanged_blob() {
    let deck = "\
+++
title = \"Arch Deck\"
kit = \"frisket\"
kind = \"deck\"
+++

::: slide arch { template = figure, title = \"System Pipeline\" }
::: figure pipeline { src = \"fig/pipe.toml\", caption = \"Pipeline\" }
::: notes
Updated v2 notes.
:::
:::
";
    let mut assets = AssetMap::default();
    assets.tympan_sources.insert(
        "fig/pipe.toml".to_owned(),
        b"[figure]\nareas = \"a b\"\n[box.a]\nlabel = \"A\"\n[box.b]\nlabel = \"B\"\n[[edge]]\nfrom = \"a\"\nto = \"b\"\n".to_vec(),
    );
    let live_v2 = LiveSlideSnapshot {
        schema: SLIDE_SNAPSHOT_SCHEMA_V2.to_owned(),
        presentation_id: "pres-99".to_owned(),
        revision_id: "srev-12".to_owned(),
        slide_ids: vec!["g12345_slide0".to_owned()],
        elements: vec![LiveSlideElement {
            object_id: "g99999_img".to_owned(),
            slide_id: "g12345_slide0".to_owned(),
            kind: "image".to_owned(),
            text: None,
            has_unresolved_comment: true,
            frisket_key: Some("arch-fig".to_owned()),
            blob_sha256: None,
            rows: None,
            cols: None,
            table_cells: Vec::new(),
        }],
    };
    let (b_opt, _, rep) = reconcile_slide_snapshot(&live_v2, deck, &assets);
    assert!(rep.ok, "{:#?}", rep.diagnostics);
    let b = b_opt.expect("v2 slide bundle");
    assert_eq!(b.schema, SLIDE_PATCH_SCHEMA_V2);
    assert_eq!(b.image_ops.len(), 1);
    assert_eq!(b.image_ops[0].object_id, "g99999_img");
    assert!(!b.image_ops[0].unchanged);
    assert_eq!(b.blobs.len(), 1);
    assert!(
        b.v2_ops
            .iter()
            .any(|op| matches!(op, SlidePatchOpV2::UpdateNotes { slide_id, .. } if slide_id == "g12345_slide0"))
    );

    // Re-sync with matching SHA-256 elides the PNG blob completely!
    let mut live_same = live_v2;
    live_same.elements[0].blob_sha256 = Some(b.image_ops[0].blob_sha256.clone());
    let (b2_opt, _, rep2) = reconcile_slide_snapshot(&live_same, deck, &assets);
    assert!(rep2.ok);
    let b2 = b2_opt.expect("v2 slide bundle 2");
    assert!(
        b2.blobs.is_empty(),
        "unchanged slide image must send 0 bytes"
    );
    assert!(b2.image_ops[0].unchanged);
}

#[test]
fn canonical_formatting_helpers_and_docs_v2_rfc_fixed_point() {
    assert_eq!(format_heading_plain("", "Architecture"), "Architecture");
    assert_eq!(
        format_heading_plain("1.2", "Rollout\nPlan"),
        "1.2 Rollout Plan"
    );
    assert_eq!(
        format_figure_caption("Figure\u{00A0}1", "Pipeline"),
        "Figure\u{00A0}1: Pipeline"
    );
    assert_eq!(format_subfigure_caption("(a)", "Left"), "(a) Left");

    let rfc = "\
+++
title = \"Order Pipeline\"
subtitle = \"Sub-300ms settlement\"
kit = \"executive\"
page = \"pageless\"
kind = \"rfc\"

[meta]
author = \"Tarek\"
status = \"Draft\"
+++

# Context

Event-driven settlement replaces polling.

::: callout { role = blue, title = \"Decision\" }
Keep idempotent replay keys.
:::

| Stage | Target |
| --- | ---: |
| Ingest | 40 ms |

::: figure arch { src = \"fig/arch.toml\", caption = \"Pipeline\" }
";
    let mut assets = AssetMap::default();
    assets.tympan_sources.insert(
        "fig/arch.toml".to_owned(),
        b"[figure]\nareas = \"a b\"\n[box.a]\nlabel = \"A\"\n[box.b]\nlabel = \"B\"\n[[edge]]\nfrom = \"a\"\nto = \"b\"\n".to_vec(),
    );

    let (empty_opt, _, empty_rep) = reconcile_doc_empty(rfc, &assets, Some("t.0".to_owned()));
    assert!(empty_rep.ok, "{:#?}", empty_rep.diagnostics);
    let empty_b = empty_opt.expect("empty bundle");
    let serialized = serde_json::to_string(&empty_b).expect("json");
    assert!(
        !serialized.contains("Figure Figure"),
        "must never double Figure prefix"
    );
    assert!(
        !serialized.contains("(("),
        "must never double subfigure parentheses"
    );

    // Simulate a live v2 snapshot matching the built RFC (eyebrow, title, subtitle, [meta] table,
    // heading, paragraph, callout table, pipe table, figure + caption) and verify 0-op fixed point!
    let fig_sha = empty_b.image_ops[0].blob_sha256.clone();
    let mut cursor = 1u32;
    let mk_para = |cursor: &mut u32, child_index: u32, named_style: &str, text: &str| {
        let start = *cursor;
        let len = text.encode_utf16().count() as u32;
        *cursor += len;
        LiveDocBlock::Paragraph {
            child_index,
            start_index: start,
            end_index: *cursor,
            named_style: named_style.to_owned(),
            bullet: false,
            text: text.to_owned(),
            inline_images: Vec::new(),
        }
    };
    let mk_tbl =
        |cursor: &mut u32, child_index: u32, rows: u32, cols: u32, entries: &[(u32, u32, &str)]| {
            let t_start = *cursor;
            let mut cells = Vec::new();
            for &(r, c, txt) in entries {
                let cs = *cursor;
                let len = txt.encode_utf16().count() as u32;
                *cursor += len;
                cells.push(LiveTableCell {
                    row: r,
                    col: c,
                    start_index: cs,
                    end_index: *cursor,
                    text: txt.to_owned(),
                    paragraphs: vec![LiveCellPara {
                        start_index: cs,
                        end_index: *cursor,
                        text: txt.to_owned(),
                        inline_images: Vec::new(),
                    }],
                });
            }
            LiveDocBlock::Table {
                child_index,
                start_index: t_start,
                end_index: *cursor,
                rows,
                cols,
                cells,
            }
        };
    let blocks = vec![
        mk_para(&mut cursor, 0, "NORMAL_TEXT", "REQUEST FOR COMMENTS\n"),
        mk_para(&mut cursor, 1, "TITLE", "Order Pipeline\n"),
        mk_para(&mut cursor, 2, "SUBTITLE", "Sub-300ms settlement\n"),
        mk_tbl(
            &mut cursor,
            3,
            1,
            2,
            &[(0, 0, "author: Tarek\n"), (0, 1, "status: Draft\n")],
        ),
        mk_para(&mut cursor, 4, "HEADING_1", "Context\n"),
        mk_para(
            &mut cursor,
            5,
            "NORMAL_TEXT",
            "Event-driven settlement replaces polling.\n",
        ),
        mk_tbl(
            &mut cursor,
            6,
            1,
            1,
            &[(0, 0, "Decision\nKeep idempotent replay keys.\n")],
        ),
        mk_tbl(
            &mut cursor,
            7,
            2,
            2,
            &[
                (0, 0, "Stage\n"),
                (0, 1, "Target\n"),
                (1, 0, "Ingest\n"),
                (1, 1, "40\u{00A0}ms\n"),
            ],
        ),
        {
            let s = cursor;
            cursor += 2;
            LiveDocBlock::Paragraph {
                child_index: 8,
                start_index: s,
                end_index: cursor,
                named_style: "NORMAL_TEXT".to_owned(),
                bullet: false,
                text: "\n".to_owned(),
                inline_images: vec![LiveInlineImage {
                    inline_object_id: "kix.1".to_owned(),
                    utf16_index: s,
                    alt_title: Some(format!("frisket:fig:fig/arch.toml:sha256:{fig_sha}")),
                    frisket_key: Some("fig/arch.toml".to_owned()),
                    blob_sha256: Some(fig_sha),
                }],
            }
        },
        mk_para(&mut cursor, 9, "NORMAL_TEXT", "Figure\u{00A0}1: Pipeline\n"),
    ];
    let live_fp = LiveSnapshot {
        schema: SNAPSHOT_SCHEMA_V2.to_owned(),
        document_id: "doc-fp".to_owned(),
        revision_id: "rev-1".to_owned(),
        tab_id: Some("t.0".to_owned()),
        plain_text: String::new(),
        comments: Vec::new(),
        available_tabs: vec![LiveTabMeta {
            tab_id: "t.0".to_owned(),
            title: "Main".to_owned(),
            index: 0,
            parent_tab_id: None,
        }],
        body_end_index: cursor + 1,
        has_suggestions: false,
        comments_source: Some("currentonly".to_owned()),
        blocks,
    };
    let (fp_bundle, _, fp_rep) = reconcile_doc_snapshot(&live_fp, rfc, &assets);
    assert!(fp_rep.ok, "{:#?}", fp_rep.diagnostics);
    let fp = fp_bundle.expect("fixed point bundle");
    assert!(
        fp.text_ops.is_empty(),
        "identical RFC must emit 0 text_ops (no eyebrow/meta/callout drift): {:#?}",
        fp.text_ops
    );
    assert!(fp.image_ops.is_empty());
    assert!(fp.blobs.is_empty());
}
