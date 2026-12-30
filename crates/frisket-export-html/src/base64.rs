//! Figures of calibrated HTML workbenches: 3x PNGs embedded as Base64.

use crate::gdocs_runs::{heading_font, mono_font};
use frisket_model::base64::encode_base64;

/// Read `(width, height)` in pixels from a PNG IHDR header (returns `None` on invalid bytes).
fn png_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.len() < 24 || &bytes[0..8] != b"\x89PNG\r\n\x1a\n" {
        return None;
    }
    let w = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let h = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    (w > 0 && h > 0).then_some((w, h))
}

/// Render a Google-Docs-compatible figure (`<p><img></p>` + styled caption `<p>`) embedding
/// calibrated retina PNG bytes at exact kernel-certified CSS pixel dimensions (`img_rect`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_figure_html(
    number: &str,
    src: &str,
    caption: &str,
    img_rect: frisket_model::span::BoxRect,
    frame: frisket_model::layout::FigureFrame,
    kit: &frisket_model::layout::KitSpec,
    assets: &frisket_model::layout::AssetMap,
    out: &mut String,
) {
    let hf = heading_font(kit);
    let mf = mono_font(kit);
    let border = match frame {
        frisket_model::layout::FigureFrame::Hairline | frisket_model::layout::FigureFrame::Mat => {
            format!("border:0.75pt solid {};", kit.palette.rule_hex)
        }
        frisket_model::layout::FigureFrame::None => String::new(),
    };
    out.push_str("<p dir=\"ltr\" style=\"margin-top:10pt;margin-bottom:4pt;text-align:center;\">");
    if let Some(png_bytes) = assets.pngs.get(src) {
        let b64 = encode_base64(png_bytes);
        let sub_w = i64::from((img_rect.x1 - img_rect.x0).max(0));
        let sub_h = i64::from((img_rect.y1 - img_rect.y0).max(0));
        let dims = if sub_w > 0 && sub_h > 0 {
            // Exact 1 CSS px = 1 Tympan scene unit = 38,100 sub-units (round to nearest px).
            let unit = i64::from(frisket_kernel::SUB_PER_SCENE);
            let dw = ((sub_w + unit / 2) / unit).max(1);
            let dh = ((sub_h + unit / 2) / unit).max(1);
            format!(" width=\"{dw}\" height=\"{dh}\"")
        } else {
            png_dimensions(png_bytes).map_or_else(String::new, |(pw, ph)| {
                let dw = (pw / 3).max(1);
                let dh = (ph / 3).max(1);
                format!(" width=\"{dw}\" height=\"{dh}\"")
            })
        };
        out.push_str(&format!(
            "<img src=\"data:image/png;base64,{b64}\" alt=\"{}\"{dims} style=\"max-width:100%;height:auto;{border}\">",
            escape_attr(caption)
        ));
    } else {
        out.push_str(&format!(
            "<span style=\"font-family:{mf};font-size:9pt;color:{};background-color:{};\">[Figure: {}]</span>",
            kit.palette.muted_hex,
            kit.palette.surface_hex,
            escape_attr(src)
        ));
    }
    out.push_str("</p>");
    if !caption.is_empty() {
        out.push_str(&format!(
            "<p dir=\"ltr\" style=\"margin-top:0pt;margin-bottom:14pt;text-align:center;\"><span style=\"font-family:{hf};font-size:9pt;font-weight:600;color:{};background-color:transparent;\">{}:&#160;</span><span style=\"font-family:{hf};font-size:9pt;font-style:italic;color:{};background-color:transparent;\">{}</span></p>",
            kit.palette.muted_hex,
            escape_attr(number),
            kit.palette.muted_hex,
            escape_attr(caption)
        ));
    }
}

fn escape_attr(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Render a side-by-side Google-Docs-safe `::: figure-grid` as a borderless equal-column table.
pub(crate) fn render_figure_grid_html(
    number: &str,
    caption: &str,
    items: &[frisket_model::layout::PlacedSubFigure],
    kit: &frisket_model::layout::KitSpec,
    assets: &frisket_model::layout::AssetMap,
    out: &mut String,
) {
    if items.is_empty() {
        return;
    }
    let hf = heading_font(kit);
    let w_pct = 100 / items.len().max(1);
    out.push_str(
        "<table style=\"width:100%;border-collapse:collapse;border:0pt solid #ffffff;margin:10pt 0 6pt 0;\"><tr>",
    );
    for item in items {
        out.push_str(&format!(
            "<td style=\"width:{w_pct}%;border:0pt solid #ffffff;padding:4pt 7pt;vertical-align:middle;text-align:center;\">"
        ));
        render_figure_html(
            &item.label,
            &item.src,
            &item.caption,
            item.img_rect,
            item.frame,
            kit,
            assets,
            out,
        );
        out.push_str("</td>");
    }
    out.push_str("</tr></table>");
    if !caption.is_empty() {
        out.push_str(&format!(
            "<p dir=\"ltr\" style=\"margin-top:0pt;margin-bottom:14pt;text-align:center;\"><span style=\"font-family:{hf};font-size:9pt;font-weight:700;color:{};background-color:transparent;\">{}:&#160;</span><span style=\"font-family:{hf};font-size:9pt;font-style:italic;color:{};background-color:transparent;\">{}</span></p>",
            kit.palette.muted_hex,
            escape_attr(number),
            kit.palette.muted_hex,
            escape_attr(caption)
        ));
    }
}
