//! Google-Docs-calibrated inline HTML block emitters.

use std::collections::BTreeMap;

use frisket_kernel::SUB_PER_PT;
use frisket_model::ast::TableAlign;
use frisket_model::layout::{AssetMap, KitSpec, PlacedItem, PlacedKind, PlacedLine, PlacedRow};

use crate::base64::{render_figure_grid_html, render_figure_html};
use crate::gdocs_runs::{
    body_font, escape_html, heading_font, mono_font, render_lines_html, status_pill_colors,
};

fn body_size_str(kit: &KitSpec) -> String {
    let pt = f64::from(kit.scale.body_size_sub) / f64::from(SUB_PER_PT);
    if (pt - pt.round()).abs() < 0.01 {
        format!("{:.0}pt", pt)
    } else {
        format!("{pt:.1}pt")
    }
}

pub(crate) fn render_block_html(
    kind: &PlacedKind,
    kit: &KitSpec,
    assets: &AssetMap,
    out: &mut String,
) {
    match kind {
        PlacedKind::TitleBanner {
            eyebrow,
            title,
            subtitle,
            meta,
        } => render_banner_html(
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
        } => render_heading_html(*level, number, text, kit, out),
        PlacedKind::Paragraph { lines } => {
            let bf = body_font(kit);
            let sz = body_size_str(kit);
            out.push_str(&format!(
                "<p dir=\"ltr\" style=\"font-family:{bf};font-size:{sz};color:{};line-height:1.5;margin-top:0pt;margin-bottom:8pt;\">",
                kit.palette.ink_hex
            ));
            render_lines_html(lines, &sz, false, kit, out);
            out.push_str("</p>");
        }
        PlacedKind::Code { lang, lines } => render_code_html(lang.as_deref(), lines, kit, out),
        PlacedKind::Math { number, body, .. } => {
            render_math_html(number.as_deref(), body, kit, out)
        }
        PlacedKind::Callout {
            role,
            title,
            paragraphs,
        } => render_callout_html(role, title, paragraphs, kit, out),
        PlacedKind::Table {
            col_widths_sub,
            rows,
            ..
        } => render_table_html(col_widths_sub, rows, kit, out),
        PlacedKind::Figure {
            number,
            src,
            caption,
            img_rect,
            frame,
            ..
        } => render_figure_html(number, src, caption, *img_rect, *frame, kit, assets, out),
        PlacedKind::FigureGrid {
            number,
            caption,
            items,
            ..
        } => render_figure_grid_html(number, caption, items, kit, assets, out),
        PlacedKind::List { items, .. } => render_list_html(items, kit, out),
        PlacedKind::Divider => {
            out.push_str(&format!(
                "<hr style=\"border:0;border-top:0.75pt solid {};margin:14pt 0;\">",
                kit.palette.rule_hex
            ));
        }
    }
}

fn render_banner_html(
    eyebrow: Option<&str>,
    title: &str,
    subtitle: Option<&str>,
    meta: &BTreeMap<String, String>,
    kit: &KitSpec,
    out: &mut String,
) {
    let hf = heading_font(kit);
    let bf = body_font(kit);
    if let Some(eb) = eyebrow {
        out.push_str(&format!(
            "<p dir=\"ltr\" style=\"font-family:{hf};font-size:8.5pt;font-weight:700;letter-spacing:0.06em;margin-top:0pt;margin-bottom:4pt;color:{};\"><span style=\"font-family:{hf};font-size:8.5pt;font-weight:700;color:{};background-color:transparent;\">{}</span></p>",
            kit.palette.accent_hex,
            kit.palette.accent_hex,
            escape_html(eb)
        ));
    }
    let title_html = title
        .lines()
        .map(escape_html)
        .collect::<Vec<_>>()
        .join("<br>");
    out.push_str(&format!(
        "<p dir=\"ltr\" data-frisket-role=\"title\" style=\"font-family:{hf};font-size:23pt;font-weight:700;line-height:1.18;margin-top:0pt;margin-bottom:6pt;color:{};\"><span style=\"font-family:{hf};font-size:23pt;font-weight:700;color:{};background-color:transparent;\">{title_html}</span></p>",
        kit.palette.ink_hex, kit.palette.ink_hex
    ));
    if let Some(sub) = subtitle {
        let sub_html = sub
            .lines()
            .map(escape_html)
            .collect::<Vec<_>>()
            .join("<br>");
        out.push_str(&format!(
            "<p dir=\"ltr\" style=\"font-family:{bf};font-size:12pt;line-height:1.42;margin-top:0pt;margin-bottom:12pt;color:{};\"><span style=\"font-family:{bf};font-size:12pt;font-weight:400;color:{};background-color:transparent;\">{sub_html}</span></p>",
            kit.palette.muted_hex, kit.palette.muted_hex
        ));
    }
    if !meta.is_empty() {
        render_meta_table_html(meta, &hf, kit, out);
    }
}

fn render_meta_table_html(
    meta: &BTreeMap<String, String>,
    hf: &str,
    kit: &KitSpec,
    out: &mut String,
) {
    let rule = &kit.palette.rule_hex;
    let total_chars: usize = meta
        .iter()
        .map(|(k, v)| k.len() + v.len() + 6)
        .sum::<usize>()
        .max(1);
    out.push_str(&format!(
        "<table style=\"width:100%;border-collapse:collapse;border-top:0.75pt solid {rule};border-bottom:0.75pt solid {rule};border-left:0pt solid #ffffff;border-right:0pt solid #ffffff;margin:0 0 16pt 0;\"><tr>"
    ));
    for (k, v) in meta {
        let w_pct = (((k.len() + v.len() + 6) * 100) / total_chars).clamp(18, 60);
        out.push_str(&format!(
            "<td style=\"width:{w_pct}%;padding:6pt 8pt;border-top:0.75pt solid {rule};border-bottom:0.75pt solid {rule};border-left:0pt solid #ffffff;border-right:0pt solid #ffffff;vertical-align:middle;\"><p dir=\"ltr\" style=\"margin:0;line-height:1.35;\"><span style=\"font-family:{hf};font-size:8pt;font-weight:700;color:{};background-color:transparent;\">{}</span>",
            kit.palette.muted_hex,
            escape_html(&format!("{}:", k.to_uppercase()))
        ));
        if k.eq_ignore_ascii_case("status") {
            let (wash, txt) = status_pill_colors(v, kit);
            out.push_str(&format!(
                "<span style=\"font-family:{hf};font-size:8.5pt;font-weight:700;color:{txt};background-color:{wash};\">&#160;{}&#160;</span>",
                escape_html(v)
            ));
        } else {
            out.push_str(&format!(
                "<span style=\"font-family:{hf};font-size:9pt;font-weight:400;color:{};background-color:transparent;\">&#160;{}</span>",
                kit.palette.ink_hex,
                escape_html(v)
            ));
        }
        out.push_str("</p></td>");
    }
    out.push_str("</tr></table>");
}

fn render_heading_html(level: u8, number: &str, text: &str, kit: &KitSpec, out: &mut String) {
    let hf = heading_font(kit);
    let (tag, sz, mt) = match level {
        1 => ("h1", "16pt", "20pt"),
        2 => ("h2", "13pt", "16pt"),
        _ => ("h3", "11pt", "12pt"),
    };
    let rendered = text
        .lines()
        .map(escape_html)
        .collect::<Vec<_>>()
        .join("<br>");
    out.push_str(&format!(
        "<{tag} dir=\"ltr\" style=\"font-family:{hf};font-size:{sz};font-weight:700;line-height:1.28;margin-top:{mt};margin-bottom:6pt;color:{};\">",
        kit.palette.ink_hex
    ));
    if !number.is_empty() {
        out.push_str(&format!(
            "<span style=\"font-family:{hf};font-size:{sz};font-weight:600;color:{};background-color:transparent;\">{}&#160;&#160;</span>",
            kit.palette.muted_hex,
            escape_html(number)
        ));
    }
    out.push_str(&format!(
        "<span style=\"font-family:{hf};font-size:{sz};font-weight:700;color:{};background-color:transparent;\">{rendered}</span></{tag}>",
        kit.palette.ink_hex
    ));
}

fn render_code_html(lang: Option<&str>, lines: &[String], kit: &KitSpec, out: &mut String) {
    let mf = mono_font(kit);
    let hf = heading_font(kit);
    let body = lines
        .iter()
        .map(|l| escape_html(l))
        .collect::<Vec<_>>()
        .join("<br>");
    out.push_str("<table style=\"width:100%;border-collapse:collapse;margin:6pt 0 12pt 0;\"><tr>");
    out.push_str(&format!(
        "<td style=\"background-color:{};border:0.75pt solid {};padding:10pt 12pt;\">",
        kit.palette.surface_hex, kit.palette.rule_hex
    ));
    if let Some(l) = lang {
        out.push_str(&format!(
            "<p dir=\"ltr\" style=\"margin:0 0 4pt 0;text-align:right;line-height:1.0;\"><span style=\"font-family:{hf};font-size:7.5pt;font-weight:700;color:{};background-color:transparent;\">{}</span></p>",
            kit.palette.muted_hex,
            escape_html(&l.to_uppercase())
        ));
    }
    out.push_str(&format!(
        "<p dir=\"ltr\" style=\"margin:0;line-height:1.42;font-family:{mf};font-size:9pt;color:{};\"><span style=\"font-family:{mf};font-size:9pt;font-weight:400;color:{};white-space:pre-wrap;\">{body}</span></p></td>",
        kit.palette.ink_hex, kit.palette.ink_hex
    ));
    out.push_str("</tr></table>");
}

fn render_math_html(number: Option<&str>, body: &str, kit: &KitSpec, out: &mut String) {
    let mf = mono_font(kit);
    let hf = heading_font(kit);
    let surf = &kit.palette.surface_hex;
    out.push_str(&format!(
        "<table style=\"width:100%;border-collapse:collapse;border:0pt solid {surf};margin:8pt 0;\"><tr>"
    ));
    out.push_str(&format!(
        "<td style=\"background-color:{surf};border:0pt solid {surf};padding:10pt 14pt;\"><p dir=\"ltr\" style=\"margin:0;\"><span style=\"font-family:{mf};font-size:10pt;color:{};background-color:transparent;\">{}</span></p></td>",
        kit.palette.ink_hex,
        escape_html(body)
    ));
    if let Some(num) = number {
        out.push_str(&format!(
            "<td style=\"width:44pt;background-color:{surf};border:0pt solid {surf};padding:10pt 12pt;text-align:right;\"><p dir=\"ltr\" style=\"margin:0;text-align:right;\"><span style=\"font-family:{hf};font-size:9.5pt;color:{};background-color:transparent;\">{}</span></p></td>",
            kit.palette.muted_hex,
            escape_html(num)
        ));
    }
    out.push_str("</tr></table>");
}

fn render_callout_html(
    role: &str,
    title: &str,
    paragraphs: &[Vec<PlacedLine>],
    kit: &KitSpec,
    out: &mut String,
) {
    let hf = heading_font(kit);
    let bf = body_font(kit);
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
    out.push_str(&format!(
        "<table style=\"width:100%;border-collapse:collapse;border:0pt solid {wash};margin:8pt 0 12pt 0;\"><tr>"
    ));
    out.push_str(&format!(
        "<td style=\"background-color:{wash};border-top:0pt solid {wash};border-right:0pt solid {wash};border-bottom:0pt solid {wash};border-left:3.5pt solid {accent};padding:10pt 14pt;\">"
    ));
    out.push_str(&format!(
        "<p dir=\"ltr\" style=\"font-family:{hf};font-size:9.5pt;font-weight:700;margin-top:0pt;margin-bottom:4pt;color:{txt};\"><span style=\"font-family:{hf};font-size:9.5pt;font-weight:700;color:{txt};background-color:transparent;\">{}</span></p>",
        escape_html(title)
    ));
    for (p_idx, p) in paragraphs.iter().enumerate() {
        let mb = if p_idx + 1 == paragraphs.len() {
            "0pt"
        } else {
            "4pt"
        };
        out.push_str(&format!(
            "<p dir=\"ltr\" style=\"font-family:{bf};font-size:9.5pt;line-height:1.44;margin-top:0pt;margin-bottom:{mb};color:{};\">",
            kit.palette.ink_hex
        ));
        render_lines_html(p, "9.5pt", false, kit, out);
        out.push_str("</p>");
    }
    out.push_str("</td></tr></table>");
}

fn render_table_html(col_widths_sub: &[i32], rows: &[PlacedRow], kit: &KitSpec, out: &mut String) {
    let hf = heading_font(kit);
    let data_rows = rows.iter().filter(|r| !r.is_header).count();
    let total_w: i64 = col_widths_sub
        .iter()
        .map(|&w| i64::from(w.max(1)))
        .sum::<i64>()
        .max(1);
    let mut body_idx = 0usize;
    out.push_str(
        "<table style=\"width:100%;border-collapse:collapse;border:0pt solid #ffffff;margin:8pt 0 14pt 0;\">",
    );
    for row in rows {
        let (tag, bg, border) = if row.is_header {
            (
                "th",
                kit.palette.surface_hex.as_str(),
                format!("1pt solid {}", kit.palette.muted_hex),
            )
        } else {
            let row_bg = if data_rows >= 4 && body_idx % 2 == 1 {
                "#FAFBFD"
            } else {
                "#ffffff"
            };
            body_idx += 1;
            (
                "td",
                row_bg,
                format!("0.5pt solid {}", kit.palette.rule_hex),
            )
        };
        out.push_str("<tr>");
        for (ci, cell) in row.cells.iter().enumerate() {
            let align = match cell.align {
                TableAlign::Right => "right",
                TableAlign::Center => "center",
                TableAlign::Left => "left",
            };
            let w_pct = col_widths_sub.get(ci).map_or(20, |&w| {
                ((i64::from(w.max(1)) * 100) / total_w).clamp(8, 80)
            });
            out.push_str(&format!(
                "<{tag} style=\"width:{w_pct}%;text-align:{align};background-color:{bg};border-top:0pt solid {bg};border-left:0pt solid {bg};border-right:0pt solid {bg};border-bottom:{border};padding:6pt 7pt;vertical-align:middle;\"><p dir=\"ltr\" style=\"margin:0;text-align:{align};font-family:{hf};font-size:9.5pt;line-height:1.38;\">"
            ));
            if cell.lines.is_empty() {
                out.push_str("&#160;");
            } else {
                render_lines_html(&cell.lines, "9.5pt", true, kit, out);
            }
            out.push_str(&format!("</p></{tag}>"));
        }
        out.push_str("</tr>");
    }
    out.push_str("</table>");
}

/// Write items as lists nested by depth. `open` writes a list's start tag after its name, `item` an
/// item's start tag and content.
pub(crate) fn render_nested(
    items: &[PlacedItem],
    out: &mut String,
    open: &str,
    mut item_html: impl FnMut(&PlacedItem, &mut String),
) {
    let mut tags: Vec<&str> = Vec::new();
    for item in items {
        let depth = usize::from(item.depth);
        let tag = if item.ordered { "ol" } else { "ul" };
        while tags.len() > depth + 1 {
            close_list(&mut tags, out);
        }
        if tags.len() == depth + 1 {
            if tags.last() == Some(&tag) {
                out.push_str("</li>");
            } else {
                close_list(&mut tags, out);
            }
        }
        if tags.len() <= depth {
            out.push_str(&format!("<{tag}{open}>"));
            tags.push(tag);
        }
        item_html(item, out);
    }
    while !tags.is_empty() {
        close_list(&mut tags, out);
    }
}

fn close_list(tags: &mut Vec<&str>, out: &mut String) {
    if let Some(tag) = tags.pop() {
        out.push_str(&format!("</li></{tag}>"));
    }
}

fn render_list_html(items: &[PlacedItem], kit: &KitSpec, out: &mut String) {
    let bf = body_font(kit);
    let sz = body_size_str(kit);
    let open = " style=\"margin-top:0pt;margin-bottom:8pt;padding-left:20pt;\"";
    render_nested(items, out, open, |item, out| {
        out.push_str(&format!(
            "<li dir=\"ltr\" style=\"font-family:{bf};font-size:{sz};color:{};line-height:1.5;margin-bottom:3pt;\"><p dir=\"ltr\" style=\"margin-top:0pt;margin-bottom:3pt;line-height:1.5;\">",
            kit.palette.ink_hex
        ));
        render_lines_html(&item.lines, &sz, false, kit, out);
        out.push_str("</p>");
    });
}
