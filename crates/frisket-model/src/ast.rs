//! Typed Abstract Syntax Tree for Frisket Mark (`frisket-mark/1`).

use std::collections::BTreeMap;

use crate::span::Span;
use serde::{Deserialize, Serialize};

/// Target page paper size.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PageSize {
    /// US Letter (`8.5 x 11 in`, `6.5 in` = `468 pt` = `624` Tympan scene units printable).
    #[default]
    Letter,
    /// ISO A4 (`210 x 297 mm`).
    A4,
    /// Wide landscape target (`1120` Tympan scene units).
    Wide,
    /// Google Docs Pageless target (`612 pt` = `816 px` = `816` Tympan units fluid reading width).
    Pageless,
}

/// Document frontmatter parsed from `+++ ... +++`.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub struct Frontmatter {
    pub title: Option<String>,
    pub subtitle: Option<String>,
    pub kit: String,
    pub page: PageSize,
    pub kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slide_size: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub columns: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub numbering: Option<bool>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub cite: BTreeMap<String, String>,
    pub meta: BTreeMap<String, String>,
}

/// Parsed Frisket Mark document.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Document {
    pub frontmatter: Frontmatter,
    pub blocks: Vec<Block>,
    pub source_len: u32,
}

/// Typed directive kinds.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ContainerKind {
    Callout,
    Theorem,
    Lemma,
    Proof,
    Decision,
    FigureGrid,
    Slide,
    Slot,
    Card,
    CardGrid,
    Notes,
}

/// Leaf directive kinds.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LeafKind {
    Figure,
    Asset,
    Divider,
}

/// Typed attribute value in `{ key = value }`.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum AttrValue {
    Str(String),
    Int(i64),
    Bool(bool),
    Ident(String),
}

/// Column alignment in a pipe table.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TableAlign {
    Left,
    Center,
    Right,
}

/// Block-level AST node with exact source byte span.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Block {
    pub span: Span,
    pub kind: BlockKind,
}

/// Variants of Frisket Mark blocks.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum BlockKind {
    Heading {
        level: u8,
        id: Option<String>,
        inlines: Vec<Inline>,
    },
    Paragraph {
        inlines: Vec<Inline>,
    },
    CodeFence {
        lang: Option<String>,
        attrs: BTreeMap<String, AttrValue>,
        code: String,
    },
    MathBlock {
        id: Option<String>,
        body: String,
    },
    Container {
        kind: ContainerKind,
        id: Option<String>,
        attrs: BTreeMap<String, AttrValue>,
        children: Vec<Block>,
    },
    Leaf {
        kind: LeafKind,
        id: Option<String>,
        attrs: BTreeMap<String, AttrValue>,
        body: Option<String>,
    },
    PipeTable {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        caption: Option<String>,
        headers: Vec<Vec<Inline>>,
        aligns: Vec<TableAlign>,
        rows: Vec<Vec<Vec<Inline>>>,
    },
    List {
        /// Whether the outermost items are numbered.
        ordered: bool,
        items: Vec<ListItem>,
    },
}

/// One item of a list, in source order; a nested list is the items of greater depth that follow.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct ListItem {
    /// `0` at the margin; at most one more than the item before it.
    pub depth: u8,
    /// Whether this item is numbered.
    pub ordered: bool,
    pub inlines: Vec<Inline>,
}

/// Typed reference namespace (`@ns:id`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RefNamespace {
    Sec,
    Fig,
    Tbl,
    Eq,
    Thm,
    Cite,
}

/// Inline AST node.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Inline {
    Text(String),
    Nbsp,
    Strong(Vec<Inline>),
    Emph(Vec<Inline>),
    Code(String),
    Math(String),
    Link {
        text: Vec<Inline>,
        url: String,
    },
    RoleSpan {
        text: Vec<Inline>,
        attrs: BTreeMap<String, AttrValue>,
    },
    CrossRef {
        ns: RefNamespace,
        id: String,
        span: Span,
    },
}
