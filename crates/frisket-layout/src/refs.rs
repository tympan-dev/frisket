//! Auto-numbering reference table and inline-to-run lowering.

use std::collections::BTreeMap;

use frisket_model::ast::{
    AttrValue, BlockKind, ContainerKind, Document, Inline, LeafKind, RefNamespace,
};
use frisket_model::layout::{PlacedRun, RunStyle};

use crate::microtype::typeset_prose;

pub(crate) struct RefLabels {
    labels: BTreeMap<(RefNamespace, String), String>,
}

impl RefLabels {
    pub(crate) fn build(doc: &Document) -> Self {
        let mut labels = BTreeMap::new();
        for (idx, cite_key) in doc.frontmatter.cite.keys().enumerate() {
            labels.insert(
                (RefNamespace::Cite, cite_key.clone()),
                format!("[{}]", idx + 1),
            );
        }
        let numbered = sections_numbered(doc);
        let (mut h1, mut h2, mut h3) = (0u32, 0u32, 0u32);
        let (mut fig_n, mut tbl_n, mut eq_n, mut thm_n) = (0u32, 0u32, 0u32, 0u32);

        for block in &doc.blocks {
            let (ns, id, label) = match &block.kind {
                BlockKind::Heading { level, id, inlines } => {
                    bump_heading(*level, &mut h1, &mut h2, &mut h3);
                    // Without numbers a section is referred to by its title.
                    let label = if numbered {
                        format!("Section\u{00A0}{}", format_section_num(*level, h1, h2, h3))
                    } else {
                        let empty = Self {
                            labels: BTreeMap::new(),
                        };
                        flatten_runs(&inlines_to_runs(inlines, &empty))
                    };
                    (RefNamespace::Sec, id, label)
                }
                BlockKind::Leaf {
                    kind: LeafKind::Figure | LeafKind::Asset,
                    id,
                    ..
                }
                | BlockKind::Container {
                    kind: ContainerKind::FigureGrid,
                    id,
                    ..
                } => {
                    fig_n += 1;
                    (RefNamespace::Fig, id, format!("Figure\u{00A0}{fig_n}"))
                }
                BlockKind::PipeTable { id, caption, .. } if id.is_some() || caption.is_some() => {
                    tbl_n += 1;
                    (RefNamespace::Tbl, id, format!("Table\u{00A0}{tbl_n}"))
                }
                BlockKind::MathBlock { id, .. } if id.is_some() => {
                    eq_n += 1;
                    (RefNamespace::Eq, id, format!("Eq.\u{00A0}({eq_n})"))
                }
                BlockKind::Container { kind, id, .. }
                    if matches!(kind, ContainerKind::Theorem | ContainerKind::Lemma) =>
                {
                    thm_n += 1;
                    let word = if *kind == ContainerKind::Lemma {
                        "Lemma"
                    } else {
                        "Theorem"
                    };
                    (RefNamespace::Thm, id, format!("{word}\u{00A0}{thm_n}"))
                }
                _ => continue,
            };
            if let Some(id) = id {
                labels.insert((ns, id.clone()), label);
            }
        }
        Self { labels }
    }

    pub(crate) fn resolve(&self, ns: RefNamespace, id: &str) -> String {
        self.labels
            .get(&(ns, id.to_owned()))
            .cloned()
            .unwrap_or_else(|| format!("@{ns:?}:{id}"))
    }
}

/// Whether headings carry numbers: as `numbering` says, else in a paper.
pub(crate) fn sections_numbered(doc: &Document) -> bool {
    doc.frontmatter
        .numbering
        .unwrap_or_else(|| doc.frontmatter.kind.as_deref() == Some("paper"))
}

pub(crate) fn bump_heading(level: u8, h1: &mut u32, h2: &mut u32, h3: &mut u32) {
    match level {
        1 => {
            *h1 += 1;
            *h2 = 0;
            *h3 = 0;
        }
        2 => {
            *h2 += 1;
            *h3 = 0;
        }
        _ => *h3 += 1,
    }
}

/// Format section number string (or empty string when section numbering is disabled).
pub(crate) fn format_section_num_opt(
    numbered: bool,
    level: u8,
    h1: u32,
    h2: u32,
    h3: u32,
) -> String {
    if !numbered {
        return String::new();
    }
    format_section_num(level, h1, h2, h3)
}

/// Returns `(space_before, space_after, font_size_sub, line_height_sub)` for a heading level.
pub(crate) fn heading_metrics(
    level: u8,
    kit: &frisket_model::layout::KitSpec,
) -> (i32, i32, i32, i32) {
    let s = &kit.scale;
    match level {
        1 => (
            s.h1_before_sub,
            s.h1_after_sub,
            s.h1_size_sub,
            frisket_kernel::pt_to_sub(21),
        ),
        2 => (
            s.h2_before_sub,
            s.h2_after_sub,
            s.h2_size_sub,
            frisket_kernel::pt_to_sub(18),
        ),
        _ => (
            s.h3_before_sub,
            s.h3_after_sub,
            s.h3_size_sub,
            frisket_kernel::pt_to_sub(15),
        ),
    }
}

pub(crate) fn format_section_num(level: u8, h1: u32, h2: u32, h3: u32) -> String {
    match level {
        1 => format!("{h1}"),
        2 => format!("{h1}.{h2}"),
        _ => format!("{h1}.{h2}.{h3}"),
    }
}

pub(crate) fn inlines_to_runs(inlines: &[Inline], refs: &RefLabels) -> Vec<PlacedRun> {
    let mut out = Vec::new();
    push_inlines(inlines, RunStyle::Regular, None, refs, &mut out);
    out
}

fn push_inlines(
    inlines: &[Inline],
    style: RunStyle,
    role: Option<String>,
    refs: &RefLabels,
    out: &mut Vec<PlacedRun>,
) {
    for inline in inlines {
        match inline {
            Inline::Text(t) => out.push(PlacedRun {
                text: typeset_prose(t),
                style,
                role: role.clone(),
                width_sub: 0,
            }),
            Inline::Nbsp => out.push(PlacedRun {
                text: "\u{00A0}".to_owned(),
                style,
                role: role.clone(),
                width_sub: 0,
            }),
            Inline::Strong(inner) => push_inlines(inner, RunStyle::Bold, role.clone(), refs, out),
            Inline::Emph(inner) => push_inlines(inner, RunStyle::Italic, role.clone(), refs, out),
            Inline::Code(c) => out.push(PlacedRun {
                text: c.clone(),
                style: RunStyle::Code,
                role: None,
                width_sub: 0,
            }),
            Inline::Math(m) => out.push(PlacedRun {
                text: m.clone(),
                style: RunStyle::Math,
                role: None,
                width_sub: 0,
            }),
            Inline::Link { text, .. } => {
                push_inlines(text, RunStyle::Link, Some("blue".to_owned()), refs, out)
            }
            Inline::RoleSpan { text, attrs } => {
                push_role_span(text, attrs, style, &role, refs, out)
            }
            Inline::CrossRef { ns, id, .. } => out.push(PlacedRun {
                text: refs.resolve(*ns, id),
                style: RunStyle::Link,
                role: Some("blue".to_owned()),
                width_sub: 0,
            }),
        }
    }
}

fn push_role_span(
    text: &[Inline],
    attrs: &BTreeMap<String, AttrValue>,
    style: RunStyle,
    role: &Option<String>,
    refs: &RefLabels,
    out: &mut Vec<PlacedRun>,
) {
    if let Some(AttrValue::Ident(brole) | AttrValue::Str(brole)) = attrs.get("badge") {
        let label = flatten_runs(&inlines_to_runs(text, refs));
        out.push(PlacedRun {
            text: label,
            style: RunStyle::Badge,
            role: Some(brole.clone()),
            width_sub: 0,
        });
    } else if let Some(AttrValue::Ident(crole) | AttrValue::Str(crole)) = attrs
        .get("service")
        .or_else(|| attrs.get("code"))
        .or_else(|| attrs.get("chip"))
    {
        let label = flatten_runs(&inlines_to_runs(text, refs));
        out.push(PlacedRun {
            text: label,
            style: RunStyle::Code,
            role: Some(crole.clone()),
            width_sub: 0,
        });
    } else {
        push_inlines(text, style, role.clone(), refs, out);
    }
}

pub(crate) fn flatten_runs(runs: &[PlacedRun]) -> String {
    let mut out = String::new();
    for r in runs {
        out.push_str(&r.text);
    }
    out
}
