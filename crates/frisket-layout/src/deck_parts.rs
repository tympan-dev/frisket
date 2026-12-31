//! Taking a slide apart into what it draws, and refusing one that draws nothing.

use frisket_model::ast::{AttrValue, Block, BlockKind, ContainerKind, Document};
use frisket_model::deck::{PlacedSlide, PlacedSlideElement, SlideElementKind, SlideTemplate};
use frisket_model::diag::{Diagnostic, Severity};
use frisket_model::span::Span;

use crate::microtype::typeset_prose;
use crate::refs::{RefLabels, flatten_runs, inlines_to_runs};

/// Title, subtitle, speaker notes and the remaining blocks of a slide.
pub(crate) type SlideParts<'a> = (String, Option<String>, String, Vec<&'a Block>);

/// Take a slide apart; a `title` slide that names no title takes the deck's.
pub(crate) fn slide_parts<'a>(
    doc: &Document,
    template: SlideTemplate,
    attrs: &std::collections::BTreeMap<String, AttrValue>,
    children: &'a [Block],
    refs: &RefLabels,
) -> SlideParts<'a> {
    let (mut title, mut subtitle, notes, body) = split_slide_parts(attrs, children, refs);
    if title.is_empty() && template == SlideTemplate::Title {
        let deck = &doc.frontmatter;
        title = deck.title.as_deref().map(typeset_prose).unwrap_or_default();
        subtitle = subtitle.or_else(|| deck.subtitle.as_deref().map(typeset_prose));
    }
    (title, subtitle, notes, body)
}

fn split_slide_parts<'a>(
    attrs: &std::collections::BTreeMap<String, AttrValue>,
    children: &'a [Block],
    refs: &RefLabels,
) -> SlideParts<'a> {
    let mut title = match attrs.get("title") {
        Some(AttrValue::Str(s)) => typeset_prose(s),
        _ => String::new(),
    };
    let subtitle = match attrs.get("subtitle") {
        Some(AttrValue::Str(s)) => Some(typeset_prose(s)),
        _ => None,
    };
    let mut notes_parts = Vec::new();
    let mut body = Vec::new();
    for b in children {
        match &b.kind {
            BlockKind::Heading { inlines, .. } if title.is_empty() => {
                title = flatten_runs(&inlines_to_runs(inlines, refs));
            }
            BlockKind::Container {
                kind: ContainerKind::Notes,
                children: nkids,
                ..
            } => notes_parts.extend(nkids.iter().flat_map(|nk| note_text(nk, refs))),
            _ => body.push(b),
        }
    }
    (title, subtitle, notes_parts.join("\n\n"), body)
}

/// The words of one block of speaker notes.
fn note_text(block: &Block, refs: &RefLabels) -> Option<String> {
    let text = |inlines| flatten_runs(&inlines_to_runs(inlines, refs));
    match &block.kind {
        BlockKind::Paragraph { inlines } => Some(text(inlines)),
        BlockKind::List { items, .. } => Some(
            items
                .iter()
                .map(|item| {
                    format!(
                        "{}- {}",
                        "  ".repeat(item.depth.into()),
                        text(&item.inlines)
                    )
                })
                .collect::<Vec<_>>()
                .join("\n"),
        ),
        _ => None,
    }
}

pub(crate) fn blank(message: String, span: Option<Span>) -> Diagnostic {
    Diagnostic {
        code: "L013".to_owned(),
        severity: Severity::Error,
        message,
        span,
        fixes: Vec::new(),
    }
}

/// Refuse a slide that would be a blank page.
pub(crate) fn check_slide_shows_something(
    slide: &PlacedSlide,
    span: Span,
    diags: &mut Vec<Diagnostic>,
) {
    let shows = |element: &PlacedSlideElement| match &element.kind {
        SlideElementKind::HeroTitle {
            title_lines,
            subtitle,
            kicker,
        } => !title_lines.is_empty() || subtitle.is_some() || kicker.is_some(),
        SlideElementKind::TextSlot {
            paragraphs,
            bullets,
            ..
        } => !paragraphs.is_empty() || !bullets.is_empty(),
        _ => true,
    };
    if slide.title_lines.is_empty() && !slide.elements.iter().any(shows) {
        diags.push(blank(
            format!(
                "slide {} has nothing on it; give it a `title` or content (speaker notes are not on the slide)",
                slide.index
            ),
            Some(span),
        ));
    }
}
