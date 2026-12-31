//! Deterministic shaped table column solver verified by `frisket-kernel::typeset::table_columns_fit`.

use frisket_kernel::typeset::table_columns_fit;
use frisket_kernel::{SUB_PER_PT, pt_to_sub};
use frisket_model::ast::{Inline, TableAlign};
use frisket_model::diag::{Diagnostic, Severity};
use frisket_model::layout::{KitSpec, PlacedCell, PlacedRow, PlacedRun, RunStyle};
use frisket_model::span::Span;

use crate::knuth_plass::{Family, Setting, break_paragraph, content_widths};
use crate::measure::Measurer;
use crate::refs::{RefLabels, inlines_to_runs};

#[allow(clippy::too_many_arguments)]
pub(crate) fn solve_and_place_table(
    headers: &[Vec<Inline>],
    aligns: &[TableAlign],
    rows: &[Vec<Vec<Inline>>],
    measure: i32,
    kit: &KitSpec,
    refs: &RefLabels,
    measurer: &Measurer<'_>,
    span: Span,
    diags: &mut Vec<Diagnostic>,
) -> (Vec<i32>, Vec<PlacedRow>, i32) {
    let ncols = headers.len().max(1);
    let pad_x = pt_to_sub(6);
    let pad_y = pt_to_sub(5);
    let cell_size = pt_to_sub(9) + SUB_PER_PT / 2;
    let cell_lead = pt_to_sub(13) + SUB_PER_PT / 2;

    let set = Setting {
        size_sub: cell_size,
        family: Family::Table,
        kit,
        measurer,
    };
    let (max_w, min_w) = measure_columns(headers, rows, ncols, refs, set);
    let widths = allocate_column_widths(&max_w, &min_w, pad_x, measure);

    if !table_columns_fit(&widths, &min_w, pad_x, measure) {
        diags.push(Diagnostic {
            code: "L003".to_owned(),
            severity: Severity::Error,
            message: format!(
                "table with {ncols} columns overflows printable measure ({} pt)",
                measure / SUB_PER_PT
            ),
            span: Some(span),
            fixes: Vec::new(),
        });
    }

    let (placed_rows, total_h) = build_table_rows(
        headers, aligns, rows, &widths, pad_x, pad_y, cell_lead, refs, set,
    );
    (widths, placed_rows, total_h)
}

/// A cell's runs as they are set: unstyled text of a header cell is bold.
fn cell_runs(cell: &[Inline], is_header: bool, refs: &RefLabels) -> Vec<PlacedRun> {
    let mut runs = inlines_to_runs(cell, refs);
    if is_header {
        for r in &mut runs {
            if r.style == RunStyle::Regular {
                r.style = RunStyle::Bold;
            }
        }
    }
    runs
}

fn measure_columns(
    headers: &[Vec<Inline>],
    rows: &[Vec<Vec<Inline>>],
    ncols: usize,
    refs: &RefLabels,
    set: Setting<'_>,
) -> (Vec<i32>, Vec<i32>) {
    let mut max_w = vec![pt_to_sub(28); ncols];
    let mut min_w = vec![pt_to_sub(28); ncols];
    for (r_idx, row) in std::iter::once(headers)
        .chain(rows.iter().map(Vec::as_slice))
        .enumerate()
    {
        for (c, cell) in row.iter().enumerate().take(ncols) {
            let (full, widest) = content_widths(&cell_runs(cell, r_idx == 0, refs), set);
            max_w[c] = max_w[c].max(full);
            min_w[c] = min_w[c].max(widest);
        }
    }
    (max_w, min_w)
}

fn allocate_column_widths(max_w: &[i32], min_w: &[i32], pad_x: i32, measure: i32) -> Vec<i32> {
    let ncols = max_w.len();
    let two_pad = pad_x.saturating_add(pad_x);
    let mut widths = vec![0i32; ncols];
    let mut locked = vec![false; ncols];
    let mut used = 0i32;

    for c in 0..ncols {
        let nat = max_w[c].saturating_add(two_pad);
        if nat <= pt_to_sub(115) && ncols > 1 {
            widths[c] = nat;
            locked[c] = true;
            used = used.saturating_add(nat);
        }
    }

    let flex: Vec<usize> = (0..ncols).filter(|&c| !locked[c]).collect();
    let remaining = measure.saturating_sub(used);
    if flex.is_empty() {
        let per = remaining / (ncols as i32);
        for w in &mut widths {
            *w = w.saturating_add(per.max(0));
        }
        return widths;
    }

    if remaining > 0 {
        let flex_sum: i64 = flex
            .iter()
            .map(|&c| i64::from(max_w[c].max(pt_to_sub(40))))
            .sum();
        let mut alloc = 0i32;
        for (idx, &c) in flex.iter().enumerate() {
            let share = if idx + 1 == flex.len() {
                remaining.saturating_sub(alloc)
            } else {
                ((i64::from(remaining) * i64::from(max_w[c].max(pt_to_sub(40)))) / flex_sum.max(1))
                    as i32
            };
            widths[c] = share.max(min_w[c].saturating_add(two_pad));
            alloc = alloc.saturating_add(widths[c]);
        }
    }
    widths
}

#[allow(clippy::too_many_arguments)]
fn build_table_rows(
    headers: &[Vec<Inline>],
    aligns: &[TableAlign],
    rows: &[Vec<Vec<Inline>>],
    widths: &[i32],
    pad_x: i32,
    pad_y: i32,
    cell_lead: i32,
    refs: &RefLabels,
    set: Setting<'_>,
) -> (Vec<PlacedRow>, i32) {
    let two_pad = pad_x.saturating_add(pad_x);
    let mut placed_rows = Vec::new();
    let mut total_h = 0i32;

    for (r_idx, row) in std::iter::once(headers)
        .chain(rows.iter().map(Vec::as_slice))
        .enumerate()
    {
        let is_header = r_idx == 0;
        let mut placed_cells = Vec::new();
        let mut max_lines = 1usize;
        for (c, &col_w) in widths.iter().enumerate() {
            let cell_inlines = row.get(c).map(Vec::as_slice).unwrap_or(&[]);
            let align = aligns.get(c).copied().unwrap_or(TableAlign::Left);
            let inner_w = col_w.saturating_sub(two_pad).max(pt_to_sub(16));
            let runs = cell_runs(cell_inlines, is_header, refs);
            let cell = build_single_cell(&runs, inner_w, align, set);
            max_lines = max_lines.max(cell.lines.len().max(1));
            placed_cells.push(cell);
        }
        let row_h = (max_lines as i32)
            .saturating_mul(cell_lead)
            .saturating_add(pad_y * 2);
        total_h = total_h.saturating_add(row_h);
        placed_rows.push(PlacedRow {
            is_header,
            height_sub: row_h,
            cells: placed_cells,
        });
    }
    (placed_rows, total_h)
}

fn build_single_cell(
    runs: &[PlacedRun],
    inner_w: i32,
    align: TableAlign,
    set: Setting<'_>,
) -> PlacedCell {
    let badge_role = runs
        .iter()
        .find(|r| r.style == RunStyle::Badge)
        .and_then(|r| r.role.clone());
    let (lines, _) = break_paragraph(runs, inner_w, set);
    PlacedCell {
        lines,
        align,
        badge_role,
    }
}
