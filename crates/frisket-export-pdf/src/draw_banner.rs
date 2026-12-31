//! PDF drawing helpers for title banners, headings, code fences, and display math blocks.

use std::collections::BTreeMap;

use frisket_model::layout::KitSpec;
use pdf_writer::Content;

use crate::draw::{draw_text, emit_rounded_rect_path, hex_rgb, sub_to_pt};
use crate::fonts::{FontEncoder, PdfFontSlot};

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_banner(
    content: &mut Content,
    x0: f32,
    x1: f32,
    top_y: f32,
    eyebrow: Option<&str>,
    title: &str,
    subtitle: Option<&str>,
    meta: &BTreeMap<String, String>,
    kit: &KitSpec,
    enc: &FontEncoder<'_>,
) {
    let ink = hex_rgb(&kit.palette.ink_hex);
    let muted = hex_rgb(&kit.palette.muted_hex);
    let accent = hex_rgb(&kit.palette.accent_hex);
    let rule = hex_rgb(&kit.palette.rule_hex);
    let mut y = top_y;

    if let Some(eb) = eyebrow {
        y -= 9.5;
        draw_text(
            content,
            PdfFontSlot::HeadingBold,
            8.25,
            x0,
            y,
            accent,
            &enc.encode(PdfFontSlot::HeadingBold, eb),
        );
        y -= 5.0;
    }

    for (idx, line) in title.lines().enumerate() {
        y -= if idx == 0 { 23.0 } else { 28.0 };
        draw_text(
            content,
            PdfFontSlot::HeadingBold,
            23.0,
            x0,
            y,
            ink,
            &enc.encode(PdfFontSlot::HeadingBold, line),
        );
    }

    if let Some(sub) = subtitle {
        y -= 4.0;
        for (idx, line) in sub.lines().enumerate() {
            y -= if idx == 0 { 15.0 } else { 17.0 };
            draw_text(
                content,
                PdfFontSlot::BodyRegular,
                12.0,
                x0,
                y,
                muted,
                &enc.encode(PdfFontSlot::BodyRegular, line),
            );
        }
    }

    if !meta.is_empty() {
        draw_banner_meta(content, x0, x1, y - 12.0, meta, kit, enc, rule, muted, ink);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_banner_meta(
    content: &mut Content,
    x0: f32,
    x1: f32,
    top_rule_y: f32,
    meta: &BTreeMap<String, String>,
    kit: &KitSpec,
    enc: &FontEncoder<'_>,
    rule: (f32, f32, f32),
    muted: (f32, f32, f32),
    ink: (f32, f32, f32),
) {
    content.set_stroke_rgb(rule.0, rule.1, rule.2);
    content.set_line_width(0.6);
    content
        .move_to(x0, top_rule_y)
        .line_to(x1, top_rule_y)
        .stroke();
    let y = top_rule_y - 14.0;
    let col_w = (x1 - x0) / 2.0;

    for (idx, (k, v)) in meta.iter().enumerate() {
        let cx = x0 + (idx % 2) as f32 * col_w;
        let row_y = y - (idx / 2) as f32 * 16.5;
        let label = format!("{}: ", k.to_uppercase());
        let lw = enc.measure_width_pt(PdfFontSlot::HeadingBold, 7.75, &label);
        draw_text(
            content,
            PdfFontSlot::HeadingBold,
            7.75,
            cx,
            row_y,
            muted,
            &enc.encode(PdfFontSlot::HeadingBold, &label),
        );
        let vx = cx + lw + 4.0;
        if k.eq_ignore_ascii_case("status") {
            draw_status_pill(content, vx, row_y, v, kit, enc);
        } else {
            draw_text(
                content,
                PdfFontSlot::HeadingRegular,
                8.75,
                vx,
                row_y,
                ink,
                &enc.encode(PdfFontSlot::HeadingRegular, v),
            );
        }
    }

    let bot_rule = y - (meta.len().div_ceil(2) as f32) * 16.5 + 8.0;
    content.set_stroke_rgb(rule.0, rule.1, rule.2);
    content.set_line_width(0.6);
    content.move_to(x0, bot_rule).line_to(x1, bot_rule).stroke();
}

fn draw_status_pill(
    content: &mut Content,
    x: f32,
    baseline_y: f32,
    value: &str,
    kit: &KitSpec,
    enc: &FontEncoder<'_>,
) {
    let lower = value.to_ascii_lowercase();
    let role_key = if lower.contains("accept") || lower.contains("approv") || lower.contains("live")
    {
        "jade"
    } else if lower.contains("draft") || lower.contains("wip") {
        "orange"
    } else if lower.contains("reject") || lower.contains("deprecat") {
        "red"
    } else {
        "blue"
    };
    let (wash, border, txt) = kit
        .role(role_key)
        .map(|r| {
            (
                hex_rgb(&r.wash_hex),
                hex_rgb(&r.border_hex),
                hex_rgb(&r.text_hex),
            )
        })
        .unwrap_or((
            hex_rgb(&kit.palette.surface_hex),
            hex_rgb(&kit.palette.rule_hex),
            hex_rgb(&kit.palette.ink_hex),
        ));
    let sz = 8.0_f32;
    let tw = enc.measure_width_pt(PdfFontSlot::HeadingBold, sz, value);
    let pw = tw + 11.0;
    let ph = sz + 4.0;
    content.set_fill_rgb(wash.0, wash.1, wash.2);
    emit_rounded_rect_path(content, x, baseline_y - 2.4, pw, ph, ph * 0.5);
    content.fill_nonzero();
    content.set_stroke_rgb(border.0, border.1, border.2);
    content.set_line_width(0.5);
    emit_rounded_rect_path(content, x, baseline_y - 2.4, pw, ph, ph * 0.5);
    content.stroke();
    draw_text(
        content,
        PdfFontSlot::HeadingBold,
        sz,
        x + 5.5,
        baseline_y,
        txt,
        &enc.encode(PdfFontSlot::HeadingBold, value),
    );
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_heading(
    content: &mut Content,
    x0: f32,
    x1: f32,
    top_y: f32,
    level: u8,
    number: &str,
    text: &str,
    kit: &KitSpec,
    enc: &FontEncoder<'_>,
) {
    let (sz, line_h) = match level {
        1 => (sub_to_pt(kit.scale.h1_size_sub), 21.0),
        2 => (sub_to_pt(kit.scale.h2_size_sub), 18.0),
        _ => (sub_to_pt(kit.scale.h3_size_sub), 15.0),
    };
    let y = top_y - sz;
    let num_w = if number.is_empty() {
        0.0
    } else {
        draw_text(
            content,
            PdfFontSlot::HeadingRegular,
            sz,
            x0,
            y,
            hex_rgb(&kit.palette.muted_hex),
            &enc.encode(PdfFontSlot::HeadingRegular, number),
        );
        enc.measure_width_pt(PdfFontSlot::HeadingRegular, sz, number) + 8.0
    };
    let ink = hex_rgb(&kit.palette.ink_hex);
    let mut last_y = y;
    for (idx, line) in text.lines().enumerate() {
        last_y = y - (idx as f32) * line_h;
        draw_text(
            content,
            PdfFontSlot::HeadingBold,
            sz,
            x0 + num_w,
            last_y,
            ink,
            &enc.encode(PdfFontSlot::HeadingBold, line),
        );
    }
    if level == 1 {
        let rule = hex_rgb(&kit.palette.rule_hex);
        content.set_stroke_rgb(rule.0, rule.1, rule.2);
        content.set_line_width(0.5);
        let ry = last_y - 5.5;
        content.move_to(x0, ry).line_to(x1, ry).stroke();
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_code(
    content: &mut Content,
    x0: f32,
    x1: f32,
    top_y: f32,
    bot_y: f32,
    lang: Option<&str>,
    lines: &[String],
    kit: &KitSpec,
    enc: &FontEncoder<'_>,
) {
    let surf = hex_rgb(&kit.palette.surface_hex);
    let rule = hex_rgb(&kit.palette.rule_hex);
    let ink = hex_rgb(&kit.palette.ink_hex);
    let muted = hex_rgb(&kit.palette.muted_hex);
    let w = (x1 - x0).max(0.0);
    let h = (top_y - bot_y).max(0.0);

    content.set_fill_rgb(surf.0, surf.1, surf.2);
    emit_rounded_rect_path(content, x0, bot_y, w, h, 4.0);
    content.fill_nonzero();
    content.set_stroke_rgb(rule.0, rule.1, rule.2);
    content.set_line_width(0.6);
    emit_rounded_rect_path(content, x0, bot_y, w, h, 4.0);
    content.stroke();

    let top_pad = if let Some(l) = lang {
        let tag = l.to_uppercase();
        let tw = enc.measure_width_pt(PdfFontSlot::HeadingBold, 7.0, &tag);
        draw_text(
            content,
            PdfFontSlot::HeadingBold,
            7.0,
            (x1 - 10.0 - tw).max(x0 + 12.0),
            top_y - 10.5,
            muted,
            &enc.encode(PdfFontSlot::HeadingBold, &tag),
        );
        14.0
    } else {
        10.0
    };

    let sz = sub_to_pt(kit.scale.mono_size_sub);
    for (li, line) in lines.iter().enumerate() {
        let y = top_y - top_pad - sz - (li as f32) * 13.0;
        draw_text(
            content,
            PdfFontSlot::Mono,
            sz,
            x0 + 12.0,
            y,
            ink,
            &enc.encode(PdfFontSlot::Mono, line),
        );
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_math(
    content: &mut Content,
    x0: f32,
    x1: f32,
    top_y: f32,
    bot_y: f32,
    number: Option<&str>,
    body: &str,
    kit: &KitSpec,
    enc: &FontEncoder<'_>,
) {
    let surf = hex_rgb(&kit.palette.surface_hex);
    let rule = hex_rgb(&kit.palette.rule_hex);
    content.set_fill_rgb(surf.0, surf.1, surf.2);
    emit_rounded_rect_path(content, x0, bot_y, x1 - x0, top_y - bot_y, 4.0);
    content.fill_nonzero();
    content.set_stroke_rgb(rule.0, rule.1, rule.2);
    content.set_line_width(0.5);
    emit_rounded_rect_path(content, x0, bot_y, x1 - x0, top_y - bot_y, 4.0);
    content.stroke();

    let y = bot_y + (top_y - bot_y) * 0.36;
    let pad_l = 10.0_f32;
    let num_reserved = number.map_or(10.0, |num| {
        enc.measure_width_pt(PdfFontSlot::HeadingRegular, 9.0, num) + 18.0
    });
    let avail = ((x1 - x0) - pad_l - num_reserved).max(40.0);
    let raw_w = enc.measure_width_pt(PdfFontSlot::Mono, 10.0, body);
    let sz = if raw_w > avail && raw_w > 0.0 {
        (10.0 * (avail / raw_w)).clamp(7.0, 10.0)
    } else {
        10.0
    };
    draw_text(
        content,
        PdfFontSlot::Mono,
        sz,
        x0 + pad_l,
        y,
        hex_rgb(&kit.palette.ink_hex),
        &enc.encode(PdfFontSlot::Mono, body),
    );
    if let Some(num) = number {
        let nw = enc.measure_width_pt(PdfFontSlot::HeadingRegular, 9.0, num);
        draw_text(
            content,
            PdfFontSlot::HeadingRegular,
            9.0,
            (x1 - 10.0 - nw).max(x0 + pad_l),
            y,
            hex_rgb(&kit.palette.muted_hex),
            &enc.encode(PdfFontSlot::HeadingRegular, num),
        );
    }
}
