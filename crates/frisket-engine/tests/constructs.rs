//! Footnotes, section references, displayed formulas, named tables and citations are set as what
//! they are, or refused at their place (`#50`).

mod common;

use common::{assets, deck, doc, outcome};
use frisket_engine::{check_source, render_source_docx_with_assets, render_source_html};
use frisket_model::diag::Report;
use frisket_model::layout::{AssetMap, PlacedDoc, PlacedKind};

fn words(placed: &PlacedDoc) -> String {
    let mut out = String::new();
    for block in &placed.blocks {
        match &block.kind {
            PlacedKind::Heading { number, text, .. } => {
                out.push_str(&format!("{number} {text}\n"));
            }
            PlacedKind::Paragraph { lines } => {
                for line in lines {
                    out.push_str(&line.text);
                    out.push(' ');
                }
                out.push('\n');
            }
            PlacedKind::Callout { title, .. } => out.push_str(&format!("{title}\n")),
            PlacedKind::List { items, .. } => {
                for line in items.iter().flat_map(|item| &item.lines) {
                    out.push_str(&line.text);
                    out.push('\n');
                }
            }
            _ => {}
        }
    }
    out.replace('\u{00A0}', " ")
}

fn set(src: &str) -> String {
    let (placed, report) = check_source(src);
    words(&placed.unwrap_or_else(|| panic!("{:#?}", report.diagnostics)))
}

fn refused(report: &Report, code: &str, src: &str, at: &str) {
    let lo = u32::try_from(src.find(at).expect("written")).expect("short");
    assert!(
        report
            .diagnostics
            .iter()
            .any(|d| d.code == code && d.span.is_some_and(|s| s.lo == lo)),
        "{src:?} must give {code} at `{at}`: {:#?}",
        report.diagnostics
    );
}

#[test]
fn a_footnote_is_refused_at_the_mark_and_at_the_note() {
    let src = doc("Kettles hum[^one] at dawn.\n\n[^one]: Mostly copper ones.\n");
    let (_, report) = check_source(&src);
    refused(&report, "S017", &src, "[^one] at");
    refused(&report, "S017", &src, "[^one]:");
}

#[test]
fn a_section_reference_reads_as_a_number_or_as_the_title() {
    let body = "# Brewing {#brew}\n\n## Water {#water}\n\nSee @sec:water.\n";
    assert!(set(&doc(body)).contains("See Water."));
    let numbered = doc(body).replace("kit = ", "numbering = true\nkit = ");
    assert!(set(&numbered).contains("See Section 1.1."));
}

#[test]
fn theorems_and_tables_carry_the_number_that_refers_to_them() {
    let text = set(&doc(
        "::: theorem t { title = \"Cooling\" }\nHeat flows.\n:::\n\n::: lemma l\nSlowly.\n:::\n\n::: table pots { caption = \"Pots\" }\n\n| Pot | Litres |\n| --- | ---: |\n| Small | 1 |\n\n:::\n\nSee @thm:t, @thm:l and @tbl:pots.\n",
    ));
    assert!(text.contains("Theorem 1 (Cooling)"), "{text}");
    assert!(text.contains("Lemma 2"), "{text}");
    assert!(text.contains("Table 1: Pots"), "{text}");
    assert!(
        text.contains("See Theorem 1, Lemma 2 and Table 1."),
        "{text}"
    );
}

#[test]
fn an_id_a_pipe_table_cannot_take_and_cells_it_cannot_hold_are_refused() {
    let src = doc("| A |\n| --- |\n| x |\n{#pots}\n");
    refused(&check_source(&src).1, "S017", &src, "{#pots}");
    let src = doc("| A |\n| --- |\n| x | lost |\n");
    refused(&check_source(&src).1, "S017", &src, "| x | lost");
    let src = doc("::: table t\nNot a table.\n:::\n");
    refused(&check_source(&src).1, "S017", &src, "::: table");
}

#[test]
fn citations_are_listed_under_references() {
    let src = "+++\nnumbering = true\n\n[cite]\nurn = \"On Urns, 1901.\"\n+++\n\n# Urns\n\nAs shown @cite:urn.\n";
    let text = set(src);
    assert!(text.contains("As shown [1]."), "{text}");
    assert!(text.contains(" References"), "no number: {text}");
    assert!(text.contains("On Urns, 1901."), "{text}");
}

#[test]
fn a_reference_on_a_slide_is_refused() {
    let src = deck("::: slide s { template = split, title = \"T\" }\nSee @sec:x now.\n:::\n");
    refused(&outcome(&src, &assets()).1, "R005", &src, "@sec:x");
}

#[test]
fn a_displayed_formula_is_typeset() {
    let src = doc("# Area {#area}\n\n$$ {#square}\nA = \\frac{1}{2} b h\n$$\n\nBy @eq:square.\n");
    let (placed, report) = check_source(&src);
    let placed = placed.unwrap_or_else(|| panic!("{:#?}", report.diagnostics));
    let formula = placed
        .blocks
        .iter()
        .find_map(|b| match &b.kind {
            PlacedKind::Figure { src, img_rect, .. } => Some((src.clone(), *img_rect)),
            _ => None,
        })
        .expect("the formula is a drawing");
    assert!(formula.0.starts_with("formula (1): "));
    // A fraction stands taller than a line of text.
    assert!(formula.1.y1 - formula.1.y0 > frisket_kernel::pt_to_sub(18));
    assert!(words(&placed).contains("By Eq. (1)."));
    let html = render_source_html(&src).0.expect("html");
    assert!(html.contains("data:image/png;base64,"));
    let (docx, _) = render_source_docx_with_assets(&src, &AssetMap::default());
    let docx = docx.expect("docx");
    assert!(
        docx.windows(11).any(|w| w == b"word/media/"),
        "the formula is in the package"
    );
}

#[test]
fn a_formula_that_cannot_be_set_is_refused_with_its_place() {
    for body in ["\\begin{matrix} a \\end{matrix} \\nosuch", "a $ b", ""] {
        let src = doc(&format!("Words.\n\n$$\n{body}\n$$\n"));
        refused(&check_source(&src).1, "F004", &src, "$$");
    }
    let long = "a + ".repeat(60);
    let src = doc(&format!("$$\n{long}b\n$$\n"));
    refused(&check_source(&src).1, "L014", &src, "$$");
}

/// `#55`: a checklist and a definition list are answered with what to write instead.
#[test]
fn a_checklist_and_a_definition_list_are_refused() {
    for (body, at) in [("- [ ] Bail the boat\n", "[ ]"), ("- [x] Bail\n", "[x]")] {
        let src = doc(body);
        refused(&check_source(&src).1, "S017", &src, at);
    }
    let src = doc("Scupper\n: a drain in the deck\n");
    refused(&check_source(&src).1, "S017", &src, ": a drain");
}

/// An attribute's words are set like the text: `~` is not printed.
#[test]
fn a_tilde_in_a_title_is_a_space() {
    let text = set(&doc("::: callout { title = \"In 5~min\" }\nSoon.\n:::\n"));
    assert!(text.contains("In 5 min"), "{text}");
}
