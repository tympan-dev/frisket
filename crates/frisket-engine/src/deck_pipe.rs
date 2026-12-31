//! Pure 16:9 slide deck pipeline (`#26`, `#27`, `#28`): parse -> deck kit -> layout_deck -> PDF / PPTX / HTML.

use frisket_export_html::render_deck_html;
use frisket_export_pdf::render_deck_pdf;
use frisket_export_pptx::render_pptx;
use frisket_kit::resolve_deck_kit;
use frisket_layout::layout_deck;
use frisket_model::deck::PlacedDeck;
use frisket_model::diag::{Diagnostic, Report, Severity};
use frisket_model::layout::AssetMap;
use frisket_source::{check_semantics, parse_document};

use crate::place::place_findings;
use crate::web_fonts::with_fonts;
use crate::{check_doc_roles, layout_fonts_for, pdf_fonts_for, tympan_bridge};

/// Check a `kind = "deck"` Frisket Mark document end-to-end with assets.
#[tauten::pure]
#[must_use]
pub fn check_deck_with_assets(src: &str, assets: &AssetMap) -> (Option<PlacedDeck>, Report) {
    let (deck, report, _) = evaluate_deck(src, assets);
    (deck, report)
}

/// Render a `kind = "deck"` source to deterministic native 16:9 vector PDF bytes.
#[tauten::pure]
#[must_use]
pub fn render_deck_pdf_with_assets(src: &str, assets: &AssetMap) -> (Option<Vec<u8>>, Report) {
    let (deck, report, compiled) = evaluate_deck(src, assets);
    let pdf = deck.as_ref().map(|d| {
        render_deck_pdf(
            d,
            pdf_fonts_for(&d.kit),
            &compiled.assets,
            &compiled.vectors,
        )
    });
    (pdf, report)
}

/// Render a `kind = "deck"` source to deterministic pure-Rust `.pptx` bytes (`sub / 4` EMUs).
#[tauten::pure]
#[must_use]
pub fn render_deck_pptx_with_assets(src: &str, assets: &AssetMap) -> (Option<Vec<u8>>, Report) {
    let (deck, report, compiled) = evaluate_deck(src, assets);
    let pptx = deck.as_ref().map(|d| render_pptx(d, &compiled.assets));
    (pptx, report)
}

/// Render a `kind = "deck"` source to responsive 16:9 HTML slide preview with speaker notes.
#[tauten::pure]
#[must_use]
pub fn render_deck_html_with_assets(src: &str, assets: &AssetMap) -> (Option<String>, Report) {
    let (deck, report, compiled) = evaluate_deck(src, assets);
    let html = deck
        .as_ref()
        .map(|d| with_fonts(&render_deck_html(d, &compiled.assets), &d.kit));
    (html, report)
}

/// Return true if `src` declares `kind = "deck"` in its frontmatter.
#[must_use]
pub fn is_deck_source(src: &str) -> bool {
    let (Some(doc), _) = parse_document(src) else {
        return false;
    };
    doc.frontmatter.kind.as_deref() == Some("deck")
}

fn evaluate_deck(
    src: &str,
    assets: &AssetMap,
) -> (Option<PlacedDeck>, Report, tympan_bridge::CompiledTympan) {
    let (doc_opt, mut diags) = parse_document(src);
    let theme_str = doc_opt
        .as_ref()
        .and_then(|d| d.frontmatter.theme.as_deref())
        .unwrap_or("light");
    let compiled = tympan_bridge::compile_tympan_assets(assets, theme_str);

    let Some(doc) = doc_opt else {
        place_findings(src, &mut diags);
        return (
            None,
            Report::new("frisket".to_owned(), 0, Vec::new(), diags),
            compiled,
        );
    };

    if doc.frontmatter.kind.as_deref() != Some("deck") {
        diags.push(Diagnostic {
            code: "S012".to_owned(),
            severity: Severity::Error,
            message: "expected `kind = \"deck\"` in frontmatter for slide deck export".to_owned(),
            span: None,
            fixes: Vec::new(),
        });
    }

    diags.extend(check_semantics(&doc));
    diags.extend(compiled.diagnostics.iter().cloned());

    let (kit, theme, slide_size, kit_diags) = resolve_deck_kit(
        &doc.frontmatter.kit,
        doc.frontmatter.theme.as_deref(),
        doc.frontmatter.slide_size.as_deref(),
    );
    diags.extend(kit_diags);
    check_doc_roles(src, &doc, &kit, &mut diags);

    let (placed, reading, layout_diags) = layout_deck(
        &doc,
        &kit,
        theme,
        slide_size,
        layout_fonts_for(&kit),
        &compiled.assets,
    );
    diags.extend(layout_diags);

    let pages = placed.slides.len() as u32;
    place_findings(src, &mut diags);
    let report = Report::new(kit.name.clone(), pages, reading, diags);
    let out = if report.ok { Some(placed) } else { None };
    (out, report, compiled)
}
