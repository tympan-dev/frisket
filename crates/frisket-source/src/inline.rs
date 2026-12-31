//! Phase 2 bounded LL(2) inline parser matching `docs/spec/grammar.ebnf`.

use frisket_model::ast::{Inline, RefNamespace};
use frisket_model::diag::{Diagnostic, Fix};
use frisket_model::span::Span;

use crate::attrs::{err, parse_id_and_attrs, span_from, starts_with_raw_html};
use crate::schema::check_attrs;

pub(crate) fn parse_inlines(
    text: &str,
    base_offset: usize,
    diags: &mut Vec<Diagnostic>,
) -> Vec<Inline> {
    let mut out = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0usize;
    let mut buf = String::new();
    refuse_inner_directive(text, base_offset, diags);

    while i < bytes.len() {
        let b = bytes[i];
        if b == b'\\' && i + 1 < bytes.len() && bytes[i + 1].is_ascii() {
            buf.push(bytes[i + 1] as char);
            i += 2;
            continue;
        }
        if let Some((inline, next_i)) = try_parse_special(text, bytes, i, base_offset, diags) {
            flush(&mut buf, &mut out);
            if let Some(node) = inline {
                out.push(node);
            }
            i = next_i;
            continue;
        }
        if let Some(ch) = text[i..].chars().next() {
            buf.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }

    flush(&mut buf, &mut out);
    out
}

/// A directive opens only at the start of a line of its own. Anywhere text is read (a table cell,
/// a list item, a heading, an indented line) its words would be printed, so it is refused.
pub(crate) fn refuse_inner_directive(text: &str, base_offset: usize, diags: &mut Vec<Diagnostic>) {
    let lead = text.trim_start();
    if !lead.starts_with(":::") {
        return;
    }
    let lo = base_offset + text.len() - lead.len();
    diags.push(err(
        "S017",
        "a `:::` directive cannot stand in a table cell, a list item, a heading or an indented line; put it on lines of its own, and for a figure in a table use `::: figure-grid`",
        Some(span_from(lo, lo + 3)),
        Vec::new(),
    ));
}

fn flush(buf: &mut String, out: &mut Vec<Inline>) {
    if !buf.is_empty() {
        out.push(Inline::Text(std::mem::take(buf)));
    }
}

fn try_parse_special(
    text: &str,
    bytes: &[u8],
    i: usize,
    base_offset: usize,
    diags: &mut Vec<Diagnostic>,
) -> Option<(Option<Inline>, usize)> {
    match bytes[i] {
        b'<' if starts_with_raw_html(&text[i..]) => {
            let lo = u32::try_from(base_offset + i).unwrap_or(u32::MAX);
            diags.push(err(
                "S008",
                "raw inline HTML is forbidden in Frisket Mark",
                Some(Span {
                    lo,
                    hi: lo.saturating_add(1),
                }),
                Vec::new(),
            ));
            Some((None, i + 1))
        }
        b'~' => Some((Some(Inline::Nbsp), i + 1)),
        b'*' => Some(parse_star(text, bytes, i, base_offset, diags)),
        b'`' => Some(parse_delimited_raw(
            text,
            i,
            base_offset,
            '`',
            "inline code",
            Inline::Code,
            diags,
        )),
        b'$' => Some(parse_delimited_raw(
            text,
            i,
            base_offset,
            '$',
            "inline math",
            Inline::Math,
            diags,
        )),
        b'[' => Some(parse_bracket(text, bytes, i, base_offset, diags)),
        b'@' => parse_cross_ref(&text[i..]).map(|(ns, id, consumed)| {
            let span = span_from(base_offset + i, base_offset + i + consumed);
            (Some(Inline::CrossRef { ns, id, span }), i + consumed)
        }),
        _ => None,
    }
}

fn parse_star(
    text: &str,
    bytes: &[u8],
    i: usize,
    base_offset: usize,
    diags: &mut Vec<Diagnostic>,
) -> (Option<Inline>, usize) {
    let lo = u32::try_from(base_offset + i).unwrap_or(u32::MAX);
    if bytes.get(i + 1) == Some(&b'*') {
        if let Some(rel_end) = text[i + 2..].find("**") {
            let inner = parse_inlines(&text[i + 2..i + 2 + rel_end], base_offset + i + 2, diags);
            return (Some(Inline::Strong(inner)), i + 2 + rel_end + 2);
        }
        diags.push(err(
            "S003",
            "unclosed strong delimiter (`**`)",
            Some(Span { lo, hi: lo + 2 }),
            Vec::new(),
        ));
        return (None, i + 2);
    }
    if let Some(rel_end) = text[i + 1..].find('*') {
        let inner = parse_inlines(&text[i + 1..i + 1 + rel_end], base_offset + i + 1, diags);
        return (Some(Inline::Emph(inner)), i + 1 + rel_end + 1);
    }
    diags.push(err(
        "S003",
        "unclosed emphasis delimiter (`*`)",
        Some(Span { lo, hi: lo + 1 }),
        Vec::new(),
    ));
    (None, i + 1)
}

fn parse_delimited_raw(
    text: &str,
    i: usize,
    base_offset: usize,
    delim: char,
    label: &str,
    wrap: fn(String) -> Inline,
    diags: &mut Vec<Diagnostic>,
) -> (Option<Inline>, usize) {
    if let Some(rel_end) = text[i + 1..].find(delim) {
        return (
            Some(wrap(text[i + 1..i + 1 + rel_end].to_owned())),
            i + 1 + rel_end + 1,
        );
    }
    let lo = u32::try_from(base_offset + i).unwrap_or(u32::MAX);
    diags.push(err(
        "S003",
        &format!("unclosed {label} delimiter (`{delim}`)"),
        Some(Span { lo, hi: lo + 1 }),
        Vec::new(),
    ));
    (None, i + 1)
}

fn parse_bracket(
    text: &str,
    bytes: &[u8],
    i: usize,
    base_offset: usize,
    diags: &mut Vec<Diagnostic>,
) -> (Option<Inline>, usize) {
    if text[i..].starts_with("[^")
        && let Some(rel_end) = text[i + 2..].find(']')
    {
        let end = i + 2 + rel_end + 1;
        diags.push(err(
            "S017",
            "footnotes are not set; put the note in the text in parentheses, or cite a source with `@cite:key` and `[cite]` in the frontmatter",
            Some(span_from(base_offset + i, base_offset + end)),
            Vec::new(),
        ));
        return (None, end);
    }
    if i == 0 && is_checkbox(text) {
        diags.push(err(
            "S017",
            "checklists are not set; write `- To do: ...` or `- Done: ...`, or a table with a status badge",
            Some(span_from(base_offset, base_offset + 3)),
            Vec::new(),
        ));
        return (None, 3);
    }
    if let Some(close_br) = text[i + 1..].find(']') {
        let after_idx = i + 1 + close_br + 1;
        let inner = &text[i + 1..i + 1 + close_br];
        if bytes.get(after_idx) == Some(&b'(')
            && let Some(close_par) = text[after_idx + 1..].find(')')
        {
            let url = text[after_idx + 1..after_idx + 1 + close_par].to_owned();
            let parsed = parse_inlines(inner, base_offset + i + 1, diags);
            return (
                Some(Inline::Link { text: parsed, url }),
                after_idx + 1 + close_par + 1,
            );
        }
        if bytes.get(after_idx) == Some(&b'{')
            && let Some(close_cur) = text[after_idx + 1..].find('}')
        {
            let attr_src = &text[after_idx..=after_idx + 1 + close_cur];
            let raw = parse_id_and_attrs(attr_src, base_offset + after_idx, diags);
            let (_, attrs) = check_attrs("span", raw, diags);
            let parsed = parse_inlines(inner, base_offset + i + 1, diags);
            return (
                Some(Inline::RoleSpan {
                    text: parsed,
                    attrs,
                }),
                after_idx + 1 + close_cur + 1,
            );
        }
    }
    let lo = u32::try_from(base_offset + i).unwrap_or(u32::MAX);
    let span = Span {
        lo,
        hi: lo.saturating_add(1),
    };
    diags.push(err(
        "S006",
        "bare `[` must be followed by `(url)` or `{attrs}`; escape literal brackets as `\\[`",
        Some(span),
        vec![Fix {
            description: "escape literal `[`".to_owned(),
            span,
            replacement: "\\[".to_owned(),
        }],
    ));
    (None, i + 1)
}

/// `[ ]` or `[x]` standing before words.
fn is_checkbox(text: &str) -> bool {
    ["[ ]", "[x]", "[X]"].iter().any(|mark| {
        text.strip_prefix(mark)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
    })
}

fn parse_cross_ref(s: &str) -> Option<(RefNamespace, String, usize)> {
    let rest = s.strip_prefix('@')?;
    let colon = rest.find(':')?;
    let ns = match &rest[..colon] {
        "sec" => RefNamespace::Sec,
        "fig" => RefNamespace::Fig,
        "tbl" => RefNamespace::Tbl,
        "eq" => RefNamespace::Eq,
        "thm" => RefNamespace::Thm,
        "cite" => RefNamespace::Cite,
        _ => return None,
    };
    let after_colon = &rest[colon + 1..];
    let id_len = after_colon
        .bytes()
        .take_while(|b| b.is_ascii_alphanumeric() || *b == b'-' || *b == b'_')
        .count();
    if id_len == 0 {
        return None;
    }
    Some((ns, after_colon[..id_len].to_owned(), 1 + colon + 1 + id_len))
}
