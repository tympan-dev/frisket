//! DrawingML slide XML & Speaker Notes XML emitter in exact `sub / 4` EMUs (`#28`).

use std::collections::BTreeMap;

use frisket_kernel::{SUB_PER_PT, pt_to_sub};
use frisket_model::deck::{
    PlacedDeck, PlacedSlide, PlacedSlideElement, SlideElementKind, SlideTemplate,
};
use frisket_model::layout::{KitSpec, PlacedItem, PlacedLine};

use crate::shapes::{
    RichPara, pic_shape, rect_shape, rich_lines_text_box, rich_text_box, table_frame, text_box,
};
use crate::xml::{hex6, sub_to_emu};

/// Build `ppt/slides/slide{N}.xml` and its relationship entries.
pub(crate) fn build_slide_xml(
    deck: &PlacedDeck,
    slide: &PlacedSlide,
    media_map: &BTreeMap<String, (String, String)>,
) -> (String, Vec<(String, String, String)>) {
    let kit = &deck.kit;
    let paper = hex6(&kit.palette.paper_hex);
    let ink = hex6(&kit.palette.ink_hex);
    let muted = hex6(&kit.palette.muted_hex);
    let rule = hex6(&kit.palette.rule_hex);
    let page_w = sub_to_emu(kit.page.width_sub);
    let mx = sub_to_emu(kit.page.margin_x_sub);
    let my = sub_to_emu(kit.page.margin_y_sub);
    let mut rels = vec![(
        "rId1".to_owned(),
        "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout"
            .to_owned(),
        "../slideLayouts/slideLayout1.xml".to_owned(),
    )];
    let mut next_rid = 2usize;
    let mut next_shape_id = 2u32;

    let mut body = String::new();

    // Slide header title + subtle editorial hairline for content templates.
    if !slide.title_lines.is_empty()
        && !matches!(
            slide.template,
            SlideTemplate::Title | SlideTemplate::Section | SlideTemplate::Statement
        )
    {
        let title_w = page_w - 2 * mx;
        let h1_c = (i64::from(kit.scale.h1_size_sub) * 100 / i64::from(SUB_PER_PT)).max(2400);
        let title_h = sub_to_emu(pt_to_sub(34) * (slide.title_lines.len() as i32));
        body.push_str(&text_box(
            next_shape_id,
            &format!("{}-title", slide.id),
            mx,
            my,
            title_w,
            title_h,
            &kit.fonts.heading,
            h1_c,
            true,
            &ink,
            "l",
            &slide.title_lines,
        ));
        next_shape_id += 1;
        body.push_str(&rect_shape(
            next_shape_id,
            &format!("{}-rule", slide.id),
            mx,
            my + title_h + sub_to_emu(pt_to_sub(2)),
            title_w,
            6350,
            &rule,
            None,
            None,
        ));
        next_shape_id += 1;
    }

    for el in &slide.elements {
        emit_element(
            el,
            kit,
            media_map,
            &mut next_shape_id,
            &mut next_rid,
            &mut rels,
            &mut body,
        );
    }

    // Subtle left-aligned deck title + right-aligned slide number footer.
    let fy = sub_to_emu(kit.page.height_sub - pt_to_sub(24));
    let cap_c = (i64::from(kit.scale.caption_size_sub) * 100 / i64::from(SUB_PER_PT)).max(1050);
    if slide.index > 1
        && let Some(deck_title) = deck.title.as_deref()
    {
        body.push_str(&text_box(
            next_shape_id,
            "slide-title-footer",
            mx,
            fy,
            (page_w - 2 * mx - sub_to_emu(pt_to_sub(84))).max(1),
            sub_to_emu(pt_to_sub(18)),
            &kit.fonts.heading,
            cap_c,
            false,
            &muted,
            "l",
            &[deck_title.to_owned()],
        ));
        next_shape_id += 1;
    }
    let footer = format!("{} / {}", slide.index, deck.slides.len());
    body.push_str(&text_box(
        next_shape_id,
        "slide-footer",
        page_w - mx - sub_to_emu(pt_to_sub(72)),
        fy,
        sub_to_emu(pt_to_sub(72)),
        sub_to_emu(pt_to_sub(18)),
        &kit.fonts.heading,
        cap_c,
        false,
        &muted,
        "r",
        &[footer],
    ));

    if !slide.notes.is_empty() {
        let rid = format!("rId{next_rid}");
        rels.push((
            rid,
            "http://schemas.openxmlformats.org/officeDocument/2006/relationships/notesSlide"
                .to_owned(),
            format!("../notesSlides/notesSlide{}.xml", slide.index),
        ));
    }

    let xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
<p:sld xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" \
xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" \
xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\">\n\
  <p:cSld>\n\
    <p:bg><p:bgPr><a:solidFill><a:srgbClr val=\"{paper}\"/></a:solidFill><a:effectLst/></p:bgPr></p:bg>\n\
    <p:spTree>\n\
      <p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>\n\
      <p:grpSpPr/>\n\
{body}\
    </p:spTree>\n\
  </p:cSld>\n\
</p:sld>\n"
    );
    (xml, rels)
}

fn emit_element(
    el: &PlacedSlideElement,
    kit: &KitSpec,
    media_map: &BTreeMap<String, (String, String)>,
    next_id: &mut u32,
    next_rid: &mut usize,
    rels: &mut Vec<(String, String, String)>,
    body: &mut String,
) {
    let x = sub_to_emu(el.rect.x0);
    let y = sub_to_emu(el.rect.y0);
    let cx = sub_to_emu(el.rect.x1 - el.rect.x0).max(1);
    let cy = sub_to_emu(el.rect.y1 - el.rect.y0).max(1);
    let ink = hex6(&kit.palette.ink_hex);
    let muted = hex6(&kit.palette.muted_hex);
    let accent = hex6(&kit.palette.accent_hex);

    match &el.kind {
        SlideElementKind::HeroTitle {
            title_lines,
            subtitle,
            kicker,
        } => {
            body.push_str(&rect_shape(
                *next_id,
                &format!("{}-pill", el.object_id),
                x,
                y,
                sub_to_emu(pt_to_sub(32)),
                sub_to_emu(pt_to_sub(3)),
                &accent,
                None,
                Some(50000),
            ));
            *next_id += 1;

            let kicker_up = kicker.as_deref().map(str::to_uppercase);
            let title_c =
                (i64::from(kit.scale.h1_size_sub) * 118 / i64::from(SUB_PER_PT)).max(2800);
            let sub_c =
                (i64::from(kit.scale.body_size_sub) * 105 / i64::from(SUB_PER_PT)).max(1450);
            let kick_c =
                (i64::from(kit.scale.caption_size_sub) * 100 / i64::from(SUB_PER_PT)).max(1050);

            let mut paras = Vec::new();
            if let Some(ref k) = kicker_up {
                paras.push(RichPara {
                    text: k.as_str(),
                    font: &kit.fonts.heading,
                    size_hundredths: kick_c,
                    bold: true,
                    color_hex: &accent,
                    align: "l",
                    space_after_pt: 8,
                });
            }
            for tl in title_lines {
                paras.push(RichPara {
                    text: tl.as_str(),
                    font: &kit.fonts.heading,
                    size_hundredths: title_c,
                    bold: true,
                    color_hex: &ink,
                    align: "l",
                    space_after_pt: 6,
                });
            }
            if let Some(sub) = subtitle {
                paras.push(RichPara {
                    text: sub.as_str(),
                    font: &kit.fonts.body,
                    size_hundredths: sub_c,
                    bold: false,
                    color_hex: &muted,
                    align: "l",
                    space_after_pt: 0,
                });
            }
            body.push_str(&rich_text_box(
                *next_id,
                &el.object_id,
                x,
                y + sub_to_emu(pt_to_sub(14)),
                cx,
                (cy - sub_to_emu(pt_to_sub(14))).max(1),
                &paras,
            ));
            *next_id += 1;
        }
        SlideElementKind::Card {
            role,
            metric,
            title_lines,
            body_size_sub,
            paragraphs,
            bullets,
        } => {
            emit_card(
                el,
                role,
                metric.as_deref(),
                title_lines,
                *body_size_sub,
                paragraphs,
                bullets,
                kit,
                next_id,
                body,
            );
        }
        SlideElementKind::TextSlot {
            body_size_sub,
            paragraphs,
            bullets,
            ..
        } => {
            let sz_c = (i64::from(*body_size_sub) * 100 / i64::from(SUB_PER_PT)).max(1350);
            body.push_str(&rich_lines_text_box(
                *next_id,
                &el.object_id,
                x,
                y,
                cx,
                cy,
                &[],
                paragraphs,
                bullets,
                sz_c,
                kit,
            ));
            *next_id += 1;
        }
        SlideElementKind::Table {
            col_widths_sub,
            rows,
            ..
        } => {
            body.push_str(&table_frame(
                *next_id,
                &el.object_id,
                x,
                y,
                cx,
                cy,
                col_widths_sub,
                rows,
                kit,
            ));
            *next_id += 1;
        }
        SlideElementKind::Figure { src, caption, .. } => {
            let cap_h = if caption.is_empty() {
                0
            } else {
                sub_to_emu(pt_to_sub(24))
            };
            let img_cy = (cy - cap_h).max(1);
            if let Some((media_file, digest)) = media_map.get(src) {
                let rid = format!("rId{}", *next_rid);
                *next_rid += 1;
                rels.push((
                    rid.clone(),
                    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image"
                        .to_owned(),
                    format!("../media/{media_file}"),
                ));
                body.push_str(&pic_shape(
                    *next_id,
                    &el.object_id,
                    Some(digest.as_str()),
                    &rid,
                    x,
                    y,
                    cx,
                    img_cy,
                ));
                *next_id += 1;
                if !caption.is_empty() {
                    let cap_c = (i64::from(kit.scale.caption_size_sub) * 100
                        / i64::from(SUB_PER_PT))
                    .max(1050);
                    body.push_str(&text_box(
                        *next_id,
                        &format!("{}-cap", el.object_id),
                        x,
                        y + img_cy + sub_to_emu(pt_to_sub(8)),
                        cx,
                        sub_to_emu(pt_to_sub(16)),
                        &kit.fonts.body,
                        cap_c,
                        false,
                        &muted,
                        "ctr",
                        std::slice::from_ref(caption),
                    ));
                    *next_id += 1;
                }
            } else {
                body.push_str(&text_box(
                    *next_id,
                    &el.object_id,
                    x,
                    y,
                    cx,
                    cy,
                    &kit.fonts.mono,
                    1200,
                    false,
                    &muted,
                    "l",
                    &[format!("[Figure: {src}] {caption}")],
                ));
                *next_id += 1;
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn emit_card(
    el: &PlacedSlideElement,
    role: &str,
    metric: Option<&str>,
    title_lines: &[String],
    body_size_sub: i32,
    paragraphs: &[Vec<PlacedLine>],
    bullets: &[PlacedItem],
    kit: &KitSpec,
    next_id: &mut u32,
    body: &mut String,
) {
    let x = sub_to_emu(el.rect.x0);
    let y = sub_to_emu(el.rect.y0);
    let cx = sub_to_emu(el.rect.x1 - el.rect.x0).max(1);
    let cy = sub_to_emu(el.rect.y1 - el.rect.y0).max(1);
    let surf = hex6(&kit.palette.surface_hex);
    let ink = hex6(&kit.palette.ink_hex);
    let rule = hex6(&kit.palette.rule_hex);
    let (border, solid, txt) = kit
        .role(role)
        .map(|r| (hex6(&r.border_hex), hex6(&r.solid_hex), hex6(&r.text_hex)))
        .unwrap_or_else(|| (rule, hex6(&kit.palette.accent_hex), ink.clone()));

    body.push_str(&rect_shape(
        *next_id,
        &el.object_id,
        x,
        y,
        cx,
        cy,
        &surf,
        Some(&border),
        Some(4500),
    ));
    *next_id += 1;
    body.push_str(&rect_shape(
        *next_id,
        &format!("{}-pill", el.object_id),
        x + sub_to_emu(pt_to_sub(14)),
        y + sub_to_emu(pt_to_sub(12)),
        sub_to_emu(pt_to_sub(26)),
        sub_to_emu(pt_to_sub(3)),
        &solid,
        None,
        Some(50000),
    ));
    *next_id += 1;

    let title_c = (i64::from(kit.scale.h3_size_sub) * 100 / i64::from(SUB_PER_PT)).max(1400);
    let body_c = (i64::from(body_size_sub) * 100 / i64::from(SUB_PER_PT)).max(1200);
    let mut heading_paras: Vec<RichPara<'_>> = Vec::new();
    if let Some(m) = metric {
        heading_paras.push(RichPara {
            text: m,
            font: &kit.fonts.heading,
            size_hundredths: (title_c * 225 / 100).min(3400),
            bold: true,
            color_hex: &txt,
            align: "l",
            space_after_pt: 6,
        });
    }
    for tl in title_lines {
        heading_paras.push(RichPara {
            text: tl.as_str(),
            font: &kit.fonts.heading,
            size_hundredths: title_c,
            bold: true,
            color_hex: &txt,
            align: "l",
            space_after_pt: 6,
        });
    }
    body.push_str(&rich_lines_text_box(
        *next_id,
        &el.object_id,
        x + sub_to_emu(pt_to_sub(14)),
        y + sub_to_emu(pt_to_sub(22)),
        (cx - sub_to_emu(pt_to_sub(28))).max(1),
        (cy - sub_to_emu(pt_to_sub(30))).max(1),
        &heading_paras,
        paragraphs,
        bullets,
        body_c,
        kit,
    ));
    *next_id += 1;
}
