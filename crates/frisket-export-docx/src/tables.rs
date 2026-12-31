//! WordprocessingML table, callout, code, math, and exact-EMU inline figure emitters.

use std::collections::BTreeMap;

use frisket_model::ast::TableAlign;
use frisket_model::layout::{KitSpec, PlacedLine, PlacedRow};
use frisket_model::span::BoxRect;

use crate::pkg_xml::{escape_xml, hex6, sub_to_emu, sub_to_twip};
use crate::runs::{RunProps, push_run, render_lines_docx, status_pill_colors};

pub(crate) fn render_meta_table(meta: &BTreeMap<String, String>, kit: &KitSpec, out: &mut String) {
    let rule = hex6(&kit.palette.rule_hex);
    let content_twips = sub_to_twip(kit.page.width_sub - 2 * kit.page.margin_x_sub).max(4000);
    let total_chars: usize = meta
        .iter()
        .map(|(k, v)| k.len() + v.len() + 6)
        .sum::<usize>()
        .max(1);
    let widths: Vec<i32> = meta
        .iter()
        .map(|(k, v)| {
            let pct = (((k.len() + v.len() + 6) * 100) / total_chars).clamp(18, 60) as i64;
            ((i64::from(content_twips) * pct) / 100) as i32
        })
        .collect();

    out.push_str(&format!(
        "<w:tbl><w:tblPr>\
         <w:tblW w:w=\"5000\" w:type=\"pct\"/>\
         <w:tblBorders>\
         <w:top w:val=\"single\" w:sz=\"6\" w:space=\"0\" w:color=\"{rule}\"/>\
         <w:bottom w:val=\"single\" w:sz=\"6\" w:space=\"0\" w:color=\"{rule}\"/>\
         <w:left w:val=\"none\"/><w:right w:val=\"none\"/><w:insideH w:val=\"none\"/><w:insideV w:val=\"none\"/>\
         </w:tblBorders>\
         <w:tblCellMar><w:top w:w=\"110\" w:type=\"dxa\"/><w:bottom w:w=\"110\" w:type=\"dxa\"/><w:left w:w=\"140\" w:type=\"dxa\"/><w:right w:w=\"140\" w:type=\"dxa\"/></w:tblCellMar>\
         </w:tblPr><w:tblGrid>"
    ));
    for w in &widths {
        out.push_str(&format!("<w:gridCol w:w=\"{w}\"/>"));
    }
    out.push_str("</w:tblGrid><w:tr><w:trPr><w:cantSplit/></w:trPr>");

    for ((k, v), w_dxa) in meta.iter().zip(widths.iter()) {
        let w_pct = ((i64::from(*w_dxa) * 5000) / i64::from(content_twips)).clamp(900, 3000);
        out.push_str(&format!(
            "<w:tc><w:tcPr><w:tcW w:w=\"{w_pct}\" w:type=\"pct\"/><w:vAlign w:val=\"center\"/></w:tcPr>\
             <w:p><w:pPr><w:spacing w:before=\"0\" w:after=\"0\" w:line=\"300\" w:lineRule=\"auto\"/></w:pPr>"
        ));
        push_run(
            out,
            &RunProps {
                font: &kit.fonts.heading,
                size_half_pt: 16,
                color_hex: &kit.palette.muted_hex,
                bold: true,
                italic: false,
                underline: false,
                fill_hex: None,
            },
            &format!("{}:", k.to_uppercase()),
        );
        if k.eq_ignore_ascii_case("status") {
            let (wash, txt) = status_pill_colors(v, kit);
            push_run(
                out,
                &RunProps {
                    font: &kit.fonts.heading,
                    size_half_pt: 17,
                    color_hex: txt,
                    bold: true,
                    italic: false,
                    underline: false,
                    fill_hex: Some(wash),
                },
                &format!("\u{00A0}{v}\u{00A0}"),
            );
        } else {
            push_run(
                out,
                &RunProps {
                    font: &kit.fonts.heading,
                    size_half_pt: 18,
                    color_hex: &kit.palette.ink_hex,
                    bold: false,
                    italic: false,
                    underline: false,
                    fill_hex: None,
                },
                &format!("\u{00A0}{v}"),
            );
        }
        out.push_str("</w:p></w:tc>");
    }
    out.push_str("</w:tr></w:tbl>\n");
}

pub(crate) fn render_code(lang: Option<&str>, lines: &[String], kit: &KitSpec, out: &mut String) {
    let surf = hex6(&kit.palette.surface_hex);
    let rule = hex6(&kit.palette.rule_hex);
    let content_twips = sub_to_twip(kit.page.width_sub - 2 * kit.page.margin_x_sub).max(4000);
    out.push_str(&format!(
        "<w:tbl><w:tblPr>\
         <w:tblW w:w=\"5000\" w:type=\"pct\"/>\
         <w:tblBorders>\
         <w:top w:val=\"single\" w:sz=\"6\" w:space=\"0\" w:color=\"{rule}\"/>\
         <w:bottom w:val=\"single\" w:sz=\"6\" w:space=\"0\" w:color=\"{rule}\"/>\
         <w:left w:val=\"single\" w:sz=\"6\" w:space=\"0\" w:color=\"{rule}\"/>\
         <w:right w:val=\"single\" w:sz=\"6\" w:space=\"0\" w:color=\"{rule}\"/>\
         </w:tblBorders>\
         <w:tblCellMar><w:top w:w=\"180\" w:type=\"dxa\"/><w:bottom w:w=\"180\" w:type=\"dxa\"/><w:left w:w=\"240\" w:type=\"dxa\"/><w:right w:w=\"240\" w:type=\"dxa\"/></w:tblCellMar>\
         </w:tblPr><w:tblGrid><w:gridCol w:w=\"{content_twips}\"/></w:tblGrid>\
         <w:tr><w:trPr><w:cantSplit/></w:trPr><w:tc><w:tcPr>\
         <w:tcW w:w=\"5000\" w:type=\"pct\"/>\
         <w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"{surf}\"/>\
         </w:tcPr>"
    ));
    if let Some(l) = lang {
        out.push_str(
            "<w:p><w:pPr><w:jc w:val=\"right\"/><w:spacing w:before=\"0\" w:after=\"60\" w:line=\"240\" w:lineRule=\"auto\"/></w:pPr>",
        );
        push_run(
            out,
            &RunProps {
                font: &kit.fonts.heading,
                size_half_pt: 15,
                color_hex: &kit.palette.muted_hex,
                bold: true,
                italic: false,
                underline: false,
                fill_hex: None,
            },
            &l.to_uppercase(),
        );
        out.push_str("</w:p>");
    }
    out.push_str(
        "<w:p><w:pPr><w:spacing w:before=\"0\" w:after=\"0\" w:line=\"330\" w:lineRule=\"auto\"/></w:pPr>",
    );
    let code_props = RunProps {
        font: &kit.fonts.mono,
        size_half_pt: 18,
        color_hex: &kit.palette.ink_hex,
        bold: false,
        italic: false,
        underline: false,
        fill_hex: None,
    };
    for (idx, line) in lines.iter().enumerate() {
        if idx > 0 {
            out.push_str("<w:r><w:br/></w:r>");
        }
        push_run(out, &code_props, line);
    }
    out.push_str("</w:p></w:tc></w:tr></w:tbl>\n");
}

pub(crate) fn render_callout(
    role: &str,
    title: &str,
    paragraphs: &[Vec<PlacedLine>],
    kit: &KitSpec,
    out: &mut String,
) {
    let role_key = match role {
        "decision" | "note" => "blue",
        "warning" => "orange",
        "risk" => "red",
        "tip" => "jade",
        other => other,
    };
    let (wash, accent, txt) = kit
        .role(role_key)
        .map(|r| {
            (
                r.wash_hex.as_str(),
                r.solid_hex.as_str(),
                r.text_hex.as_str(),
            )
        })
        .unwrap_or((
            kit.palette.surface_hex.as_str(),
            kit.palette.accent_hex.as_str(),
            kit.palette.ink_hex.as_str(),
        ));
    let wash6 = hex6(wash);
    let accent6 = hex6(accent);
    let content_twips = sub_to_twip(kit.page.width_sub - 2 * kit.page.margin_x_sub).max(4000);
    out.push_str(&format!(
        "<w:tbl><w:tblPr>\
         <w:tblW w:w=\"5000\" w:type=\"pct\"/>\
         <w:tblBorders>\
         <w:top w:val=\"none\"/><w:bottom w:val=\"none\"/><w:right w:val=\"none\"/>\
         <w:left w:val=\"single\" w:sz=\"28\" w:space=\"0\" w:color=\"{accent6}\"/>\
         </w:tblBorders>\
         <w:tblCellMar><w:top w:w=\"180\" w:type=\"dxa\"/><w:bottom w:w=\"180\" w:type=\"dxa\"/><w:left w:w=\"260\" w:type=\"dxa\"/><w:right w:w=\"240\" w:type=\"dxa\"/></w:tblCellMar>\
         </w:tblPr><w:tblGrid><w:gridCol w:w=\"{content_twips}\"/></w:tblGrid>\
         <w:tr><w:trPr><w:cantSplit/></w:trPr><w:tc><w:tcPr>\
         <w:tcW w:w=\"5000\" w:type=\"pct\"/>\
         <w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"{wash6}\"/>\
         </w:tcPr>\
         <w:p><w:pPr><w:spacing w:before=\"0\" w:after=\"80\"/></w:pPr>"
    ));
    push_run(
        out,
        &RunProps {
            font: &kit.fonts.heading,
            size_half_pt: 19,
            color_hex: txt,
            bold: true,
            italic: false,
            underline: false,
            fill_hex: None,
        },
        title,
    );
    out.push_str("</w:p>");
    for (p_idx, p) in paragraphs.iter().enumerate() {
        let after = if p_idx + 1 == paragraphs.len() { 0 } else { 80 };
        out.push_str(&format!(
            "<w:p><w:pPr><w:spacing w:before=\"0\" w:after=\"{after}\" w:line=\"340\" w:lineRule=\"auto\"/></w:pPr>"
        ));
        render_lines_docx(p, 19, false, kit, out);
        out.push_str("</w:p>");
    }
    out.push_str("</w:tc></w:tr></w:tbl>\n");
}

pub(crate) fn render_table(
    col_widths_sub: &[i32],
    rows: &[PlacedRow],
    kit: &KitSpec,
    out: &mut String,
) {
    let content_twips = sub_to_twip(kit.page.width_sub - 2 * kit.page.margin_x_sub).max(4000);
    let total_w: i64 = col_widths_sub
        .iter()
        .map(|&w| i64::from(w.max(1)))
        .sum::<i64>()
        .max(1);
    let data_rows = rows.iter().filter(|r| !r.is_header).count();
    let rule = hex6(&kit.palette.rule_hex);
    let muted = hex6(&kit.palette.muted_hex);
    let surf = hex6(&kit.palette.surface_hex);

    out.push_str(&format!(
        "<w:tbl><w:tblPr>\
         <w:tblW w:w=\"5000\" w:type=\"pct\"/>\
         <w:tblBorders>\
         <w:top w:val=\"none\"/><w:left w:val=\"none\"/><w:right w:val=\"none\"/><w:insideV w:val=\"none\"/>\
         <w:bottom w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"{rule}\"/>\
         <w:insideH w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"{rule}\"/>\
         </w:tblBorders>\
         <w:tblCellMar><w:top w:w=\"120\" w:type=\"dxa\"/><w:bottom w:w=\"120\" w:type=\"dxa\"/><w:left w:w=\"140\" w:type=\"dxa\"/><w:right w:w=\"140\" w:type=\"dxa\"/></w:tblCellMar>\
         </w:tblPr><w:tblGrid>"
    ));
    for &w in col_widths_sub {
        let col_dxa = ((i64::from(w.max(1)) * i64::from(content_twips)) / total_w).max(600);
        out.push_str(&format!("<w:gridCol w:w=\"{col_dxa}\"/>"));
    }
    out.push_str("</w:tblGrid>");

    let mut body_idx = 0usize;
    for row in rows {
        let (bg, bottom_sz, bottom_color, header_tag) = if row.is_header {
            (surf.as_str(), 8, muted.as_str(), "<w:tblHeader/>")
        } else {
            let row_bg = if data_rows >= 4 && body_idx % 2 == 1 {
                "FAFBFD"
            } else {
                "FFFFFF"
            };
            body_idx += 1;
            (row_bg, 4, rule.as_str(), "")
        };
        out.push_str(&format!(
            "<w:tr><w:trPr><w:cantSplit/>{header_tag}</w:trPr>"
        ));
        for (ci, cell) in row.cells.iter().enumerate() {
            let jc = match cell.align {
                TableAlign::Right => "right",
                TableAlign::Center => "center",
                TableAlign::Left => "left",
            };
            let w_pct = col_widths_sub.get(ci).map_or(1000, |&w| {
                ((i64::from(w.max(1)) * 5000) / total_w).clamp(400, 4000)
            });
            out.push_str(&format!(
                "<w:tc><w:tcPr>\
                 <w:tcW w:w=\"{w_pct}\" w:type=\"pct\"/>\
                 <w:tcBorders><w:top w:val=\"none\"/><w:left w:val=\"none\"/><w:right w:val=\"none\"/><w:bottom w:val=\"single\" w:sz=\"{bottom_sz}\" w:space=\"0\" w:color=\"{bottom_color}\"/></w:tcBorders>\
                 <w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"{bg}\"/>\
                 <w:vAlign w:val=\"center\"/>\
                 </w:tcPr><w:p><w:pPr><w:jc w:val=\"{jc}\"/><w:spacing w:before=\"0\" w:after=\"0\" w:line=\"320\" w:lineRule=\"auto\"/></w:pPr>"
            ));
            if cell.lines.is_empty() {
                push_run(
                    out,
                    &RunProps {
                        font: &kit.fonts.heading,
                        size_half_pt: 19,
                        color_hex: &kit.palette.ink_hex,
                        bold: false,
                        italic: false,
                        underline: false,
                        fill_hex: None,
                    },
                    "\u{00A0}",
                );
            } else {
                render_lines_docx(&cell.lines, 19, true, kit, out);
            }
            out.push_str("</w:p></w:tc>");
        }
        out.push_str("</w:tr>");
    }
    out.push_str("</w:tbl>\n");
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn render_figure(
    number: &str,
    src: &str,
    caption: &str,
    img_rect: BoxRect,
    kit: &KitSpec,
    image_rids: &BTreeMap<String, (String, String)>,
    next_docpr_id: &mut u32,
    out: &mut String,
) {
    out.push_str(
        "<w:p><w:pPr><w:jc w:val=\"center\"/><w:keepNext/><w:spacing w:before=\"160\" w:after=\"80\"/></w:pPr>",
    );
    if let Some((rid, digest)) = image_rids.get(src) {
        let cx = sub_to_emu((img_rect.x1 - img_rect.x0).max(4));
        let cy = sub_to_emu((img_rect.y1 - img_rect.y0).max(4));
        let docpr_id = *next_docpr_id;
        *next_docpr_id = next_docpr_id.saturating_add(1);
        let alt = escape_xml(if caption.is_empty() { src } else { caption });
        let tag = escape_xml(&frisket_model::sha256::format_fig_tag(src, digest));
        out.push_str(&format!(
            "<w:r><w:drawing><wp:inline distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\">\
             <wp:extent cx=\"{cx}\" cy=\"{cy}\"/>\
             <wp:docPr id=\"{docpr_id}\" name=\"{tag}\" descr=\"{alt}\"/>\
             <a:graphic><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\">\
             <pic:pic>\
             <pic:nvPicPr><pic:cNvPr id=\"0\" name=\"{tag}\"/><pic:cNvPicPr/></pic:nvPicPr>\
             <pic:blipFill><a:blip r:embed=\"{rid}\"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill>\
             <pic:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm>\
             <a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></pic:spPr>\
             </pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r>"
        ));
    } else {
        push_run(
            out,
            &RunProps {
                font: &kit.fonts.mono,
                size_half_pt: 18,
                color_hex: &kit.palette.muted_hex,
                bold: false,
                italic: false,
                underline: false,
                fill_hex: Some(&kit.palette.surface_hex),
            },
            &format!("[Figure: {src}]"),
        );
    }
    out.push_str("</w:p>\n");
    if !caption.is_empty() {
        out.push_str(
            "<w:p><w:pPr><w:jc w:val=\"center\"/><w:spacing w:before=\"0\" w:after=\"240\"/></w:pPr>",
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
