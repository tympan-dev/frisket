//! Boxes-and-Glue layout engine: Knuth-Plass line breaking, Skrifa table column solver,
//! penalty pagination, asset framing, and Lean-4 kernel validation (`frisket-kernel::typeset`).

#![forbid(unsafe_code)]

pub mod assets;
pub mod balanced;
mod blocks;
pub mod deck;
mod deck_cards;
mod deck_slots;
pub mod knuth_plass;
pub mod measure;
pub mod microtype;
mod refs;
mod table;

use frisket_kernel::typeset::{
    Rect, pagination_keep_next_ok, rect_in_bounds, vertical_gap_ok, widow_orphan_ok,
};
use frisket_kernel::{SUB_PER_PT, pt_to_sub};
use frisket_model::ast::Document;
use frisket_model::diag::{Diagnostic, ReadingPage, Severity};
use frisket_model::layout::{AssetMap, KitSpec, PlacedBlock, PlacedDoc, PlacedKind};
use frisket_model::span::BoxRect;

pub use deck::layout_deck;

use crate::blocks::{Counters, MeasuredBlock, measure_block};
use crate::measure::{FontBundle, Measurer};
use crate::microtype::typeset_prose;
use crate::refs::RefLabels;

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
    let two_col = doc.frontmatter.columns == Some(2);
    let col_gutter = pt_to_sub(18);
    let col_w = if two_col {
        ((page_bounds.x1 - page_bounds.x0) - col_gutter) / 2
    } else {
        page_bounds.x1 - page_bounds.x0
    };
    let mut page: u32 = 1;
    let mut col: u8 = 0;
    let mut cursor_y: i32 = page_bounds.y0;
    let mut placed: Vec<PlacedBlock> = Vec::new();

    if let Some((banner, next_y)) = place_title_banner(doc, page_bounds, page, cursor_y, &measurer)
    {
        placed.push(banner);
        cursor_y = next_y;
    }
    let page1_top_y = cursor_y;

    let numbered = doc
        .frontmatter
        .numbering
        .unwrap_or_else(|| doc.frontmatter.kind.as_deref() == Some("paper"));
    let mut counters = Counters {
        numbered,
        ..Counters::default()
    };
    for (idx, block) in doc.blocks.iter().enumerate() {
        let active_bounds = column_bounds(page_bounds, col, col_w, col_gutter, two_col);
        let mut mb = measure_block(
            block,
            active_bounds,
            kit,
            &refs,
            &mut counters,
            &measurer,
            assets,
            &mut diags,
        );
        let lookahead = if mb.keep_with_next && idx + 1 < doc.blocks.len() {
            pt_to_sub(48)
        } else {
            0
        };
        loop {
            let bounds = column_bounds(page_bounds, col, col_w, col_gutter, two_col);
            let top = if cursor_y > bounds.y0 {
                cursor_y.saturating_add(mb.space_before)
            } else {
                cursor_y
            };
            let available = bounds.y1.saturating_sub(top).saturating_sub(lookahead);
            let fits = mb.height <= available;
            let rest = if fits {
                None
            } else {
                split_paragraph(&mut mb, available, kit.scale.body_leading_sub)
            };

            // Place oversized atomic blocks once on an empty page so validation can report them.
            if fits || rest.is_some() || cursor_y <= bounds.y0 {
                let rect = Rect {
                    y0: top,
                    y1: top.saturating_add(mb.height),
                    ..bounds
                };
                if !two_col {
                    validate_placed_rect(&placed, page, rect, block.span, bounds, &mut diags);
                }
                cursor_y = rect.y1.saturating_add(mb.space_after);
                placed.push(place_block(mb, page, rect));
                let Some(tail) = rest else { break };
                mb = tail;
            }

            // Advance either the unbroken block or the remaining paragraph lines.
            if two_col && col == 0 {
                col = 1;
                cursor_y = if page == 1 { page1_top_y } else { bounds.y0 };
            } else {
                page = page.saturating_add(1);
                col = 0;
                cursor_y = bounds.y0;
            }
        }
    }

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

fn column_bounds(page: Rect, col: u8, col_w: i32, gutter: i32, two_col: bool) -> Rect {
    if !two_col {
        return page;
    }
    let x0 = if col == 0 {
        page.x0
    } else {
        page.x0.saturating_add(col_w).saturating_add(gutter)
    };
    Rect {
        x0,
        y0: page.y0,
        x1: x0.saturating_add(col_w),
        y1: page.y1,
    }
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
        kind: PlacedKind::TitleBanner {
            eyebrow,
            title: title_lines.join("\n"),
            subtitle: subtitle_lines.map(|sl| sl.join("\n")),
            meta: doc.frontmatter.meta.clone(),
        },
    };
    Some((block, rect.y1.saturating_add(pt_to_sub(18))))
}

/// Keep the largest legal prefix in `mb` and return the continuation, if any.
fn split_paragraph(mb: &mut MeasuredBlock, available: i32, leading: i32) -> Option<MeasuredBlock> {
    const MIN_LINES: u32 = 2;
    let PlacedKind::Paragraph { lines } = &mut mb.kind else {
        return None;
    };
    let fit = u32::try_from(available.checked_div(leading)?).ok()?;
    let first = fit.min(mb.para_lines.saturating_sub(MIN_LINES));
    let rest = mb.para_lines - first;
    if !widow_orphan_ok(first, rest, MIN_LINES, MIN_LINES) {
        return None;
    }

    let mut tail = lines.split_off(first as usize);
    mb.para_lines = first;
    mb.height = (first as i32).saturating_mul(leading);
    for line in &mut tail {
        line.y_baseline_sub = line.y_baseline_sub.saturating_sub(mb.height);
    }
    Some(MeasuredBlock {
        kind: PlacedKind::Paragraph { lines: tail },
        height: (rest as i32).saturating_mul(leading),
        para_lines: rest,
        space_before: 0,
        ..*mb
    })
}

fn place_block(mut mb: MeasuredBlock, page: u32, rect: Rect) -> PlacedBlock {
    if let PlacedKind::Figure { img_rect, .. } = &mut mb.kind {
        let h = img_rect.y1 - img_rect.y0;
        img_rect.y0 = rect.y0;
        img_rect.y1 = rect.y0.saturating_add(h);
    } else if let PlacedKind::FigureGrid { items, .. } = &mut mb.kind {
        for item in items {
            item.img_rect.y0 = rect.y0.saturating_add(item.img_rect.y0);
            item.img_rect.y1 = rect.y0.saturating_add(item.img_rect.y1);
        }
    }
    PlacedBlock {
        page,
        rect: BoxRect::from(rect),
        keep_with_next: mb.keep_with_next,
        kind: mb.kind,
    }
}

fn validate_placed_rect(
    placed: &[PlacedBlock],
    page: u32,
    rect: Rect,
    span: frisket_model::span::Span,
    bounds: Rect,
    diags: &mut Vec<Diagnostic>,
) {
    if !rect_in_bounds(rect, bounds) {
        diags.push(Diagnostic {
            code: "L001".to_owned(),
            severity: Severity::Error,
            message: format!("block exceeds printable page bounds on page {page}"),
            span: Some(span),
            fixes: Vec::new(),
        });
    }
    let Some(prev) = placed.last() else {
        return;
    };
    if prev.page == page && !vertical_gap_ok(prev.rect.into(), rect, 0) {
        diags.push(Diagnostic {
            code: "L002".to_owned(),
            severity: Severity::Error,
            message: format!("vertical block overlap detected on page {page}"),
            span: Some(span),
            fixes: Vec::new(),
        });
    }
    if !pagination_keep_next_ok(prev.keep_with_next, prev.page, page) {
        diags.push(Diagnostic {
            code: "L004".to_owned(),
            severity: Severity::Error,
            message: format!("heading stranded at bottom of page {}", prev.page),
            span: Some(span),
            fixes: Vec::new(),
        });
    }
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
            Some(format!("{number} ({w_pt}×{h_pt}pt)"))
        }
        PlacedKind::FigureGrid { number, items, .. } => {
            Some(format!("{number} ({}-up grid)", items.len()))
        }
        PlacedKind::Callout { title, .. } => Some(format!("Callout '{title}'")),
        _ => None,
    }
}
