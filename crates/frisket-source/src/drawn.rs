//! Refuse a block that the layout would leave out: what a document or a slide template draws.

use frisket_model::ast::{AttrValue, Block, BlockKind, ContainerKind, Document, LeafKind};
use frisket_model::deck::SlideTemplate;
use frisket_model::diag::{Diagnostic, Severity};
use frisket_model::span::Span;

/// Check that every block stands somewhere it is drawn.
pub(crate) fn check_drawn(doc: &Document, diags: &mut Vec<Diagnostic>) {
    if doc.frontmatter.kind.as_deref() == Some("deck") {
        check_deck(&doc.blocks, diags);
    } else {
        for block in &doc.blocks {
            check_document_block(block, diags);
        }
    }
}

fn refuse(code: &str, message: String, span: Span, diags: &mut Vec<Diagnostic>) {
    diags.push(Diagnostic {
        code: code.to_owned(),
        severity: Severity::Error,
        message,
        span: Some(span),
        fixes: Vec::new(),
    });
}

/// What a message calls a block.
fn label(kind: &BlockKind) -> String {
    let word = match kind {
        BlockKind::Heading { .. } => "heading",
        BlockKind::Paragraph { .. } => "paragraph",
        BlockKind::CodeFence { .. } => "code fence",
        BlockKind::MathBlock { .. } => "displayed formula",
        BlockKind::PipeTable { .. } => "table",
        BlockKind::List { .. } => "list",
        BlockKind::Leaf { kind, .. } => return format!("`::: {}`", leaf_word(*kind)),
        BlockKind::Container { kind, .. } => return format!("`::: {}`", container_word(*kind)),
    };
    word.to_owned()
}

fn leaf_word(kind: LeafKind) -> &'static str {
    match kind {
        LeafKind::Figure => "figure",
        LeafKind::Asset => "asset",
        LeafKind::Divider => "divider",
    }
}

/// The directive word of a container.
pub(crate) fn container_word(kind: ContainerKind) -> &'static str {
    match kind {
        ContainerKind::Callout => "callout",
        ContainerKind::Theorem => "theorem",
        ContainerKind::Lemma => "lemma",
        ContainerKind::Proof => "proof",
        ContainerKind::Decision => "decision",
        ContainerKind::FigureGrid => "figure-grid",
        ContainerKind::Slide => "slide",
        ContainerKind::Slot => "slot",
        ContainerKind::Card => "card",
        ContainerKind::CardGrid => "card-grid",
        ContainerKind::Notes => "notes",
    }
}

fn check_document_block(block: &Block, diags: &mut Vec<Diagnostic>) {
    let BlockKind::Container { kind, children, .. } = &block.kind else {
        return;
    };
    match kind {
        ContainerKind::Slide
        | ContainerKind::Slot
        | ContainerKind::Card
        | ContainerKind::CardGrid
        | ContainerKind::Notes => refuse(
            "R006",
            format!(
                "{} is drawn on slides only; write `kind = \"deck\"`, or use `::: callout` or a heading",
                label(&block.kind)
            ),
            block.span,
            diags,
        ),
        ContainerKind::FigureGrid => {
            if !(1..=4).contains(&children.len()) {
                refuse(
                    "R006",
                    format!("a figure grid draws 1 to 4 figures, not {}", children.len()),
                    block.span,
                    diags,
                );
            }
        }
        _ => {
            for child in children {
                if !matches!(child.kind, BlockKind::Paragraph { .. }) {
                    refuse(
                        "R006",
                        format!(
                            "{} holds paragraphs; a {} inside it is not drawn, so put it after the box",
                            label(&block.kind),
                            label(&child.kind)
                        ),
                        child.span,
                        diags,
                    );
                }
            }
        }
    }
}

fn check_deck(blocks: &[Block], diags: &mut Vec<Diagnostic>) {
    let mut number = 0u32;
    for block in blocks {
        let BlockKind::Container {
            kind: ContainerKind::Slide,
            attrs,
            children,
            ..
        } = &block.kind
        else {
            refuse(
                "S010",
                format!(
                    "a deck draws `::: slide` blocks only; put this {} inside one",
                    label(&block.kind)
                ),
                block.span,
                diags,
            );
            continue;
        };
        number += 1;
        let template = match attrs.get("template") {
            Some(AttrValue::Ident(n) | AttrValue::Str(n)) => SlideTemplate::from_name(n),
            _ if number == 1 => Some(SlideTemplate::Title),
            _ => Some(SlideTemplate::Split),
        };
        // An unknown template is reported by the layout.
        let Some(template) = template else {
            continue;
        };
        let hero = matches!(
            template,
            SlideTemplate::Title | SlideTemplate::Section | SlideTemplate::Statement
        );
        if !hero && (attrs.contains_key("subtitle") || attrs.contains_key("kicker")) {
            refuse(
                "R006",
                "`subtitle` and `kicker` are drawn on `title`, `section` and `statement` slides only"
                    .to_owned(),
                block.span,
                diags,
            );
        }
        let titled = matches!(attrs.get("title"), Some(AttrValue::Str(s)) if !s.is_empty());
        let body = slide_body(children, titled, diags);
        check_slide_body(template, &body, diags);
    }
}

/// The blocks of a slide besides its title heading and its notes.
fn slide_body<'a>(
    children: &'a [Block],
    mut titled: bool,
    diags: &mut Vec<Diagnostic>,
) -> Vec<&'a Block> {
    let mut body = Vec::new();
    for child in children {
        match &child.kind {
            BlockKind::Heading { .. } if !titled => titled = true,
            BlockKind::Container {
                kind: ContainerKind::Notes,
                children: notes,
                ..
            } => only_text(notes, "speaker notes hold paragraphs and lists", diags),
            _ => body.push(child),
        }
    }
    body
}

fn not_drawn(block: &Block, rule: &str, diags: &mut Vec<Diagnostic>) {
    refuse(
        "R006",
        format!("this {} is not drawn: {rule}", label(&block.kind)),
        block.span,
        diags,
    );
}

fn only_text(blocks: &[Block], rule: &str, diags: &mut Vec<Diagnostic>) {
    for block in blocks {
        if !matches!(
            block.kind,
            BlockKind::Paragraph { .. } | BlockKind::List { .. }
        ) {
            not_drawn(block, rule, diags);
        }
    }
}

fn is_figure(block: &Block) -> bool {
    matches!(
        block.kind,
        BlockKind::Leaf {
            kind: LeafKind::Figure | LeafKind::Asset,
            ..
        }
    )
}

/// One side of a slide draws one figure or table alone, or paragraphs and lists.
fn check_region(blocks: &[&Block], diags: &mut Vec<Diagnostic>) {
    let media = blocks
        .iter()
        .position(|b| is_figure(b) || matches!(b.kind, BlockKind::PipeTable { .. }));
    for (idx, block) in blocks.iter().enumerate() {
        if matches!(
            &block.kind,
            BlockKind::PipeTable { id, caption, .. } if id.is_some() || caption.is_some()
        ) {
            refuse(
                "R006",
                "a slide numbers no tables; write the pipe table without `::: table`, and its caption in the slide title"
                    .to_owned(),
                block.span,
                diags,
            );
        }
        let text = matches!(
            block.kind,
            BlockKind::Paragraph { .. } | BlockKind::List { .. }
        );
        let drawn = match media {
            Some(at) => at == idx,
            None => text,
        };
        if !drawn {
            not_drawn(
                block,
                "one side of a slide draws either one figure or table, or paragraphs and lists",
                diags,
            );
        }
    }
}

fn check_slide_body(template: SlideTemplate, body: &[&Block], diags: &mut Vec<Diagnostic>) {
    match template {
        SlideTemplate::Title | SlideTemplate::Section | SlideTemplate::Statement => {
            for block in body {
                not_drawn(
                    block,
                    "this template draws a title, subtitle and kicker",
                    diags,
                );
            }
        }
        SlideTemplate::ThreeCard | SlideTemplate::Grid2x2 | SlideTemplate::Metrics => {
            check_cards(body, diags);
        }
        SlideTemplate::Table => check_region(body, diags),
        SlideTemplate::Figure => {
            let first = body.iter().position(|b| is_figure(b));
            for (idx, block) in body.iter().enumerate() {
                if first != Some(idx) {
                    not_drawn(block, "a `figure` slide draws one figure", diags);
                }
            }
        }
        SlideTemplate::Split => check_split(body, diags),
    }
}

fn check_split<'a>(body: &[&'a Block], diags: &mut Vec<Diagnostic>) {
    let mut left: Vec<&'a Block> = Vec::new();
    let mut right: Vec<&'a Block> = Vec::new();
    for (idx, block) in body.iter().enumerate() {
        match &block.kind {
            BlockKind::Container {
                kind: ContainerKind::Slot,
                children,
                ..
            } if idx == 0 => left.extend(children.iter()),
            BlockKind::Container {
                kind: ContainerKind::Slot,
                children,
                ..
            } => right.extend(children.iter()),
            _ if is_figure(block) => right.push(block),
            _ => left.push(block),
        }
    }
    check_region(&left, diags);
    check_region(&right, diags);
}

fn check_cards(body: &[&Block], diags: &mut Vec<Diagnostic>) {
    const RULE: &str = "a card slide draws `::: card` blocks only";
    for block in body {
        match &block.kind {
            BlockKind::Container {
                kind: ContainerKind::Card,
                attrs,
                children,
                ..
            } => {
                if children.is_empty()
                    && !attrs.contains_key("title")
                    && !attrs.contains_key("metric")
                {
                    not_drawn(block, "the card has no title, metric or text", diags);
                }
                only_text(children, "a card holds paragraphs and lists", diags);
            }
            BlockKind::Container {
                kind: ContainerKind::CardGrid,
                children,
                ..
            } => check_cards(&children.iter().collect::<Vec<_>>(), diags),
            _ => not_drawn(block, RULE, diags),
        }
    }
}
