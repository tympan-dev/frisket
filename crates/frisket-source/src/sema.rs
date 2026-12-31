//! Static semantic checker driven by `frisket-kernel::sema`.

use std::collections::BTreeSet;

use frisket_kernel::sema::{
    BLOCK_CALLOUT, BLOCK_CODE_OR_MATH, BLOCK_DOCUMENT, BLOCK_FIGURE, BLOCK_FIGURE_GRID,
    BLOCK_HEADING, BLOCK_LIST, BLOCK_PARAGRAPH, containment_ok, heading_step_ok,
};
use frisket_model::ast::{
    Block, BlockKind, ContainerKind, Document, Inline, LeafKind, RefNamespace,
};
use frisket_model::diag::{Diagnostic, Severity};

use crate::drawn::check_drawn;

/// Validate heading steps, regular-tree containment, duplicate IDs, and typed `@ns:id` references.
#[must_use]
pub fn check_semantics(doc: &Document) -> Vec<Diagnostic> {
    let mut diags = Vec::new();
    let mut declared: BTreeSet<(RefNamespace, String)> = BTreeSet::new();
    for cite_key in doc.frontmatter.cite.keys() {
        declared.insert((RefNamespace::Cite, cite_key.clone()));
    }
    let mut prev_heading: u8 = 0;

    collect_and_check_blocks(
        &doc.blocks,
        BLOCK_DOCUMENT,
        &mut prev_heading,
        &mut declared,
        &mut diags,
    );

    check_refs_in_blocks(&doc.blocks, &declared, &mut diags);
    check_drawn(doc, &mut diags);
    diags
}

fn block_role(kind: &BlockKind) -> u8 {
    match kind {
        BlockKind::Heading { .. } => BLOCK_HEADING,
        BlockKind::Paragraph { .. } => BLOCK_PARAGRAPH,
        BlockKind::CodeFence { .. } | BlockKind::MathBlock { .. } => BLOCK_CODE_OR_MATH,
        BlockKind::Container {
            kind: ContainerKind::FigureGrid,
            ..
        } => BLOCK_FIGURE_GRID,
        BlockKind::Container { .. } => BLOCK_CALLOUT,
        BlockKind::Leaf {
            kind: LeafKind::Figure | LeafKind::Asset,
            ..
        } => BLOCK_FIGURE,
        BlockKind::Leaf { .. } | BlockKind::PipeTable { .. } => BLOCK_CALLOUT,
        BlockKind::List { .. } => BLOCK_LIST,
    }
}

fn collect_and_check_blocks(
    blocks: &[Block],
    parent_role: u8,
    prev_heading: &mut u8,
    declared: &mut BTreeSet<(RefNamespace, String)>,
    diags: &mut Vec<Diagnostic>,
) {
    for block in blocks {
        let child_role = block_role(&block.kind);
        if !containment_ok(parent_role, child_role) {
            diags.push(Diagnostic {
                code: "R002".to_owned(),
                severity: Severity::Error,
                message: "block is not permitted inside this parent container".to_owned(),
                span: Some(block.span),
                fixes: Vec::new(),
            });
        }

        match &block.kind {
            BlockKind::Heading { level, id, .. } => {
                if !heading_step_ok(*prev_heading, *level) {
                    diags.push(Diagnostic {
                        code: "R001".to_owned(),
                        severity: Severity::Error,
                        message: format!(
                            "heading level H{level} skips a level after H{}",
                            *prev_heading
                        ),
                        span: Some(block.span),
                        fixes: Vec::new(),
                    });
                }
                *prev_heading = *level;
                if let Some(id_str) = id {
                    register_id(RefNamespace::Sec, id_str, block.span, declared, diags);
                }
            }
            BlockKind::MathBlock {
                id: Some(id_str), ..
            } => {
                register_id(RefNamespace::Eq, id_str, block.span, declared, diags);
            }
            BlockKind::Container {
                kind, id, children, ..
            } => {
                if let Some(id_str) = id {
                    let ns = match kind {
                        ContainerKind::Theorem | ContainerKind::Lemma => RefNamespace::Thm,
                        ContainerKind::FigureGrid => RefNamespace::Fig,
                        _ => RefNamespace::Sec,
                    };
                    register_id(ns, id_str, block.span, declared, diags);
                }
                if matches!(
                    kind,
                    ContainerKind::Slide
                        | ContainerKind::Slot
                        | ContainerKind::Card
                        | ContainerKind::CardGrid
                ) {
                    let mut local_heading = 0u8;
                    collect_and_check_blocks(
                        children,
                        BLOCK_DOCUMENT,
                        &mut local_heading,
                        declared,
                        diags,
                    );
                } else {
                    collect_and_check_blocks(children, child_role, prev_heading, declared, diags);
                }
            }
            BlockKind::Leaf {
                kind,
                id: Some(id_str),
                ..
            } => {
                let ns = match kind {
                    LeafKind::Figure | LeafKind::Asset => RefNamespace::Fig,
                    LeafKind::Table => RefNamespace::Tbl,
                    LeafKind::Divider => RefNamespace::Sec,
                };
                register_id(ns, id_str, block.span, declared, diags);
            }
            _ => {}
        }
    }
}

fn register_id(
    ns: RefNamespace,
    id: &str,
    span: frisket_model::span::Span,
    declared: &mut BTreeSet<(RefNamespace, String)>,
    diags: &mut Vec<Diagnostic>,
) {
    if !declared.insert((ns, id.to_owned())) {
        diags.push(Diagnostic {
            code: "R004".to_owned(),
            severity: Severity::Error,
            message: format!("duplicate anchor id `{id}` in namespace {ns:?}"),
            span: Some(span),
            fixes: Vec::new(),
        });
    }
}

fn check_refs_in_blocks(
    blocks: &[Block],
    declared: &BTreeSet<(RefNamespace, String)>,
    diags: &mut Vec<Diagnostic>,
) {
    for block in blocks {
        match &block.kind {
            BlockKind::Heading { inlines, .. } | BlockKind::Paragraph { inlines } => {
                check_refs_in_inlines(inlines, declared, diags);
            }
            BlockKind::Container { children, .. } => {
                check_refs_in_blocks(children, declared, diags);
            }
            BlockKind::PipeTable { headers, rows, .. } => {
                for cell in headers {
                    check_refs_in_inlines(cell, declared, diags);
                }
                for row in rows {
                    for cell in row {
                        check_refs_in_inlines(cell, declared, diags);
                    }
                }
            }
            BlockKind::List { items, .. } => {
                for item in items {
                    check_refs_in_inlines(item, declared, diags);
                }
            }
            _ => {}
        }
    }
}

fn check_refs_in_inlines(
    inlines: &[Inline],
    declared: &BTreeSet<(RefNamespace, String)>,
    diags: &mut Vec<Diagnostic>,
) {
    for inline in inlines {
        match inline {
            Inline::Strong(inner)
            | Inline::Emph(inner)
            | Inline::Link { text: inner, .. }
            | Inline::RoleSpan { text: inner, .. } => {
                check_refs_in_inlines(inner, declared, diags);
            }
            Inline::CrossRef { ns, id, span } if !declared.contains(&(*ns, id.clone())) => {
                diags.push(Diagnostic {
                    code: "R003".to_owned(),
                    severity: Severity::Error,
                    message: format!("unresolved reference `@{}:{id}`", ns_str(*ns)),
                    span: Some(*span),
                    fixes: Vec::new(),
                });
            }
            _ => {}
        }
    }
}

fn ns_str(ns: RefNamespace) -> &'static str {
    match ns {
        RefNamespace::Sec => "sec",
        RefNamespace::Fig => "fig",
        RefNamespace::Tbl => "tbl",
        RefNamespace::Eq => "eq",
        RefNamespace::Thm => "thm",
        RefNamespace::Cite => "cite",
    }
}
