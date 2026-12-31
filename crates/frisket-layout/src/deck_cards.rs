//! Card-grid layout and Müller-Brockmann peer-row height harmonization for 16:9 slide decks (`#27`).

use frisket_kernel::pt_to_sub;
use frisket_kernel::slide::{optical_slack_top, slide_slot_fits};
use frisket_kernel::typeset::Rect;
use frisket_model::ast::{AttrValue, Block, BlockKind, ContainerKind};
use frisket_model::deck::{PlacedSlideElement, SlideElementKind};
use frisket_model::diag::{Diagnostic, Severity};
use frisket_model::layout::KitSpec;
use frisket_model::span::{BoxRect, Span};

use crate::balanced::break_balanced;
use crate::deck_slots::measure_slot_text;
use crate::measure::{FaceKind, Measurer};
use crate::microtype::typeset_prose;
use crate::refs::RefLabels;

#[allow(clippy::too_many_arguments)]
pub(crate) fn place_card_grid(
    slide_id: &str,
    blocks: &[&Block],
    cols: usize,
    area: Rect,
    gutter: i32,
    kit: &KitSpec,
    refs: &RefLabels,
    measurer: &Measurer<'_>,
    span: Span,
    elements: &mut Vec<PlacedSlideElement>,
    diags: &mut Vec<Diagnostic>,
) {
    let cards = collect_cards(blocks);
    if cards.is_empty() {
        return;
    }
    let eff_cols = if cols == 0 {
        cards.len().clamp(2, 4)
    } else {
        cols
    };
    let rows = cards.len().div_ceil(eff_cols);
    let total_w = area.x1 - area.x0;
    let total_h = area.y1 - area.y0;
    let col_w = (total_w - gutter * (eff_cols as i32 - 1)) / (eff_cols as i32);
    let max_row_h = (total_h - gutter * (rows as i32 - 1)) / (rows as i32);
    let inner_w = col_w.saturating_sub(pt_to_sub(28)).max(pt_to_sub(80));
    let body_sz = kit.scale.mono_size_sub.max(pt_to_sub(12));
    let title_sz = kit.scale.h3_size_sub.max(pt_to_sub(14));
    let title_lead = title_sz.saturating_mul(13) / 10;

    let mut measured = Vec::with_capacity(cards.len());
    for (idx, (role, metric, raw_title, kids)) in cards.iter().enumerate() {
        let title_lines = break_balanced(
            raw_title,
            inner_w,
            title_sz,
            FaceKind::HeadingBold,
            measurer,
        );
        let (paras, bullets, body_h) =
            measure_slot_text(kids, inner_w, body_sz, kit, refs, measurer);
        let metric_h = if metric.is_some() { pt_to_sub(42) } else { 0 };
        let nat_h = pt_to_sub(34)
            + metric_h
            + title_lead.saturating_mul(title_lines.len().max(1) as i32)
            + body_h;
        measured.push((
            idx,
            role.clone(),
            metric.clone(),
            title_lines,
            paras,
            bullets,
            nat_h,
        ));
    }

    let mut row_heights = vec![0i32; rows];
    for (r, rh_slot) in row_heights.iter_mut().enumerate() {
        let start = r * eff_cols;
        let end = ((r + 1) * eff_cols).min(measured.len());
        let mut rmin = i32::MAX;
        let mut rmax = 0i32;
        for m in &measured[start..end] {
            rmin = rmin.min(m.6);
            rmax = rmax.max(m.6);
        }
        if rmin > 0 && rmax > (rmin.saturating_mul(9) / 5) {
            diags.push(Diagnostic {
                code: "W021".to_owned(),
                severity: Severity::Warning,
                message: format!(
                    "peer cards on slide `{slide_id}` row {} diverge by >1.8x height; balance copy length",
                    r + 1
                ),
                span: Some(span),
                fixes: Vec::new(),
            });
        }
        *rh_slot = rmax.min(max_row_h);
    }

    let used_h: i32 = row_heights.iter().copied().sum::<i32>() + gutter * (rows as i32 - 1);
    let slack = total_h.saturating_sub(used_h).max(0);
    let mut cur_y = area.y0.saturating_add(optical_slack_top(slack));

    for (r, &rh) in row_heights.iter().enumerate() {
        let start = r * eff_cols;
        let end = ((r + 1) * eff_cols).min(measured.len());
        for (c, item) in measured[start..end].iter().enumerate() {
            let cx0 = area.x0 + (c as i32) * (col_w + gutter);
            let rect = Rect {
                x0: cx0,
                y0: cur_y,
                x1: cx0 + col_w,
                y1: cur_y + rh,
            };
            if !slide_slot_fits(inner_w, item.6, rect) {
                diags.push(Diagnostic {
                    code: "L010".to_owned(),
                    severity: Severity::Error,
                    message: format!(
                        "card #{} on slide `{slide_id}` overflows its 16:9 grid slot",
                        item.0 + 1
                    ),
                    span: Some(span),
                    fixes: Vec::new(),
                });
            }
            elements.push(PlacedSlideElement {
                object_id: format!("{slide_id}-card-{}", item.0 + 1),
                rect: BoxRect::from(rect),
                kind: SlideElementKind::Card {
                    role: item.1.clone(),
                    metric: item.2.clone(),
                    title_lines: item.3.clone(),
                    body_size_sub: body_sz,
                    paragraphs: item.4.clone(),
                    bullets: item.5.clone(),
                },
            });
        }
        cur_y = cur_y.saturating_add(rh).saturating_add(gutter);
    }
}

type RawCard<'a> = (String, Option<String>, String, &'a [Block]);

fn collect_cards<'a>(blocks: &[&'a Block]) -> Vec<RawCard<'a>> {
    let mut out = Vec::new();
    for b in blocks {
        if let BlockKind::Container {
            kind: ContainerKind::CardGrid,
            children,
            ..
        } = &b.kind
        {
            for kid in children {
                if let BlockKind::Container {
                    kind: ContainerKind::Card,
                    attrs,
                    children: ckids,
                    ..
                } = &kid.kind
                {
                    out.push(extract_card(attrs, ckids));
                }
            }
        } else if let BlockKind::Container {
            kind: ContainerKind::Card,
            attrs,
            children: ckids,
            ..
        } = &b.kind
        {
            out.push(extract_card(attrs, ckids));
        }
    }
    out
}

fn extract_card<'a>(
    attrs: &std::collections::BTreeMap<String, AttrValue>,
    kids: &'a [Block],
) -> RawCard<'a> {
    let role = match attrs.get("role") {
        Some(AttrValue::Ident(r) | AttrValue::Str(r)) => r.clone(),
        _ => "blue".to_owned(),
    };
    let metric = match attrs.get("metric") {
        Some(AttrValue::Str(m)) => Some(typeset_prose(m)),
        _ => None,
    };
    let title = match attrs.get("title") {
        Some(AttrValue::Str(t)) => typeset_prose(t),
        _ => String::new(),
    };
    (role, metric, title, kids)
}
