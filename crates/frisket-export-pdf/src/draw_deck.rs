//! Native 16:9 vector PDF deck renderer (`#27`).

use std::collections::BTreeMap;

use frisket_model::deck::{PlacedDeck, PlacedSlide, SlideElementKind, SlideTemplate};
use frisket_model::layout::AssetMap;
use pdf_writer::{Content, Filter, Finish, Name, Pdf, Rect as PdfRect, Ref, TextStr};

use crate::draw::{draw_text, hex_rgb, sub_to_pt};
use crate::draw_deck_elements::draw_slide_element;
use crate::fonts::{FontEncoder, FontRefTuple, PdfFontSlot, PdfFonts, write_embedded_font};
use crate::images::{DecodedImage, decode_png_rgb, zlib_compress};
use crate::picture::{TympanVector, write_forms};

/// Render a kernel-validated 16:9 [`PlacedDeck`] into deterministic native vector PDF 1.7 bytes.
#[must_use]
pub fn render_deck_pdf(
    deck: &PlacedDeck,
    fonts: PdfFonts<'_>,
    assets: &AssetMap,
    drawings: &BTreeMap<String, TympanVector>,
) -> Vec<u8> {
    let kit = &deck.kit;
    let page_w = sub_to_pt(kit.page.width_sub);
    let page_h = sub_to_pt(kit.page.height_sub);
    let encoder = FontEncoder::build_for_deck(deck, fonts);
    let decoded_images = decode_deck_images(deck, assets, drawings);

    let mut pdf = Pdf::new();
    let mut next_id = 1i32;
    let mut alloc = || {
        let r = Ref::new(next_id);
        next_id += 1;
        r
    };

    let catalog_id = alloc();
    let page_tree_id = alloc();
    let outline_id = alloc();
    let font_ids: Vec<(PdfFontSlot, FontRefTuple)> = PdfFontSlot::ALL
        .iter()
        .map(|&slot| (slot, (alloc(), alloc(), alloc(), alloc(), alloc())))
        .collect();

    let mut image_refs: BTreeMap<String, (String, Ref)> = BTreeMap::new();
    for (idx, src) in decoded_images.keys().enumerate() {
        image_refs.insert(src.clone(), (format!("Im{}", idx + 1), alloc()));
    }

    let slide_count = deck.slides.len().max(1);
    let page_ids: Vec<Ref> = (0..slide_count).map(|_| alloc()).collect();
    let content_ids: Vec<Ref> = (0..slide_count).map(|_| alloc()).collect();
    let outline_item_ids: Vec<Ref> = (0..deck.slides.len()).map(|_| alloc()).collect();

    let mut catalog = pdf.catalog(catalog_id);
    catalog.pages(page_tree_id);
    if !outline_item_ids.is_empty() {
        catalog.outlines(outline_id);
    }
    catalog.finish();

    pdf.pages(page_tree_id)
        .kids(page_ids.iter().copied())
        .count(slide_count as i32)
        .finish();

    write_slide_outlines(
        &mut pdf,
        outline_id,
        &outline_item_ids,
        &deck.slides,
        &page_ids,
        page_h,
    );
    for (slot, refs) in &font_ids {
        write_embedded_font(&mut pdf, *refs, encoder.subset(*slot));
    }
    for (src, img) in &decoded_images {
        if let Some((_, img_ref)) = image_refs.get(src) {
            let mut xobj = pdf.image_xobject(*img_ref, &img.rgb_compressed);
            xobj.filter(Filter::FlateDecode);
            xobj.width(img.width as i32)
                .height(img.height as i32)
                .color_space()
                .device_rgb();
            xobj.bits_per_component(8);
            xobj.finish();
        }
    }

    write_forms(&mut pdf, &mut alloc, drawings, &mut image_refs);

    for (idx, slide) in deck.slides.iter().enumerate() {
        let stream =
            build_slide_stream(deck, slide, page_w, page_h, &encoder, &image_refs, drawings);
        let compressed = zlib_compress(&stream);
        pdf.stream(content_ids[idx], &compressed)
            .filter(Filter::FlateDecode)
            .finish();

        let mut page = pdf.page(page_ids[idx]);
        page.parent(page_tree_id);
        page.media_box(PdfRect::new(0.0, 0.0, page_w, page_h));
        page.contents(content_ids[idx]);
        let mut res = page.resources();
        let mut fonts_dict = res.fonts();
        for (slot, (type0_id, _, _, _, _)) in &font_ids {
            fonts_dict.pair(Name(slot.pdf_name()), *type0_id);
        }
        fonts_dict.finish();
        if !image_refs.is_empty() {
            let mut xobjs = res.x_objects();
            for (im_name, im_ref) in image_refs.values() {
                xobjs.pair(Name(im_name.as_bytes()), *im_ref);
            }
            xobjs.finish();
        }
        res.finish();
        page.finish();
    }

    pdf.finish()
}

fn decode_deck_images(
    deck: &PlacedDeck,
    assets: &AssetMap,
    drawings: &BTreeMap<String, TympanVector>,
) -> BTreeMap<String, DecodedImage> {
    let mut out = BTreeMap::new();
    for slide in &deck.slides {
        for el in &slide.elements {
            if let SlideElementKind::Figure { src, .. } = &el.kind
                && !src.is_empty()
                && !drawings.contains_key(src)
                && !out.contains_key(src)
                && let Some(raw) = assets.pngs.get(src)
                && let Some(img) = decode_png_rgb(raw)
            {
                out.insert(src.clone(), img);
            }
        }
    }
    out
}

fn write_slide_outlines(
    pdf: &mut Pdf,
    outline_id: Ref,
    item_ids: &[Ref],
    slides: &[PlacedSlide],
    page_ids: &[Ref],
    page_h: f32,
) {
    let (Some(&first), Some(&last)) = (item_ids.first(), item_ids.last()) else {
        return;
    };
    pdf.outline(outline_id)
        .first(first)
        .last(last)
        .count(item_ids.len() as i32)
        .finish();
    for (idx, slide) in slides.iter().enumerate() {
        let mut item = pdf.outline_item(item_ids[idx]);
        item.parent(outline_id);
        let label = format!("{}. {}", slide.index, slide.title_lines.join(" "));
        item.title(TextStr(&label));
        if idx > 0 {
            item.prev(item_ids[idx - 1]);
        }
        if idx + 1 < item_ids.len() {
            item.next(item_ids[idx + 1]);
        }
        if let Some(&target_page) = page_ids.get(idx) {
            item.dest().page(target_page).xyz(0.0, page_h, None);
        }
        item.finish();
    }
}

#[allow(clippy::too_many_arguments)]
fn build_slide_stream(
    deck: &PlacedDeck,
    slide: &PlacedSlide,
    page_w: f32,
    page_h: f32,
    enc: &FontEncoder<'_>,
    image_refs: &BTreeMap<String, (String, Ref)>,
    drawings: &BTreeMap<String, TympanVector>,
) -> Vec<u8> {
    let kit = &deck.kit;
    let mut content = Content::new();
    let paper = hex_rgb(&kit.palette.paper_hex);
    let ink = hex_rgb(&kit.palette.ink_hex);
    let muted = hex_rgb(&kit.palette.muted_hex);
    let rule = hex_rgb(&kit.palette.rule_hex);

    content.set_fill_rgb(paper.0, paper.1, paper.2);
    content.rect(0.0, 0.0, page_w, page_h).fill_nonzero();

    let mx = sub_to_pt(kit.page.margin_x_sub);
    let my = sub_to_pt(kit.page.margin_y_sub);
    if !slide.title_lines.is_empty()
        && !matches!(
            slide.template,
            SlideTemplate::Title | SlideTemplate::Section | SlideTemplate::Statement
        )
    {
        let sz = sub_to_pt(kit.scale.h1_size_sub);
        let lead = sz * 1.18;
        let mut last_y = page_h - my - sz;
        for (li, line) in slide.title_lines.iter().enumerate() {
            last_y = page_h - my - sz - (li as f32) * lead;
            draw_text(
                &mut content,
                PdfFontSlot::HeadingBold,
                sz,
                mx,
                last_y,
                ink,
                &enc.encode(PdfFontSlot::HeadingBold, line),
            );
        }
        content.set_stroke_rgb(rule.0, rule.1, rule.2);
        content.set_line_width(0.5);
        content
            .move_to(mx, last_y - 7.5)
            .line_to(page_w - mx, last_y - 7.5)
            .stroke();
    }

    for el in &slide.elements {
        draw_slide_element(&mut content, el, page_h, kit, enc, image_refs, drawings);
    }

    let cap_sz = sub_to_pt(kit.scale.caption_size_sub);
    if slide.index > 1
        && let Some(deck_title) = deck.title.as_deref()
    {
        draw_text(
            &mut content,
            PdfFontSlot::HeadingRegular,
            cap_sz,
            mx,
            14.0,
            muted,
            &enc.encode(PdfFontSlot::HeadingRegular, deck_title),
        );
    }
    let footer = format!("{} / {}", slide.index, deck.slides.len());
    let fw = enc.measure_width_pt(PdfFontSlot::HeadingRegular, cap_sz, &footer);
    draw_text(
        &mut content,
        PdfFontSlot::HeadingRegular,
        cap_sz,
        (page_w - mx - fw).max(mx),
        14.0,
        muted,
        &enc.encode(PdfFontSlot::HeadingRegular, &footer),
    );
    content.finish().to_vec()
}
