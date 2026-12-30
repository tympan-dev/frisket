//! 16:9 HTML slide deck & speaker-notes presenter preview (`#27`).

use frisket_kernel::SUB_PER_PT;
use frisket_model::ast::TableAlign;
use frisket_model::deck::{PlacedDeck, SlideElementKind, SlideTemplate};
use frisket_model::layout::{AssetMap, KitSpec, PlacedLine, PlacedRow, RunStyle};

use crate::gdocs_runs::{body_font, escape_html as esc, heading_font, mono_font};
use frisket_model::base64::encode_base64;

/// Render a kernel-validated 16:9 [`PlacedDeck`] to standalone responsive HTML with speaker notes.
#[must_use]
pub fn render_deck_html(deck: &PlacedDeck, assets: &AssetMap) -> String {
    let kit = &deck.kit;
    let w_pt = kit.page.width_sub / SUB_PER_PT;
    let h_pt = kit.page.height_sub / SUB_PER_PT;
    let hf = heading_font(kit);
    let bf = body_font(kit);
    let mut out = String::new();
    out.push_str("<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n");
    out.push_str("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n");
    out.push_str(&format!(
        "<title>{}</title>\n<style>\n",
        esc(deck.title.as_deref().unwrap_or("Frisket Deck"))
    ));
    out.push_str(&format!(
        "body{{margin:0;padding:24px;background:#0d1117;font-family:{bf};display:flex;flex-direction:column;gap:24px;align-items:center;}}\n"
    ));
    out.push_str(&format!(
        ".slide{{position:relative;width:min(100%,960px);aspect-ratio:{w_pt}/{h_pt};background:{};color:{};border:1px solid {};border-radius:10px;padding:36px 48px 34px 48px;box-sizing:border-box;display:flex;flex-direction:column;gap:16px;box-shadow:0 12px 36px rgba(0,0,0,.35);}}\n",
        kit.palette.paper_hex, kit.palette.ink_hex, kit.palette.rule_hex
    ));
    out.push_str(&format!(
        ".slide-title{{font-family:{hf};font-size:26px;font-weight:700;margin:0;padding-bottom:10px;border-bottom:1px solid {};line-height:1.18;letter-spacing:-0.015em;}}\n",
        kit.palette.rule_hex
    ));
    out.push_str(".grid{display:grid;gap:18px;flex:1;align-items:stretch;}\n");
    out.push_str(".hero-wrap{display:flex;flex-direction:column;justify-content:center;gap:12px;height:100%;}\n");
    out.push_str(&format!(
        ".card{{border-radius:8px;padding:18px;background:{};box-sizing:border-box;}}\n",
        kit.palette.surface_hex
    ));
    out.push_str(".pill{width:28px;height:3.5px;border-radius:999px;margin-bottom:12px;}\n");
    out.push_str(&format!(
        ".folio-l{{position:absolute;left:48px;bottom:14px;font-family:{hf};font-size:11px;color:{};}}\n",
        kit.palette.muted_hex
    ));
    out.push_str(&format!(
        ".folio{{position:absolute;right:48px;bottom:14px;font-family:{hf};font-size:11px;color:{};}}\n",
        kit.palette.muted_hex
    ));
    out.push_str(".notes{width:min(100%,960px);background:#161b22;color:#9aa6be;padding:12px 16px;border-radius:6px;font-size:13px;box-sizing:border-box;}\n");
    out.push_str("</style>\n</head>\n<body>\n");

    let total = deck.slides.len();
    for slide in &deck.slides {
        let is_hero = matches!(
            slide.template,
            SlideTemplate::Title | SlideTemplate::Section | SlideTemplate::Statement
        );
        out.push_str(&format!(
            "<section class=\"slide\" data-slide=\"{}\">\n",
            slide.index
        ));
        if !is_hero && !slide.title_lines.is_empty() {
            out.push_str(&format!(
                "<h2 class=\"slide-title\">{}</h2>\n",
                slide
                    .title_lines
                    .iter()
                    .map(|s| esc(s))
                    .collect::<Vec<_>>()
                    .join("<br>")
            ));
        }
        let cols = match slide.template {
            SlideTemplate::ThreeCard => 3,
            SlideTemplate::Grid2x2 | SlideTemplate::Split => 2,
            SlideTemplate::Metrics => slide.elements.len().clamp(2, 4),
            _ => 1,
        };
        out.push_str(&format!(
            "<div class=\"grid\" style=\"grid-template-columns:repeat({cols},minmax(0,1fr));\">\n"
        ));
        for el in &slide.elements {
            render_el_html(el, kit, assets, &mut out);
        }
        out.push_str("</div>\n");
        if slide.index > 1
            && let Some(deck_title) = deck.title.as_deref()
        {
            out.push_str(&format!(
                "<div class=\"folio-l\">{}</div>\n",
                esc(deck_title)
            ));
        }
        out.push_str(&format!(
            "<div class=\"folio\">{} / {total}</div>\n</section>\n",
            slide.index
        ));
        if !slide.notes.is_empty() {
            out.push_str(&format!(
                "<aside class=\"notes\"><strong>Slide {} notes:</strong> {}</aside>\n",
                slide.index,
                esc(&slide.notes)
            ));
        }
    }

    out.push_str("</body>\n</html>\n");
    out
}

fn render_el_html(
    el: &frisket_model::deck::PlacedSlideElement,
    kit: &KitSpec,
    assets: &AssetMap,
    out: &mut String,
) {
    match &el.kind {
        SlideElementKind::HeroTitle {
            title_lines,
            subtitle,
            kicker,
        } => render_hero_html(
            title_lines,
            subtitle.as_deref(),
            kicker.as_deref(),
            kit,
            out,
        ),
        SlideElementKind::Card {
            role,
            metric,
            title_lines,
            paragraphs,
            bullets,
            ..
        } => render_card_html(
            role,
            metric.as_deref(),
            title_lines,
            paragraphs,
            bullets,
            kit,
            out,
        ),
        SlideElementKind::TextSlot {
            paragraphs,
            bullets,
            ..
        } => render_text_slot_html(paragraphs, bullets, kit, out),
        SlideElementKind::Table { rows, .. } => render_table_slide_html(rows, kit, out),
        SlideElementKind::Figure { src, caption, .. } => {
            render_figure_slide_html(src, caption, kit, assets, out)
        }
    }
}

fn render_hero_html(
    title_lines: &[String],
    subtitle: Option<&str>,
    kicker: Option<&str>,
    kit: &KitSpec,
    out: &mut String,
) {
    let hf = heading_font(kit);
    out.push_str("<div class=\"hero-wrap\">");
    out.push_str(&format!(
        "<div class=\"pill\" style=\"background:{};width:36px;margin-bottom:4px;\"></div>",
        kit.palette.accent_hex
    ));
    if let Some(k) = kicker {
        out.push_str(&format!(
            "<p style=\"margin:0;font-family:{hf};color:{};font-weight:700;text-transform:uppercase;letter-spacing:0.08em;font-size:12px;\">{}</p>",
            kit.palette.accent_hex,
            esc(k)
        ));
    }
    if !title_lines.is_empty() {
        let t = title_lines
            .iter()
            .map(|s| esc(s))
            .collect::<Vec<_>>()
            .join("<br>");
        out.push_str(&format!(
            "<h1 style=\"margin:0;font-family:{hf};color:{};font-size:38px;font-weight:700;line-height:1.15;letter-spacing:-0.02em;\">{t}</h1>",
            kit.palette.ink_hex
        ));
    }
    if let Some(sub) = subtitle {
        out.push_str(&format!(
            "<p style=\"margin:4px 0 0 0;color:{};font-size:18px;line-height:1.45;max-width:740px;\">{}</p>",
            kit.palette.muted_hex,
            esc(sub)
        ));
    }
    out.push_str("</div>");
}

fn render_card_html(
    role: &str,
    metric: Option<&str>,
    title_lines: &[String],
    paragraphs: &[Vec<PlacedLine>],
    bullets: &[Vec<PlacedLine>],
    kit: &KitSpec,
    out: &mut String,
) {
    let hf = heading_font(kit);
    let (border, solid, txt) = kit
        .role(role)
        .map(|r| {
            (
                r.border_hex.as_str(),
                r.solid_hex.as_str(),
                r.text_hex.as_str(),
            )
        })
        .unwrap_or((
            kit.palette.rule_hex.as_str(),
            kit.palette.accent_hex.as_str(),
            kit.palette.ink_hex.as_str(),
        ));
    out.push_str(&format!(
        "<div class=\"card\" style=\"border:1px solid {border};\"><div class=\"pill\" style=\"background:{solid};\"></div>"
    ));
    if let Some(m) = metric {
        out.push_str(&format!(
            "<div style=\"font-family:{hf};color:{txt};font-size:38px;font-weight:700;line-height:1.08;letter-spacing:-0.03em;margin:0 0 8px 0;\">{}</div>",
            esc(m)
        ));
    }
    out.push_str(&format!(
        "<h3 style=\"margin:0 0 10px 0;font-family:{hf};color:{txt};font-size:16px;font-weight:700;\">{}</h3>",
        esc(&title_lines.join(" "))
    ));
    for p in paragraphs {
        out.push_str("<p style=\"margin:0 0 8px 0;font-size:14px;line-height:1.48;\">");
        render_deck_lines(p, kit, out);
        out.push_str("</p>");
    }
    if !bullets.is_empty() {
        out.push_str("<ul style=\"margin:0;padding-left:18px;font-size:14px;line-height:1.5;\">");
        for b in bullets {
            out.push_str("<li style=\"margin-bottom:4px;\">");
            render_deck_lines(b, kit, out);
            out.push_str("</li>");
        }
        out.push_str("</ul>");
    }
    out.push_str("</div>");
}

fn render_text_slot_html(
    paragraphs: &[Vec<PlacedLine>],
    bullets: &[Vec<PlacedLine>],
    kit: &KitSpec,
    out: &mut String,
) {
    out.push_str("<div>");
    for p in paragraphs {
        out.push_str("<p style=\"margin:0 0 10px 0;font-size:16px;line-height:1.5;\">");
        render_deck_lines(p, kit, out);
        out.push_str("</p>");
    }
    if !bullets.is_empty() {
        out.push_str("<ul style=\"margin:0;padding-left:20px;font-size:16px;line-height:1.52;\">");
        for b in bullets {
            out.push_str("<li style=\"margin-bottom:6px;\">");
            render_deck_lines(b, kit, out);
            out.push_str("</li>");
        }
        out.push_str("</ul>");
    }
    out.push_str("</div>");
}

fn render_table_slide_html(rows: &[PlacedRow], kit: &KitSpec, out: &mut String) {
    let hf = heading_font(kit);
    out.push_str(&format!(
        "<table style=\"width:100%;border-collapse:collapse;font-family:{hf};font-size:14px;\">"
    ));
    for r in rows {
        let bg = if r.is_header {
            kit.palette.surface_hex.as_str()
        } else {
            "transparent"
        };
        out.push_str("<tr>");
        let tag = if r.is_header { "th" } else { "td" };
        for c in &r.cells {
            let align = match c.align {
                TableAlign::Right => "right",
                TableAlign::Center => "center",
                TableAlign::Left => "left",
            };
            out.push_str(&format!(
                "<{tag} style=\"padding:8px 10px;background:{bg};border-bottom:1px solid {};text-align:{align};\">",
                kit.palette.rule_hex
            ));
            render_deck_lines(&c.lines, kit, out);
            out.push_str(&format!("</{tag}>"));
        }
        out.push_str("</tr>");
    }
    out.push_str("</table>");
}

fn render_figure_slide_html(
    src: &str,
    caption: &str,
    kit: &KitSpec,
    assets: &AssetMap,
    out: &mut String,
) {
    out.push_str("<figure style=\"margin:0;text-align:center;\">");
    if let Some(png) = assets.pngs.get(src) {
        let b64 = encode_base64(png);
        out.push_str(&format!(
            "<img src=\"data:image/png;base64,{b64}\" alt=\"{}\" style=\"max-width:100%;max-height:280px;height:auto;\">",
            esc(caption)
        ));
    }
    if !caption.is_empty() {
        out.push_str(&format!(
            "<figcaption style=\"font-size:12px;font-style:italic;color:{};margin-top:8px;\">{}</figcaption>",
            kit.palette.muted_hex,
            esc(caption)
        ));
    }
    out.push_str("</figure>");
}

fn render_deck_lines(lines: &[PlacedLine], kit: &KitSpec, out: &mut String) {
    let mf = mono_font(kit);
    let hf = heading_font(kit);
    for (li, line) in lines.iter().enumerate() {
        if li > 0 {
            out.push(' ');
        }
        for run in &line.runs {
            match run.style {
                RunStyle::Bold => out.push_str(&format!("<strong>{}</strong>", esc(&run.text))),
                RunStyle::Italic => out.push_str(&format!("<em>{}</em>", esc(&run.text))),
                RunStyle::Code | RunStyle::Math => {
                    let (bg, fg, border) = run
                        .role
                        .as_deref()
                        .and_then(|role| kit.role(role))
                        .map(|r| {
                            (
                                r.wash_hex.as_str(),
                                r.text_hex.as_str(),
                                r.border_hex.as_str(),
                            )
                        })
                        .unwrap_or((
                            kit.palette.surface_hex.as_str(),
                            kit.palette.ink_hex.as_str(),
                            kit.palette.rule_hex.as_str(),
                        ));
                    let wt = if run.role.is_some() {
                        "font-weight:600;"
                    } else {
                        ""
                    };
                    out.push_str(&format!(
                        "<code style=\"font-family:{mf};font-size:0.88em;{wt}background:{bg};color:{fg};border:1px solid {border};padding:1px 5px;border-radius:4px;\">{}</code>",
                        esc(&run.text)
                    ));
                }
                RunStyle::Badge => {
                    let role = run.role.as_deref().unwrap_or("slate");
                    let (wash, txt) = kit
                        .role(role)
                        .map(|r| (r.wash_hex.as_str(), r.text_hex.as_str()))
                        .unwrap_or((
                            kit.palette.surface_hex.as_str(),
                            kit.palette.ink_hex.as_str(),
                        ));
                    out.push_str(&format!(
                        "<span style=\"font-family:{hf};font-size:0.82em;font-weight:700;background:{wash};color:{txt};padding:1px 7px;border-radius:999px;\">{}</span>",
                        esc(&run.text)
                    ));
                }
                RunStyle::Link => out.push_str(&format!(
                    "<span style=\"color:{};text-decoration:underline;\">{}</span>",
                    kit.palette.accent_hex,
                    esc(&run.text)
                )),
                RunStyle::Regular => out.push_str(&esc(&run.text)),
            }
        }
    }
}
