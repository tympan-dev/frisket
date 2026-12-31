//! Attribute map parsing, trailing ID extraction, and low-level syntax helpers.

use std::collections::BTreeMap;

use frisket_model::ast::AttrValue;
use frisket_model::diag::{Diagnostic, Fix, Severity};
use frisket_model::span::Span;

use crate::schema::check_attrs;

pub(crate) fn split_trailing_id(s: &str) -> (&str, Option<String>) {
    let t = s.trim_end();
    if let Some(open) = t.rfind("{#") {
        if t.ends_with('}') && open > 0 && t.as_bytes()[open - 1] == b' ' {
            let id = t[open + 2..t.len() - 1].trim().to_owned();
            return (t[..open].trim_end(), Some(id));
        }
        if open == 0 && t.ends_with('}') {
            let id = t[2..t.len() - 1].trim().to_owned();
            return ("", Some(id));
        }
    }
    (t, None)
}

/// The language and attributes after the opening backticks; `s` begins at byte `base`.
pub(crate) fn parse_fence_header(
    s: &str,
    base: usize,
    diags: &mut Vec<Diagnostic>,
) -> (Option<String>, BTreeMap<String, AttrValue>) {
    let lead = s.trim_start();
    if lead.is_empty() {
        return (None, BTreeMap::new());
    }
    let word = if lead.starts_with('{') {
        ""
    } else {
        split_first_word(lead).0
    };
    let rest = &lead[word.len()..];
    let raw = parse_id_and_attrs(rest, base + s.len() - rest.len(), diags);
    let (_, attrs) = check_attrs("code", raw, diags);
    let lang = Some(word.to_owned()).filter(|w| !w.is_empty());
    (lang, attrs)
}

/// One `key = value` as written, with its place.
pub(crate) struct RawPair {
    pub(crate) key: String,
    pub(crate) key_span: Span,
    pub(crate) value: AttrValue,
    pub(crate) value_span: Span,
    pub(crate) written: String,
}

/// What stands after a directive word, before it is checked against its place.
#[derive(Default)]
pub(crate) struct RawAttrs {
    pub(crate) id: Option<(String, Span)>,
    pub(crate) pairs: Vec<RawPair>,
}

/// Parse `[id] [{ ... }]`, where `s` begins at byte `base` of the source.
pub(crate) fn parse_id_and_attrs(s: &str, base: usize, diags: &mut Vec<Diagnostic>) -> RawAttrs {
    let mut raw = RawAttrs::default();
    let brace = s.find('{');
    let before = brace.map_or(s, |at| &s[..at]);
    if !before.trim().is_empty() {
        let lo = base + (before.len() - before.trim_start().len());
        let id = before.trim().to_owned();
        let span = span_from(lo, lo + id.len());
        raw.id = Some((id, span));
    }
    let Some(at) = brace else {
        return raw;
    };
    let attr_str = s[at..].trim_end();
    if !attr_str.ends_with('}') {
        diags.push(err(
            "S007",
            "unclosed attribute map (`{...}`)",
            Some(span_from(base + at, base + at + 1)),
            Vec::new(),
        ));
        return raw;
    }
    for (offset, pair) in split_attr_pairs(&attr_str[1..attr_str.len() - 1]) {
        let lo = base + at + 1 + offset + (pair.len() - pair.trim_start().len());
        parse_single_attr(pair.trim(), lo, &mut raw, diags);
    }
    raw
}

/// Parse one trimmed item of an attribute map that begins at byte `lo`.
fn parse_single_attr(p: &str, lo: usize, raw: &mut RawAttrs, diags: &mut Vec<Diagnostic>) {
    if p.is_empty() {
        return;
    }
    if let Some(hash_id) = p.strip_prefix('#') {
        raw.id = Some((hash_id.to_owned(), span_from(lo, lo + p.len())));
        return;
    }
    let Some((k, v)) = p.split_once('=') else {
        diags.push(err(
            "S007",
            &format!("malformed attribute `{p}`; write `key = value`"),
            Some(span_from(lo, lo + p.len())),
            Vec::new(),
        ));
        return;
    };
    let val_str = v.trim();
    let val = if val_str.starts_with('"') && val_str.ends_with('"') && val_str.len() >= 2 {
        AttrValue::Str(
            val_str[1..val_str.len() - 1]
                .replace("\\\"", "\"")
                .replace("\\\\", "\\"),
        )
    } else if val_str == "true" {
        AttrValue::Bool(true)
    } else if val_str == "false" {
        AttrValue::Bool(false)
    } else if let Ok(n) = val_str.parse::<i64>() {
        AttrValue::Int(n)
    } else {
        AttrValue::Ident(val_str.to_owned())
    };
    let val_lo = lo + p.len() - v.trim_start().len();
    raw.pairs.push(RawPair {
        key: k.trim().to_owned(),
        key_span: span_from(lo, lo + k.trim_end().len()),
        value: val,
        value_span: span_from(val_lo, val_lo + val_str.len()),
        written: val_str.to_owned(),
    });
}

/// Split at commas outside strings, with the byte offset of each item.
fn split_attr_pairs(s: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut in_str = false;
    let mut esc = false;
    for (idx, ch) in s.char_indices() {
        if esc {
            esc = false;
        } else if in_str {
            if ch == '\\' {
                esc = true;
            } else if ch == '"' {
                in_str = false;
            }
        } else if ch == '"' {
            in_str = true;
        } else if ch == ',' {
            out.push((start, &s[start..idx]));
            start = idx + 1;
        }
    }
    if !s[start..].trim().is_empty() {
        out.push((start, &s[start..]));
    }
    out
}

pub(crate) fn split_first_word(s: &str) -> (&str, &str) {
    match s.find(char::is_whitespace) {
        Some(idx) => (&s[..idx], s[idx..].trim_start()),
        None => (s, ""),
    }
}

pub(crate) fn ordered_prefix_len(s: &str) -> Option<usize> {
    let dlen = s.bytes().take_while(u8::is_ascii_digit).count();
    if dlen > 0
        && s.as_bytes().get(dlen) == Some(&b'.')
        && s.as_bytes().get(dlen + 1) == Some(&b' ')
    {
        Some(dlen + 2)
    } else {
        None
    }
}

pub(crate) fn starts_with_raw_html(s: &str) -> bool {
    if s.starts_with("<!--") {
        return true;
    }
    if let Some(after) = s.strip_prefix('<') {
        let first = after
            .strip_prefix('/')
            .unwrap_or(after)
            .as_bytes()
            .first()
            .copied();
        return matches!(first, Some(b'a'..=b'z' | b'A'..=b'Z'));
    }
    false
}

pub(crate) fn span_from(start: usize, end: usize) -> Span {
    Span {
        lo: u32::try_from(start).unwrap_or(u32::MAX),
        hi: u32::try_from(end).unwrap_or(u32::MAX),
    }
}

pub(crate) fn err(code: &str, msg: &str, span: Option<Span>, fixes: Vec<Fix>) -> Diagnostic {
    Diagnostic {
        code: code.to_owned(),
        severity: Severity::Error,
        message: msg.to_owned(),
        span,
        fixes,
    }
}
