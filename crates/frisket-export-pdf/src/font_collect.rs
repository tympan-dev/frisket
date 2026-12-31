//! Character-usage collectors for deterministic PDF font subsetting across documents and decks.

use std::collections::{BTreeMap, BTreeSet};

use frisket_model::deck::{PlacedDeck, SlideElementKind};
use frisket_model::layout::{PlacedDoc, PlacedKind, PlacedLine, RunStyle};

use crate::fonts::PdfFontSlot;

pub(crate) fn seeded_char_map() -> BTreeMap<PdfFontSlot, BTreeSet<char>> {
    let mut map: BTreeMap<PdfFontSlot, BTreeSet<char>> = BTreeMap::new();
    for slot in PdfFontSlot::ALL {
        let set = map.entry(slot).or_default();
        for b in 0x20u8..=0x7Eu8 {
            set.insert(char::from(b));
        }
        for ch in "•–—…“”‘’§×÷→←↔≤≥≠±°·\u{00A0}".chars() {
            set.insert(ch);
        }
    }
    map
}

pub(crate) fn collect_doc_chars(doc: &PlacedDoc, out: &mut BTreeMap<PdfFontSlot, BTreeSet<char>>) {
    if let Some(t) = &doc.title {
        add_chars(out, PdfFontSlot::HeadingRegular, t);
        add_chars(out, PdfFontSlot::HeadingBold, t);
    }
    if let Some(s) = &doc.subtitle {
        add_chars(out, PdfFontSlot::BodyRegular, s);
    }
    for block in &doc.blocks {
        collect_kind_chars(&block.kind, out);
    }
}

pub(crate) fn collect_deck_chars(
    deck: &PlacedDeck,
    out: &mut BTreeMap<PdfFontSlot, BTreeSet<char>>,
) {
    if let Some(t) = &deck.title {
        add_chars(out, PdfFontSlot::HeadingBold, t);
    }
    for slide in &deck.slides {
        for tl in &slide.title_lines {
            add_chars(out, PdfFontSlot::HeadingBold, tl);
        }
        for el in &slide.elements {
            collect_slide_element_chars(&el.kind, out);
        }
    }
}

fn collect_slide_element_chars(
    kind: &SlideElementKind,
    out: &mut BTreeMap<PdfFontSlot, BTreeSet<char>>,
) {
    match kind {
        SlideElementKind::HeroTitle {
            title_lines,
            subtitle,
            kicker,
        } => {
            if let Some(k) = kicker {
                add_chars(out, PdfFontSlot::HeadingBold, &k.to_uppercase());
            }
            for tl in title_lines {
                add_chars(out, PdfFontSlot::HeadingBold, tl);
            }
            if let Some(sub) = subtitle {
                add_chars(out, PdfFontSlot::BodyRegular, sub);
            }
        }
        SlideElementKind::TextSlot {
            paragraphs,
            bullets,
            ..
        } => {
            for p in paragraphs {
                collect_lines_chars(p, false, out);
            }
            for b in bullets {
                collect_lines_chars(&b.lines, false, out);
            }
        }
        SlideElementKind::Card {
            metric,
            title_lines,
            paragraphs,
            bullets,
            ..
        } => {
            if let Some(m) = metric {
                add_chars(out, PdfFontSlot::HeadingBold, m);
            }
            for tl in title_lines {
                add_chars(out, PdfFontSlot::HeadingBold, tl);
            }
            for p in paragraphs {
                collect_lines_chars(p, false, out);
            }
            for b in bullets {
                collect_lines_chars(&b.lines, false, out);
            }
        }
        SlideElementKind::Table { rows, .. } => {
            for r in rows {
                for c in &r.cells {
                    collect_lines_chars(&c.lines, true, out);
                }
            }
        }
        SlideElementKind::Figure { caption, src, .. } => {
            add_chars(out, PdfFontSlot::HeadingRegular, caption);
            add_chars(out, PdfFontSlot::BodyItalic, caption);
            add_chars(out, PdfFontSlot::Mono, src);
        }
    }
}

fn collect_kind_chars(kind: &PlacedKind, out: &mut BTreeMap<PdfFontSlot, BTreeSet<char>>) {
    match kind {
        PlacedKind::TitleBanner {
            eyebrow,
            title,
            subtitle,
            meta,
        } => {
            if let Some(eb) = eyebrow {
                add_chars(out, PdfFontSlot::HeadingBold, eb);
            }
            add_chars(out, PdfFontSlot::HeadingBold, title);
            if let Some(sub) = subtitle {
                add_chars(out, PdfFontSlot::BodyRegular, sub);
            }
            for (k, v) in meta {
                add_chars(out, PdfFontSlot::HeadingBold, &k.to_uppercase());
                add_chars(out, PdfFontSlot::HeadingRegular, v);
                add_chars(out, PdfFontSlot::HeadingBold, v);
            }
        }
        PlacedKind::Heading { number, text, .. } => {
            add_chars(out, PdfFontSlot::HeadingRegular, number);
            add_chars(out, PdfFontSlot::HeadingBold, text);
        }
        PlacedKind::Paragraph { lines } => collect_lines_chars(lines, false, out),
        PlacedKind::Code { lang, lines } => {
            if let Some(l) = lang {
                add_chars(out, PdfFontSlot::HeadingBold, &l.to_uppercase());
            }
            for l in lines {
                add_chars(out, PdfFontSlot::Mono, l);
            }
        }
        PlacedKind::Math { number, body, .. } => {
            add_chars(out, PdfFontSlot::Mono, body);
            if let Some(n) = number {
                add_chars(out, PdfFontSlot::HeadingRegular, n);
            }
        }
        PlacedKind::Callout {
            title, paragraphs, ..
        } => {
            add_chars(out, PdfFontSlot::HeadingBold, title);
            for p in paragraphs {
                collect_lines_chars(p, false, out);
            }
        }
        PlacedKind::Table { rows, .. } => {
            for r in rows {
                for c in &r.cells {
                    collect_lines_chars(&c.lines, true, out);
                }
            }
        }
        PlacedKind::Figure {
            number,
            src,
            caption,
            ..
        } => {
            add_chars(out, PdfFontSlot::HeadingBold, number);
            add_chars(out, PdfFontSlot::BodyItalic, caption);
            add_chars(out, PdfFontSlot::Mono, src);
        }
        PlacedKind::FigureGrid {
            number,
            caption,
            items,
            ..
        } => {
            add_chars(out, PdfFontSlot::HeadingBold, number);
            add_chars(out, PdfFontSlot::BodyItalic, caption);
            for item in items {
                add_chars(out, PdfFontSlot::HeadingBold, &item.label);
                add_chars(out, PdfFontSlot::BodyItalic, &item.caption);
                add_chars(out, PdfFontSlot::Mono, &item.src);
            }
        }
        PlacedKind::List { items, .. } => {
            for it in items {
                collect_lines_chars(&it.lines, false, out);
            }
        }
        PlacedKind::Divider => {}
    }
}

fn collect_lines_chars(
    lines: &[PlacedLine],
    in_table: bool,
    out: &mut BTreeMap<PdfFontSlot, BTreeSet<char>>,
) {
    for line in lines {
        for run in &line.runs {
            let slot = match run.style {
                RunStyle::Bold => {
                    if in_table {
                        PdfFontSlot::HeadingBold
                    } else {
                        PdfFontSlot::BodyBold
                    }
                }
                RunStyle::Badge => PdfFontSlot::HeadingBold,
                RunStyle::Italic => PdfFontSlot::BodyItalic,
                RunStyle::Code | RunStyle::Math => PdfFontSlot::Mono,
                RunStyle::Regular | RunStyle::Link => {
                    if in_table {
                        PdfFontSlot::HeadingRegular
                    } else {
                        PdfFontSlot::BodyRegular
                    }
                }
            };
            add_chars(out, slot, &run.text);
        }
    }
}

fn add_chars(out: &mut BTreeMap<PdfFontSlot, BTreeSet<char>>, slot: PdfFontSlot, s: &str) {
    let set = out.entry(slot).or_default();
    for ch in s.chars() {
        set.insert(ch);
    }
}
