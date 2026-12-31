//! Sources and assets shared by the source-language tests.

use frisket_engine::{check_deck_with_assets, check_source_with_assets, is_deck_source};
use frisket_model::diag::Report;
use frisket_model::layout::AssetMap;

pub fn doc(body: &str) -> String {
    format!("+++\ntitle = \"Test document\"\nkit = \"frisket\"\n+++\n\n{body}")
}

pub fn deck(body: &str) -> String {
    format!("+++\ntitle = \"Test deck\"\nkit = \"frisket\"\nkind = \"deck\"\n+++\n\n{body}")
}

pub fn solid_png(w: u32, h: u32, rgb: [u8; 3]) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, w, h);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header().expect("png header");
        let data: Vec<u8> = (0..w * h).flat_map(|_| rgb).collect();
        writer.write_image_data(&data).expect("png data");
    }
    out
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
