//! Split, table, figure, and hero slot placement for 16:9 slide decks (`#27`).

use frisket_kernel::pt_to_sub;
use frisket_kernel::slide::{optical_slack_2_3_ok, optical_slack_top, slide_slot_fits};
use frisket_kernel::typeset::Rect;
use frisket_model::ast::{AttrValue, Block, BlockKind, ContainerKind, LeafKind};
use frisket_model::deck::{PlacedSlideElement, SlideElementKind};
use frisket_model::diag::{Diagnostic, Severity};
use frisket_model::layout::{AssetMap, FigureFrame, KitSpec, PlacedItem, PlacedLine};
use frisket_model::span::{BoxRect, Span};

use crate::assets::{inspect_png, place_png_in_slot, require_file};
use crate::blocks::prose;
use crate::knuth_plass::break_paragraph;
use crate::list::{Indent, set_items};
use crate::measure::Measurer;
use crate::microtype::typeset_prose;
use crate::refs::{RefLabels, inlines_to_runs};
use crate::table::solve_and_place_table;
use crate::type_size::{Medium, judge};

pub(crate) fn place_hero_slide(
    slide_id: &str,
    title_lines: &[String],
    subtitle: Option<&str>,
    attrs: &std::collections::BTreeMap<String, AttrValue>,
    bounds: Rect,
    elements: &mut Vec<PlacedSlideElement>,
) {
    let kicker = match attrs.get("kicker") {
        Some(AttrValue::Str(s)) => Some(typeset_prose(s)),
        _ => None,
    };
    let content_h = pt_to_sub(36)
        .saturating_mul(title_lines.len().max(1) as i32)
        .saturating_add(if subtitle.is_some() { pt_to_sub(28) } else { 0 })
        .saturating_add(if kicker.is_some() { pt_to_sub(20) } else { 0 });
    let avail_h = bounds.y1 - bounds.y0;
    let slack = avail_h.saturating_sub(content_h).max(0);
    let top = optical_slack_top(slack);
    let _ok = optical_slack_2_3_ok(slack, top, slack - top);
    let rect = Rect {
        x0: bounds.x0,
        y0: bounds.y0.saturating_add(top),
        x1: bounds.x1,
        y1: bounds
            .y0
            .saturating_add(top)
            .saturating_add(content_h)
            .min(bounds.y1),
    };
    elements.push(PlacedSlideElement {
        object_id: format!("{slide_id}-hero"),
        rect: BoxRect::from(rect),
        kind: SlideElementKind::HeroTitle {
            title_lines: title_lines.to_vec(),
            subtitle: subtitle.map(str::to_owned),
            kicker,
        },
    });
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn place_split_slide(
    slide_id: &str,
    blocks: &[&Block],
    area: Rect,
    gutter: i32,
    kit: &KitSpec,
    refs: &RefLabels,
    measurer: &Measurer<'_>,
    assets: &AssetMap,
    span: Span,
    elements: &mut Vec<PlacedSlideElement>,
    diags: &mut Vec<Diagnostic>,
) {
    let half_w = ((area.x1 - area.x0) - gutter) / 2;
    let left_rect = Rect {
        x0: area.x0,
        y0: area.y0,
        x1: area.x0 + half_w,
        y1: area.y1,
    };
    let right_rect = Rect {
        x0: area.x0 + half_w + gutter,
        y0: area.y0,
        x1: area.x1,
        y1: area.y1,
    };
    let mut left_blocks: Vec<&Block> = Vec::new();
    let mut right_blocks: Vec<&Block> = Vec::new();
    for (idx, b) in blocks.iter().enumerate() {
        if let BlockKind::Container {
            kind: ContainerKind::Slot,
            children,
            ..
        } = &b.kind
        {
            if idx == 0 {
                left_blocks.extend(children.iter());
            } else {
                right_blocks.extend(children.iter());
            }
        } else if matches!(
            b.kind,
            BlockKind::Leaf {
                kind: LeafKind::Figure | LeafKind::Asset,
                ..
            }
        ) {
            right_blocks.push(b);
        } else {
            left_blocks.push(b);
        }
    }
    let left_mass = place_generic_slot(
        &format!("{slide_id}-left"),
        &left_blocks,
        left_rect,
        kit,
        refs,
        measurer,
        assets,
        span,
        elements,
        diags,
    );
    let right_mass = place_generic_slot(
        &format!("{slide_id}-right"),
        &right_blocks,
        right_rect,
        kit,
        refs,
        measurer,
        assets,
        span,
        elements,
        diags,
    );
    if left_mass > 0 && right_mass > 0 && (left_mass > right_mass * 3 || right_mass > left_mass * 3)
    {
        diags.push(Diagnostic {
            code: "W022".to_owned(),
            severity: Severity::Warning,
            message: format!("slide `{slide_id}` has lopsided left/right visual mass (>3:1 ratio)"),
            span: Some(span),
            fixes: Vec::new(),
        });
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn place_table_slide(
    slide_id: &str,
    blocks: &[&Block],
    area: Rect,
    kit: &KitSpec,
    refs: &RefLabels,
    measurer: &Measurer<'_>,
    span: Span,
    elements: &mut Vec<PlacedSlideElement>,
    diags: &mut Vec<Diagnostic>,
) {
    let _ = place_generic_slot(
        &format!("{slide_id}-table"),
        blocks,
        area,
        kit,
        refs,
        measurer,
        &AssetMap::default(),
        span,
        elements,
        diags,
    );
}

pub(crate) fn place_figure_slide(
    slide_id: &str,
    blocks: &[&Block],
    area: Rect,
    assets: &AssetMap,
    elements: &mut Vec<PlacedSlideElement>,
    diags: &mut Vec<Diagnostic>,
) {
    for b in blocks {
        if let BlockKind::Leaf {
            kind: LeafKind::Figure | LeafKind::Asset,
            attrs,
            ..
        } = &b.kind
        {
            let _ = place_figure_in_rect(
                &format!("{slide_id}-fig"),
                attrs,
                area,
                assets,
                b.span,
                elements,
                diags,
            );
            return;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn place_generic_slot(
    object_id: &str,
    blocks: &[&Block],
    rect: Rect,
    kit: &KitSpec,
    refs: &RefLabels,
    measurer: &Measurer<'_>,
    assets: &AssetMap,
    span: Span,
    elements: &mut Vec<PlacedSlideElement>,
    diags: &mut Vec<Diagnostic>,
) -> i32 {
    for b in blocks {
        if let BlockKind::Leaf {
            kind: LeafKind::Figure | LeafKind::Asset,
            attrs,
            ..
        } = &b.kind
        {
            return place_figure_in_rect(object_id, attrs, rect, assets, b.span, elements, diags);
        }
        if let BlockKind::PipeTable {
            headers,
            aligns,
            rows,
            ..
        } = &b.kind
        {
            let measure = rect.x1 - rect.x0;
            let (col_w, placed_rows, table_h) = solve_and_place_table(
                headers, aligns, rows, measure, kit, refs, measurer, span, diags,
            );
            if !slide_slot_fits(measure, table_h, rect) {
                diags.push(Diagnostic {
                    code: "L010".to_owned(),
                    severity: Severity::Error,
                    message: format!("table in `{object_id}` overflows slide height"),
                    span: Some(span),
                    fixes: Vec::new(),
                });
            }
            elements.push(PlacedSlideElement {
                object_id: object_id.to_owned(),
                rect: BoxRect::from(rect),
                kind: SlideElementKind::Table {
                    col_widths_sub: col_w,
                    pad_x_sub: pt_to_sub(6),
                    pad_y_sub: pt_to_sub(5),
                    rows: placed_rows,
                },
            });
            return table_h;
        }
    }
    let measure = rect.x1 - rect.x0;
    let owned: Vec<Block> = blocks.iter().map(|b| (*b).clone()).collect();
    let (paras, bullets, text_h) = measure_slot_text(
        &owned,
        measure,
        kit.scale.body_size_sub,
        kit,
        refs,
        measurer,
    );
    if !slide_slot_fits(measure, text_h, rect) {
        diags.push(Diagnostic {
            code: "L010".to_owned(),
            severity: Severity::Error,
            message: format!("text slot `{object_id}` overflows its 16:9 slide region"),
            span: Some(span),
            fixes: Vec::new(),
        });
    }
    elements.push(PlacedSlideElement {
        object_id: object_id.to_owned(),
        rect: BoxRect::from(rect),
        kind: SlideElementKind::TextSlot {
            heading: None,
            body_size_sub: kit.scale.body_size_sub,
            paragraphs: paras,
            bullets,
        },
    });
    text_h
}

fn place_figure_in_rect(
    object_id: &str,
    attrs: &std::collections::BTreeMap<String, AttrValue>,
    rect: Rect,
    assets: &AssetMap,
    span: Span,
    elements: &mut Vec<PlacedSlideElement>,
    diags: &mut Vec<Diagnostic>,
) -> i32 {
    let src = match attrs.get("src") {
        Some(AttrValue::Str(s)) => s.clone(),
        _ => String::new(),
    };
    let caption = match attrs.get("caption") {
        Some(AttrValue::Str(s)) => typeset_prose(s),
        _ => String::new(),
    };
    let scale = match attrs.get("scale") {
        Some(AttrValue::Int(n)) => (*n).clamp(1, 4) as i32,
        // A drawing may be shown half as large again as its own size, to be read across a room.
        _ if assets.tympan_sources.contains_key(&src) => 2,
        _ => 2,
    };
    let req_frame = match attrs.get("frame") {
        Some(AttrValue::Str(s) | AttrValue::Ident(s)) => Some(s.as_str()),
        _ => None,
    };
    require_file(&src, assets, span, diags);
    let cap_h = if caption.is_empty() { 0 } else { pt_to_sub(18) };
    let avail_w = (rect.x1 - rect.x0).max(1);
    let avail_h = (rect.y1 - rect.y0).saturating_sub(cap_h).max(1);

    let (placed_rect, frame) = if let Some(png_bytes) = assets.pngs.get(&src)
        && let Some(m) = inspect_png(png_bytes)
    {
        let (fit_w, fit_h, fr) =
            place_png_in_slot(m, scale, req_frame, avail_w, avail_h, Some(span), diags);
        judge(&src, assets, fit_w, Medium::Slide, span, diags);
        let total_h = fit_h.saturating_add(cap_h);
        let fx0 = rect.x0.saturating_add((avail_w.saturating_sub(fit_w)) / 2);
        let fy0 = rect
            .y0
            .saturating_add(((rect.y1 - rect.y0).saturating_sub(total_h)) / 2);
        (
            Rect {
                x0: fx0,
                y0: fy0,
                x1: fx0.saturating_add(fit_w),
                y1: fy0.saturating_add(total_h),
            },
            fr,
        )
    } else {
        (rect, FigureFrame::None)
    };
    elements.push(PlacedSlideElement {
        object_id: object_id.to_owned(),
        rect: BoxRect::from(placed_rect),
        kind: SlideElementKind::Figure {
            src,
            caption,
            frame,
        },
    });
    placed_rect.y1 - placed_rect.y0
}

pub(crate) fn measure_slot_text(
    blocks: &[Block],
    measure: i32,
    size_sub: i32,
    kit: &KitSpec,
    refs: &RefLabels,
    measurer: &Measurer<'_>,
) -> (Vec<Vec<PlacedLine>>, Vec<PlacedItem>, i32) {
    let leading = size_sub.saturating_mul(14) / 10;
    let mut paras = Vec::new();
    let mut bullets = Vec::new();
    let mut h = 0i32;
    for b in blocks {
        match &b.kind {
            BlockKind::Paragraph { inlines } => {
                let runs = inlines_to_runs(inlines, refs);
                let (lines, _) = break_paragraph(&runs, measure, prose(size_sub, kit, measurer));
                h = h.saturating_add(
                    leading.saturating_mul(lines.len().max(1) as i32) + pt_to_sub(6),
                );
                paras.push(lines);
            }
            BlockKind::List { items, .. } => {
                let indent = Indent {
                    marker: pt_to_sub(14),
                    level: pt_to_sub(14),
                };
                let measure = measure.max(pt_to_sub(74));
                let set = prose(size_sub, kit, measurer);
                let (placed, _) = set_items(items, measure, indent, refs, set);
                for item in &placed {
                    h = h.saturating_add(
                        leading.saturating_mul(item.lines.len().max(1) as i32) + pt_to_sub(4),
                    );
                }
                bullets.extend(placed);
            }
            _ => {}
        }
    }
    (paras, bullets, h)
}
