//! An edit to a cell of a live table is in the patch, or refused with its place (`#72`).

use frisket_engine::reconcile_doc_snapshot;
use frisket_model::layout::AssetMap;
use frisket_model::patch::{
    DocTextOp, LiveCellPara, LiveDocBlock, LiveSnapshot, LiveTableCell, SNAPSHOT_SCHEMA_V2,
};

const DOC: &str = "\
+++
title = \"Orchard\"
+++

| Tree | Crates |
|---|---|
| Pear | twelve |
";

/// A live document with the table of [`DOC`], whose last cell holds `paragraphs`.
fn live(paragraphs: &[&str]) -> LiveSnapshot {
    let mut at = 11;
    let mut cells = Vec::new();
    let texts: [&[&str]; 4] = [&["Tree\n"], &["Crates\n"], &["Pear\n"], paragraphs];
    for (row, col, texts) in [
        (0, 0, texts[0]),
        (0, 1, texts[1]),
        (1, 0, texts[2]),
        (1, 1, texts[3]),
    ] {
        at += 2;
        let start = at;
        let mut held = Vec::new();
        for text in texts {
            let end = at + u32::try_from(text.len()).expect("short");
            held.push(LiveCellPara {
                start_index: at,
                end_index: end,
                text: (*text).to_owned(),
                inline_images: Vec::new(),
            });
            at = end;
        }
        cells.push(LiveTableCell {
            row,
            col,
            start_index: start,
            end_index: at,
            text: texts.concat(),
            paragraphs: held,
        });
    }
    LiveSnapshot {
        schema: SNAPSHOT_SCHEMA_V2.to_owned(),
        document_id: "doc-1".to_owned(),
        revision_id: "rev-1".to_owned(),
        tab_id: None,
        plain_text: "Orchard\n".to_owned(),
        comments: Vec::new(),
        available_tabs: Vec::new(),
        body_end_index: at + 2,
        has_suggestions: false,
        comments_source: None,
        blocks: vec![
            LiveDocBlock::Paragraph {
                child_index: 0,
                start_index: 1,
                end_index: 9,
                named_style: "TITLE".to_owned(),
                bullet: false,
                text: "Orchard\n".to_owned(),
                inline_images: Vec::new(),
            },
            LiveDocBlock::Table {
                child_index: 1,
                start_index: 10,
                end_index: at + 1,
                rows: 2,
                cols: 2,
                cells,
            },
        ],
    }
}

#[test]
fn an_edit_inside_one_paragraph_of_a_cell_is_in_the_patch() {
    let (bundle, _, report) = reconcile_doc_snapshot(&live(&["ten\n"]), DOC, &AssetMap::default());
    assert!(report.ok, "{:#?}", report.diagnostics);
    let ops = bundle.expect("a patch").text_ops;
    assert!(
        ops.iter()
            .any(|op| matches!(op, DocTextOp::InsertText { .. })),
        "{ops:?}"
    );
}

#[test]
fn an_edit_across_two_paragraphs_of_a_cell_is_refused_with_its_place() {
    let (_, _, report) =
        reconcile_doc_snapshot(&live(&["ten\n", "or so\n"]), DOC, &AssetMap::default());
    assert!(!report.ok);
    let refused = report
        .diagnostics
        .iter()
        .find(|d| d.code == "C003")
        .expect("a refusal");
    assert!(
        refused.message.contains("row 2, column 2"),
        "{}",
        refused.message
    );
}
