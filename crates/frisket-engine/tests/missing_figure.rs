//! A figure whose file is missing is an error at its place, never an empty box (`#73`).

mod common;

use common::{assets, deck, doc, outcome};
use frisket_model::layout::AssetMap;

/// The one `F005` of `source`, which must point at the line that names the file.
fn refused(source: &str, assets: &AssetMap) -> String {
    let (_, report) = outcome(source, assets);
    assert!(!report.ok, "passed: {source}");
    let found: Vec<_> = report
        .diagnostics
        .iter()
        .filter(|d| d.code == "F005")
        .collect();
    assert_eq!(found.len(), 1, "{:#?}", report.diagnostics);
    let place = found[0].span.expect("a place");
    let line = source[place.lo as usize..].lines().next().unwrap_or("");
    assert!(line.contains("::: figure"), "placed at {line:?}");
    found[0].message.clone()
}

#[test]
fn a_missing_file_is_refused_at_its_place() {
    let cases = [
        doc("Words.\n\n::: figure { src = \"gone.toml\" }\n"),
        doc("::: figure { src = \"gone.png\" }\n"),
        doc(
            "::: figure-grid {}\n::: figure { src = \"a.png\" }\n::: figure { src = \"gone.png\" }\n:::\n",
        ),
        deck(
            "::: slide one { template = figure, title = \"One\" }\n::: figure { src = \"gone.toml\" }\n:::\n",
        ),
    ];
    for source in cases {
        assert!(refused(&source, &assets()).contains("gone."), "{source}");
    }
}

#[test]
fn a_figure_that_names_no_file_or_a_broken_one_is_refused() {
    let no_src = doc("::: figure { caption = \"Nothing\" }\n");
    assert!(refused(&no_src, &assets()).contains("needs `src`"));

    let mut broken = assets();
    broken.pngs.insert("torn.png".to_owned(), b"torn".to_vec());
    let torn = doc("::: figure { src = \"torn.png\" }\n");
    assert!(refused(&torn, &broken).contains("not a PNG"));
}
