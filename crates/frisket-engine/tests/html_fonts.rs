//! HTML carries the fonts it was measured in, cut to its characters, with their licences (`#65`).

use frisket_engine::{render_deck_html_with_assets, render_source_html_with_assets};
use frisket_model::layout::AssetMap;
use skrifa::instance::{LocationRef, Size};
use skrifa::outline::DrawSettings;
use skrifa::outline::OutlinePen;
use skrifa::raw::{FontRef, TableProvider};
use skrifa::{MetadataProvider, Tag};
use std::collections::BTreeSet;

const WORDS: &str = "Kettles, ambers and na\u{EF}ve r\u{E9}sum\u{E9}s: **strong**, *stressed* and `code` \
fi ffl -> 0123.";

fn doc(body: &str) -> String {
    format!("+++\ntitle = \"Kettles\"\nkit = \"frisket\"\n+++\n\n{body}\n")
}

#[derive(Default)]
struct Path(Vec<[f32; 2]>);

impl OutlinePen for Path {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.push([x, y]);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.push([x, y]);
    }
    fn quad_to(&mut self, _: f32, _: f32, x: f32, y: f32) {
        self.0.push([x, y]);
    }
    fn curve_to(&mut self, _: f32, _: f32, _: f32, _: f32, x: f32, y: f32) {
        self.0.push([x, y]);
    }
    fn close(&mut self) {}
}

fn decode(base64: &str) -> Vec<u8> {
    let value = |c: u8| match c {
        b'A'..=b'Z' => c - b'A',
        b'a'..=b'z' => c - b'a' + 26,
        b'0'..=b'9' => c - b'0' + 52,
        b'+' => 62,
        _ => 63,
    };
    let (mut out, mut bits, mut held) = (Vec::new(), 0u32, 0);
    for c in base64.bytes().take_while(|&c| c != b'=') {
        bits = (bits << 6) | u32::from(value(c));
        held += 6;
        if held >= 8 {
            held -= 8;
            out.push((bits >> held) as u8);
        }
    }
    out
}

/// `(family, weight, style, font)` of each face the page declares.
fn faces(html: &str) -> Vec<(String, String, String, Vec<u8>)> {
    html.split("@font-face{")
        .skip(1)
        .map(|rule| {
            let part = |from: &str, to: &str| {
                let rest = &rule[rule.find(from).expect("part") + from.len()..];
                rest[..rest.find(to).expect("end")].to_owned()
            };
            (
                part("font-family:'", "'"),
                part("font-weight:", ";"),
                part("font-style:", ";"),
                decode(&part("base64,", ")")),
            )
        })
        .collect()
}

fn outline(font: &FontRef<'_>, c: char) -> (f32, Vec<[f32; 2]>) {
    let glyph = font.charmap().map(c).unwrap_or_else(|| panic!("no `{c}`"));
    let size = Size::unscaled();
    let advance = font
        .glyph_metrics(size, LocationRef::default())
        .advance_width(glyph)
        .expect("an advance");
    let mut path = Path::default();
    font.outline_glyphs()
        .get(glyph)
        .expect("an outline")
        .draw(
            DrawSettings::unhinted(size, LocationRef::default()),
            &mut path,
        )
        .expect("drawn");
    (advance, path.0)
}

/// Every face has the characters of `WORDS` with outlines and nothing to substitute them by.
fn assert_faces(html: &str, families: &[&str]) {
    let faces = faces(html);
    let found: BTreeSet<&str> = faces.iter().map(|f| f.0.as_str()).collect();
    assert_eq!(found, families.iter().copied().collect(), "the families");
    for (family, weight, style, bytes) in &faces {
        let which = format!("{family} {weight} {style}");
        let font = FontRef::new(bytes).unwrap_or_else(|e| panic!("{which}: {e}"));
        assert!(font.gsub().is_err() && font.gpos().is_err(), "{which}");
        assert!(font.data_for_tag(Tag::new(b"name")).is_some(), "{which}");
        for c in "Kettles\u{EF}\u{E9}0123".chars() {
            let (advance, path) = outline(&font, c);
            assert!(advance > 0.0 && !path.is_empty(), "{which}: `{c}` is blank");
        }
        assert!(bytes.len() < 260_000, "{which}: {} bytes", bytes.len());
        assert!(
            font.charmap().map('\u{416}').is_none(),
            "{which}: a glyph not used"
        );
    }
    for family in families {
        assert!(
            html.contains(&format!("subsets of {family}, shared")),
            "{family}"
        );
    }
    assert!(html.matches("SIL OPEN FONT LICENSE").count() >= families.len() - 1);
    assert!(html.contains("Copyright 2020 The Inter Project Authors"));
}

#[test]
fn a_document_carries_the_faces_of_its_kit() {
    let cases: [(&str, &[&str]); 3] = [
        ("frisket", &["Inter", "JetBrains Mono"]),
        ("editorial", &["Source Serif 4", "Inter", "JetBrains Mono"]),
        (
            "executive",
            &["Inter", "Plus Jakarta Sans", "JetBrains Mono"],
        ),
    ];
    for (kit, families) in cases {
        let source = doc(WORDS).replace("kit = \"frisket\"", &format!("kit = \"{kit}\""));
        let (html, report) = render_source_html_with_assets(&source, &AssetMap::default());
        assert!(report.ok, "{kit}: {:#?}", report.diagnostics);
        let html = html.expect("HTML");
        assert_faces(&html, families);
        let (again, _) = render_source_html_with_assets(&source, &AssetMap::default());
        assert_eq!(Some(html), again, "{kit}: the same bytes");
    }
}

#[test]
fn a_deck_carries_them_too() {
    let slide = format!("::: slide one {{ template = split, title = \"One\" }}\n{WORDS}\n:::\n");
    let source = doc(&slide).replace(
        "kit = \"frisket\"\n",
        "kit = \"frisket\"\nkind = \"deck\"\n",
    );
    let (html, report) = render_deck_html_with_assets(&source, &AssetMap::default());
    assert!(report.ok, "{:#?}", report.diagnostics);
    assert_faces(&html.expect("HTML"), &["Inter", "JetBrains Mono"]);
}
