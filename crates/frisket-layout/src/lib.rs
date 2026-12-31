//! Boxes-and-Glue layout engine: Knuth-Plass line breaking, Skrifa table column solver,
//! penalty pagination, asset framing, and Lean-4 kernel validation (`frisket-kernel::typeset`).

#![forbid(unsafe_code)]

pub mod assets;
pub mod balanced;
mod blocks;
pub mod deck;
mod deck_cards;
mod deck_parts;
mod deck_slots;
mod expand;
mod flow;
pub mod knuth_plass;
mod list;
mod math;
pub mod measure;
pub mod microtype;
mod refs;
mod table;
mod type_size;

use frisket_kernel::typeset::Rect;
use frisket_kernel::{SUB_PER_PT, pt_to_sub};
use frisket_model::ast::Document;
use frisket_model::diag::{Diagnostic, ReadingPage, Severity};
use frisket_model::layout::{AssetMap, KitSpec, PlacedBlock, PlacedDoc, PlacedKind};
use frisket_model::span::BoxRect;

pub use deck::layout_deck;
pub use math::{FORMULA_SCALE, FormulaRequest, formula_requests};

use crate::blocks::{Counters, measure_block};
use crate::expand::expand;
use crate::flow::Flow;
use crate::measure::{FontBundle, Measurer};
use crate::microtype::typeset_prose;
use crate::refs::{RefLabels, sections_numbered};

/// Lay out a parsed document with OpenType glyph shaping, Knuth-Plass line breaking,
/// deterministic table column solving, penalty pagination, asset framing, and kernel checks.
#[must_use]
pub fn layout_document(
    doc: &Document,
    kit: &KitSpec,
    fonts: FontBundle<'_>,
    assets: &AssetMap,
) -> (PlacedDoc, Vec<ReadingPage>, Vec<Diagnostic>) {
    let mut diags = Vec::new();
    let Some(measurer) = Measurer::new(fonts) else {
        diags.push(Diagnostic {
            code: "K001".to_owned(),
            severity: Severity::Error,
            message: "failed to parse bundled OpenType fonts".to_owned(),
            span: None,
            fixes: Vec::new(),
        });
        let empty = PlacedDoc {
            title: doc.frontmatter.title.clone(),
            subtitle: doc.frontmatter.subtitle.clone(),
            kit: kit.clone(),
            page_count: 0,
            blocks: Vec::new(),
        };
        return (empty, Vec::new(), diags);
    };

    let refs = RefLabels::build(doc);
    let page_bounds: Rect = kit.content_rect().into();
    let mut flow = Flow::new(page_bounds, doc.frontmatter.columns == Some(2));

    if let Some((banner, next_y)) =
        place_title_banner(doc, page_bounds, flow.page(), page_bounds.y0, &measurer)
    {
        flow.place_banner(banner, next_y);
    }

    let numbered = sections_numbered(doc);
    let mut counters = Counters {
        numbered,
        ..Counters::default()
    };
    let laid = expand(doc);
    for (idx, item) in laid.iter().enumerate() {
        let block = &item.block;
        counters.numbered = numbered && !item.unnumbered;
        let mut measured = measure_block(
            block,
            flow.column(),
            kit,
            &refs,
            &mut counters,
            &measurer,
            assets,
            &mut diags,
        );
        measured.keep_with_next |= item.keep_with_next;
        flow.place(measured, block.span, idx + 1 < laid.len(), kit, &mut diags);
    }
    let (placed, page) = flow.finish();

    let reading = build_reading(&placed, page, page_bounds);
    let placed_doc = PlacedDoc {
        title: doc.frontmatter.title.clone(),
        subtitle: doc.frontmatter.subtitle.clone(),
        kit: kit.clone(),
        page_count: page,
        blocks: placed,
    };
    (placed_doc, reading, diags)
}

fn kind_eyebrow(kind: Option<&str>) -> Option<String> {
    let raw = kind?.trim();
    match raw {
        "" | "doc" | "document" | "deck" => None,
        "rfc" => Some("REQUEST FOR COMMENTS".to_owned()),
        "adr" => Some("ARCHITECTURE DECISION RECORD".to_owned()),
        "paper" => Some("RESEARCH PAPER".to_owned()),
        "memo" => Some("TECHNICAL MEMO".to_owned()),
        "report" => Some("TECHNICAL REPORT".to_owned()),
        "spec" => Some("TECHNICAL SPECIFICATION".to_owned()),
        other => Some(other.to_uppercase()),
    }
}

fn place_title_banner(
    doc: &Document,
    bounds: Rect,
    page: u32,
    cursor_y: i32,
    measurer: &Measurer<'_>,
) -> Option<(PlacedBlock, i32)> {
    let raw_title = doc.frontmatter.title.as_deref()?;
    let measure = bounds.x1.saturating_sub(bounds.x0);
    let eyebrow = kind_eyebrow(doc.frontmatter.kind.as_deref());
    let title_lines = crate::balanced::break_balanced(
        &typeset_prose(raw_title),
        measure,
        pt_to_sub(23),
        crate::measure::FaceKind::HeadingBold,
        measurer,
    );
    let subtitle_lines = doc.frontmatter.subtitle.as_deref().map(|sub| {
        crate::balanced::break_balanced(
            &typeset_prose(sub),
            measure,
            pt_to_sub(12),
            crate::measure::FaceKind::Regular,
            measurer,
        )
    });

    let mut h = if eyebrow.is_some() { pt_to_sub(14) } else { 0 };
    h = h.saturating_add(pt_to_sub(28).saturating_mul(title_lines.len().max(1) as i32));
    if let Some(ref sl) = subtitle_lines {
        h = h
            .saturating_add(pt_to_sub(4))
            .saturating_add(pt_to_sub(17).saturating_mul(sl.len().max(1) as i32));
    }
    if !doc.frontmatter.meta.is_empty() {
        let rows = doc.frontmatter.meta.len().div_ceil(2) as i32;
        h = h
            .saturating_add(pt_to_sub(18))
            .saturating_add(rows * pt_to_sub(17));
    }
    let rect = Rect {
        x0: bounds.x0,
        y0: cursor_y,
        x1: bounds.x1,
        y1: cursor_y.saturating_add(h),
    };
    let block = PlacedBlock {
        page,
        rect: BoxRect::from(rect),
        keep_with_next: false,
        continues: false,
        kind: PlacedKind::TitleBanner {
            eyebrow,
            title: title_lines.join("\n"),
            subtitle: subtitle_lines.map(|sl| sl.join("\n")),
            meta: doc.frontmatter.meta.clone(),
        },
    };
    Some((block, rect.y1.saturating_add(pt_to_sub(18))))
}

fn build_reading(placed: &[PlacedBlock], page_count: u32, bounds: Rect) -> Vec<ReadingPage> {
    let page_height = bounds.y1.saturating_sub(bounds.y0);
    let mut reading = Vec::new();
    for p in 1..=page_count {
        let mut max_y = bounds.y0;
        let mut parts = Vec::new();
        for b in placed.iter().filter(|b| b.page == p) {
            max_y = max_y.max(b.rect.y1);
            if let Some(label) = summarize_kind(&b.kind) {
                parts.push(label);
            }
        }
        let used = max_y.saturating_sub(bounds.y0).max(0);
        let fill_pct = if page_height > 0 {
            u8::try_from(((i64::from(used) * 100) / i64::from(page_height)).clamp(0, 100))
                .unwrap_or(100)
        } else {
            0
        };
        reading.push(ReadingPage {
            page: p,
            fill_percent: fill_pct,
            summary: if parts.is_empty() {
                "prose".to_owned()
            } else {
                parts.join(", ")
            },
        });
    }
    reading
}

fn summarize_kind(kind: &PlacedKind) -> Option<String> {
    match kind {
        PlacedKind::TitleBanner { title, .. } => Some(format!("Title '{title}'")),
        PlacedKind::Heading { number, text, .. } => {
            if number.is_empty() {
                Some(format!("Heading '{text}'"))
            } else {
                Some(format!("§{number} '{text}'"))
            }
        }
        PlacedKind::Table {
            col_widths_sub,
            rows,
            ..
        } => {
            let cols_pt: Vec<String> = col_widths_sub
                .iter()
                .map(|w| format!("{}", w / SUB_PER_PT))
                .collect();
            Some(format!(
                "Table ({}r, cols {}pt)",
                rows.len(),
                cols_pt.join("/")
            ))
        }
        PlacedKind::Figure {
            number, img_rect, ..
        } => {
            let w_pt = (img_rect.x1 - img_rect.x0) / SUB_PER_PT;
            let h_pt = (img_rect.y1 - img_rect.y0) / SUB_PER_PT;
            let what = if number.is_empty() { "Formula" } else { number };
            Some(format!("{what} ({w_pt}×{h_pt}pt)"))
        }
        PlacedKind::FigureGrid { number, items, .. } => {
            Some(format!("{number} ({}-up grid)", items.len()))
        }
        PlacedKind::Callout { title, .. } => Some(format!("Callout '{title}'")),
        _ => None,
    }
}
