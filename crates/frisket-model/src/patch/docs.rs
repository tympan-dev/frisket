//! Persisted Google Docs snapshot and patch wire contracts (`v1` and `v2`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{EncodedBlob, default_true};

/// Schema identifier for `v1` Google Docs patch bundles.
pub const PATCH_SCHEMA: &str = "frisket.patch/v1";

/// Schema identifier for `v2` Google Docs patch bundles (multi-tab, rich Docs API, chunked blobs).
pub const PATCH_SCHEMA_V2: &str = "frisket.patch/v2";

/// Schema identifier for `v1` live Google Docs snapshots.
pub const SNAPSHOT_SCHEMA: &str = "frisket.snapshot/v1";

/// Schema identifier for `v2` live Google Docs snapshots exported by `docs-sidebar.gs`.
pub const SNAPSHOT_SCHEMA_V2: &str = "frisket.snapshot/v2";

/// An anchored reviewer comment on a live Google Doc.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct LiveComment {
    pub id: String,
    pub author: String,
    pub quoted_text: String,
    pub content: String,
    pub resolved: bool,
}

/// Metadata for one tab inside a multi-tab Google Doc (`includeTabsContent: true`).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct LiveTabMeta {
    pub tab_id: String,
    pub title: String,
    pub index: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_tab_id: Option<String>,
}

/// One inline image present inside a live Google Doc paragraph or table cell.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct LiveInlineImage {
    pub inline_object_id: String,
    pub utf16_index: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alt_title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frisket_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blob_sha256: Option<String>,
}

/// One paragraph inside a live Google Doc table cell.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct LiveCellPara {
    pub start_index: u32,
    pub end_index: u32,
    pub text: String,
    #[serde(default)]
    pub inline_images: Vec<LiveInlineImage>,
}

/// One cell inside a live Google Doc table with exact server Kix UTF-16 indices.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct LiveTableCell {
    pub row: u32,
    pub col: u32,
    pub start_index: u32,
    pub end_index: u32,
    pub text: String,
    #[serde(default)]
    pub paragraphs: Vec<LiveCellPara>,
}

/// One top-level structural element inside a Google Doc tab body with exact Kix coordinates.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum LiveDocBlock {
    Paragraph {
        child_index: u32,
        start_index: u32,
        end_index: u32,
        #[serde(default)]
        named_style: String,
        #[serde(default)]
        bullet: bool,
        text: String,
        #[serde(default)]
        inline_images: Vec<LiveInlineImage>,
    },
    Table {
        child_index: u32,
        start_index: u32,
        end_index: u32,
        rows: u32,
        cols: u32,
        #[serde(default)]
        cells: Vec<LiveTableCell>,
    },
    Other {
        child_index: u32,
        start_index: u32,
        end_index: u32,
        element_kind: String,
    },
}

/// Live Google Doc snapshot (`v1` or `v2`) used as the diff base for comment-safe updates.
#[tauten::persisted]
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct LiveSnapshot {
    pub schema: String,
    pub document_id: String,
    pub revision_id: String,
    pub tab_id: Option<String>,
    #[serde(default)]
    pub plain_text: String,
    #[serde(default)]
    pub comments: Vec<LiveComment>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub available_tabs: Vec<LiveTabMeta>,
    #[serde(default)]
    pub body_end_index: u32,
    #[serde(default)]
    pub has_suggestions: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comments_source: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blocks: Vec<LiveDocBlock>,
}

/// Legacy `v1` atomic UTF-16 or blob patch operation kept for backward compatibility.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "kebab-case")]
pub enum PatchOp {
    DeleteUtf16Range {
        start: u32,
        end: u32,
    },
    InsertUtf16Text {
        index: u32,
        text: String,
    },
    InsertImageBlob {
        paragraph_index: u32,
        mime: String,
        width_pt: i32,
        base64: String,
    },
}

/// Explicit full-mask run style emitted for Docs API `updateTextStyle` (zero Arial fallback).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct DocTextStyle {
    pub font_family: String,
    pub font_weight: u16,
    pub font_size_pt_x10: u32,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub fg_hex: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bg_hex: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link_url: Option<String>,
    #[serde(default)]
    pub is_code: bool,
}

/// Line spacing in percent of normal (100). Never 0, which the sidebar script would silently read
/// as "not given" and replace with its own default.
#[tauten::refined(value >= 1 && value <= 1000, serde)]
pub struct LineSpacingPct(u32);

/// Explicit paragraph style emitted for Docs API `updateParagraphStyle`.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct DocParaStyle {
    pub named_style: String,
    pub alignment: String,
    pub space_above_pt_x10: u32,
    pub space_below_pt_x10: u32,
    pub line_spacing_pct: LineSpacingPct,
    pub keep_with_next: bool,
    pub keep_lines_together: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border_bottom_hex: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shading_hex: Option<String>,
    #[serde(default)]
    pub indent_start_pt_x10: u32,
}

/// Relative UTF-16 styled run inside a newly inserted paragraph or table cell.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct DocStyledRun {
    pub start_offset: u32,
    pub end_offset: u32,
    pub style: DocTextStyle,
}

/// Content and styling for one cell populated in Sub-batch 1B after `insertTable`.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct DocTableCellSpec {
    pub row: u32,
    pub col: u32,
    pub text: String,
    pub para_style: DocParaStyle,
    #[serde(default)]
    pub runs: Vec<DocStyledRun>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bg_hex: Option<String>,
    pub pad_pt: u16,
}

/// Specification of a table inserted in Sub-batch 1A and populated in Sub-batch 1B.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct NewTableSpec {
    pub insert_index: u32,
    pub rows: u32,
    pub cols: u32,
    pub col_widths_pt: Vec<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border_hex: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accent_left_hex: Option<String>,
    pub borderless: bool,
    pub cells: Vec<DocTableCellSpec>,
    pub table_ordinal: u32,
}

/// Structural row/column mutation on an existing Google Docs table.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "kebab-case")]
pub enum TableStructAction {
    InsertRow {
        table_start_index: u32,
        row_index: u32,
        insert_below: bool,
    },
    DeleteRow {
        table_start_index: u32,
        row_index: u32,
    },
    InsertColumn {
        table_start_index: u32,
        col_index: u32,
        insert_right: bool,
    },
    DeleteColumn {
        table_start_index: u32,
        col_index: u32,
    },
}

/// Phase 1 Docs API v2 operation (`<= 8` variants, respecting Tauten `max_enum_variants = 12`).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "kebab-case")]
pub enum DocTextOp {
    UpdateDocStyle {
        pageless: bool,
        margin_top_pt: u32,
        margin_bottom_pt: u32,
        margin_left_pt: u32,
        margin_right_pt: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        page_bg_hex: Option<String>,
    },
    DeleteRange {
        start: u32,
        end: u32,
    },
    InsertText {
        index: u32,
        text: String,
    },
    StyleParagraph {
        start: u32,
        end: u32,
        style: DocParaStyle,
    },
    SetBullets {
        start: u32,
        end: u32,
        ordered: bool,
        remove: bool,
    },
    StyleText {
        start: u32,
        end: u32,
        style: DocTextStyle,
    },
    MutateTableStructure {
        action: TableStructAction,
    },
    InsertNewTable {
        spec: NewTableSpec,
    },
}

/// Non-clamping, typed Phase 2 image target slot in the post-Phase-1 Google Doc body.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(tag = "slot_kind", rename_all = "kebab-case")]
pub enum ImageTargetSlot {
    BodyParagraph {
        child_index: u32,
        replace_existing: bool,
    },
    TableCellParagraph {
        table_child_index: u32,
        row: u32,
        col: u32,
        cell_child_index: u32,
        replace_existing: bool,
    },
}

/// Phase 2 `DocumentApp` image placement referencing a content-addressed blob in `bundle.blobs`.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct DocImageOp {
    pub frisket_key: String,
    pub blob_sha256: String,
    pub slot: ImageTargetSlot,
    pub width_pt: i32,
    pub height_pt: i32,
    pub alt_title: String,
    pub alt_desc: String,
}

/// Verified patch bundle (`v1` or `v2`) emitted by `frisket-export-gdocs`.
#[tauten::persisted]
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct PatchBundle {
    pub schema: String,
    pub document_id: String,
    pub base_revision_id: String,
    pub tab_id: Option<String>,
    #[serde(default = "default_true")]
    pub strict: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ops: Vec<PatchOp>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub text_ops: Vec<DocTextOp>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub image_ops: Vec<DocImageOp>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub blobs: BTreeMap<String, EncodedBlob>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_body_children: Option<u32>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_spacing_is_a_plain_number_that_is_never_zero() {
        let json = serde_json::to_string(&LineSpacingPct::lit::<128>()).unwrap();
        assert_eq!(json, "128");
        let read = |text: &str| serde_json::from_str::<LineSpacingPct>(text);
        assert_eq!(read("50").unwrap().get(), 50);
        assert!(read("0").is_err());
        assert!(read("1001").is_err());
    }
}
