//! Canonical printer for Frisket Mark (`parse(fmt(ast)) == Ok(ast)`).

use std::collections::BTreeMap;

use frisket_model::ast::{
    AttrValue, Block, BlockKind, ContainerKind, Document, Inline, LeafKind, ListItem, PageSize,
    RefNamespace, TableAlign,
};

/// Render a [`Document`] into canonical Frisket Mark text.
#[must_use]
pub fn fmt_document(doc: &Document) -> String {
    let mut out = String::new();
    fmt_frontmatter(&doc.frontmatter, &mut out);
    for block in &doc.blocks {
        out.push('\n');
        fmt_block(block, &mut out);
    }
    out
}

fn fmt_frontmatter(fm: &frisket_model::ast::Frontmatter, out: &mut String) {
    out.push_str("+++\n");
    if let Some(title) = &fm.title {
        out.push_str(&format!("title = {}\n", quote_str(title)));
    }
    if let Some(subtitle) = &fm.subtitle {
        out.push_str(&format!("subtitle = {}\n", quote_str(subtitle)));
    }
    out.push_str(&format!("kit = {}\n", quote_str(&fm.kit)));
    let page = match fm.page {
        PageSize::Letter => "letter",
        PageSize::A4 => "a4",
        PageSize::Wide => "wide",
        PageSize::Pageless => "pageless",
    };
    // A deck takes its size from `slide_size`; the parser refuses `page` there.
    if fm.kind.as_deref() != Some("deck") {
        out.push_str(&format!("page = \"{page}\"\n"));
    }
    if let Some(kind) = &fm.kind {
        out.push_str(&format!("kind = {}\n", quote_str(kind)));
    }
    if let Some(theme) = &fm.theme {
        out.push_str(&format!("theme = {}\n", quote_str(theme)));
    }
    if let Some(slide_size) = &fm.slide_size {
        out.push_str(&format!("slide_size = {}\n", quote_str(slide_size)));
    }
    if let Some(cols) = fm.columns {
        out.push_str(&format!("columns = {cols}\n"));
    }
    if let Some(numbering) = fm.numbering {
        out.push_str(&format!("numbering = {numbering}\n"));
    }
    if !fm.cite.is_empty() {
        out.push_str("\n[cite]\n");
        for (k, v) in &fm.cite {
            out.push_str(&format!("{k} = {}\n", quote_str(v)));
        }
    }
    if !fm.meta.is_empty() {
        out.push_str("\n[meta]\n");
        for (k, v) in &fm.meta {
            out.push_str(&format!("{k} = {}\n", quote_str(v)));
        }
    }
    out.push_str("+++\n");
}

fn fmt_block(block: &Block, out: &mut String) {
    match &block.kind {
        BlockKind::Heading { level, id, inlines } => {
            fmt_heading(*level, id.as_deref(), inlines, out)
        }
        BlockKind::Paragraph { inlines } => {
            fmt_inlines(inlines, out);
            out.push('\n');
        }
        BlockKind::CodeFence { lang, attrs, code } => {
            fmt_code_fence(lang.as_deref(), attrs, code, out)
        }
        BlockKind::MathBlock { id, body } => fmt_math_block(id.as_deref(), body, out),
        BlockKind::Container {
            kind,
            id,
            attrs,
            children,
        } => {
            fmt_container(*kind, id.as_deref(), attrs, children, out);
        }
        BlockKind::Leaf {
            kind, id, attrs, ..
        } => fmt_leaf(*kind, id.as_deref(), attrs, out),
        BlockKind::PipeTable {
            id,
            caption,
            headers,
            aligns,
            rows,
        } => {
            let named = id.is_some() || caption.is_some();
            if named {
                fmt_table_open(id.as_deref(), caption.as_deref(), out);
            }
            fmt_pipe_table(headers, aligns, rows, out);
            if named {
                out.push_str(":::\n");
            }
        }
        BlockKind::List { items, .. } => fmt_list(items, out),
    }
}

fn fmt_heading(level: u8, id: Option<&str>, inlines: &[Inline], out: &mut String) {
    for _ in 0..level {
        out.push('#');
    }
    out.push(' ');
    fmt_inlines(inlines, out);
    if let Some(id_str) = id {
        out.push_str(&format!(" {{#{id_str}}}"));
    }
    out.push('\n');
}

fn fmt_code_fence(
    lang: Option<&str>,
    attrs: &BTreeMap<String, AttrValue>,
    code: &str,
    out: &mut String,
) {
    out.push_str("```");
    if let Some(l) = lang {
        out.push_str(l);
    }
    if !attrs.is_empty() {
        out.push(' ');
        fmt_attrs(attrs, out);
    }
    out.push('\n');
    if !code.is_empty() {
        out.push_str(code);
        out.push('\n');
    }
    out.push_str("```\n");
}

fn fmt_math_block(id: Option<&str>, body: &str, out: &mut String) {
    out.push_str("$$");
    if let Some(id_str) = id {
        out.push_str(&format!(" {{#{id_str}}}"));
    }
    out.push('\n');
    if !body.is_empty() {
        out.push_str(body);
        out.push('\n');
    }
    out.push_str("$$\n");
}

fn fmt_container(
    kind: ContainerKind,
    id: Option<&str>,
    attrs: &BTreeMap<String, AttrValue>,
    children: &[Block],
    out: &mut String,
) {
    let k = match kind {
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
    };
    out.push_str(&format!("::: {k}"));
    if let Some(id_str) = id {
        out.push_str(&format!(" {id_str}"));
    }
    if !attrs.is_empty() {
        out.push(' ');
        fmt_attrs(attrs, out);
    }
    out.push('\n');
    for (idx, child) in children.iter().enumerate() {
        if idx > 0 {
            out.push('\n');
        }
        fmt_block(child, out);
    }
    out.push_str(":::\n");
}

fn fmt_leaf(
    kind: LeafKind,
    id: Option<&str>,
    attrs: &BTreeMap<String, AttrValue>,
    out: &mut String,
) {
    let k = match kind {
        LeafKind::Figure => "figure",
        LeafKind::Asset => "asset",
        LeafKind::Divider => "divider",
    };
    out.push_str(&format!("::: {k}"));
    if let Some(id_str) = id {
        out.push_str(&format!(" {id_str}"));
    }
    if !attrs.is_empty() {
        out.push(' ');
        fmt_attrs(attrs, out);
    }
    out.push('\n');
}

fn fmt_table_open(id: Option<&str>, caption: Option<&str>, out: &mut String) {
    out.push_str("::: table");
    if let Some(id_str) = id {
        out.push_str(&format!(" {id_str}"));
    }
    if let Some(words) = caption {
        out.push_str(&format!(" {{ caption = {} }}", quote_str(words)));
    }
    out.push('\n');
}

fn fmt_pipe_table(
    headers: &[Vec<Inline>],
    aligns: &[TableAlign],
    rows: &[Vec<Vec<Inline>>],
    out: &mut String,
) {
    fmt_pipe_row(headers, out);
    out.push('|');
    for align in aligns {
        let s = match align {
            TableAlign::Left => " --- |",
            TableAlign::Center => " :---: |",
            TableAlign::Right => " ---: |",
        };
        out.push_str(s);
    }
    out.push('\n');
    for row in rows {
        fmt_pipe_row(row, out);
    }
}

fn fmt_list(items: &[ListItem], out: &mut String) {
    // The number reached in each open list.
    let mut numbers: Vec<u32> = Vec::new();
    for item in items {
        let depth = usize::from(item.depth);
        numbers.resize(depth + 1, 0);
        numbers[depth] += 1;
        for _ in 0..depth {
            out.push_str("  ");
        }
        if item.ordered {
            out.push_str(&format!("{}. ", numbers[depth]));
        } else {
            out.push_str("- ");
        }
        fmt_inlines(&item.inlines, out);
        out.push('\n');
    }
}

fn fmt_pipe_row(cells: &[Vec<Inline>], out: &mut String) {
    out.push('|');
    for cell in cells {
        out.push(' ');
        fmt_inlines(cell, out);
        out.push_str(" |");
    }
    out.push('\n');
}

fn fmt_attrs(attrs: &BTreeMap<String, AttrValue>, out: &mut String) {
    out.push_str("{ ");
    for (idx, (k, v)) in attrs.iter().enumerate() {
        if idx > 0 {
            out.push_str(", ");
        }
        out.push_str(k);
        out.push_str(" = ");
        match v {
            AttrValue::Str(s) => out.push_str(&quote_str(s)),
            AttrValue::Int(n) => out.push_str(&n.to_string()),
            AttrValue::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            AttrValue::Ident(id) => out.push_str(id),
        }
    }
    out.push_str(" }");
}

fn fmt_inlines(inlines: &[Inline], out: &mut String) {
    for inline in inlines {
        match inline {
            Inline::Text(t) => fmt_escaped_text(t, out),
            Inline::Nbsp => out.push('~'),
            Inline::Strong(inner) => {
                out.push_str("**");
                fmt_inlines(inner, out);
                out.push_str("**");
            }
            Inline::Emph(inner) => {
                out.push('*');
                fmt_inlines(inner, out);
                out.push('*');
            }
            Inline::Code(c) => {
                out.push('`');
                out.push_str(c);
                out.push('`');
            }
            Inline::Math(m) => {
                out.push('$');
                out.push_str(m);
                out.push('$');
            }
            Inline::Link { text, url } => {
                out.push('[');
                fmt_inlines(text, out);
                out.push_str("](");
                out.push_str(url);
                out.push(')');
            }
            Inline::RoleSpan { text, attrs } => {
                out.push('[');
                fmt_inlines(text, out);
                out.push(']');
                fmt_attrs(attrs, out);
            }
            Inline::CrossRef { ns, id, .. } => {
                let ns_s = match ns {
                    RefNamespace::Sec => "sec",
                    RefNamespace::Fig => "fig",
                    RefNamespace::Tbl => "tbl",
                    RefNamespace::Eq => "eq",
                    RefNamespace::Thm => "thm",
                    RefNamespace::Cite => "cite",
                };
                out.push_str(&format!("@{ns_s}:{id}"));
            }
        }
    }
}

fn fmt_escaped_text(t: &str, out: &mut String) {
    for ch in t.chars() {
        if matches!(ch, '\\' | '*' | '`' | '$' | '[' | '~') {
            out.push('\\');
        }
        out.push(ch);
    }
}

fn quote_str(s: &str) -> String {
    let escaped = s.replace('\\', "\\\\").replace('"', "\\\"");
    format!("\"{escaped}\"")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::parse_document;
    use crate::sema::check_semantics;

    #[test]
    fn canonical_roundtrip_and_sema() {
        let sample = "\
+++
title = \"Order Pipeline v2\"
subtitle = \"Cut p99 settlement latency below 400 ms\"
kit = \"frisket\"
page = \"letter\"
kind = \"rfc\"

[meta]
author = \"Tarek\"
status = \"Accepted\"
+++

# Architecture {#arch}

See @fig:pipeline and @sec:arch for the 50~ms budget with **bold**, *italic*, `code`, and [Accepted]{ badge = jade }.

::: callout { role = decision, title = \"TL;DR\" }
We replace polling with an event-driven queue.
:::

::: figure pipeline { src = \"figures/pipeline.toml\", caption = \"End-to-end order pipeline\" }

| Stage | Current | Target |
| --- | ---: | ---: |
| Ingest | 180~ms | 40~ms |
| Settlement | 3900~ms | 280~ms |
";
        let (doc, diags) = parse_document(sample);
        assert!(diags.is_empty(), "unexpected syntax diags: {diags:?}");
        let doc = doc.expect("parsed document");
        let sema_diags = check_semantics(&doc);
        assert!(
            sema_diags.is_empty(),
            "unexpected sema diags: {sema_diags:?}"
        );

        let formatted = fmt_document(&doc);
        let (doc2, diags2) = parse_document(&formatted);
        assert!(diags2.is_empty(), "reparse diags: {diags2:?}");
        let doc2 = doc2.expect("reparsed document");
        assert_eq!(formatted, fmt_document(&doc2));
    }

    #[test]
    fn rejects_html_tabs_h4_and_bad_refs() {
        let bad = "# Top\n\n### Skipped\n\n#### TooDeep\n\n<div>raw</div>\n\n\tindented\n\nSee @fig:missing and [bare.\n";
        let (_, diags) = parse_document(bad);
        let codes: Vec<&str> = diags.iter().map(|d| d.code.as_str()).collect();
        assert!(codes.contains(&"S002"), "expected S002 tab: {codes:?}");
        assert!(
            codes.contains(&"S006"),
            "expected S006 bare bracket: {codes:?}"
        );
        assert!(codes.contains(&"S008"), "expected S008 raw html: {codes:?}");
        assert!(codes.contains(&"S014"), "expected S014 H4+: {codes:?}");

        let bad_sema = "# Top\n\n### Skipped\n\nSee @fig:missing.\n";
        let (doc, sdiags) = parse_document(bad_sema);
        assert!(sdiags.is_empty());
        let rdiags = check_semantics(&doc.unwrap());
        let rcodes: Vec<&str> = rdiags.iter().map(|d| d.code.as_str()).collect();
        assert!(
            rcodes.contains(&"R001"),
            "expected R001 heading jump: {rcodes:?}"
        );
        assert!(
            rcodes.contains(&"R003"),
            "expected R003 missing ref: {rcodes:?}"
        );
    }
}
