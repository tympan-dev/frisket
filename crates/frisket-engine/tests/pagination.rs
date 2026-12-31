//! A paragraph at a page's end is split as the widow and orphan rule allows (`#48`).

#[path = "common/zip.rs"]
mod zip;

use frisket_engine::{check_source, render_source_docx_with_assets, render_source_html};
use frisket_model::layout::{AssetMap, PlacedKind};

/// One paragraph of several lines.
const PAGE_END: &str = include_str!("fixtures/page-end.md");

/// The fixture with `filler` one-line paragraphs before its paragraph, so that it starts lower.
fn after_filler(filler: usize) -> String {
    let (head, paragraph) = PAGE_END.split_once("\n\nThe harbour").expect("fixture");
    let filler = "A short line.\n\n".repeat(filler);
    format!("{head}\n\n{filler}The harbour{paragraph}")
}

/// `(page, lines)` of each piece of the fixture's paragraph.
fn pieces(filler: usize) -> Vec<(u32, usize)> {
    let (placed, report) = check_source(&after_filler(filler));
    assert!(report.ok, "{filler}: {:#?}", report.diagnostics);
    let blocks = placed.expect("placed").blocks;
    let first = blocks
        .iter()
        .position(|b| {
            matches!(&b.kind, PlacedKind::Paragraph { lines } if lines[0].text.starts_with("The harbour"))
        })
        .expect("the paragraph");
    blocks[first..]
        .iter()
        .map(|b| match &b.kind {
            PlacedKind::Paragraph { lines } => (b.page, lines.len()),
            other => panic!("unexpected {other:?}"),
        })
        .collect()
}

#[test]
fn a_paragraph_at_a_page_end_is_split_with_two_lines_or_more_on_each_side() {
    let whole = pieces(0);
    let [(1, total)] = whole[..] else {
        panic!("{whole:?}");
    };
    assert!(total >= 4, "the fixture's paragraph has {total} lines");

    let (mut split, mut moved_whole, mut two_carried) = (0, 0, 0);
    // Every height the paragraph can start at around the first page's end.
    for filler in 1..60 {
        match pieces(filler)[..] {
            [(1, lines)] => assert_eq!(lines, total),
            [(2, lines)] => {
                assert_eq!(lines, total);
                moved_whole += 1;
            }
            // Past the first page's end.
            [(2.., _), ..] => break,
            [(1, first), (2, rest)] => {
                assert_eq!(first + rest, total, "{filler}");
                assert!(first >= 2 && rest >= 2, "{filler}: {first} + {rest}");
                split += 1;
                two_carried += usize::from(rest == 2);
            }
            ref other => panic!("{filler}: {other:?}"),
        }
    }
    assert!(split > 0, "the paragraph was never split");
    assert!(moved_whole > 0, "a single line was never refused");
    assert!(
        two_carried > 0,
        "lines were never carried over for the widow"
    );
}

#[test]
fn a_split_paragraph_is_one_paragraph_in_outputs_that_reflow() {
    let filler = (1..60).find(|&n| pieces(n).len() == 2).expect("a split");
    let src = after_filler(filler);
    let (html, _) = render_source_html(&src);
    let html = html.expect("HTML");
    let (docx, _) = render_source_docx_with_assets(&src, &AssetMap::default());
    let docx = zip::zip_entry(&docx.expect("DOCX"), "word/document.xml");
    for (out, end_of_paragraph) in [(html, "</p>"), (docx, "</w:p>")] {
        let start = out.find("The harbour").expect("start of the paragraph");
        let end = out[start..].find("what was found").expect("its end");
        assert!(
            !out[start..start + end].contains(end_of_paragraph),
            "cut in two"
        );
    }
}

#[test]
fn a_paragraph_longer_than_a_page_runs_over_pages() {
    let src = format!(
        "+++\ntitle = \"Long\"\nkit = \"frisket\"\n+++\n\n{}\n",
        "A clerk writes each boat into the ledger when it ties up. ".repeat(400)
    );
    let (placed, report) = check_source(&src);
    assert!(report.ok, "{:#?}", report.diagnostics);
    assert!(placed.expect("placed").page_count >= 3);
}

/// Words that make a condition into a constant.
const CONSTANT: [&str; 2] = [concat!("|| ", "true"), concat!("&& ", "false")];

fn sources(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("directory") {
        let path = entry.expect("entry").path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// A heading goes to the next page with a block that is too tall to stay under it.
#[test]
fn a_heading_leaves_the_page_with_what_it_introduces() {
    let row = "| One | Two |\n";
    let table = format!("| A | B |\n|---|---|\n{}", row.repeat(12));
    for filler in 10..45 {
        let body = "A short line.\n\n".repeat(filler);
        let src = format!(
            "+++\ntitle = \"Carry\"\nkit = \"frisket\"\n+++\n\n{body}# Figures\n\n{table}"
        );
        let (placed, report) = check_source(&src);
        assert!(report.ok, "{filler}: {:#?}", report.diagnostics);
        let blocks = placed.expect("placed").blocks;
        let at = blocks
            .iter()
            .position(|b| matches!(b.kind, PlacedKind::Heading { .. }))
            .expect("the heading");
        assert_eq!(blocks[at].page, blocks[at + 1].page, "{filler}");
    }
}

#[test]
fn no_predicate_is_overridden_by_a_constant() {
    let mut files = Vec::new();
    sources(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(".."),
        &mut files,
    );
    assert!(files.len() > 50);
    for file in files {
        let text = std::fs::read_to_string(&file).expect("source");
        for words in CONSTANT {
            assert!(!text.contains(words), "`{words}` in {}", file.display());
        }
    }
}
