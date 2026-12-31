//! Sources and assets shared by the source-language tests.

mod png;

use frisket_engine::{check_deck_with_assets, check_source_with_assets, is_deck_source};
use frisket_model::diag::Report;
use frisket_model::layout::AssetMap;
pub use png::solid_png;

pub fn doc(body: &str) -> String {
    format!("+++\ntitle = \"Test document\"\nkit = \"frisket\"\n+++\n\n{body}")
}

pub fn deck(body: &str) -> String {
    format!("+++\ntitle = \"Test deck\"\nkit = \"frisket\"\nkind = \"deck\"\n+++\n\n{body}")
}

pub fn assets() -> AssetMap {
    let mut assets = AssetMap::default();
    assets
        .pngs
        .insert("a.png".to_owned(), solid_png(960, 480, [40, 90, 160]));
    assets
        .pngs
        .insert("b.png".to_owned(), solid_png(960, 320, [160, 90, 40]));
    assets
}

/// What was set, as a comparable string, and the report.
pub fn outcome(src: &str, assets: &AssetMap) -> (String, Report) {
    if is_deck_source(src) || src.contains("kind = \"deck\"") {
        let (deck, report) = check_deck_with_assets(src, assets);
        (format!("{deck:?}"), report)
    } else {
        let (placed, report) = check_source_with_assets(src, assets);
        (format!("{placed:?}"), report)
    }
}
