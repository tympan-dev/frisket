//! Every example of every guide topic is run and looked at, and the examples together use every
//! kind of block, attribute, template and frontmatter key (`#53`, `#55`).

#[path = "common/png.rs"]
mod png_file;

use std::collections::BTreeSet;

use frisket_engine::{
    GUIDE, GUIDE_BLOCKS, GUIDE_SLIDES, check_deck_with_assets, check_source_with_assets,
    format_source, render_deck_pdf_with_assets, render_deck_pptx_with_assets,
    render_source_docx_with_assets, render_source_html_with_assets, render_source_pdf_with_assets,
};
use frisket_model::ast::{Block, BlockKind, Document, Inline};
use frisket_model::diag::Report;
use frisket_model::layout::AssetMap;
use frisket_source::frontmatter::FRONTMATTER_KEYS;
use frisket_source::parse_document;
use frisket_source::schema::PLACES;
use png_file::solid_png;

/// The fenced blocks of a manual: the info string after four backticks, and the body.
fn fences(manual: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut open: Option<(String, String)> = None;
    for line in manual.lines() {
        match (&mut open, line.strip_prefix("````")) {
            (None, Some(info)) => open = Some((info.to_owned(), String::new())),
            (Some(_), Some(_)) => out.extend(open.take()),
            (Some((_, body)), None) => {
                body.push_str(line);
                body.push('\n');
            }
            (None, None) => {}
        }
    }
    assert!(open.is_none(), "unclosed example");
    out
}

fn manuals() -> [&'static str; 3] {
    [GUIDE, GUIDE_BLOCKS, GUIDE_SLIDES]
}

fn examples() -> Vec<String> {
    manuals()
        .iter()
        .flat_map(|m| fences(m))
        .filter_map(|(info, body)| (info == "frisket").then_some(body))
        .collect()
}

/// The figures the manuals show, and the one picture they name as present.
fn assets() -> AssetMap {
    let mut assets = AssetMap::default();
    for (info, body) in manuals().iter().flat_map(|m| fences(m)) {
        if let Some(path) = info.strip_prefix("toml ") {
            assets
                .tympan_sources
                .insert(path.to_owned(), body.into_bytes());
        }
    }
    assets.pngs.insert(
        "screens/queue.png".to_owned(),
        solid_png(960, 480, [40, 90, 160]),
    );
    assets
}

fn is_deck(src: &str) -> bool {
    src.contains("kind = \"deck\"")
}

fn assert_clean(report: &Report, src: &str) {
    assert!(
        report.diagnostics.is_empty(),
        "{:#?}\nin\n{src}",
        report.diagnostics
    );
    for page in &report.reading {
        assert!(
            !page.summary.contains("untitled"),
            "{}\nin\n{src}",
            page.summary
        );
    }
}

#[test]
fn every_example_checks_formats_and_renders_the_same_bytes_twice() {
    let assets = assets();
    let examples = examples();
    assert!(examples.len() >= 5);
    for src in examples {
        let (formatted, report) = format_source(&src);
        assert!(report.ok, "{:#?}\nin\n{src}", report.diagnostics);
        let formatted = formatted.expect("formatted");
        assert_eq!(format_source(&formatted).0.as_ref(), Some(&formatted));
        for source in [&src, &formatted] {
            if is_deck(source) {
                assert_clean(&check_deck_with_assets(source, &assets).1, source);
                let (pdf, _) = render_deck_pdf_with_assets(source, &assets);
                assert_eq!(pdf, render_deck_pdf_with_assets(source, &assets).0);
                assert!(pdf.is_some());
                assert!(render_deck_pptx_with_assets(source, &assets).0.is_some());
            } else {
                assert_clean(&check_source_with_assets(source, &assets).1, source);
                let (pdf, _) = render_source_pdf_with_assets(source, &assets);
                assert_eq!(pdf, render_source_pdf_with_assets(source, &assets).0);
                assert!(pdf.is_some());
                assert!(render_source_html_with_assets(source, &assets).0.is_some());
                assert!(render_source_docx_with_assets(source, &assets).0.is_some());
            }
        }
    }
}

/// `(place, key)` pairs and bare places the examples write.
#[derive(Default)]
struct Used(BTreeSet<(String, String)>);

impl Used {
    fn add(&mut self, place: &str, keys: impl Iterator<Item = String>) {
        self.0.insert((place.to_owned(), String::new()));
        for key in keys {
            self.0.insert((place.to_owned(), key));
        }
    }

    fn blocks(&mut self, blocks: &[Block]) {
        for block in blocks {
            self.block(block);
        }
    }

    fn block(&mut self, block: &Block) {
        let word = |kind: String| kind.to_lowercase();
        match &block.kind {
            BlockKind::Container {
                kind,
                attrs,
                children,
                ..
            } => {
                let name = match word(format!("{kind:?}")).as_str() {
                    "figuregrid" => "figure-grid".to_owned(),
                    "cardgrid" => "card-grid".to_owned(),
                    other => other.to_owned(),
                };
                self.add(&name, attrs.keys().cloned());
                self.blocks(children);
            }
            BlockKind::Leaf { kind, attrs, .. } => {
                self.add(&word(format!("{kind:?}")), attrs.keys().cloned());
            }
            BlockKind::PipeTable {
                id,
                caption,
                headers,
                rows,
                ..
            } => {
                if id.is_some() || caption.is_some() {
                    self.add("table", caption.iter().map(|_| "caption".to_owned()));
                }
                for cell in headers.iter().chain(rows.iter().flatten()) {
                    self.inlines(cell);
                }
            }
            BlockKind::CodeFence { attrs, .. } => self.add("code", attrs.keys().cloned()),
            BlockKind::Paragraph { inlines } | BlockKind::Heading { inlines, .. } => {
                self.inlines(inlines);
            }
            BlockKind::List { items, .. } => {
                for item in items {
                    self.inlines(&item.inlines);
                }
            }
            BlockKind::MathBlock { .. } => self.add("$$", std::iter::empty()),
        }
    }

    fn inlines(&mut self, inlines: &[Inline]) {
        for inline in inlines {
            match inline {
                Inline::RoleSpan { attrs, .. } => self.add("span", attrs.keys().cloned()),
                Inline::CrossRef { ns, .. } => {
                    self.add(&format!("@{ns:?}"), std::iter::empty());
                }
                _ => {}
            }
        }
    }
}

fn documents() -> Vec<Document> {
    examples()
        .iter()
        .map(|src| parse_document(src).0.expect("parses"))
        .collect()
}

#[test]
fn the_examples_use_every_kind_attribute_reference_template_and_key() {
    let mut used = Used::default();
    for doc in documents() {
        used.blocks(&doc.blocks);
    }
    let has = |place: &str, key: &str| used.0.contains(&(place.to_owned(), key.to_owned()));
    let mut missing = Vec::new();
    for place in PLACES {
        if !has(place.name, "") {
            missing.push(place.name.to_owned());
        }
        // A span takes one of its four keys, which are spellings of two looks.
        let keys = place.keys.iter().filter(|_| place.name != "span");
        missing.extend(
            keys.filter(|k| !has(place.name, k.name))
                .map(|k| format!("{}.{}", place.name, k.name)),
        );
    }
    for other in ["$$", "@Sec", "@Fig", "@Tbl", "@Eq", "@Thm", "@Cite"] {
        if !has(other, "") {
            missing.push(other.to_owned());
        }
    }
    assert!(missing.is_empty(), "in no example: {missing:?}");

    let all = examples().join("\n");
    for key in FRONTMATTER_KEYS {
        assert!(
            all.lines()
                .any(|l| l.starts_with(&format!("{key} =")) || l == format!("[{key}]")),
            "frontmatter `{key}` is in no example"
        );
    }
    for template in [
        "title",
        "section",
        "statement",
        "split",
        "three-card",
        "grid-2x2",
        "metrics",
        "table",
        "figure",
    ] {
        assert!(
            all.contains(&format!("template = {template}")),
            "template `{template}` is in no example"
        );
    }
    for key in ["badge", "service"] {
        assert!(has("span", key), "span `{key}` is in no example");
    }
}

#[test]
fn the_manuals_name_the_commands_and_the_sync_route() {
    assert!(GUIDE.contains("frisket fix"));
    assert!(GUIDE.contains("frisket apps-script docs"));
    assert!(GUIDE.contains("baseline.json"));
    assert!(GUIDE_SLIDES.contains("slide_size"));
    assert!(!GUIDE_SLIDES.contains("slide_aspect"));
    assert!(GUIDE_SLIDES.contains("frisket apps-script slides"));
    assert!(GUIDE_SLIDES.contains("baseline.json"));
    for place in PLACES {
        let written = match place.name {
            "span" => "[words]{...}".to_owned(),
            "code" => "code fence".to_owned(),
            other => format!("`{other}`"),
        };
        assert!(GUIDE_BLOCKS.contains(&written), "{written} is not listed");
        for key in place.keys {
            assert!(GUIDE_BLOCKS.contains(&format!("`{}`", key.name)));
        }
    }
}
