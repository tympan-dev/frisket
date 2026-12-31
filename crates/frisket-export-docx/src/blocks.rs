//! WordprocessingML block dispatcher & prose/banner/heading/list/divider emitters.

use std::collections::BTreeMap;

use frisket_model::layout::{KitSpec, PlacedItem, PlacedKind, PlacedLine, PlacedSubFigure};

use crate::pkg_xml::{escape_xml, hex6, sub_to_emu, sub_to_half_pt, sub_to_twip};
use crate::runs::{RunProps, push_run, render_lines_docx};
use crate::tables::{
    render_callout, render_code, render_figure, render_math, render_meta_table, render_table,
};

/// Returns whether a block ends with a top-level `<w:tbl>` (used for Kix non-adjacent-table guard).
#[must_use]
pub(crate) fn ends_with_table(kind: &PlacedKind) -> bool {
    match kind {
        PlacedKind::TitleBanner { meta, .. } => !meta.is_empty(),
        PlacedKind::Code { .. }
        | PlacedKind::Math { .. }
        | PlacedKind::Callout { .. }
        | PlacedKind::Table { .. }
        | PlacedKind::FigureGrid { .. } => true,
        _ => false,
    }
}

/// Returns whether a block starts with a top-level `<w:tbl>`.
#[must_use]
pub(crate) fn starts_with_table(kind: &PlacedKind) -> bool {
    matches!(
        kind,
        PlacedKind::Code { .. }
            | PlacedKind::Math { .. }
            | PlacedKind::Callout { .. }
            | PlacedKind::Table { .. }
            | PlacedKind::FigureGrid { .. }
    )
}

/// Compact `2pt` separator paragraph between consecutive tables so Word/Kix never merges them.
pub(crate) fn push_table_separator(out: &mut String) {
    out.push_str(
        "<w:p><w:pPr><w:spacing w:before=\"0\" w:after=\"0\" w:line=\"40\" w:lineRule=\"exact\"/></w:pPr></w:p>\n",
    );
}

/// The next free identifiers of a document.
pub(crate) struct Ids {
    pub(crate) docpr: u32,
    pub(crate) num: u32,
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn render_block_docx(
    kind: &PlacedKind,
    kit: &KitSpec,
    image_rids: &BTreeMap<String, (String, String)>,
    ids: &mut Ids,
    out: &mut String,
) {
    match kind {
        PlacedKind::TitleBanner {
            eyebrow,
            title,
            subtitle,
            meta,
        } => render_banner(
            eyebrow.as_deref(),
            title,
            subtitle.as_deref(),
            meta,
            kit,
            out,
        ),
        PlacedKind::Heading {
            level,
            number,
            text,
            ..
        } => render_heading(*level, number, text, kit, out),
        PlacedKind::Paragraph { lines } => render_paragraph(lines, kit, out),
        PlacedKind::Code { lang, lines } => render_code(lang.as_deref(), lines, kit, out),
        PlacedKind::Math { number, body, .. } => render_math(number.as_deref(), body, kit, out),
        PlacedKind::Callout {
            role,
            title,
            paragraphs,
        } => render_callout(role, title, paragraphs, kit, out),
        PlacedKind::Table {
            col_widths_sub,
            rows,
            ..
        } => render_table(col_widths_sub, rows, kit, out),
        PlacedKind::Figure {
            number,
            src,
            caption,
            img_rect,
            ..
        } => render_figure(
            number,
            src,
            caption,
            *img_rect,
            kit,
            image_rids,
            &mut ids.docpr,
            out,
        ),
        PlacedKind::FigureGrid {
            number,
            caption,
            items,
            ..
        } => render_figure_grid(number, caption, items, kit, image_rids, &mut ids.docpr, out),
        PlacedKind::List { items, .. } => render_list(items, kit, &mut ids.num, out),
        PlacedKind::Divider => render_divider(kit, out),
    }
}

fn push_multiline_runs(out: &mut String, props: &RunProps<'_>, text: &str) {
    for (idx, line) in text.lines().enumerate() {
        if idx > 0 {
            out.push_str("<w:r><w:br/></w:r>");
        }
        push_run(out, props, line);
    }
}

fn render_banner(
    eyebrow: Option<&str>,
    title: &str,
    subtitle: Option<&str>,
    meta: &BTreeMap<String, String>,
    kit: &KitSpec,
    out: &mut String,
) {
    if let Some(eb) = eyebrow {
        out.push_str("<w:p><w:pPr><w:spacing w:before=\"0\" w:after=\"80\"/></w:pPr>");
        push_run(
            out,
            &RunProps {
                font: &kit.fonts.heading,
                size_half_pt: 17,
                color_hex: &kit.palette.accent_hex,
                bold: true,
                italic: false,
                underline: false,
                fill_hex: None,
            },
            eb,
        );
        out.push_str("</w:p>\n");
    }
    out.push_str(
        "<w:p><w:pPr><w:spacing w:before=\"0\" w:after=\"120\" w:line=\"284\" w:lineRule=\"auto\"/></w:pPr>",
    );
    push_multiline_runs(
        out,
        &RunProps {
            font: &kit.fonts.heading,
            size_half_pt: 46,
            color_hex: &kit.palette.ink_hex,
            bold: true,
            italic: false,
            underline: false,
            fill_hex: None,
        },
        title,
    );
    out.push_str("</w:p>\n");

    if let Some(sub) = subtitle {
        out.push_str(
            "<w:p><w:pPr><w:spacing w:before=\"0\" w:after=\"220\" w:line=\"336\" w:lineRule=\"auto\"/></w:pPr>",
        );
        push_multiline_runs(
            out,
            &RunProps {
                font: &kit.fonts.body,
                size_half_pt: 24,
                color_hex: &kit.palette.muted_hex,
                bold: false,
                italic: false,
                underline: false,
                fill_hex: None,
            },
            sub,
        );
        out.push_str("</w:p>\n");
    }

    if !meta.is_empty() {
        render_meta_table(meta, kit, out);
    }
}

fn render_heading(level: u8, number: &str, text: &str, kit: &KitSpec, out: &mut String) {
    let (style_id, sz_half_pt, before_twips, after_twips) = match level {
        1 => ("Heading1", 32, 360, 120),
        2 => ("Heading2", 26, 280, 100),
        _ => ("Heading3", 22, 220, 80),
    };
    out.push_str(&format!(
        "<w:p><w:pPr><w:pStyle w:val=\"{style_id}\"/><w:keepNext/><w:spacing w:before=\"{before_twips}\" w:after=\"{after_twips}\" w:line=\"300\" w:lineRule=\"auto\"/></w:pPr>"
    ));
    if !number.is_empty() {
        push_run(
            out,
            &RunProps {
                font: &kit.fonts.heading,
                size_half_pt: sz_half_pt,
                color_hex: &kit.palette.muted_hex,
                bold: true,
                italic: false,
                underline: false,
                fill_hex: None,
            },
            &format!("{number}\u{00A0}\u{00A0}"),
        );
    }
    push_multiline_runs(
        out,
        &RunProps {
            font: &kit.fonts.heading,
            size_half_pt: sz_half_pt,
            color_hex: &kit.palette.ink_hex,
            bold: true,
            italic: false,
            underline: false,
            fill_hex: None,
        },
        text,
    );
    out.push_str("</w:p>\n");
}

fn render_paragraph(lines: &[PlacedLine], kit: &KitSpec, out: &mut String) {
    let sz = sub_to_half_pt(kit.scale.body_size_sub);
    out.push_str(
        "<w:p><w:pPr><w:spacing w:before=\"0\" w:after=\"160\" w:line=\"348\" w:lineRule=\"auto\"/></w:pPr>",
    );
    render_lines_docx(lines, sz, false, kit, out);
    out.push_str("</w:p>\n");
}

/// Numbering 1 is the bullets; each numbered list, nested or not, has one of its own from 2, so
/// that it starts at 1.
fn render_list(items: &[PlacedItem], kit: &KitSpec, next_num_id: &mut u32, out: &mut String) {
    let sz = sub_to_half_pt(kit.scale.body_size_sub);
    // The numbering of the numbered list open at each depth.
    let mut open: Vec<u32> = Vec::new();
    for (idx, item) in items.iter().enumerate() {
        let after = if idx + 1 == items.len() { 160 } else { 60 };
        let depth = usize::from(item.depth);
        open.resize(depth + 1, 1);
        if item.ordered && item.number == 1 {
            open[depth] = *next_num_id;
            *next_num_id = next_num_id.saturating_add(1);
        }
        let num_id = if item.ordered { open[depth] } else { 1 };
        out.push_str(&format!(
            "<w:p><w:pPr><w:numPr><w:ilvl w:val=\"{depth}\"/><w:numId w:val=\"{num_id}\"/></w:numPr>\
             <w:spacing w:before=\"0\" w:after=\"{after}\" w:line=\"348\" w:lineRule=\"auto\"/></w:pPr>"
        ));
        render_lines_docx(&item.lines, sz, false, kit, out);
        out.push_str("</w:p>\n");
    }
}

fn render_divider(kit: &KitSpec, out: &mut String) {
    let rule = hex6(&kit.palette.rule_hex);
    out.push_str(&format!(
        "<w:p><w:pPr><w:pBdr><w:bottom w:val=\"single\" w:sz=\"6\" w:space=\"1\" w:color=\"{rule}\"/></w:pBdr>\
         <w:spacing w:before=\"120\" w:after=\"180\"/></w:pPr></w:p>\n"
    ));
}

fn render_figure_grid(
    number: &str,
    caption: &str,
    items: &[PlacedSubFigure],
    kit: &KitSpec,
    image_rids: &BTreeMap<String, (String, String)>,
    next_docpr_id: &mut u32,
    out: &mut String,
) {
    if items.is_empty() {
        return;
    }
    let content_twips = sub_to_twip(kit.page.width_sub - 2 * kit.page.margin_x_sub).max(4000);
    let col_twips = content_twips / (items.len() as i32);
    let col_pct = 5000 / (items.len() as i32);
    out.push_str(
        "<w:tbl><w:tblPr><w:tblW w:w=\"5000\" w:type=\"pct\"/>\
         <w:tblBorders><w:top w:val=\"none\"/><w:bottom w:val=\"none\"/><w:left w:val=\"none\"/><w:right w:val=\"none\"/><w:insideH w:val=\"none\"/><w:insideV w:val=\"none\"/></w:tblBorders>\
         <w:tblCellMar><w:top w:w=\"80\" w:type=\"dxa\"/><w:bottom w:w=\"80\" w:type=\"dxa\"/><w:left w:w=\"140\" w:type=\"dxa\"/><w:right w:w=\"140\" w:type=\"dxa\"/></w:tblCellMar>\
         </w:tblPr><w:tblGrid>",
    );
    for _ in items {
        out.push_str(&format!("<w:gridCol w:w=\"{col_twips}\"/>"));
    }
    out.push_str("</w:tblGrid><w:tr><w:trPr><w:cantSplit/></w:trPr>");
    for item in items {
        out.push_str(&format!(
            "<w:tc><w:tcPr><w:tcW w:w=\"{col_pct}\" w:type=\"pct\"/><w:vAlign w:val=\"center\"/></w:tcPr>\
             <w:p><w:pPr><w:jc w:val=\"center\"/><w:spacing w:before=\"40\" w:after=\"60\"/></w:pPr>"
        ));
        if let Some((rid, digest)) = image_rids.get(&item.src) {
            let cx = sub_to_emu((item.img_rect.x1 - item.img_rect.x0).max(4));
            let cy = sub_to_emu((item.img_rect.y1 - item.img_rect.y0).max(4));
            let docpr_id = *next_docpr_id;
            *next_docpr_id = next_docpr_id.saturating_add(1);
            let alt = escape_xml(if item.caption.is_empty() {
                &item.src
            } else {
                &item.caption
            });
            let tag = escape_xml(&frisket_model::sha256::format_fig_tag(&item.src, digest));
            out.push_str(&format!(
                "<w:r><w:drawing><wp:inline distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\">\
                 <wp:extent cx=\"{cx}\" cy=\"{cy}\"/>\
                 <wp:docPr id=\"{docpr_id}\" name=\"{tag}\" descr=\"{alt}\"/>\
                 <a:graphic><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\">\
                 <pic:pic><pic:nvPicPr><pic:cNvPr id=\"0\" name=\"{tag}\"/><pic:cNvPicPr/></pic:nvPicPr>\
                 <pic:blipFill><a:blip r:embed=\"{rid}\"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill>\
                 <pic:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm>\
                 <a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic>\
                 </wp:inline></w:drawing></w:r>"
            ));
        } else {
            push_run(
                out,
                &RunProps {
                    font: &kit.fonts.mono,
                    size_half_pt: 17,
                    color_hex: &kit.palette.muted_hex,
                    bold: false,
                    italic: false,
                    underline: false,
                    fill_hex: Some(&kit.palette.surface_hex),
                },
                &format!("[Figure: {}]", item.src),
            );
        }
        out.push_str(
            "</w:p><w:p><w:pPr><w:jc w:val=\"center\"/><w:spacing w:before=\"0\" w:after=\"40\"/></w:pPr>",
        );
        push_run(
            out,
            &RunProps {
                font: &kit.fonts.heading,
                size_half_pt: 17,
                color_hex: &kit.palette.muted_hex,
                bold: true,
                italic: false,
                underline: false,
                fill_hex: None,
            },
            &format!("{}\u{00A0}", item.label),
        );
        if !item.caption.is_empty() {
            push_run(
                out,
                &RunProps {
                    font: &kit.fonts.heading,
                    size_half_pt: 17,
                    color_hex: &kit.palette.muted_hex,
                    bold: false,
                    italic: true,
                    underline: false,
                    fill_hex: None,
                },
                &item.caption,
            );
        }
        out.push_str("</w:p></w:tc>");
    }
    out.push_str("</w:tr></w:tbl>\n");
    if !caption.is_empty() {
        out.push_str(
            "<w:p><w:pPr><w:jc w:val=\"center\"/><w:spacing w:before=\"40\" w:after=\"220\"/></w:pPr>",
        );
        push_run(
            out,
            &RunProps {
                font: &kit.fonts.heading,
                size_half_pt: 18,
                color_hex: &kit.palette.muted_hex,
                bold: true,
                italic: false,
                underline: false,
                fill_hex: None,
            },
            &format!("{number}:\u{00A0}"),
        );
        push_run(
            out,
            &RunProps {
                font: &kit.fonts.heading,
                size_half_pt: 18,
                color_hex: &kit.palette.muted_hex,
                bold: false,
                italic: true,
                underline: false,
                fill_hex: None,
            },
            caption,
        );
        out.push_str("</w:p>\n");
    }
}
