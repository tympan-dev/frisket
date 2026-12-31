//! The width a line is measured at is the width that is drawn (`#62`): the glyph advances in the PDF
//! add up to every run's measured width, for every inline kind and every place prose is set.

#[path = "common/pdf.rs"]
mod pdf;

use frisket_engine::{
    check_deck_with_assets, check_source_with_assets, render_deck_pdf_with_assets,
    render_source_pdf_with_assets,
};
use frisket_model::deck::SlideElementKind;
use frisket_model::layout::{AssetMap, PlacedKind, PlacedLine, PlacedRow, RunStyle};
use pdf::{Draw, draws};

const KINDS: &str = "Plain words of text, **strong words of text**, *stressed words of text*, \
`code words of text`, $E = m c^2 + \\frac{a}{b}$, a [linked run of words](https://example.invalid), \
tied~words~here, [New badge]{ badge = jade }, [a queue name]{ service = iris }, see @sec:start and \
@cite:ref and the note[^one] at the end of it.";

fn document(kit: &str) -> String {
    format!(
        "+++\ntitle = \"Widths\"\nkit = \"{kit}\"\n[cite]\nref = \"A source\"\n+++\n\n\
         # Start {{#start}}\n\n{KINDS}\n\n- {KINDS}\n\n\
         ::: callout {{ role = \"note\", title = \"Note\" }}\n{KINDS}\n:::\n\n\
         | Head $a + b + c$ cell | Second **head** cell | Third *head* cell |\n|---|---|---|\n\
         | The **strong part** of it | $x = y + z + w$ | a *plain remark* on the [dock](https://example.invalid) end |\n\
         | `some code here` | [Late]{{ badge = red }} by $n$ days | tied~words and more words |\n"
    )
}

/// Padding a chip or badge has at each side of its glyphs, in points.
fn padding(style: RunStyle) -> f64 {
    match style {
        RunStyle::Code => 3.0,
        RunStyle::Badge => 5.5,
        _ => 0.0,
    }
}

/// Follow `line`'s runs through `draws` from `next` on, and hold each to its measured width.
fn assert_line(line: &PlacedLine, draws: &[Draw], next: &mut usize) {
    let shown = |t: &str| t.replace('\u{00A0}', " ");
    let first = &line.runs[0].text;
    let at = draws[*next..]
        .iter()
        .position(|d| shown(&d.text) == shown(first))
        .unwrap_or_else(|| panic!("`{first}` of `{}` is not drawn", line.text));
    let start = *next + at;
    let mut x = draws[start].x - padding(line.runs[0].style);
    let mut total = 0;
    for (run, draw) in line.runs.iter().zip(&draws[start..]) {
        let pad = padding(run.style);
        let measured = f64::from(run.width_sub) / f64::from(frisket_kernel::SUB_PER_PT);
        assert_eq!(shown(&draw.text), shown(&run.text), "in `{}`", line.text);
        assert!(
            (draw.x - (x + pad)).abs() < 0.05 && (draw.width - (measured - 2.0 * pad)).abs() < 0.05,
            "`{}` ({:?}) in `{}`: measured {measured:.2} pt from {x:.2}, drawn {:.2} pt from {:.2}",
            run.text,
            run.style,
            line.text,
            draw.width,
            draw.x,
        );
        x += measured;
        total += run.width_sub;
    }
    assert_eq!(total, line.width_sub, "runs of `{}`", line.text);
    *next = start + line.runs.len();
}

fn cell_lines(rows: &[PlacedRow]) -> impl Iterator<Item = &PlacedLine> {
    rows.iter().flat_map(|r| &r.cells).flat_map(|c| &c.lines)
}

#[test]
fn every_inline_kind_is_drawn_at_its_measured_width() {
    // `editorial` sets prose and table cells in different families.
    for kit in ["frisket", "editorial", "executive"] {
        let src = document(kit);
        let assets = AssetMap::default();
        let (placed, report) = check_source_with_assets(&src, &assets);
        assert!(report.ok, "{kit}: {:#?}", report.diagnostics);
        let (pdf, _) = render_source_pdf_with_assets(&src, &assets);
        let draws = draws(&pdf.expect("PDF"));
        let mut next = 0;
        let mut checked = 0;
        for block in &placed.expect("placed").blocks {
            let lines: Vec<&PlacedLine> = match &block.kind {
                PlacedKind::Paragraph { lines } => lines.iter().collect(),
                PlacedKind::List { items, .. } => items.iter().flat_map(|i| &i.lines).collect(),
                PlacedKind::Callout { paragraphs, .. } => paragraphs.iter().flatten().collect(),
                PlacedKind::Table { rows, .. } => cell_lines(rows).collect(),
                _ => Vec::new(),
            };
            for line in lines {
                assert_line(line, &draws, &mut next);
                checked += 1;
            }
        }
        assert!(checked >= 12, "{kit}: only {checked} lines checked");
    }
}

#[test]
fn slide_text_is_drawn_at_its_measured_width() {
    let src = format!(
        "+++\ntitle = \"Widths\"\nkit = \"frisket\"\nkind = \"deck\"\n+++\n\n\
         ::: slide {{ template = \"split\" }}\n# One slide\n::: slot\n- {}\n:::\n::: slot\n\
         A **strong part** and $x = y + z + w$ with `code here`.\n:::\n:::\n",
        "A *stressed part*, $a + b + c$ and `code` in a bullet."
    );
    let assets = AssetMap::default();
    let (deck, report) = check_deck_with_assets(&src, &assets);
    assert!(report.ok, "{:#?}", report.diagnostics);
    let (pdf, _) = render_deck_pdf_with_assets(&src, &assets);
    let draws = draws(&pdf.expect("PDF"));
    let mut next = 0;
    let mut checked = 0;
    for element in deck.expect("deck").slides.iter().flat_map(|s| &s.elements) {
        if let SlideElementKind::TextSlot {
            paragraphs,
            bullets,
            ..
        } = &element.kind
        {
            for line in paragraphs
                .iter()
                .flatten()
                .chain(bullets.iter().flat_map(|i| &i.lines))
            {
                assert_line(line, &draws, &mut next);
                checked += 1;
            }
        }
    }
    assert!(checked >= 2, "only {checked} lines checked");
}
