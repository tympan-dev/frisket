//! 16:9 Swiss grid slide deck layout orchestrator (`#27`): 8 templates, `L010`–`L012`, `W020`–`W022`.

use frisket_kernel::pt_to_sub;
use frisket_kernel::slide::{
    SLIDE_TEXT_BODY, SLIDE_TEXT_CAPTION, SLIDE_TEXT_CARD, slide_rects_disjoint, slide_type_size_ok,
};
use frisket_kernel::typeset::Rect;
use frisket_model::ast::{AttrValue, Block, BlockKind, ContainerKind, Document};
use frisket_model::deck::{
    DeckTheme, PlacedDeck, PlacedSlide, PlacedSlideElement, SlideElementKind, SlideSize,
    SlideTemplate,
};
use frisket_model::diag::{Diagnostic, ReadingPage, Severity};
use frisket_model::layout::{AssetMap, KitSpec, PlacedLine};
use frisket_model::span::Span;

use crate::balanced::break_balanced;
use crate::deck_cards::place_card_grid;
use crate::deck_slots::{
    place_figure_slide, place_hero_slide, place_split_slide, place_table_slide,
};
use crate::measure::{FaceKind, FontBundle, Measurer};
use crate::microtype::typeset_prose;
use crate::refs::{RefLabels, flatten_runs, inlines_to_runs};

/// Lay out a `kind = "deck"` Frisket Mark document onto a fixed 16:9 Swiss grid.
#[must_use]
pub fn layout_deck(
    doc: &Document,
    kit: &KitSpec,
    theme: DeckTheme,
    slide_size: SlideSize,
    fonts: FontBundle<'_>,
    assets: &AssetMap,
) -> (PlacedDeck, Vec<ReadingPage>, Vec<Diagnostic>) {
    let mut diags = Vec::new();
    let Some(measurer) = Measurer::new(fonts) else {
        diags.push(Diagnostic {
            code: "K001".to_owned(),
            severity: Severity::Error,
            message: "failed to parse bundled OpenType fonts".to_owned(),
            span: None,
            fixes: Vec::new(),
        });
        return (
            PlacedDeck {
                title: doc.frontmatter.title.clone(),
                subtitle: doc.frontmatter.subtitle.clone(),
                theme,
                slide_size,
                kit: kit.clone(),
                slides: Vec::new(),
            },
            Vec::new(),
            diags,
        );
    };

    check_slide_type_floors(kit, &mut diags);
    let refs = RefLabels::build(doc);
    let bounds: Rect = kit.content_rect().into();
    let mut slides = Vec::new();
    let mut reading = Vec::new();

    for block in &doc.blocks {
        if let BlockKind::Container {
            kind: ContainerKind::Slide,
            id,
            attrs,
            children,
        } = &block.kind
        {
            let slide_num = (slides.len() + 1) as u32;
            let slide_id = id.clone().unwrap_or_else(|| format!("slide-{slide_num}"));
            let tmpl = parse_template(attrs, slide_num, block.span, &mut diags);
            let parts = slide_parts(doc, tmpl, attrs, children, &refs);
            let slide = layout_single_slide(
                slide_num, slide_id, tmpl, attrs, parts, bounds, kit, &refs, &measurer, assets,
                block.span, &mut diags,
            );
            let fill_pct = estimate_slide_fill(&slide, bounds);
            let title_preview = slide.title_lines.join(" ");
            reading.push(ReadingPage {
                page: slide_num,
                fill_percent: fill_pct,
                summary: format!(
                    "slide {slide_num} ({tmpl:?}): {} [{} words]",
                    if title_preview.is_empty() {
                        "untitled"
                    } else {
                        title_preview.as_str()
                    },
                    slide.word_count
                ),
            });
            check_slide_shows_something(&slide, block.span, &mut diags);
            slides.push(slide);
        }
    }
    if slides.is_empty() {
        diags.push(blank("the deck has no `::: slide`".to_owned(), None));
    }

    (
        PlacedDeck {
            title: doc.frontmatter.title.clone(),
            subtitle: doc.frontmatter.subtitle.clone(),
            theme,
            slide_size,
            kit: kit.clone(),
            slides,
        },
        reading,
        diags,
    )
}

fn check_slide_type_floors(kit: &KitSpec, diags: &mut Vec<Diagnostic>) {
    let checks = [
        (
            SLIDE_TEXT_BODY,
            kit.scale.body_size_sub,
            "body (>= 13.5 pt)",
        ),
        (
            SLIDE_TEXT_CARD,
            kit.scale.mono_size_sub,
            "card/table (>= 12 pt)",
        ),
        (
            SLIDE_TEXT_CAPTION,
            kit.scale.caption_size_sub,
            "caption (>= 10.5 pt)",
        ),
    ];
    for (kind, sz, label) in checks {
        if !slide_type_size_ok(kind, sz) {
            diags.push(Diagnostic {
                code: "L012".to_owned(),
                severity: Severity::Error,
                message: format!("slide typography below back-of-room floor for {label}"),
                span: None,
                fixes: Vec::new(),
            });
        }
    }
}

fn parse_template(
    attrs: &std::collections::BTreeMap<String, AttrValue>,
    slide_num: u32,
    span: Span,
    diags: &mut Vec<Diagnostic>,
) -> SlideTemplate {
    let Some(AttrValue::Ident(name) | AttrValue::Str(name)) = attrs.get("template") else {
        return if slide_num == 1 {
            SlideTemplate::Title
        } else {
            SlideTemplate::Split
        };
    };
    match SlideTemplate::from_name(name) {
        Some(t) => t,
        None => {
            diags.push(Diagnostic {
                code: "S011".to_owned(),
                severity: Severity::Error,
                message: format!("unknown slide template `{name}`"),
                span: Some(span),
                fixes: Vec::new(),
            });
            SlideTemplate::Split
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn layout_single_slide(
    index: u32,
    id: String,
    template: SlideTemplate,
    attrs: &std::collections::BTreeMap<String, AttrValue>,
    parts: SlideParts<'_>,
    bounds: Rect,
    kit: &KitSpec,
    refs: &RefLabels,
    measurer: &Measurer<'_>,
    assets: &AssetMap,
    span: Span,
    diags: &mut Vec<Diagnostic>,
) -> PlacedSlide {
    let (raw_title, subtitle, notes, body_blocks) = parts;
    let content_w = bounds.x1 - bounds.x0;
    let title_sz = if matches!(
        template,
        SlideTemplate::Title | SlideTemplate::Section | SlideTemplate::Statement
    ) {
        kit.scale.h1_size_sub.saturating_mul(7) / 6
    } else {
        kit.scale.h1_size_sub
    };
    let title_lines = if raw_title.is_empty() {
        Vec::new()
    } else {
        break_balanced(
            &raw_title,
            content_w,
            title_sz,
            FaceKind::HeadingBold,
            measurer,
        )
    };

    let mut elements = Vec::new();
    let gutter = pt_to_sub(14);
    let header_h = if title_lines.is_empty() {
        0
    } else {
        pt_to_sub(30).saturating_mul(title_lines.len() as i32) + pt_to_sub(12)
    };
    let body_area = Rect {
        x0: bounds.x0,
        y0: bounds.y0.saturating_add(header_h),
        x1: bounds.x1,
        y1: bounds.y1.saturating_sub(pt_to_sub(18)),
    };

    match template {
        SlideTemplate::Title | SlideTemplate::Section | SlideTemplate::Statement => {
            place_hero_slide(
                &id,
                &title_lines,
                subtitle.as_deref(),
                attrs,
                bounds,
                &mut elements,
            );
        }
        SlideTemplate::ThreeCard | SlideTemplate::Grid2x2 | SlideTemplate::Metrics => {
            let cols = match template {
                SlideTemplate::ThreeCard => 3,
                SlideTemplate::Grid2x2 => 2,
                _ => 0,
            };
            place_card_grid(
                &id,
                &body_blocks,
                cols,
                body_area,
                gutter,
                kit,
                refs,
                measurer,
                span,
                &mut elements,
                diags,
            );
        }
        SlideTemplate::Table => {
            place_table_slide(
                &id,
                &body_blocks,
                body_area,
                kit,
                refs,
                measurer,
                span,
                &mut elements,
                diags,
            );
        }
        SlideTemplate::Figure => {
            place_figure_slide(
                &id,
                &body_blocks,
                body_area,
                assets,
                span,
                &mut elements,
                diags,
            );
        }
        SlideTemplate::Split => {
            place_split_slide(
                &id,
                &body_blocks,
                body_area,
                gutter,
                kit,
                refs,
                measurer,
                assets,
                span,
                &mut elements,
                diags,
            );
        }
    }

    verify_slide_disjoint(&elements, gutter, span, diags);
    let word_count = count_slide_words(&title_lines, subtitle.as_deref(), &elements);
    if word_count > 65 {
        diags.push(Diagnostic {
            code: "W020".to_owned(),
            severity: Severity::Warning,
            message: format!(
                "slide {index} has {word_count} words (> 65-word wall-of-text threshold); trim prose or split slide"
            ),
            span: Some(span),
            fixes: Vec::new(),
        });
    }

    PlacedSlide {
        index,
        id,
        template,
        title_lines,
        subtitle,
        elements,
        notes,
        word_count,
    }
}

/// Title, subtitle, speaker notes and the remaining blocks of a slide.
type SlideParts<'a> = (String, Option<String>, String, Vec<&'a Block>);

/// Take a slide apart; a `title` slide that names no title takes the deck's.
fn slide_parts<'a>(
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
                .map(|item| format!("- {}", text(item)))
                .collect::<Vec<_>>()
                .join("\n"),
        ),
        _ => None,
    }
}

fn blank(message: String, span: Option<Span>) -> Diagnostic {
    Diagnostic {
        code: "L013".to_owned(),
        severity: Severity::Error,
        message,
        span,
        fixes: Vec::new(),
    }
}

/// Refuse a slide that would be a blank page.
fn check_slide_shows_something(slide: &PlacedSlide, span: Span, diags: &mut Vec<Diagnostic>) {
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

fn verify_slide_disjoint(
    elements: &[PlacedSlideElement],
    gutter: i32,
    span: Span,
    diags: &mut Vec<Diagnostic>,
) {
    for i in 0..elements.len() {
        for j in (i + 1)..elements.len() {
            let a: Rect = elements[i].rect.into();
            let b: Rect = elements[j].rect.into();
            if !slide_rects_disjoint(a, b, gutter) {
                diags.push(Diagnostic {
                    code: "L011".to_owned(),
                    severity: Severity::Error,
                    message: format!(
                        "slide elements `{}` and `{}` violate gutter clearance",
                        elements[i].object_id, elements[j].object_id
                    ),
                    span: Some(span),
                    fixes: Vec::new(),
                });
            }
        }
    }
}

fn count_slide_words(
    title_lines: &[String],
    subtitle: Option<&str>,
    elements: &[PlacedSlideElement],
) -> usize {
    let mut n: usize = title_lines
        .iter()
        .map(|l| l.split_whitespace().count())
        .sum();
    if let Some(sub) = subtitle {
        n += sub.split_whitespace().count();
    }
    for el in elements {
        match &el.kind {
            SlideElementKind::TextSlot {
                paragraphs,
                bullets,
                ..
            } => n += count_line_groups(paragraphs) + count_line_groups(bullets),
            SlideElementKind::Card {
                metric,
                title_lines: ct,
                paragraphs,
                bullets,
                ..
            } => {
                if let Some(m) = metric {
                    n += m.split_whitespace().count();
                }
                n += ct
                    .iter()
                    .map(|l| l.split_whitespace().count())
                    .sum::<usize>();
                n += count_line_groups(paragraphs) + count_line_groups(bullets);
            }
            _ => {}
        }
    }
    n
}

fn count_line_groups(groups: &[Vec<PlacedLine>]) -> usize {
    groups
        .iter()
        .flat_map(|g| g.iter())
        .map(|l| l.text.split_whitespace().count())
        .sum()
}

fn estimate_slide_fill(slide: &PlacedSlide, bounds: Rect) -> u8 {
    let total_area =
        i64::from((bounds.x1 - bounds.x0).max(1)) * i64::from((bounds.y1 - bounds.y0).max(1));
    let used_area: i64 = slide
        .elements
        .iter()
        .map(|e| {
            i64::from((e.rect.x1 - e.rect.x0).max(0)) * i64::from((e.rect.y1 - e.rect.y0).max(0))
        })
        .sum();
    ((used_area.saturating_mul(100)) / total_area).clamp(0, 100) as u8
}
