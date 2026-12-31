//! Native vector PDF 1.7 writer (`pdf-writer` + `subsetter` + `skrifa` + `flate2` + `png`).

#![forbid(unsafe_code)]

mod draw;
mod draw_banner;
mod draw_blocks;
mod draw_deck;
mod draw_deck_elements;
mod font_collect;
mod fonts;
mod images;
mod picture;

use std::collections::BTreeMap;

use frisket_model::layout::{AssetMap, PlacedDoc, PlacedKind};
use pdf_writer::{Content, Filter, Finish, Name, Pdf, Rect as PdfRect, Ref, TextStr};

pub use draw_deck::render_deck_pdf;
pub use fonts::PdfFonts;
pub use picture::TympanVector;

use draw::{draw_block, draw_running_chrome, hex_rgb, sub_to_pt};
use fonts::{FontEncoder, FontRefTuple, PdfFontSlot, write_embedded_font};
use images::{DecodedImage, decode_png_rgb, zlib_compress};
use picture::write_forms;

/// Summary of PDF pages prepared for vector emission.
#[must_use]
pub fn plan_pdf_pages(doc: &PlacedDoc) -> u32 {
    doc.page_count
}

/// Render a kernel-validated [`PlacedDoc`] into deterministic native PDF 1.7 bytes.
#[must_use]
pub fn render_pdf(doc: &PlacedDoc, fonts: PdfFonts<'_>, assets: &AssetMap) -> Vec<u8> {
    render_pdf_with_drawings(doc, fonts, assets, &BTreeMap::new())
}

/// Render a kernel-validated [`PlacedDoc`] with in-process native vector Tympan drawings.
#[must_use]
pub fn render_pdf_with_drawings(
    doc: &PlacedDoc,
    fonts: PdfFonts<'_>,
    assets: &AssetMap,
    drawings: &BTreeMap<String, TympanVector>,
) -> Vec<u8> {
    let kit = &doc.kit;
    let page_w = sub_to_pt(kit.page.width_sub);
    let page_h = sub_to_pt(kit.page.height_sub);
    let encoder = FontEncoder::build(doc, fonts);
    let decoded_images = decode_referenced_images(doc, assets, drawings);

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

    let page_count = doc.page_count.max(1);
    let page_ids: Vec<Ref> = (0..page_count).map(|_| alloc()).collect();
    let content_ids: Vec<Ref> = (0..page_count).map(|_| alloc()).collect();

    let headings = collect_headings(doc, page_h);
    let outline_item_ids: Vec<Ref> = (0..headings.len()).map(|_| alloc()).collect();

    let mut catalog = pdf.catalog(catalog_id);
    catalog.pages(page_tree_id);
    if !outline_item_ids.is_empty() {
        catalog.outlines(outline_id);
    }
    catalog.finish();

    pdf.pages(page_tree_id)
        .kids(page_ids.iter().copied())
        .count(page_count as i32)
        .finish();

    write_outlines(
        &mut pdf,
        outline_id,
        &outline_item_ids,
        &headings,
        &page_ids,
        sub_to_pt(kit.page.margin_x_sub),
    );

    for (slot, refs) in &font_ids {
        write_embedded_font(&mut pdf, *refs, encoder.subset(*slot));
    }
    write_image_xobjects(&mut pdf, &decoded_images, &image_refs);
    write_forms(&mut pdf, &mut alloc, drawings, &mut image_refs);

    for p in 1..=page_count {
        let p_idx = (p - 1) as usize;
        let stream_bytes = build_page_stream(
            doc,
            p,
            page_count,
            page_w,
            page_h,
            &encoder,
            &image_refs,
            drawings,
        );
        let compressed = zlib_compress(&stream_bytes);
        pdf.stream(content_ids[p_idx], &compressed)
            .filter(Filter::FlateDecode)
            .finish();

        let mut page = pdf.page(page_ids[p_idx]);
        page.parent(page_tree_id);
        page.media_box(PdfRect::new(0.0, 0.0, page_w, page_h));
        page.contents(content_ids[p_idx]);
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

fn decode_referenced_images(
    doc: &PlacedDoc,
    assets: &AssetMap,
    drawings: &BTreeMap<String, TympanVector>,
) -> BTreeMap<String, DecodedImage> {
    let mut out = BTreeMap::new();
    let mut try_insert = |src: &str| {
        if !src.is_empty()
            && !drawings.contains_key(src)
            && !out.contains_key(src)
            && let Some(raw) = assets.pngs.get(src)
            && let Some(img) = decode_png_rgb(raw)
        {
            out.insert(src.to_owned(), img);
        }
    };
    for block in &doc.blocks {
        match &block.kind {
            PlacedKind::Figure { src, .. } => try_insert(src),
            PlacedKind::FigureGrid { items, .. } => {
                for item in items {
                    try_insert(&item.src);
                }
            }
            _ => {}
        }
    }
    out
}

fn collect_headings(doc: &PlacedDoc, page_h: f32) -> Vec<(u32, String, f32)> {
    doc.blocks
        .iter()
        .filter_map(|b| match &b.kind {
            PlacedKind::Heading { number, text, .. } => Some((
                b.page,
                frisket_model::layout::format_heading_plain(number, text),
                page_h - sub_to_pt(b.rect.y0),
            )),
            _ => None,
        })
        .collect()
}

fn write_outlines(
    pdf: &mut Pdf,
    outline_id: Ref,
    item_ids: &[Ref],
    headings: &[(u32, String, f32)],
    page_ids: &[Ref],
    margin_x: f32,
) {
    let (Some(&first), Some(&last)) = (item_ids.first(), item_ids.last()) else {
        return;
    };
    pdf.outline(outline_id)
        .first(first)
        .last(last)
        .count(item_ids.len() as i32)
        .finish();
    for (idx, (pno, title, top_y)) in headings.iter().enumerate() {
        let mut item = pdf.outline_item(item_ids[idx]);
        item.parent(outline_id);
        item.title(TextStr(title));
        if idx > 0 {
            item.prev(item_ids[idx - 1]);
        }
        if idx + 1 < item_ids.len() {
            item.next(item_ids[idx + 1]);
        }
        let target_idx = (pno.saturating_sub(1) as usize).min(page_ids.len().saturating_sub(1));
        if let Some(&target_page) = page_ids.get(target_idx) {
            item.dest().page(target_page).xyz(margin_x, *top_y, None);
        }
        item.finish();
    }
}

fn write_image_xobjects(
    pdf: &mut Pdf,
    decoded_images: &BTreeMap<String, DecodedImage>,
    image_refs: &BTreeMap<String, (String, Ref)>,
) {
    for (src, img) in decoded_images {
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
}

#[allow(clippy::too_many_arguments)]
fn build_page_stream(
    doc: &PlacedDoc,
    p: u32,
    page_count: u32,
    page_w: f32,
    page_h: f32,
    encoder: &FontEncoder<'_>,
    image_refs: &BTreeMap<String, (String, Ref)>,
    drawings: &BTreeMap<String, TympanVector>,
) -> Vec<u8> {
    let kit = &doc.kit;
    let mut content = Content::new();
    let paper = hex_rgb(&kit.palette.paper_hex);
    content.set_fill_rgb(paper.0, paper.1, paper.2);
    content.rect(0.0, 0.0, page_w, page_h).fill_nonzero();

    if p >= 2 {
        let running_title = doc.title.as_deref().unwrap_or("Frisket Document");
        draw_running_chrome(&mut content, p, page_count, running_title, kit, encoder);
    }

    for block in doc.blocks.iter().filter(|b| b.page == p) {
        draw_block(
            &mut content,
            block,
            page_h,
            kit,
            encoder,
            image_refs,
            drawings,
        );
    }
    content.finish().to_vec()
}
