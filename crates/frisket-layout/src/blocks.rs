//! Per-block layout calculators backed by `frisket-kernel::typeset`.

use std::collections::BTreeMap;

use frisket_kernel::typeset::{Rect, line_fits_measure};
use frisket_kernel::{SUB_PER_PT, pt_to_sub};
use frisket_model::ast::{AttrValue, Block, BlockKind, ContainerKind, Inline, LeafKind, ListItem};
use frisket_model::diag::{Diagnostic, Severity};
use frisket_model::layout::{AssetMap, KitSpec, PlacedKind};
use frisket_model::span::Span;

use crate::assets::{layout_figure_block, layout_figure_grid};
use crate::balanced::break_balanced;
use crate::knuth_plass::{Family, Setting, break_paragraph};
use crate::list::{Indent, set_items};
use crate::math::layout_formula;
use crate::measure::{FaceKind, Measurer};
use crate::microtype::typeset_prose;
use crate::refs::{
    RefLabels, bump_heading, flatten_runs, format_section_num_opt, heading_metrics, inlines_to_runs,
};
use crate::table::solve_and_place_table;

#[derive(Default)]
pub(crate) struct Counters {
    pub(crate) numbered: bool,
    pub(crate) h1: u32,
    pub(crate) h2: u32,
    pub(crate) h3: u32,
    pub(crate) fig: u32,
    pub(crate) eq: u32,
    pub(crate) thm: u32,
}

pub(crate) struct MeasuredBlock {
    pub(crate) space_before: i32,
    pub(crate) space_after: i32,
    pub(crate) keep_with_next: bool,
    pub(crate) height: i32,
    pub(crate) kind: PlacedKind,
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn measure_block(
    block: &Block,
    bounds: Rect,
    kit: &KitSpec,
    refs: &RefLabels,
    counters: &mut Counters,
    measurer: &Measurer<'_>,
    assets: &AssetMap,
    diags: &mut Vec<Diagnostic>,
) -> MeasuredBlock {
    let measure = bounds.x1.saturating_sub(bounds.x0);
    match &block.kind {
        BlockKind::Heading { level, id, inlines } => {
            bump_heading(*level, &mut counters.h1, &mut counters.h2, &mut counters.h3);
            let number = format_section_num_opt(
                counters.numbered,
                *level,
                counters.h1,
                counters.h2,
                counters.h3,
            );
            let raw = flatten_runs(&inlines_to_runs(inlines, refs));
            let (sb, sa, sz, line_h) = heading_metrics(*level, kit);
            let num_w = if number.is_empty() {
                0
            } else {
                measurer.width_sub(&number, FaceKind::HeadingRegular, sz) + pt_to_sub(10)
            };
            let avail = measure.saturating_sub(num_w).max(pt_to_sub(120));
            let wrapped = break_balanced(&raw, avail, sz, FaceKind::HeadingBold, measurer);
            let rule_extra = if *level == 1 { pt_to_sub(6) } else { 0 };
            let h = line_h
                .saturating_mul(wrapped.len().max(1) as i32)
                .saturating_add(rule_extra);
            MeasuredBlock {
                space_before: sb,
                space_after: sa,
                keep_with_next: true,
                height: h,
                kind: PlacedKind::Heading {
                    level: *level,
                    number,
                    text: wrapped.join("\n"),
                    id: id.clone(),
                },
            }
        }
        BlockKind::Paragraph { inlines } => {
            measure_paragraph(inlines, measure, kit, refs, measurer, block.span, diags)
        }
        BlockKind::CodeFence { lang, code, .. } => measure_code(
            lang.as_deref(),
            code,
            measure,
            kit,
            measurer,
            block.span,
            diags,
        ),
        BlockKind::MathBlock { id, body } => {
            let number = id.as_ref().map(|_| {
                counters.eq += 1;
                counters.eq
            });
            let (height, kind) = layout_formula(
                id.as_deref(),
                body,
                number,
                bounds,
                assets,
                block.span,
                diags,
            );
            MeasuredBlock {
                // The drawing carries its own margin.
                space_before: 0,
                space_after: pt_to_sub(4),
                keep_with_next: false,
                height,
                kind,
            }
        }
        BlockKind::Container {
            kind: ContainerKind::FigureGrid,
            id,
            attrs,
            children,
        } => {
            counters.fig += 1;
            let (height, kind) = layout_figure_grid(
                id.as_deref(),
                counters.fig,
                attrs,
                children,
                bounds,
                assets,
                block.span,
                diags,
            );
            MeasuredBlock {
                space_before: pt_to_sub(8),
                space_after: pt_to_sub(12),
                keep_with_next: false,
                height,
                kind,
            }
        }
        BlockKind::Container {
            kind,
            attrs,
            children,
            ..
        } => {
            let number = matches!(kind, ContainerKind::Theorem | ContainerKind::Lemma).then(|| {
                counters.thm += 1;
                counters.thm
            });
            let mut mb = measure_callout(*kind, attrs, children, measure, kit, refs, measurer);
            if let (Some(n), PlacedKind::Callout { title, .. }) = (number, &mut mb.kind) {
                *title = numbered_title(*kind, n, attrs);
            }
            mb
        }
        BlockKind::Leaf {
            kind: LeafKind::Divider,
            ..
        } => MeasuredBlock {
            space_before: pt_to_sub(8),
            space_after: pt_to_sub(8),
            keep_with_next: false,
            height: pt_to_sub(4),
            kind: PlacedKind::Divider,
        },
        BlockKind::Leaf { id, attrs, .. } => {
            counters.fig += 1;
            let (height, kind) = layout_figure_block(
                id.as_deref(),
                counters.fig,
                attrs,
                bounds,
                assets,
                block.span,
                diags,
            );
            MeasuredBlock {
                space_before: pt_to_sub(8),
                space_after: pt_to_sub(12),
                keep_with_next: false,
                height,
                kind,
            }
        }
        BlockKind::PipeTable {
            headers,
            aligns,
            rows,
            ..
        } => {
            let (col_widths, placed_rows, table_h) = solve_and_place_table(
                headers, aligns, rows, measure, kit, refs, measurer, block.span, diags,
            );
            MeasuredBlock {
                space_before: pt_to_sub(6),
                space_after: pt_to_sub(12),
                keep_with_next: false,
                height: table_h,
                kind: PlacedKind::Table {
                    col_widths_sub: col_widths,
                    pad_x_sub: pt_to_sub(6),
                    pad_y_sub: pt_to_sub(5),
                    rows: placed_rows,
                },
            }
        }
        BlockKind::List { ordered, items } => measure_list(
            *ordered,
            items,
            measure,
            refs,
            prose(kit.scale.body_size_sub, kit, measurer),
            block.span,
            diags,
        ),
    }
}

/// Body-family text at `size_sub`.
pub(crate) fn prose<'a>(
    size_sub: i32,
    kit: &'a KitSpec,
    measurer: &'a Measurer<'a>,
) -> Setting<'a> {
    Setting {
        size_sub,
        family: Family::Prose,
        kit,
        measurer,
    }
}

fn measure_paragraph(
    inlines: &[Inline],
    measure: i32,
    kit: &KitSpec,
    refs: &RefLabels,
    measurer: &Measurer<'_>,
    span: Span,
    diags: &mut Vec<Diagnostic>,
) -> MeasuredBlock {
    let runs = inlines_to_runs(inlines, refs);
    let set = prose(kit.scale.body_size_sub, kit, measurer);
    let (mut lines, all_fit) = break_paragraph(&runs, measure, set);
    if !all_fit {
        diags.push(overfull("paragraph", span));
    }
    let total_lines = lines.len() as u32;
    for (li, line) in lines.iter_mut().enumerate() {
        line.y_baseline_sub = (li as i32)
            .saturating_mul(kit.scale.body_leading_sub)
            .saturating_add(kit.scale.body_size_sub);
    }
    let height = (total_lines.max(1) as i32).saturating_mul(kit.scale.body_leading_sub);
    MeasuredBlock {
        space_before: 0,
        space_after: kit.scale.para_gap_sub,
        keep_with_next: false,
        height,
        kind: PlacedKind::Paragraph { lines },
    }
}

fn measure_code(
    lang: Option<&str>,
    code: &str,
    measure: i32,
    kit: &KitSpec,
    measurer: &Measurer<'_>,
    span: Span,
    diags: &mut Vec<Diagnostic>,
) -> MeasuredBlock {
    let pad_x = pt_to_sub(12);
    let pad_y = pt_to_sub(10);
    let code_measure = measure.saturating_sub(pad_x * 2);
    let code_lines: Vec<String> = code.lines().map(ToOwned::to_owned).collect();
    for (lno, cl) in code_lines.iter().enumerate() {
        let w = measurer.width_sub(cl, FaceKind::Mono, kit.scale.mono_size_sub);
        if !line_fits_measure(w, code_measure) {
            diags.push(Diagnostic {
                code: "L007".to_owned(),
                severity: Severity::Error,
                message: format!(
                    "code line {} exceeds code block width ({} pt > {} pt)",
                    lno + 1,
                    w / SUB_PER_PT,
                    code_measure / SUB_PER_PT
                ),
                span: Some(span),
                fixes: Vec::new(),
            });
        }
    }
    let lang_head = if lang.is_some() { pt_to_sub(4) } else { 0 };
    let height = (code_lines.len().max(1) as i32)
        .saturating_mul(pt_to_sub(13))
        .saturating_add(pad_y * 2)
        .saturating_add(lang_head);
    MeasuredBlock {
        space_before: pt_to_sub(4),
        space_after: pt_to_sub(10),
        keep_with_next: false,
        height,
        kind: PlacedKind::Code {
            lang: lang.map(ToOwned::to_owned),
            lines: code_lines,
        },
    }
}

fn measure_callout(
    kind: ContainerKind,
    attrs: &BTreeMap<String, AttrValue>,
    children: &[Block],
    measure: i32,
    kit: &KitSpec,
    refs: &RefLabels,
    measurer: &Measurer<'_>,
) -> MeasuredBlock {
    let role = match attrs.get("role") {
        Some(AttrValue::Ident(r) | AttrValue::Str(r)) => r.clone(),
        _ => match kind {
            ContainerKind::Theorem | ContainerKind::Lemma => "iris".to_owned(),
            ContainerKind::Proof => "slate".to_owned(),
            _ => "blue".to_owned(),
        },
    };
    let title = match attrs.get("title") {
        Some(AttrValue::Str(t)) => typeset_prose(t),
        _ => format!("{kind:?}"),
    };
    let inner_measure = measure.saturating_sub(pt_to_sub(28));
    let mut paragraphs = Vec::new();
    let mut body_h = 0i32;
    for (p_idx, child) in children.iter().enumerate() {
        if let BlockKind::Paragraph { inlines } = &child.kind {
            let runs = inlines_to_runs(inlines, refs);
            let set = prose(pt_to_sub(9) + SUB_PER_PT / 2, kit, measurer);
            let (lines, _) = break_paragraph(&runs, inner_measure, set);
            if p_idx > 0 {
                body_h = body_h.saturating_add(pt_to_sub(4));
            }
            body_h = body_h
                .saturating_add((lines.len().max(1) as i32) * (pt_to_sub(13) + SUB_PER_PT / 2));
            paragraphs.push(lines);
        }
    }
    // Symmetric 10pt top + 14pt title + 3pt gap + body_h + 10pt bottom (accounting for last baseline).
    let total_h = pt_to_sub(30).saturating_add(body_h);
    MeasuredBlock {
        space_before: pt_to_sub(6),
        space_after: pt_to_sub(12),
        keep_with_next: false,
        height: total_h,
        kind: PlacedKind::Callout {
            role,
            title,
            paragraphs,
        },
    }
}

/// The head of a theorem or lemma, carrying the number references print.
fn numbered_title(kind: ContainerKind, number: u32, attrs: &BTreeMap<String, AttrValue>) -> String {
    let word = if kind == ContainerKind::Lemma {
        "Lemma"
    } else {
        "Theorem"
    };
    match attrs.get("title") {
        Some(AttrValue::Str(t)) => format!("{word} {number} ({})", typeset_prose(t)),
        _ => format!("{word} {number}"),
    }
}

fn measure_list(
    ordered: bool,
    items: &[ListItem],
    measure: i32,
    refs: &RefLabels,
    set: Setting<'_>,
    span: Span,
    diags: &mut Vec<Diagnostic>,
) -> MeasuredBlock {
    let indent = Indent {
        marker: pt_to_sub(16),
        level: pt_to_sub(16),
    };
    let (placed_items, all_fit) = set_items(items, measure, indent, refs, set);
    if !all_fit {
        diags.push(overfull("list item", span));
    }
    let total_h = placed_items.iter().fold(0i32, |total, item| {
        total
            .saturating_add((item.lines.len().max(1) as i32) * set.kit.scale.body_leading_sub)
            .saturating_add(pt_to_sub(3))
    });
    MeasuredBlock {
        space_before: pt_to_sub(2),
        space_after: set.kit.scale.para_gap_sub,
        keep_with_next: false,
        height: total_h,
        kind: PlacedKind::List {
            ordered,
            items: placed_items,
        },
    }
}

fn overfull(what: &str, span: Span) -> Diagnostic {
    Diagnostic {
        code: "L001".to_owned(),
        severity: Severity::Error,
        message: format!("overfull {what} line exceeds printable measure"),
        span: Some(span),
        fixes: Vec::new(),
    }
}
