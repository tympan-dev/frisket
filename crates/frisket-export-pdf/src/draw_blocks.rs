//! PDF drawing helpers for callouts, tables, figures, and lists.

use std::collections::BTreeMap;

use frisket_model::ast::TableAlign;
use frisket_model::layout::{FigureFrame, KitSpec, PlacedItem, PlacedLine, PlacedRow};
use frisket_model::span::BoxRect;
use pdf_writer::{Content, Name, Ref};

use crate::draw::{
    draw_form, draw_placed_line, draw_placed_line_styled, draw_text, emit_rounded_rect_path,
    hex_rgb, sub_to_pt,
};
use crate::fonts::{FontEncoder, PdfFontSlot};
use crate::picture::TympanVector;

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_callout(
    content: &mut Content,
    x0: f32,
    x1: f32,
    top_y: f32,
    bot_y: f32,
    role: &str,
    title: &str,
    paragraphs: &[Vec<PlacedLine>],
    kit: &KitSpec,
    enc: &FontEncoder<'_>,
) {
    let role_key = match role {
        "decision" | "note" => "blue",
        "warning" => "orange",
        "risk" => "red",
        "tip" => "jade",
        other => other,
    };
    let (wash, accent, title_col) = kit
        .role(role_key)
        .map(|r| {
            (
                hex_rgb(&r.wash_hex),
                hex_rgb(&r.solid_hex),
                hex_rgb(&r.text_hex),
            )
        })
        .unwrap_or((
            hex_rgb(&kit.palette.surface_hex),
            hex_rgb(&kit.palette.accent_hex),
            hex_rgb(&kit.palette.ink_hex),
        ));
    let w = (x1 - x0).max(0.0);
    let h = (top_y - bot_y).max(0.0);

    content.set_fill_rgb(wash.0, wash.1, wash.2);
    emit_rounded_rect_path(content, x0, bot_y, w, h, 4.0);
    content.fill_nonzero();
    content.set_fill_rgb(accent.0, accent.1, accent.2);
    emit_rounded_rect_path(content, x0, bot_y, 3.5, h, 1.5);
    content.fill_nonzero();

    let mut y = top_y - 18.0;
    draw_text(
        content,
        PdfFontSlot::HeadingBold,
        9.5,
        x0 + 14.0,
        y,
        title_col,
        &enc.encode(PdfFontSlot::HeadingBold, title),
    );
    y -= 15.5;
    for (p_idx, para) in paragraphs.iter().enumerate() {
        if p_idx > 0 {
            y -= 4.0;
        }
        for line in para {
            draw_placed_line(content, x0 + 14.0, y, 9.5, kit, line, enc);
            y -= 13.5;
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_table(
    content: &mut Content,
    x0: f32,
    x1: f32,
    top_y: f32,
    col_widths_sub: &[i32],
    pad_x_sub: i32,
    pad_y_sub: i32,
    rows: &[PlacedRow],
    kit: &KitSpec,
    enc: &FontEncoder<'_>,
) {
    let pad_x = sub_to_pt(pad_x_sub);
    let pad_y = sub_to_pt(pad_y_sub);
    let surf = hex_rgb(&kit.palette.surface_hex);
    let zebra = hex_rgb("#FAFBFD");
    let muted = hex_rgb(&kit.palette.muted_hex);
    let rule = hex_rgb(&kit.palette.rule_hex);
    let data_rows = rows.iter().filter(|r| !r.is_header).count();
    let mut row_top = top_y;
    let mut body_idx = 0usize;

    for row in rows {
        let rh = sub_to_pt(row.height_sub);
        let row_bot = row_top - rh;
        if row.is_header {
            content.set_fill_rgb(surf.0, surf.1, surf.2);
            content.rect(x0, row_bot, x1 - x0, rh).fill_nonzero();
            content.set_stroke_rgb(muted.0, muted.1, muted.2);
            content.set_line_width(0.9);
        } else {
            if data_rows >= 4 && body_idx % 2 == 1 {
                content.set_fill_rgb(zebra.0, zebra.1, zebra.2);
                content.rect(x0, row_bot, x1 - x0, rh).fill_nonzero();
            }
            body_idx += 1;
            content.set_stroke_rgb(rule.0, rule.1, rule.2);
            content.set_line_width(0.5);
        }
        content.move_to(x0, row_bot).line_to(x1, row_bot).stroke();

        let mut cx = x0;
        for (c_idx, cell) in row.cells.iter().enumerate() {
            let cw = col_widths_sub.get(c_idx).map_or(72.0, |w| sub_to_pt(*w));
            for (li, line) in cell.lines.iter().enumerate() {
                let ly = row_top - pad_y - 9.0 - (li as f32) * 13.5;
                let lw = sub_to_pt(line.width_sub);
                let lx = match cell.align {
                    TableAlign::Right => (cx + cw - pad_x - lw).max(cx + pad_x),
                    TableAlign::Center => cx + ((cw - lw) / 2.0).max(pad_x),
                    TableAlign::Left => cx + pad_x,
                };
                draw_placed_line_styled(content, lx, ly, 9.5, true, kit, line, enc);
            }
            cx += cw;
        }
        row_top = row_bot;
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_figure(
    content: &mut Content,
    page_h: f32,
    number: &str,
    src: &str,
    caption: &str,
    img_rect: BoxRect,
    frame: FigureFrame,
    kit: &KitSpec,
    enc: &FontEncoder<'_>,
    image_refs: &BTreeMap<String, (String, Ref)>,
    drawings: &BTreeMap<String, TympanVector>,
) {
    let fx0 = sub_to_pt(img_rect.x0);
    let fx1 = sub_to_pt(img_rect.x1);
    let ftop = page_h - sub_to_pt(img_rect.y0);
    let fbot = page_h - sub_to_pt(img_rect.y1);
    let fw = fx1 - fx0;
    let fh = ftop - fbot;
    let surf = hex_rgb(&kit.palette.surface_hex);
    let muted = hex_rgb(&kit.palette.muted_hex);
    let rule = hex_rgb(&kit.palette.rule_hex);

    if let Some(figure) = drawings.get(src)
        && let Some((name, _)) = image_refs.get(src)
    {
        draw_form(content, name, figure, (fx0, fbot), (fw, fh));
    } else if let Some((im_name, _)) = image_refs.get(src) {
        content.save_state();
        content.transform([fw, 0.0, 0.0, fh, fx0, fbot]);
        content.x_object(Name(im_name.as_bytes()));
        content.restore_state();
    } else {
        content.set_fill_rgb(surf.0, surf.1, surf.2);
        emit_rounded_rect_path(content, fx0, fbot, fw, fh, 4.0);
        content.fill_nonzero();
        let label = format!("[Figure: {src}]");
        draw_text(
            content,
            PdfFontSlot::Mono,
            9.0,
            fx0 + 16.0,
            fbot + fh * 0.5,
            muted,
            &enc.encode(PdfFontSlot::Mono, &label),
        );
    }

    if matches!(frame, FigureFrame::Hairline | FigureFrame::Mat) {
        content.set_stroke_rgb(rule.0, rule.1, rule.2);
        content.set_line_width(0.75);
        content.rect(fx0, fbot, fw, fh).stroke();
    }
    if !caption.is_empty() {
        let prefix = format!("{number}: ");
        let cap_sz = sub_to_pt(kit.scale.caption_size_sub);
        let pw = enc.measure_width_pt(PdfFontSlot::HeadingBold, cap_sz, &prefix);
        let cw = enc.measure_width_pt(PdfFontSlot::BodyItalic, cap_sz, caption);
        let total_w = pw + cw;
        let cx = (fx0 + (fw - total_w) * 0.5).max(fx0);
        draw_text(
            content,
            PdfFontSlot::HeadingBold,
            cap_sz,
            cx,
            fbot - 14.0,
            muted,
            &enc.encode(PdfFontSlot::HeadingBold, &prefix),
        );
        draw_text(
            content,
            PdfFontSlot::BodyItalic,
            cap_sz,
            cx + pw,
            fbot - 14.0,
            muted,
            &enc.encode(PdfFontSlot::BodyItalic, caption),
        );
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_figure_grid(
    content: &mut Content,
    x0: f32,
    x1: f32,
    bot_y: f32,
    page_h: f32,
    number: &str,
    caption: &str,
    items: &[frisket_model::layout::PlacedSubFigure],
    kit: &KitSpec,
    enc: &FontEncoder<'_>,
    image_refs: &BTreeMap<String, (String, Ref)>,
    drawings: &BTreeMap<String, TympanVector>,
) {
    for item in items {
        draw_figure(
            content,
            page_h,
            &item.label,
            &item.src,
            &item.caption,
            item.img_rect,
            item.frame,
            kit,
            enc,
            image_refs,
            drawings,
        );
    }
    if !caption.is_empty() {
        let cap_sz = sub_to_pt(kit.scale.caption_size_sub);
        let muted = hex_rgb(&kit.palette.muted_hex);
        let prefix = format!("{number}: ");
        let pw = enc.measure_width_pt(PdfFontSlot::HeadingBold, cap_sz, &prefix);
        let cw = enc.measure_width_pt(PdfFontSlot::BodyItalic, cap_sz, caption);
        let cx = (x0 + ((x1 - x0) - (pw + cw)) * 0.5).max(x0);
        draw_text(
            content,
            PdfFontSlot::HeadingBold,
            cap_sz,
            cx,
            bot_y + 3.0,
            muted,
            &enc.encode(PdfFontSlot::HeadingBold, &prefix),
        );
        draw_text(
            content,
            PdfFontSlot::BodyItalic,
            cap_sz,
            cx + pw,
            bot_y + 3.0,
            muted,
            &enc.encode(PdfFontSlot::BodyItalic, caption),
        );
    }
}

/// Draw an item's marker: its number, or a mark that tells the levels of nesting apart.
pub(crate) fn draw_marker(
    content: &mut Content,
    item: &PlacedItem,
    (x, y): (f32, f32),
    size: f32,
    bullet: (f32, f32, f32),
    muted: (f32, f32, f32),
    enc: &FontEncoder<'_>,
) {
    if item.ordered {
        draw_text(
            content,
            PdfFontSlot::HeadingBold,
            size * 0.92,
            x + 1.0,
            y,
            muted,
            &enc.encode(PdfFontSlot::HeadingBold, &item.marker()),
        );
        return;
    }
    let r = size * 0.157;
    let (cx, cy) = (x + 5.0, y + size * 0.34);
    match item.depth {
        0 => {
            content.set_fill_rgb(bullet.0, bullet.1, bullet.2);
            emit_rounded_rect_path(content, cx - r, cy - r, r * 2.0, r * 2.0, r);
            content.fill_nonzero();
        }
        1 => {
            content.set_stroke_rgb(bullet.0, bullet.1, bullet.2);
            content.set_line_width(0.7);
            emit_rounded_rect_path(content, cx - r, cy - r, r * 2.0, r * 2.0, r);
            content.stroke();
        }
        _ => {
            content.set_fill_rgb(bullet.0, bullet.1, bullet.2);
            content.rect(cx - 2.0, cy - 0.4, 4.0, 0.8).fill_nonzero();
        }
    }
}

pub(crate) fn draw_list(
    content: &mut Content,
    x0: f32,
    top_y: f32,
    items: &[PlacedItem],
    kit: &KitSpec,
    enc: &FontEncoder<'_>,
) {
    let sz = sub_to_pt(kit.scale.body_size_sub);
    let lead = sub_to_pt(kit.scale.body_leading_sub);
    let muted = hex_rgb(&kit.palette.muted_hex);
    let accent = hex_rgb(&kit.palette.accent_hex);
    let mut y = top_y - sz;
    for item in items {
        let x = x0 + 16.0 * f32::from(item.depth);
        draw_marker(content, item, (x, y), sz, accent, muted, enc);
        for line in &item.lines {
            draw_placed_line(content, x + 16.0, y, sz, kit, line, enc);
            y -= lead;
        }
        y -= 3.0;
    }
}
