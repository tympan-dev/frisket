//! A chart that reads a data file is drawn from it, or refused with its place (`#81`).

mod common;

use common::{assets, deck, doc, outcome};
use frisket_engine::{
    missing_figure_data, render_source_html_with_assets, render_source_pdf_with_assets,
};
use frisket_model::layout::AssetMap;

const CHART: &str = "\
[figure]
title = \"Water in the well\"
[chart.level]
data = \"well.csv\"
x = \"day\"
series = [{ column = \"metres\", label = \"Level\" }]
";

fn page() -> String {
    doc("::: figure well { src = \"figures/well.toml\", caption = \"The well\" }\n")
}

fn with_chart() -> AssetMap {
    let mut all = assets();
    all.tympan_sources
        .insert("figures/well.toml".to_owned(), CHART.as_bytes().to_vec());
    all
}

#[test]
fn the_file_is_looked_for_beside_the_figure_and_drawn() {
    let mut all = with_chart();
    let wanted: Vec<_> = missing_figure_data(&all).into_iter().collect();
    assert_eq!(wanted, ["figures/well.csv"]);

    let mut pages = Vec::new();
    for last in ["3", "9"] {
        let csv = format!("day,metres\n1,2\n2,4\n3,{last}\n");
        all.figure_data
            .insert("figures/well.csv".to_owned(), csv.into_bytes());
        assert!(missing_figure_data(&all).is_empty());
        let (pdf, report) = render_source_pdf_with_assets(&page(), &all);
        assert!(report.ok, "{:#?}", report.diagnostics);
        let (html, report) = render_source_html_with_assets(&page(), &all);
        assert!(report.ok, "{:#?}", report.diagnostics);
        pages.push((pdf.expect("a PDF"), html.expect("a page")));
    }
    assert_ne!(pages[0].0, pages[1].0, "the PDF does not show the data");
    assert_ne!(pages[0].1, pages[1].1, "the page does not show the data");
}

#[test]
fn a_missing_data_file_is_refused_at_the_figure() {
    let slide = deck(
        "::: slide one { template = figure, title = \"One\" }\n::: figure { src = \"figures/well.toml\" }\n:::\n",
    );
    for source in [page(), slide] {
        let (_, report) = outcome(&source, &with_chart());
        assert!(!report.ok, "passed: {source}");
        let refused = report
            .diagnostics
            .iter()
            .find(|d| d.message.contains("well.csv"))
            .expect("the file is named");
        let place = refused.span.expect("a place");
        assert!(source[place.lo as usize..].starts_with("figures/well.toml"));
    }
}
