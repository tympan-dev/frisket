//! Table-backed block lowering (code/math cards, callouts, pipe tables, figure grids) for
//! Build-from-Empty Docs API v2 (`#32`).

use frisket_model::ast::TableAlign;
use frisket_model::layout::{
    KitSpec, PlacedLine, PlacedRow, PlacedSubFigure, format_figure_caption,
    format_subfigure_caption,
};
use frisket_model::patch::{DocStyledRun, DocTableCellSpec, ImageTargetSlot, NewTableSpec};

use crate::docs_styles::{
    body_text_style, flatten_lines_with_runs, normal_para_style, sub_to_pt, sub_to_pt_x10,
};
use crate::myers::utf16_len;

use super::blocks::push_caption_para;
use super::{EmittedElement, PendingImage, ensure_table_guard};

pub(super) fn lower_code(
    header: Option<&str>,
    body: &str,
    kit: &KitSpec,
    elements: &mut Vec<EmittedElement>,
    table_ordinal: &mut u32,
) {
    ensure_table_guard(elements, kit);
    let content = match header {
        Some(h) if !h.is_empty() => format!("{h}\n{body}"),
        _ => body.to_owned(),
    };
    let mut st = body_text_style(kit);
    st.font_family = kit.fonts.mono.clone();
    st.font_size_pt_x10 = sub_to_pt_x10(kit.scale.mono_size_sub).max(85);
    st.is_code = true;
    let total_w = sub_to_pt(kit.page.width_sub - 2 * kit.page.margin_x_sub).max(400);
    elements.push(EmittedElement::Table(NewTableSpec {
        insert_index: 1,
        rows: 1,
        cols: 1,
        col_widths_pt: vec![total_w],
        border_hex: Some(kit.palette.rule_hex.clone()),
        accent_left_hex: Some(kit.palette.accent_hex.clone()),
        borderless: false,
        cells: vec![DocTableCellSpec {
            row: 0,
            col: 0,
            runs: vec![DocStyledRun {
                start_offset: 0,
                end_offset: utf16_len(&content),
                style: st,
            }],
            text: content,
            para_style: normal_para_style(kit),
            bg_hex: Some(kit.palette.surface_hex.clone()),
            pad_pt: 8,
        }],
        table_ordinal: *table_ordinal,
    }));
    *table_ordinal = table_ordinal.saturating_add(1);
}

pub(super) fn lower_callout(
    role: &str,
    title: &str,
    paragraphs: &[Vec<PlacedLine>],
    kit: &KitSpec,
    elements: &mut Vec<EmittedElement>,
    table_ordinal: &mut u32,
) {
    ensure_table_guard(elements, kit);
    let (bg, accent, title_fg) = kit
        .role(role)
        .map(|rc| {
            (
                rc.wash_hex.clone(),
                rc.solid_hex.clone(),
                rc.text_hex.clone(),
            )
        })
        .unwrap_or_else(|| {
            (
                kit.palette.surface_hex.clone(),
                kit.palette.accent_hex.clone(),
                kit.palette.ink_hex.clone(),
            )
        });
    let mut full = title.to_owned();
    let mut runs = Vec::new();
    let mut t_st = body_text_style(kit);
    t_st.font_family = kit.fonts.heading.clone();
    t_st.bold = true;
    t_st.font_weight = 700;
    t_st.fg_hex = title_fg;
    let mut cursor = utf16_len(&full);
    if cursor > 0 {
        runs.push(DocStyledRun {
            start_offset: 0,
            end_offset: cursor,
            style: t_st,
        });
    }
    for para in paragraphs {
        let (ptxt, pruns) = flatten_lines_with_runs(para, kit);
        if ptxt.is_empty() {
            continue;
        }
        if !full.is_empty() {
            full.push('\n');
            cursor = cursor.saturating_add(1);
        }
        for r in pruns {
            runs.push(DocStyledRun {
                start_offset: cursor.saturating_add(r.start_offset),
                end_offset: cursor.saturating_add(r.end_offset),
                style: r.style,
            });
        }
        cursor = cursor.saturating_add(utf16_len(&ptxt));
        full.push_str(&ptxt);
    }
    let total_w = sub_to_pt(kit.page.width_sub - 2 * kit.page.margin_x_sub).max(400);
    elements.push(EmittedElement::Table(NewTableSpec {
        insert_index: 1,
        rows: 1,
        cols: 1,
        col_widths_pt: vec![total_w],
        border_hex: Some(kit.palette.rule_hex.clone()),
        accent_left_hex: Some(accent),
        borderless: false,
        cells: vec![DocTableCellSpec {
            row: 0,
            col: 0,
            text: full,
            para_style: normal_para_style(kit),
            runs,
            bg_hex: Some(bg),
            pad_pt: 8,
        }],
        table_ordinal: *table_ordinal,
    }));
    *table_ordinal = table_ordinal.saturating_add(1);
}

pub(super) fn lower_table(
    col_widths_sub: &[i32],
    rows: &[PlacedRow],
    kit: &KitSpec,
    elements: &mut Vec<EmittedElement>,
    table_ordinal: &mut u32,
) {
    if rows.is_empty() {
        return;
    }
    ensure_table_guard(elements, kit);
    let col_widths_pt: Vec<u32> = col_widths_sub.iter().map(|&w| sub_to_pt(w)).collect();
    let cols = u32::try_from(col_widths_pt.len()).unwrap_or(1).max(1);
    let mut cells = Vec::new();
    for (r_idx, row) in rows.iter().enumerate() {
        for (c_idx, cell) in row.cells.iter().enumerate() {
            let (txt, mut runs) = flatten_lines_with_runs(&cell.lines, kit);
            if row.is_header {
                for r in &mut runs {
                    r.style.font_family = kit.fonts.heading.clone();
                    r.style.bold = true;
                    r.style.font_weight = 600;
                }
            }
            let mut p = normal_para_style(kit);
            p.space_below_pt_x10 = 0;
            p.alignment = match cell.align {
                TableAlign::Left => "START",
                TableAlign::Center => "CENTER",
                TableAlign::Right => "END",
            }
            .to_owned();
            let bg = if row.is_header {
                Some(kit.palette.surface_hex.clone())
            } else {
                cell.badge_role
                    .as_deref()
                    .and_then(|r| kit.role(r))
                    .map(|rc| rc.wash_hex.clone())
            };
            cells.push(DocTableCellSpec {
                row: u32::try_from(r_idx).unwrap_or(0),
                col: u32::try_from(c_idx).unwrap_or(0),
                text: txt,
                para_style: p,
                runs,
                bg_hex: bg,
                pad_pt: 6,
            });
        }
    }
    elements.push(EmittedElement::Table(NewTableSpec {
        insert_index: 1,
        rows: u32::try_from(rows.len()).unwrap_or(1),
        cols,
        col_widths_pt,
        border_hex: Some(kit.palette.rule_hex.clone()),
        accent_left_hex: None,
        borderless: false,
        cells,
        table_ordinal: *table_ordinal,
    }));
    *table_ordinal = table_ordinal.saturating_add(1);
}

pub(super) fn lower_figure_grid(
    number: &str,
    caption: &str,
    items: &[PlacedSubFigure],
    kit: &KitSpec,
    elements: &mut Vec<EmittedElement>,
    pending_imgs: &mut Vec<PendingImage>,
    table_ordinal: &mut u32,
) {
    if items.is_empty() {
        return;
    }
    ensure_table_guard(elements, kit);
    let table_child_idx = u32::try_from(elements.len()).unwrap_or(0);
    let cols = u32::try_from(items.len()).unwrap_or(1);
    let col_w = (sub_to_pt(kit.page.width_sub - 2 * kit.page.margin_x_sub).max(400) / cols).max(80);
    let mut cells = Vec::new();
    for (c_idx, item) in items.iter().enumerate() {
        let mut p = normal_para_style(kit);
        p.alignment = "CENTER".to_owned();
        p.space_below_pt_x10 = 0;
        let sub_cap = format_subfigure_caption(&item.label, &item.caption);
        let mut st = body_text_style(kit);
        st.font_size_pt_x10 = sub_to_pt_x10(kit.scale.caption_size_sub).max(85);
        st.fg_hex = kit.palette.muted_hex.clone();
        let runs = if sub_cap.is_empty() {
            Vec::new()
        } else {
            vec![DocStyledRun {
                start_offset: 0,
                end_offset: utf16_len(&sub_cap),
                style: st,
            }]
        };
        cells.push(DocTableCellSpec {
            row: 0,
            col: u32::try_from(c_idx).unwrap_or(0),
            text: sub_cap,
            para_style: p,
            runs,
            bg_hex: None,
            pad_pt: 4,
        });
        pending_imgs.push(PendingImage {
            frisket_key: item.src.clone(),
            src: item.src.clone(),
            slot: ImageTargetSlot::TableCellParagraph {
                table_child_index: table_child_idx,
                row: 0,
                col: u32::try_from(c_idx).unwrap_or(0),
                cell_child_index: 0,
                replace_existing: true,
            },
            width_pt: sub_to_pt(item.img_rect.x1 - item.img_rect.x0) as i32,
            height_pt: sub_to_pt(item.img_rect.y1 - item.img_rect.y0) as i32,
            alt_desc: if item.caption.is_empty() {
                item.src.clone()
            } else {
                item.caption.clone()
            },
        });
    }
    elements.push(EmittedElement::Table(NewTableSpec {
        insert_index: 1,
        rows: 1,
        cols,
        col_widths_pt: vec![col_w; cols as usize],
        border_hex: None,
        accent_left_hex: None,
        borderless: true,
        cells,
        table_ordinal: *table_ordinal,
    }));
    *table_ordinal = table_ordinal.saturating_add(1);
    if !caption.is_empty() {
        push_caption_para(&format_figure_caption(number, caption), kit, elements);
    }
}
