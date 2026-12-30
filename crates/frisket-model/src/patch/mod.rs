//! Persisted wire contracts for live Google Docs & Slides reconciliation (`v1` and `v2`, `#31`).
//!
//! `v2` adds multi-tab snapshots (`available_tabs`, `blocks` with exact server Kix UTF-16 ranges),
//! rich Docs API styling & two-sub-batch new tables (`DocTextOp`), typed non-clamping Phase 2
//! image slots (`ImageTargetSlot`), SHA-256 content-addressed `blobs`, strict preflight receipts
//! (`ExecutionReceipt`), and rich-run Object-ID Slides patches (`SlidePatchOpV2`), while remaining
//! 100% backward-compatible with `v1` snapshots and bundles via `#[serde(default)]`.

mod docs;
mod slides;

use serde::{Deserialize, Serialize};

pub use docs::{
    DocImageOp, DocParaStyle, DocStyledRun, DocTableCellSpec, DocTextOp, DocTextStyle,
    ImageTargetSlot, LineSpacingPct, LiveCellPara, LiveComment, LiveDocBlock, LiveInlineImage,
    LiveSnapshot, LiveTabMeta, LiveTableCell, NewTableSpec, PATCH_SCHEMA, PATCH_SCHEMA_V2,
    PatchBundle, PatchOp, SNAPSHOT_SCHEMA, SNAPSHOT_SCHEMA_V2, TableStructAction,
};
pub use slides::{
    LiveSlideCell, LiveSlideElement, LiveSlideSnapshot, SLIDE_PATCH_SCHEMA, SLIDE_PATCH_SCHEMA_V2,
    SLIDE_SNAPSHOT_SCHEMA, SLIDE_SNAPSHOT_SCHEMA_V2, SlideImageOp, SlidePatchBundle, SlidePatchOp,
    SlidePatchOpV2, SlideRunStyle,
};

/// Schema identifier for structured Apps Script v2 preflight/execution receipts.
pub const RECEIPT_SCHEMA_V2: &str = "frisket.receipt/v2";

/// Content-addressed binary asset (typically a `3×` PNG figure) stored once per SHA-256 digest.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct EncodedBlob {
    pub mime: String,
    pub base64: String,
    pub byte_len: u32,
}

/// One skipped operation recorded in an [`ExecutionReceipt`].
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct ReceiptSkip {
    pub op_index: u32,
    pub target_id: String,
    pub reason: String,
}

/// Structured JSON receipt returned by `docs-sidebar.gs` and `slides-sidebar.gs` (`v2`).
#[tauten::persisted]
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct ExecutionReceipt {
    pub schema: String,
    pub ok: bool,
    pub dry_run: bool,
    pub old_revision_id: String,
    pub new_revision_id: Option<String>,
    pub applied_ops: u32,
    pub applied_images: u32,
    #[serde(default)]
    pub skipped: Vec<ReceiptSkip>,
    #[serde(default)]
    pub errors: Vec<String>,
}

pub(crate) fn default_true() -> bool {
    true
}
