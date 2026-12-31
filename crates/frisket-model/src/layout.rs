//! Kit specifications, rich placed-page layout contracts, and pure asset inputs (`1 pt = 1,280`).

use std::collections::BTreeMap;

use crate::ast::TableAlign;
use crate::span::BoxRect;
use serde::{Deserialize, Serialize};

/// Semantic role color swatch matching Tympan's light palette.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct RoleColors {
    pub name: String,
    pub base_hex: String,
    pub solid_hex: String,
    pub wash_hex: String,
    pub border_hex: String,
    pub text_hex: String,
}

/// Font family selections for a dual-target kit (all native in Google Docs and bundled OFL).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct KitFonts {
    pub body: String,
    pub heading: String,
    pub mono: String,
    pub math: String,
}

/// Modular typographic scale and heading spacing rhythm (in `1/1280 pt` sub-units).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct KitTypeScale {
    pub body_size_sub: i32,
    pub body_leading_sub: i32,
    pub mono_size_sub: i32,
    pub caption_size_sub: i32,
    pub h1_size_sub: i32,
    pub h2_size_sub: i32,
    pub h3_size_sub: i32,
    pub h1_before_sub: i32,
    pub h1_after_sub: i32,
    pub h2_before_sub: i32,
    pub h2_after_sub: i32,
    pub h3_before_sub: i32,
    pub h3_after_sub: i32,
    pub para_gap_sub: i32,
}

/// Page dimensions and margins in exact `1/1280 pt` sub-units.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct KitPageMetrics {
    pub width_sub: i32,
    pub height_sub: i32,
    pub margin_x_sub: i32,
    pub margin_y_sub: i32,
}

/// Base neutral + accent color palette.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct KitPalette {
    pub paper_hex: String,
    pub accent_hex: String,
    pub ink_hex: String,
    pub muted_hex: String,
    pub surface_hex: String,
    pub rule_hex: String,
}

/// Resolved dual-target kit metrics (all sizes in exact sub-units, `1 pt = 1,280`).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct KitSpec {
    pub name: String,
    pub fonts: KitFonts,
    pub scale: KitTypeScale,
    pub page: KitPageMetrics,
    pub palette: KitPalette,
    pub roles: BTreeMap<String, RoleColors>,
}

impl KitSpec {
    /// Printable content box inside page margins.
    #[must_use]
    pub fn content_rect(&self) -> BoxRect {
        BoxRect {
            x0: self.page.margin_x_sub,
            y0: self.page.margin_y_sub,
            x1: self.page.width_sub.saturating_sub(self.page.margin_x_sub),
            y1: self.page.height_sub.saturating_sub(self.page.margin_y_sub),
        }
    }

    /// Look up a semantic role color swatch, falling back to `slate`.
    #[must_use]
    pub fn role(&self, name: &str) -> Option<&RoleColors> {
        self.roles.get(name).or_else(|| self.roles.get("slate"))
    }
}

/// Inline text style for placed runs.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RunStyle {
    #[default]
    Regular,
    Bold,
    Italic,
    Code,
    Math,
    Link,
    Badge,
}

/// A styled run inside a placed line.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct PlacedRun {
    pub text: String,
    pub style: RunStyle,
    pub role: Option<String>,
    pub width_sub: i32,
}

/// A single Knuth-Plass broken line with exact horizontal width and vertical bounds.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct PlacedLine {
    pub text: String,
    pub runs: Vec<PlacedRun>,
    pub width_sub: i32,
    pub y_baseline_sub: i32,
}

/// A laid-out table cell at an exact column width.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct PlacedCell {
    pub lines: Vec<PlacedLine>,
    pub align: TableAlign,
    pub badge_role: Option<String>,
}

/// A laid-out table row.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct PlacedRow {
    pub is_header: bool,
    pub height_sub: i32,
    pub cells: Vec<PlacedCell>,
}

/// Framing mode for raster screenshots and figures.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FigureFrame {
    #[default]
    None,
    Hairline,
    Mat,
}

/// Pre-loaded asset bytes passed into the pure layout/export pipeline by the CLI edge.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct AssetMap {
    pub pngs: BTreeMap<String, Vec<u8>>,
    pub tympan_sources: BTreeMap<String, Vec<u8>>,
    /// The data files that charts read, by their path beside the document.
    pub figure_data: BTreeMap<String, Vec<u8>>,
    /// How large the type of each drawn Tympan figure is, by its `src`.
    pub figure_types: BTreeMap<String, FigureType>,
}

/// The canvas of a drawn figure and its smallest type, in one unit.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct FigureType {
    pub canvas: i32,
    pub smallest_em: i32,
}

/// One subfigure cell placed inside a side-by-side `::: figure-grid` container.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct PlacedSubFigure {
    pub label: String,
    pub src: String,
    pub caption: String,
    pub img_rect: BoxRect,
    pub frame: FigureFrame,
}

/// A list item as it is set: its place in the nesting, its number and its lines.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct PlacedItem {
    pub depth: u8,
    pub ordered: bool,
    /// The item's number within its own list, from `1`; `0` for a bulleted item.
    pub number: u32,
    pub lines: Vec<PlacedLine>,
}

impl PlacedItem {
    /// The marker of the item in outputs that write it as text.
    #[must_use]
    pub fn marker(&self) -> String {
        match (self.ordered, self.depth) {
            (true, _) => format!("{}.", self.number),
            (false, 0) => "\u{2022}".to_owned(),
            (false, 1) => "\u{25E6}".to_owned(),
            (false, _) => "\u{2013}".to_owned(),
        }
    }
}

/// Kind of placed block on a page.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PlacedKind {
    TitleBanner {
        eyebrow: Option<String>,
        title: String,
        subtitle: Option<String>,
        meta: BTreeMap<String, String>,
    },
    Heading {
        level: u8,
        number: String,
        text: String,
        id: Option<String>,
    },
    Paragraph {
        lines: Vec<PlacedLine>,
    },
    Code {
        lang: Option<String>,
        lines: Vec<String>,
    },
    Callout {
        role: String,
        title: String,
        paragraphs: Vec<Vec<PlacedLine>>,
    },
    Table {
        col_widths_sub: Vec<i32>,
        pad_x_sub: i32,
        pad_y_sub: i32,
        rows: Vec<PlacedRow>,
    },
    Figure {
        id: Option<String>,
        number: String,
        src: String,
        caption: String,
        img_rect: BoxRect,
        frame: FigureFrame,
        png_width_px: Option<u32>,
        png_height_px: Option<u32>,
    },
    FigureGrid {
        id: Option<String>,
        number: String,
        caption: String,
        gutter_sub: i32,
        items: Vec<PlacedSubFigure>,
    },
    List {
        ordered: bool,
        items: Vec<PlacedItem>,
    },
    Divider,
}

/// A single kernel-checked block placed on a specific page.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct PlacedBlock {
    pub page: u32,
    pub rect: BoxRect,
    pub keep_with_next: bool,
    /// Whether this block is the rest of the paragraph that the block before it began.
    #[serde(default)]
    pub continues: bool,
    pub kind: PlacedKind,
}

/// A finished, kernel-validated placed document ready for PDF / HTML / Google Docs backends.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct PlacedDoc {
    pub title: Option<String>,
    pub subtitle: Option<String>,
    pub kit: KitSpec,
    pub page_count: u32,
    pub blocks: Vec<PlacedBlock>,
}

impl PlacedDoc {
    /// The document with every paragraph that was split across pages or columns made whole again,
    /// for outputs that reflow and have no pages of their own to keep.
    #[must_use]
    pub fn unpaginated(&self) -> Self {
        let mut blocks: Vec<PlacedBlock> = Vec::with_capacity(self.blocks.len());
        for block in &self.blocks {
            if block.continues
                && let PlacedKind::Paragraph { lines: rest } = &block.kind
                && let Some(PlacedBlock {
                    kind: PlacedKind::Paragraph { lines },
                    ..
                }) = blocks.last_mut()
            {
                lines.extend(rest.iter().cloned());
            } else {
                blocks.push(block.clone());
            }
        }
        Self {
            blocks,
            ..self.clone()
        }
    }
}

/// Format a heading's display text without leading spaces when `number` is empty and with
/// internal balanced line breaks collapsed to single spaces (`#36`).
#[must_use]
pub fn format_heading_plain(number: &str, text: &str) -> String {
    let clean_text = text.replace('\n', " ");
    let clean_text = clean_text.trim();
    let clean_num = number.trim();
    if clean_num.is_empty() {
        clean_text.to_owned()
    } else if clean_text.is_empty() {
        clean_num.to_owned()
    } else {
        format!("{clean_num} {clean_text}")
    }
}

/// Format a figure caption without doubling an existing `"Figure"` prefix in `number` (`#36`).
#[must_use]
pub fn format_figure_caption(number: &str, caption: &str) -> String {
    let clean_num = number.trim();
    let clean_cap = caption.replace('\n', " ");
    let clean_cap = clean_cap.trim();
    let prefix = if clean_num.is_empty() {
        String::new()
    } else if clean_num.starts_with("Figure") {
        clean_num.to_owned()
    } else {
        format!("Figure {clean_num}")
    };
    if prefix.is_empty() {
        clean_cap.to_owned()
    } else if clean_cap.is_empty() {
        prefix
    } else {
        format!("{prefix}: {clean_cap}")
    }
}

/// Format a subfigure caption without doubling existing parentheses in `label` (`#36`).
#[must_use]
pub fn format_subfigure_caption(label: &str, caption: &str) -> String {
    let clean_cap = caption.replace('\n', " ");
    let clean_cap = clean_cap.trim();
    if clean_cap.is_empty() {
        return String::new();
    }
    let clean_lbl = label.trim();
    if clean_lbl.is_empty() {
        clean_cap.to_owned()
    } else if clean_lbl.starts_with('(') && clean_lbl.ends_with(')') {
        format!("{clean_lbl} {clean_cap}")
    } else {
        format!("({clean_lbl}) {clean_cap}")
    }
}
