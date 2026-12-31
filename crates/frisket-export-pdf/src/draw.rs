//! PDF page chrome, core block dispatch, and inline text-line rendering.

use std::collections::BTreeMap;

use frisket_kernel::SUB_PER_PT;
use frisket_model::layout::{KitSpec, PlacedBlock, PlacedKind, PlacedLine, RunStyle};
use pdf_writer::{Content, Name, Ref, Str};

use crate::draw_banner::{draw_banner, draw_code, draw_heading, draw_math};
use crate::draw_blocks::{draw_callout, draw_figure, draw_figure_grid, draw_list, draw_table};
use crate::fonts::{FontEncoder, PdfFontSlot};
use crate::picture::TympanVector;

pub(crate) fn sub_to_pt(sub: i32) -> f32 {
    (f64::from(sub) / f64::from(SUB_PER_PT)) as f32
}

pub(crate) fn hex_rgb(hex: &str) -> (f32, f32, f32) {
    let h = hex.strip_prefix('#').unwrap_or(hex);
    if h.len() != 6 {
        return (0.0, 0.0, 0.0);
    }
    let r = u8::from_str_radix(&h[0..2], 16).unwrap_or(0);
    let g = u8::from_str_radix(&h[2..4], 16).unwrap_or(0);
    let b = u8::from_str_radix(&h[4..6], 16).unwrap_or(0);
    (
        f32::from(r) / 255.0,
        f32::from(g) / 255.0,
        f32::from(b) / 255.0,
    )
}

pub(crate) fn draw_running_chrome(
    content: &mut Content,
    page_num: u32,
    page_count: u32,
    title: &str,
    kit: &KitSpec,
    enc: &FontEncoder<'_>,
) {
    let page_w = sub_to_pt(kit.page.width_sub);
    let page_h = sub_to_pt(kit.page.height_sub);
    let margin_x = sub_to_pt(kit.page.margin_x_sub);
    let right_x = page_w - margin_x;
    let header_y = page_h - 42.0;
    let footer_y = 38.0;
    let muted = hex_rgb(&kit.palette.muted_hex);
    let rule = hex_rgb(&kit.palette.rule_hex);

    content.set_stroke_rgb(rule.0, rule.1, rule.2);
    content.set_line_width(0.5);
    content
        .move_to(margin_x, header_y - 6.0)
        .line_to(right_x, header_y - 6.0)
        .stroke();
    content
        .move_to(margin_x, footer_y + 12.0)
        .line_to(right_x, footer_y + 12.0)
        .stroke();

    draw_text(
        content,
        PdfFontSlot::HeadingRegular,
        8.5,
        margin_x,
        header_y,
        muted,
        &enc.encode(PdfFontSlot::HeadingRegular, title),
    );
    let page_str = format!("Page {page_num} of {page_count}");
    let pw = enc.measure_width_pt(PdfFontSlot::HeadingRegular, 8.5, &page_str);
    draw_text(
        content,
        PdfFontSlot::HeadingRegular,
        8.5,
        (right_x - pw).max(margin_x),
        footer_y,
        muted,
        &enc.encode(PdfFontSlot::HeadingRegular, &page_str),
    );
}

pub(crate) fn draw_block(
    content: &mut Content,
    block: &PlacedBlock,
    page_h: f32,
    kit: &KitSpec,
    enc: &FontEncoder<'_>,
    image_refs: &BTreeMap<String, (String, Ref)>,
    drawings: &BTreeMap<String, TympanVector>,
) {
    let x0 = sub_to_pt(block.rect.x0);
    let x1 = sub_to_pt(block.rect.x1);
    let top_y = page_h - sub_to_pt(block.rect.y0);
    let bot_y = page_h - sub_to_pt(block.rect.y1);

    match &block.kind {
        PlacedKind::TitleBanner {
            eyebrow,
            title,
            subtitle,
            meta,
        } => {
            draw_banner(
                content,
                x0,
                x1,
                top_y,
                eyebrow.as_deref(),
                title,
                subtitle.as_deref(),
                meta,
                kit,
                enc,
            );
        }
        PlacedKind::Heading {
            level,
            number,
            text,
            ..
        } => {
            draw_heading(content, x0, x1, top_y, *level, number, text, kit, enc);
        }
        PlacedKind::Paragraph { lines } => {
            let sz = sub_to_pt(kit.scale.body_size_sub);
            let lead = sub_to_pt(kit.scale.body_leading_sub);
            for (li, line) in lines.iter().enumerate() {
                draw_placed_line(
                    content,
                    x0,
                    top_y - sz - (li as f32) * lead,
                    sz,
                    kit,
                    line,
                    enc,
                );
            }
        }
        PlacedKind::Code { lang, lines } => draw_code(
            content,
            x0,
            x1,
            top_y,
            bot_y,
            lang.as_deref(),
            lines,
            kit,
            enc,
        ),
        PlacedKind::Math { number, body, .. } => {
            draw_math(
                content,
                x0,
                x1,
                top_y,
                bot_y,
                number.as_deref(),
                body,
                kit,
                enc,
            );
        }
        PlacedKind::Callout {
            role,
            title,
            paragraphs,
        } => {
            draw_callout(
                content, x0, x1, top_y, bot_y, role, title, paragraphs, kit, enc,
            );
        }
        PlacedKind::Table {
            col_widths_sub,
            pad_x_sub,
            pad_y_sub,
            rows,
        } => {
            draw_table(
                content,
                x0,
                x1,
                top_y,
                col_widths_sub,
                *pad_x_sub,
                *pad_y_sub,
                rows,
                kit,
                enc,
            );
        }
        PlacedKind::Figure {
            number,
            src,
            caption,
            img_rect,
            frame,
            ..
        } => {
            draw_figure(
                content, page_h, number, src, caption, *img_rect, *frame, kit, enc, image_refs,
                drawings,
            );
        }
        PlacedKind::FigureGrid {
            number,
            caption,
            items,
            ..
        } => {
            draw_figure_grid(
                content, x0, x1, bot_y, page_h, number, caption, items, kit, enc, image_refs,
                drawings,
            );
        }
        PlacedKind::List { items, .. } => draw_list(content, x0, top_y, items, kit, enc),
        PlacedKind::Divider => {
            let r = hex_rgb(&kit.palette.rule_hex);
            content.set_stroke_rgb(r.0, r.1, r.2);
            content.set_line_width(0.6);
            let y = (top_y + bot_y) * 0.5;
            content.move_to(x0, y).line_to(x1, y).stroke();
        }
    }
}

pub(crate) fn draw_placed_line(
    content: &mut Content,
    start_x: f32,
    y: f32,
    base_size: f32,
    kit: &KitSpec,
    line: &PlacedLine,
    enc: &FontEncoder<'_>,
) {
    draw_placed_line_styled(content, start_x, y, base_size, false, kit, line, enc);
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_placed_line_styled(
    content: &mut Content,
    start_x: f32,
    y: f32,
    base_size: f32,
    use_heading_family: bool,
    kit: &KitSpec,
    line: &PlacedLine,
    enc: &FontEncoder<'_>,
) {
    let mut x = start_x;
    let ink = hex_rgb(&kit.palette.ink_hex);
    let surf = hex_rgb(&kit.palette.surface_hex);
    let rule = hex_rgb(&kit.palette.rule_hex);
    let accent = hex_rgb(&kit.palette.accent_hex);
    let reg_slot = if use_heading_family {
        PdfFontSlot::HeadingRegular
    } else {
        PdfFontSlot::BodyRegular
    };
    let bold_slot = if use_heading_family {
        PdfFontSlot::HeadingBold
    } else {
        PdfFontSlot::BodyBold
    };

    for run in &line.runs {
        let w = sub_to_pt(run.width_sub);
        match run.style {
            RunStyle::Code => {
                let sz = sub_to_pt(kit.scale.mono_size_sub);
                let ph = sz + 4.5;
                let (bg, border, fg) = run
                    .role
                    .as_deref()
                    .and_then(|role| kit.role(role))
                    .map(|r| {
                        (
                            hex_rgb(&r.wash_hex),
                            hex_rgb(&r.border_hex),
                            hex_rgb(&r.text_hex),
                        )
                    })
                    .unwrap_or((surf, rule, ink));
                content.set_fill_rgb(bg.0, bg.1, bg.2);
                emit_rounded_rect_path(content, x, y - 2.5, w, ph, 2.5);
                content.fill_nonzero();
                content.set_stroke_rgb(border.0, border.1, border.2);
                content.set_line_width(if run.role.is_some() { 0.5 } else { 0.4 });
                emit_rounded_rect_path(content, x, y - 2.5, w, ph, 2.5);
                content.stroke();
                draw_text(
                    content,
                    PdfFontSlot::Mono,
                    sz,
                    x + 3.0,
                    y,
                    fg,
                    &enc.encode(PdfFontSlot::Mono, &run.text),
                );
            }
            RunStyle::Badge => {
                let sz = sub_to_pt(kit.scale.caption_size_sub);
                let ph = sz + 4.5;
                let role = run.role.as_deref().unwrap_or("slate");
                let (wash, border, txt) = kit
                    .role(role)
                    .map(|r| {
                        (
                            hex_rgb(&r.wash_hex),
                            hex_rgb(&r.border_hex),
                            hex_rgb(&r.text_hex),
                        )
                    })
                    .unwrap_or((surf, rule, ink));
                content.set_fill_rgb(wash.0, wash.1, wash.2);
                emit_rounded_rect_path(content, x, y - 2.5, w, ph, ph * 0.5);
                content.fill_nonzero();
                content.set_stroke_rgb(border.0, border.1, border.2);
                content.set_line_width(0.5);
                emit_rounded_rect_path(content, x, y - 2.5, w, ph, ph * 0.5);
                content.stroke();
                draw_text(
                    content,
                    PdfFontSlot::HeadingBold,
                    sz,
                    x + 5.5,
                    y,
                    txt,
                    &enc.encode(PdfFontSlot::HeadingBold, &run.text),
                );
            }
            RunStyle::Italic => {
                draw_text(
                    content,
                    PdfFontSlot::BodyItalic,
                    base_size,
                    x,
                    y,
                    ink,
                    &enc.encode(PdfFontSlot::BodyItalic, &run.text),
                );
            }
            RunStyle::Link => {
                draw_text(
                    content,
                    reg_slot,
                    base_size,
                    x,
                    y,
                    accent,
                    &enc.encode(reg_slot, &run.text),
                );
            }
            RunStyle::Math => {
                draw_text(
                    content,
                    PdfFontSlot::Mono,
                    base_size,
                    x,
                    y,
                    ink,
                    &enc.encode(PdfFontSlot::Mono, &run.text),
                );
            }
            RunStyle::Bold => {
                draw_text(
                    content,
                    bold_slot,
                    base_size,
                    x,
                    y,
                    ink,
                    &enc.encode(bold_slot, &run.text),
                );
            }
            RunStyle::Regular => {
                draw_text(
                    content,
                    reg_slot,
                    base_size,
                    x,
                    y,
                    ink,
                    &enc.encode(reg_slot, &run.text),
                );
            }
        }
        x += w;
    }
}

pub(crate) fn draw_text(
    content: &mut Content,
    slot: PdfFontSlot,
    size_pt: f32,
    x: f32,
    y: f32,
    rgb: (f32, f32, f32),
    glyph_bytes: &[u8],
) {
    if glyph_bytes.is_empty() {
        return;
    }
    content.set_fill_rgb(rgb.0, rgb.1, rgb.2);
    content.begin_text();
    content.set_font(Name(slot.pdf_name()), size_pt);
    content.next_line(x, y);
    content.show(Str(glyph_bytes));
    content.end_text();
}

pub(crate) fn emit_rounded_rect_path(
    content: &mut Content,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    r: f32,
) {
    if r <= 0.1 {
        content.rect(x, y, w, h);
        return;
    }
    let k = r * 0.552_284_8;
    content.move_to(x + r, y);
    content.line_to(x + w - r, y);
    content.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
    content.line_to(x + w, y + h - r);
    content.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
    content.line_to(x + r, y + h);
    content.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
    content.line_to(x, y + r);
    content.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    content.close_path();
}

/// Place a figure's form, fitted and centred in the rectangle of its slot.
pub(crate) fn draw_form(
    content: &mut Content,
    name: &str,
    figure: &TympanVector,
    (x, bottom): (f32, f32),
    (width, height): (f32, f32),
) {
    if figure.width <= 0.0 || figure.height <= 0.0 || width <= 0.0 || height <= 0.0 {
        return;
    }
    let scale = (width / figure.width).min(height / figure.height);
    let left = x + (width - figure.width * scale) * 0.5;
    let top = bottom + height - (height - figure.height * scale) * 0.5;
    content.save_state();
    content.transform([scale, 0.0, 0.0, -scale, left, top]);
    content.x_object(Name(name.as_bytes()));
    content.restore_state();
}
