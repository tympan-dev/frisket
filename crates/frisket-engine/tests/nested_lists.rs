//! A second-level list item nests in PDF, HTML, DOCX and PPTX (`#49`).

#[path = "common/pdf.rs"]
mod pdf;
#[path = "common/zip.rs"]
mod zip;

use frisket_engine::{
    format_source, render_deck_html_with_assets, render_deck_pdf_with_assets,
    render_deck_pptx_with_assets, render_source_docx_with_assets, render_source_html,
    render_source_pdf_with_assets,
};
use frisket_model::layout::AssetMap;

const DOCUMENT: &str = include_str!("fixtures/nested-list.md");
const DECK: &str = include_str!("fixtures/nested-list-deck.md");

/// Where the line that begins with `words` starts, in points from the left.
fn left_of(draws: &[pdf::Draw], words: &str) -> f64 {
    draws
        .iter()
        .find(|d| d.text.starts_with(words))
        .unwrap_or_else(|| panic!("`{words}` is not drawn"))
        .x
}

fn assert_pdf_nests(draws: &[pdf::Draw]) {
    let outer = left_of(draws, "Staff arrive");
    let inner = left_of(draws, "The first tram");
    let innermost = left_of(draws, "The depot gate");
    assert!(inner > outer + 10.0, "{inner} is not inside {outer}");
    assert!(
        innermost > inner + 10.0,
        "{innermost} is not inside {inner}"
    );
    assert!(draws.iter().all(|d| !d.text.starts_with('-')));
    assert!(
        draws
            .iter()
            .all(|d| d.x >= 0.0 && d.width >= 0.0 && d.x + d.width < 720.0)
    );
}

#[test]
fn a_pdf_page_and_slide_indent_each_level() {
    let assets = AssetMap::default();
    let (page, report) = render_source_pdf_with_assets(DOCUMENT, &assets);
    assert!(report.ok, "{:#?}", report.diagnostics);
    let draws = pdf::draws(&page.expect("PDF"));
    assert_pdf_nests(&draws);
    // A continuation line is part of its item, and each numbered list starts at 1.
    assert!(
        draws
            .iter()
            .any(|d| d.text.contains("earlier than the baker"))
    );
    let numbers: Vec<&str> = draws
        .iter()
        .filter(|d| d.text.len() == 2 && d.text.ends_with('.'))
        .map(|d| d.text.as_str())
        .collect();
    assert_eq!(numbers, ["1.", "2.", "1.", "2.", "1."]);

    let (slide, report) = render_deck_pdf_with_assets(DECK, &assets);
    assert!(report.ok, "{:#?}", report.diagnostics);
    assert_pdf_nests(&pdf::draws(&slide.expect("deck PDF")));
}

#[test]
fn html_puts_each_nested_list_inside_its_item() {
    let (html, _) = render_source_html(DOCUMENT);
    let (deck, _) = render_deck_html_with_assets(DECK, &AssetMap::default());
    for html in [html.expect("HTML"), deck.expect("deck HTML")] {
        let outer = html.find("Staff arrive").expect("outer item");
        let inner = html.find("The first tram").expect("inner item");
        let innermost = html.find("The depot gate").expect("innermost item");
        let between = &html[outer..inner];
        assert!(
            between.contains("<ul") && !between.contains("</li>"),
            "{between}"
        );
        let between = &html[inner..innermost];
        assert!(
            between.contains("<ol") && !between.contains("</li>"),
            "{between}"
        );
        assert!(!html.contains("- The first tram"));
    }
}

#[test]
fn docx_states_each_level_and_restarts_each_numbered_list() {
    let (docx, _) = render_source_docx_with_assets(DOCUMENT, &AssetMap::default());
    let docx = docx.expect("DOCX");
    let body = zip::zip_entry(&docx, "word/document.xml");
    let levels: Vec<(char, char)> = body
        .split("<w:ilvl w:val=\"")
        .skip(1)
        .map(|at| {
            let num = at.split("<w:numId w:val=\"").nth(1).expect("numbering");
            (
                at.chars().next().expect("level"),
                num.chars().next().expect("number"),
            )
        })
        .collect();
    let levels: String = levels.iter().map(|(l, n)| format!("{l}{n} ")).collect();
    assert_eq!(levels, "01 11 22 22 01 03 11 03 14 ");
    let numbering = zip::zip_entry(&docx, "word/numbering.xml");
    for id in 2..=4 {
        assert!(numbering.contains(&format!("<w:num w:numId=\"{id}\">")));
    }
}

#[test]
fn pptx_states_each_level() {
    let (pptx, report) = render_deck_pptx_with_assets(DECK, &AssetMap::default());
    assert!(report.ok, "{:#?}", report.diagnostics);
    let slide = zip::zip_entry(&pptx.expect("PPTX"), "ppt/slides/slide1.xml");
    for (level, words) in [
        (0, "Staff arrive"),
        (1, "The first tram"),
        (2, "The depot gate"),
    ] {
        let before = &slide[..slide.find(words).expect("item")];
        let paragraph = &before[before.rfind("<a:p>").expect("paragraph")..];
        assert!(
            paragraph.contains(&format!("lvl=\"{level}\"")),
            "{paragraph}"
        );
    }
}

#[test]
fn fmt_keeps_the_nesting() {
    let (once, _) = format_source(DOCUMENT);
    let once = once.expect("formatted");
    assert!(
        once.contains("\n  - The first tram is at ten past four\n"),
        "{once}"
    );
    assert!(once.contains("\n    2. The side door\n"), "{once}");
    let (twice, _) = format_source(&once);
    assert_eq!(twice.as_deref(), Some(once.as_str()));
}
