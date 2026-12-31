//! Compiled-in authoring manuals (`frisket guide [slides|blocks]`). Every example in them is run by
//! `crates/frisket-engine/tests/guide.rs`, which also fails when a kind, an attribute or a
//! frontmatter key is in no example.

/// The document manual (`frisket guide`).
pub const GUIDE: &str = include_str!("../../../docs/guide/documents.md");

/// The slide deck manual (`frisket guide slides`).
pub const GUIDE_SLIDES: &str = include_str!("../../../docs/guide/slides.md");

/// Every kind of block and every attribute (`frisket guide blocks`).
pub const GUIDE_BLOCKS: &str = include_str!("../../../docs/guide/blocks.md");

/// The manual a topic word names.
#[must_use]
pub fn guide_topic(topic: &str) -> Option<&'static str> {
    match topic {
        "" | "docs" | "documents" => Some(GUIDE),
        "slides" | "deck" => Some(GUIDE_SLIDES),
        "blocks" => Some(GUIDE_BLOCKS),
        _ => None,
    }
}
