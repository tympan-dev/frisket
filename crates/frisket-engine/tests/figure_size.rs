//! A figure is judged at the size it is placed at (`#52`): type under the least size of the medium
//! is an error that names the width the figure needs.

use frisket_engine::{check_deck_with_assets, check_source_with_assets};
use frisket_model::diag::Diagnostic;
use frisket_model::layout::AssetMap;

const FIGURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/tympan");

/// Some 1,100 units across, and five boxes in a row.
const WIDE: &str = "10-ferry-terminal.toml";
const SMALL: &str = "01-bakery-bread.toml";
/// Two boxes.
const SHORT: (&str, &str) = (
    "short.toml",
    "[figure]\nareas = \"a b\"\n[box.a]\nlabel = \"Quay\"\n[box.b]\nlabel = \"Ferry\"\n\
     [[edge]]\nfrom = \"a\"\nto = \"b\"\n",
);

fn assets() -> AssetMap {
    let mut assets = AssetMap::default();
    for name in [WIDE, SMALL] {
        let source = std::fs::read(format!("{FIGURES}/{name}")).expect("a figure");
        assets.tympan_sources.insert(name.to_owned(), source);
    }
    assets
        .tympan_sources
        .insert(SHORT.0.to_owned(), SHORT.1.as_bytes().to_vec());
    assets
}

fn document(page: &str, body: &str) -> Vec<Diagnostic> {
    let source =
        format!("+++\ntitle = \"Ferries\"\nkit = \"frisket\"\npage = \"{page}\"\n+++\n\n{body}\n");
    let (_, report) = check_source_with_assets(&source, &assets());
    report.diagnostics
}

fn deck(src: &str) -> Vec<Diagnostic> {
    let source = format!(
        "+++\ntitle = \"Ferries\"\nkit = \"frisket\"\nkind = \"deck\"\n+++\n\n\
         ::: slide one {{ template = figure, title = \"One\" }}\n::: figure {{ src = \"{src}\" }}\n:::\n"
    );
    let (_, report) = check_deck_with_assets(&source, &assets());
    report.diagnostics
}

fn too_small(diagnostics: &[Diagnostic]) -> Vec<&str> {
    diagnostics
        .iter()
        .filter(|d| d.code == "F006")
        .inspect(|d| assert!(d.span.is_some(), "a place"))
        .map(|d| d.message.as_str())
        .collect()
}

/// The width in points that a message asks for.
fn needed(message: &str) -> u32 {
    let after = message.split("at least ").nth(1).expect("a width");
    after
        .split(' ')
        .next()
        .expect("a number")
        .parse()
        .expect("a number")
}

#[test]
fn two_figures_side_by_side_on_a4_are_refused_with_the_width_each_needs() {
    let grid = format!(
        "::: figure-grid {{}}\n::: figure {{ src = \"{WIDE}\" }}\n::: figure {{ src = \"{WIDE}\" }}\n:::"
    );
    let report = document("a4", &grid);
    let found = too_small(&report);
    assert_eq!(found.len(), 2, "{report:#?}");
    assert!(found[0].contains("a document needs 6.0 pt"), "{}", found[0]);
    assert!((450..700).contains(&needed(found[0])), "{}", found[0]);
}

#[test]
fn the_width_named_is_the_width_that_passes() {
    let figure = format!("::: figure {{ src = \"{WIDE}\" }}");
    let refused = document("letter", &figure);
    let [message] = too_small(&refused)[..] else {
        panic!("{refused:#?}");
    };
    // The wide page gives a figure 840 pt.
    assert!((469..=840).contains(&needed(message)), "{message}");
    assert_eq!(too_small(&document("wide", &figure)), Vec::<&str>::new());
}

#[test]
fn a_figure_that_can_be_read_passes() {
    let figure = format!("::: figure {{ src = \"{SMALL}\" }}");
    let report = document("letter", &figure);
    assert!(report.is_empty(), "{report:#?}");
}

#[test]
fn a_slide_asks_for_larger_type_than_a_page() {
    let report = deck(WIDE);
    let [message] = too_small(&report)[..] else {
        panic!("{report:#?}");
    };
    assert!(message.contains("a slide needs 10.5 pt"), "{message}");
    let fits = deck(SHORT.0);
    assert!(fits.is_empty(), "{fits:#?}");
}

#[test]
fn the_author_does_not_state_the_size_of_a_figure() {
    let figure = format!("::: figure {{ src = \"{SMALL}\", scene_width = 600 }}");
    let report = document("letter", &figure);
    assert!(report.iter().any(|d| d.code == "S015"), "{report:#?}");
}
