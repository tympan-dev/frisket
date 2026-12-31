//! Slide element drawing helpers for 16:9 vector PDF decks (hero, text slots, cards, tables, figures).

use std::collections::BTreeMap;

use frisket_model::deck::SlideElementKind;
use frisket_model::layout::PlacedItem;
use pdf_writer::{Content, Name, Ref};

use crate::draw::{
    draw_form, draw_placed_line, draw_text, emit_rounded_rect_path, hex_rgb, sub_to_pt,
};
use crate::draw_blocks::{draw_marker, draw_table};
use crate::fonts::{FontEncoder, PdfFontSlot};
use crate::picture::TympanVector;

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_slide_element(
    content: &mut Content,
    el: &frisket_model::deck::PlacedSlideElement,
    page_h: f32,
    kit: &frisket_model::layout::KitSpec,
    enc: &FontEncoder<'_>,
    image_refs: &BTreeMap<String, (String, Ref)>,
    drawings: &BTreeMap<String, TympanVector>,
) {
    let x0 = sub_to_pt(el.rect.x0);
    let x1 = sub_to_pt(el.rect.x1);
    let top_y = page_h - sub_to_pt(el.rect.y0);
    let bot_y = page_h - sub_to_pt(el.rect.y1);
    let w = (x1 - x0).max(0.0);
    let h = (top_y - bot_y).max(0.0);
    let ink = hex_rgb(&kit.palette.ink_hex);
    let muted = hex_rgb(&kit.palette.muted_hex);
    let accent = hex_rgb(&kit.palette.accent_hex);

    match &el.kind {
        SlideElementKind::HeroTitle {
            title_lines,
            subtitle,
            kicker,
        } => draw_hero_element(
            content,
            x0,
            top_y,
            title_lines,
            subtitle.as_deref(),
            kicker.as_deref(),
            kit,
            enc,
            ink,
            muted,
            accent,
        ),
        SlideElementKind::TextSlot {
            body_size_sub,
            paragraphs,
            bullets,
            ..
        } => draw_text_slot(
            content,
            x0,
            top_y,
            sub_to_pt(*body_size_sub),
            paragraphs,
            bullets,
            kit,
            enc,
            accent,
        ),
        SlideElementKind::Card {
            role,
            metric,
            title_lines,
            body_size_sub,
            paragraphs,
            bullets,
        } => draw_card_element(
            content,
            x0,
            bot_y,
            top_y,
            w,
            h,
            role,
            metric.as_deref(),
            title_lines,
            sub_to_pt(*body_size_sub),
            paragraphs,
            bullets,
            kit,
            enc,
        ),
        SlideElementKind::Table {
            col_widths_sub,
            pad_x_sub,
            pad_y_sub,
            rows,
        } => draw_table(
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
        ),
        SlideElementKind::Figure { src, caption, .. } => {
            let cap_h = if caption.is_empty() { 0.0 } else { 18.0 };
            let img_h = (h - cap_h).max(1.0);
            let img_bot = bot_y + cap_h;
            if let Some(figure) = drawings.get(src)
                && let Some((name, _)) = image_refs.get(src)
            {
                draw_form(content, name, figure, (x0, img_bot), (w, img_h));
            } else if let Some((im_name, _)) = image_refs.get(src) {
                content.save_state();
                content.transform([w, 0.0, 0.0, img_h, x0, img_bot]);
                content.x_object(Name(im_name.as_bytes()));
                content.restore_state();
            }
            if !caption.is_empty() {
                let csz = sub_to_pt(kit.scale.caption_size_sub);
                let cw = enc.measure_width_pt(PdfFontSlot::BodyItalic, csz, caption);
                let cx = (x0 + (w - cw) * 0.5).max(x0);
                draw_text(
                    content,
                    PdfFontSlot::BodyItalic,
                    csz,
                    cx,
                    bot_y + 3.0,
                    muted,
                    &enc.encode(PdfFontSlot::BodyItalic, caption),
                );
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_hero_element(
    content: &mut Content,
    x0: f32,
    top_y: f32,
    title_lines: &[String],
    subtitle: Option<&str>,
    kicker: Option<&str>,
    kit: &frisket_model::layout::KitSpec,
    enc: &FontEncoder<'_>,
    ink: (f32, f32, f32),
    muted: (f32, f32, f32),
    accent: (f32, f32, f32),
) {
    let title_sz = sub_to_pt(kit.scale.h1_size_sub) * 1.18;
    let sub_sz = sub_to_pt(kit.scale.body_size_sub) * 1.05;
    let kick_sz = sub_to_pt(kit.scale.caption_size_sub);
    let mut y = top_y - 12.0;

    content.set_fill_rgb(accent.0, accent.1, accent.2);
    emit_rounded_rect_path(content, x0, y + 4.0, 32.0, 3.0, 1.5);
    content.fill_nonzero();
    y -= 12.0;

    if let Some(k) = kicker {
        draw_text(
            content,
            PdfFontSlot::HeadingBold,
            kick_sz,
            x0,
            y,
            accent,
            &enc.encode(PdfFontSlot::HeadingBold, &k.to_uppercase()),
        );
        y -= kick_sz * 2.1;
    } else {
        // The title's capitals stay clear of the bar.
        y -= title_sz * 0.3;
    }
    for line in title_lines {
        draw_text(
            content,
            PdfFontSlot::HeadingBold,
            title_sz,
            x0,
            y - 10.0,
            ink,
            &enc.encode(PdfFontSlot::HeadingBold, line),
        );
        y -= title_sz * 1.24;
    }
    if let Some(sub) = subtitle {
        draw_text(
            content,
            PdfFontSlot::BodyRegular,
            sub_sz,
            x0,
            y - 10.0,
            muted,
            &enc.encode(PdfFontSlot::BodyRegular, sub),
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_text_slot(
    content: &mut Content,
    x0: f32,
    top_y: f32,
    sz: f32,
    paragraphs: &[Vec<frisket_model::layout::PlacedLine>],
    bullets: &[PlacedItem],
    kit: &frisket_model::layout::KitSpec,
    enc: &FontEncoder<'_>,
    accent: (f32, f32, f32),
) {
    let lead = sz * 1.42;
    let mut y = top_y - sz;
    for p in paragraphs {
        for line in p {
            draw_placed_line(content, x0, y, sz, kit, line, enc);
            y -= lead;
        }
        y -= 6.0;
    }
    let muted = hex_rgb(&kit.palette.muted_hex);
    for item in bullets {
        let x = x0 + 14.0 * f32::from(item.depth);
        draw_marker(content, item, (x, y), sz, accent, muted, enc);
        for line in &item.lines {
            draw_placed_line(content, x + 14.0, y, sz, kit, line, enc);
            y -= lead;
        }
        y -= 4.0;
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_card_element(
    content: &mut Content,
    x0: f32,
    bot_y: f32,
    top_y: f32,
    w: f32,
    h: f32,
    role: &str,
    metric: Option<&str>,
    title_lines: &[String],
    sz: f32,
    paragraphs: &[Vec<frisket_model::layout::PlacedLine>],
    bullets: &[PlacedItem],
    kit: &frisket_model::layout::KitSpec,
    enc: &FontEncoder<'_>,
) {
    let surf = hex_rgb(&kit.palette.surface_hex);
    let accent = hex_rgb(&kit.palette.accent_hex);
    let ink = hex_rgb(&kit.palette.ink_hex);
    let rule = hex_rgb(&kit.palette.rule_hex);
    let (border, solid, txt) = kit
        .role(role)
        .map(|r| {
            (
                hex_rgb(&r.border_hex),
                hex_rgb(&r.solid_hex),
                hex_rgb(&r.text_hex),
            )
        })
        .unwrap_or((rule, accent, ink));

    content.set_fill_rgb(surf.0, surf.1, surf.2);
    emit_rounded_rect_path(content, x0, bot_y, w, h, 6.0);
    content.fill_nonzero();
    content.set_stroke_rgb(border.0, border.1, border.2);
    content.set_line_width(0.75);
    emit_rounded_rect_path(content, x0, bot_y, w, h, 6.0);
    content.stroke();

    content.set_fill_rgb(solid.0, solid.1, solid.2);
    emit_rounded_rect_path(content, x0 + 14.0, top_y - 14.0, 26.0, 3.0, 1.5);
    content.fill_nonzero();

    let title_sz = sub_to_pt(kit.scale.h3_size_sub);
    let mut y = top_y - 22.0;
    if let Some(m) = metric {
        let m_sz = (title_sz * 2.25).min(34.0);
        y -= m_sz * 0.85;
        draw_text(
            content,
            PdfFontSlot::HeadingBold,
            m_sz,
            x0 + 14.0,
            y,
            txt,
            &enc.encode(PdfFontSlot::HeadingBold, m),
        );
        y -= 10.0;
    }
    y -= title_sz * 0.75;
    for tl in title_lines {
        draw_text(
            content,
            PdfFontSlot::HeadingBold,
            title_sz,
            x0 + 14.0,
            y,
            txt,
            &enc.encode(PdfFontSlot::HeadingBold, tl),
        );
        y -= title_sz * 1.3;
    }
    let lead = sz * 1.4;
    y -= 4.0;
    for p in paragraphs {
        for line in p {
            draw_placed_line(content, x0 + 14.0, y, sz, kit, line, enc);
            y -= lead;
        }
        y -= 4.0;
    }
    let muted = hex_rgb(&kit.palette.muted_hex);
    for item in bullets {
        let x = x0 + 14.0 + 12.0 * f32::from(item.depth);
        draw_marker(content, item, (x - 1.0, y), sz, solid, muted, enc);
        for line in &item.lines {
            draw_placed_line(content, x + 12.0, y, sz, kit, line, enc);
            y -= lead;
        }
        y -= 3.0;
    }
}
