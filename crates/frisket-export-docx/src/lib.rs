//! Pure-Rust deterministic WordprocessingML `.docx` exporter (`effects = []`).
//!
//! Emits byte-identical OOXML `.docx` archives with explicit `<w:rFonts>` on every run,
//! exact integer `sub / 4` EMU figure extents, proportional tables, Document Outline heading
//! styles, and Kix non-adjacent-table guards for 100%-deterministic Google Docs import without
//! network access or external CLI dependencies.

#![forbid(unsafe_code)]

mod blocks;
mod pkg_xml;
mod runs;
mod tables;
mod zip;

use std::collections::BTreeMap;

use frisket_model::layout::{AssetMap, PlacedDoc, PlacedKind};
use frisket_model::sha256::sha256_hex;

use crate::blocks::{
    Ids, ends_with_table, push_table_separator, render_block_docx, starts_with_table,
};
use crate::pkg_xml::{
    content_types_xml, document_rels_xml, numbering_xml, root_rels_xml, styles_xml, sub_to_twip,
};
use crate::zip::ZipBuilder;

/// Render a kernel-validated [`PlacedDoc`] into deterministic `.docx` archive bytes.
#[must_use]
pub fn render_docx(doc: &PlacedDoc, assets: &AssetMap) -> Vec<u8> {
    let mut image_rids: BTreeMap<String, (String, String)> = BTreeMap::new();
    let mut image_rels: Vec<(String, String)> = Vec::new();
    let mut media_bytes: Vec<(String, Vec<u8>)> = Vec::new();

    let mut register_img = |src: &str| {
        if !image_rids.contains_key(src)
            && let Some(raw) = assets.pngs.get(src)
        {
            let idx = image_rels.len() + 1;
            let rid = format!("rId{}", idx + 2);
            let file = format!("image{idx}.png");
            let digest = sha256_hex(raw);
            image_rids.insert(src.to_owned(), (rid.clone(), digest));
            image_rels.push((rid, file.clone()));
            media_bytes.push((file, raw.clone()));
        }
    };
    for block in &doc.blocks {
        match &block.kind {
            PlacedKind::Figure { src, .. } => register_img(src),
            PlacedKind::FigureGrid { items, .. } => {
                for item in items {
                    register_img(&item.src);
                }
            }
            _ => {}
        }
    }

    let document_xml = build_document_xml(doc, &image_rids);
    let mut zip = ZipBuilder::default();
    zip.add_deflated(
        "[Content_Types].xml",
        content_types_xml(!media_bytes.is_empty()).into_bytes(),
    );
    zip.add_deflated("_rels/.rels", root_rels_xml().into_bytes());
    zip.add_deflated(
        "word/_rels/document.xml.rels",
        document_rels_xml(&image_rels).into_bytes(),
    );
    zip.add_deflated("word/styles.xml", styles_xml(&doc.kit).into_bytes());
    zip.add_deflated(
        "word/numbering.xml",
        numbering_xml(&doc.kit, numbered_lists(doc)).into_bytes(),
    );
    zip.add_deflated("word/document.xml", document_xml.into_bytes());
    for (file, bytes) in media_bytes {
        zip.add_stored(format!("word/media/{file}"), bytes);
    }
    zip.finish()
}

/// How many numbered lists the document holds, nested ones counted.
fn numbered_lists(doc: &PlacedDoc) -> u32 {
    let starts = doc.blocks.iter().map(|block| match &block.kind {
        PlacedKind::List { items, .. } => items.iter().filter(|i| i.number == 1).count(),
        _ => 0,
    });
    u32::try_from(starts.sum::<usize>()).unwrap_or(u32::MAX)
}

fn build_document_xml(doc: &PlacedDoc, image_rids: &BTreeMap<String, (String, String)>) -> String {
    let mut out = String::new();
    out.push_str(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
         <w:document \
         xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" \
         xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\" \
         xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" \
         xmlns:pic=\"http://schemas.openxmlformats.org/drawingml/2006/picture\" \
         xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\">\n\
         <w:body>\n",
    );

    let mut prev_ended_with_table = false;
    let mut ids = Ids { docpr: 1, num: 2 };
    for (idx, block) in doc.blocks.iter().enumerate() {
        let starts_tbl = starts_with_table(&block.kind);
        if (idx == 0 && starts_tbl) || (prev_ended_with_table && starts_tbl) {
            push_table_separator(&mut out);
        }
        render_block_docx(&block.kind, &doc.kit, image_rids, &mut ids, &mut out);
        prev_ended_with_table = ends_with_table(&block.kind);
    }

    if prev_ended_with_table {
        push_table_separator(&mut out);
    }

    let pg_w = sub_to_twip(doc.kit.page.width_sub).max(8640);
    let pg_h = sub_to_twip(doc.kit.page.height_sub).max(11520);
    let mx = sub_to_twip(doc.kit.page.margin_x_sub).max(720);
    let my = sub_to_twip(doc.kit.page.margin_y_sub).max(720);
    out.push_str(&format!(
        "<w:sectPr>\
         <w:pgSz w:w=\"{pg_w}\" w:h=\"{pg_h}\"/>\
         <w:pgMar w:top=\"{my}\" w:right=\"{mx}\" w:bottom=\"{my}\" w:left=\"{mx}\" w:header=\"720\" w:footer=\"720\" w:gutter=\"0\"/>\
         </w:sectPr>\n\
         </w:body>\n</w:document>\n"
    ));
    out
}
