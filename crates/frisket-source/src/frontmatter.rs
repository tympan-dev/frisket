//! The `+++` TOML frontmatter: its keys, and the place of anything wrong in it.

use frisket_model::ast::Frontmatter;
use frisket_model::diag::{Diagnostic, Fix};
use frisket_model::span::Span;

use crate::attrs::{err, span_from};
use crate::near::nearest;
use crate::parse::{LineRec, RawFrontmatter, line_span};

/// Every key the frontmatter takes; `cite` and `meta` are tables.
pub const FRONTMATTER_KEYS: &[&str] = &[
    "title",
    "subtitle",
    "kit",
    "page",
    "kind",
    "theme",
    "slide_size",
    "columns",
    "numbering",
    "cite",
    "meta",
];

pub(crate) fn parse_frontmatter(
    src: &str,
    lines: &[LineRec<'_>],
    pos: &mut usize,
    diags: &mut Vec<Diagnostic>,
) -> Option<Frontmatter> {
    let default_fm = Frontmatter {
        kit: "frisket".to_owned(),
        ..Frontmatter::default()
    };
    if *pos >= lines.len() || lines[*pos].text != "+++" {
        return Some(default_fm);
    }
    let start_line = *pos;
    *pos += 1;
    let body_start = lines.get(*pos).map_or(src.len(), |l| l.start);
    let closed = (*pos..lines.len()).find(|&idx| lines[idx].text == "+++");
    let Some(end_line) = closed else {
        diags.push(err(
            "S003",
            "unclosed TOML frontmatter (`+++`)",
            Some(line_span(lines[start_line])),
            Vec::new(),
        ));
        return None;
    };
    let body = &lines[start_line + 1..end_line];
    let toml_text = &src[body_start..lines[end_line].start];
    *pos = end_line + 1;
    let table = match toml::from_str::<toml::Table>(toml_text) {
        Ok(table) => table,
        Err(e) => {
            diags.push(toml_error(&e, body_start, lines[start_line]));
            return Some(default_fm);
        }
    };
    let mut unknown = false;
    for name in table
        .keys()
        .filter(|k| !FRONTMATTER_KEYS.contains(&k.as_str()))
    {
        unknown = true;
        diags.push(unknown_key(
            name,
            key_span(body, name).unwrap_or_else(|| line_span(lines[start_line])),
        ));
    }
    if unknown {
        return Some(default_fm);
    }
    match toml::from_str::<RawFrontmatter>(toml_text) {
        Ok(raw) => Some(raw.into_frontmatter()),
        Err(e) => {
            diags.push(toml_error(&e, body_start, lines[start_line]));
            Some(default_fm)
        }
    }
}

fn toml_error(e: &toml::de::Error, body_start: usize, fence: LineRec<'_>) -> Diagnostic {
    let span = e.span().map_or_else(
        || line_span(fence),
        |r| span_from(body_start + r.start, body_start + r.end),
    );
    err(
        "S005",
        &format!(
            "invalid TOML frontmatter: {}",
            e.message().replace('\n', " ")
        ),
        Some(span),
        Vec::new(),
    )
}

fn unknown_key(name: &str, span: Span) -> Diagnostic {
    let Some(good) = nearest(name, FRONTMATTER_KEYS) else {
        return err(
            "S005",
            &format!(
                "unknown frontmatter key `{name}`; it takes `{}`",
                FRONTMATTER_KEYS.join("`, `")
            ),
            Some(span),
            Vec::new(),
        );
    };
    err(
        "S005",
        &format!("unknown frontmatter key `{name}`; did you mean `{good}`?"),
        Some(span),
        vec![Fix {
            description: format!("rename `{name}` to `{good}`"),
            span,
            replacement: good.to_owned(),
        }],
    )
}

/// Where the key (or table header) `name` is written among the frontmatter lines.
pub(crate) fn key_span(body: &[LineRec<'_>], name: &str) -> Option<Span> {
    for line in body {
        let trimmed = line.text.trim_start();
        let opened = trimmed.trim_start_matches(['[', '"']);
        let Some(rest) = opened.strip_prefix(name) else {
            continue;
        };
        if rest.trim_start().starts_with(['=', ']', '"', '.']) {
            let lo = line.start + line.text.len() - opened.len();
            return Some(span_from(lo, lo + name.len()));
        }
    }
    None
}
