//! The blocks a document is laid out from: its own, with a caption line above each named table and
//! the list of cited sources at the end.

use frisket_model::ast::{Block, BlockKind, Document, Inline, ListItem};
use frisket_model::span::Span;

/// One block to lay out.
pub(crate) struct Laid {
    pub(crate) block: Block,
    /// Stays with the block after it.
    pub(crate) keep_with_next: bool,
    /// A heading that takes no section number.
    pub(crate) unnumbered: bool,
}

impl Laid {
    fn plain(block: Block) -> Self {
        Self {
            block,
            keep_with_next: false,
            unnumbered: false,
        }
    }
}

/// Expand a document into what is laid out.
pub(crate) fn expand(doc: &Document) -> Vec<Laid> {
    let mut out = Vec::new();
    let mut table = 0u32;
    for block in &doc.blocks {
        if let BlockKind::PipeTable { id, caption, .. } = &block.kind
            && (id.is_some() || caption.is_some())
        {
            table += 1;
            out.push(table_caption(table, caption.as_deref(), block.span));
        }
        out.push(Laid::plain(block.clone()));
    }
    if !doc.frontmatter.cite.is_empty() {
        references(doc, &mut out);
    }
    out
}

fn table_caption(number: u32, caption: Option<&str>, span: Span) -> Laid {
    let mut inlines = vec![Inline::Strong(vec![Inline::Text(format!(
        "Table\u{00A0}{number}"
    ))])];
    if let Some(words) = caption {
        inlines.push(Inline::Text(format!(": {words}")));
    }
    let kind = BlockKind::Paragraph { inlines };
    Laid {
        keep_with_next: true,
        ..Laid::plain(Block { span, kind })
    }
}

/// The sources of `[cite]`, in the order of the numbers `@cite:key` prints.
fn references(doc: &Document, out: &mut Vec<Laid>) {
    let span = Span::default();
    let heading = BlockKind::Heading {
        level: 1,
        id: None,
        inlines: vec![Inline::Text("References".to_owned())],
    };
    out.push(Laid {
        unnumbered: true,
        ..Laid::plain(Block {
            span,
            kind: heading,
        })
    });
    let items = doc
        .frontmatter
        .cite
        .values()
        .map(|entry| ListItem {
            depth: 0,
            ordered: true,
            inlines: vec![Inline::Text(entry.clone())],
        })
        .collect();
    let kind = BlockKind::List {
        ordered: true,
        items,
    };
    out.push(Laid::plain(Block { span, kind }));
}
