//! A figure in a PDF is Tympan's picture of it (`#63`): for every gallery figure, and for figures
//! with dashes, dots and a chart, each mark of Tympan's SVG is on the page with the same points,
//! colours, width and dashes, every glyph stands where the SVG puts it, and the words are text.

use frisket_engine::render_source_pdf_with_assets;
use frisket_model::layout::AssetMap;
use tympan_engine::{Options, Want, run_drawing};
use tympan_model::chart::NoData;

#[path = "common/figure.rs"]
mod figure;

const FIGURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/tympan");

fn sources() -> Vec<(String, Vec<u8>)> {
    let mut out: Vec<_> = std::fs::read_dir(FIGURES)
        .expect("the figures")
        .map(|entry| {
            let path = entry.expect("an entry").path();
            let name = path.file_name().expect("a name").to_string_lossy();
            (name.into_owned(), std::fs::read(&path).expect("a figure"))
        })
        .collect();
    out.sort();
    out
}

fn on_the_page(name: &str, source: &[u8]) -> Vec<u8> {
    let document = format!(
        "+++\ntitle = \"Figure\"\nkit = \"frisket\"\npage = \"wide\"\n+++\n\n::: figure f {{ src = \"{name}\" }}\n"
    );
    let mut assets = AssetMap::default();
    assets
        .tympan_sources
        .insert(name.to_owned(), source.to_vec());
    let (pdf, report) = render_source_pdf_with_assets(&document, &assets);
    assert!(report.ok, "{name}: {:#?}", report.diagnostics);
    pdf.expect("a PDF")
}

fn picture(name: &str, source: &[u8]) -> String {
    let options = Options {
        theme: "light",
        want: Want::Svg,
        geometry: false,
    };
    let (outcome, _) = run_drawing(name, source, None, &NoData, &options);
    String::from_utf8(outcome.artifact.expect("Tympan's picture")).expect("UTF-8")
}

#[test]
fn every_mark_of_tympans_picture_is_on_the_page() {
    let sources = sources();
    assert!(sources.len() >= 13, "the gallery and the two line figures");
    for (name, source) in sources {
        let expected = figure::of_svg(&picture(&name, &source));
        let drawn = figure::of_pdf(&on_the_page(&name, &source));
        assert!(!expected.shapes.is_empty(), "{name}: nothing to compare");
        assert_eq!(
            expected.shapes.len(),
            drawn.shapes.len(),
            "{name}: the number of shapes"
        );
        for (index, (want, got)) in expected.shapes.iter().zip(&drawn.shapes).enumerate() {
            figure::same_shape(want, got, &format!("{name}, shape {index}"));
        }
        figure::same_glyphs(&expected.glyphs, &drawn.glyphs, &name);
    }
}

fn figure_on_the_page(name: &str) -> figure::Figure {
    let source = std::fs::read(format!("{FIGURES}/{name}")).expect("a figure");
    figure::of_pdf(&on_the_page(name, &source))
}

/// What a failure of the comparison above would lose, said of the page itself.
#[test]
fn dashes_round_bends_and_the_crossing_gap_reach_the_page() {
    let lines = figure_on_the_page("lines-and-borders.toml");
    let dashed = lines.shapes.iter().filter(|s| s.pieces > 1).count();
    assert!(dashed >= 4, "two dashed or dotted edges and two borders");

    let ferry = figure_on_the_page("10-ferry-terminal.toml");
    assert!(ferry.curved_strokes > 8, "the bends of its edges are round");
    let gapped = ferry
        .shapes
        .iter()
        .filter(|s| s.stroke.is_some() && s.fill.is_none() && s.pieces > 1)
        .count();
    assert!(gapped > 0, "an edge is parted where another crosses it");
}

#[test]
fn the_words_of_a_figure_are_text() {
    let text = figure_on_the_page("10-ferry-terminal.toml").text;
    for words in [
        "A morning at the ferry terminal",
        "Departures board",
        "vehicle sizes",
        "Ship\u{2019}s log",
    ] {
        assert!(text.contains(words), "`{words}` is not in {text:?}");
    }
}
