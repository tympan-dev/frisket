//! Phase 1 deterministic LL(1) block parser matching `docs/spec/grammar.ebnf`.

use std::collections::BTreeMap;

use frisket_kernel::syntax::{ByteSpan, spans_ordered};
use frisket_model::ast::{Block, BlockKind, Document, Frontmatter, PageSize};
use frisket_model::diag::{Diagnostic, Fix, Severity};
use frisket_model::span::Span;
use serde::Deserialize;

use crate::attrs::{
    err, ordered_prefix_len, parse_fence_header, span_from, split_trailing_id, starts_with_raw_html,
};
use crate::blocks::{
    is_pipe_table_start, parse_bullet_list, parse_directive, parse_ordered_list, parse_paragraph,
    parse_pipe_table,
};
use crate::inline::parse_inlines;

/// Maximum admitted source size (4 MiB).
pub const MAX_SOURCE_BYTES: usize = 4 * 1024 * 1024;

/// The keys an author may write in the frontmatter. The shape is locked: a change to it is a
/// change to the source language (`docs/spec/grammar.ebnf`).
#[tauten::persisted]
#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct RawFrontmatter {
    title: Option<String>,
    subtitle: Option<String>,
    kit: Option<String>,
    page: Option<PageSize>,
    kind: Option<String>,
    theme: Option<String>,
    slide_size: Option<String>,
    columns: Option<u8>,
    numbering: Option<bool>,
    #[serde(default)]
    cite: BTreeMap<String, String>,
    #[serde(default)]
    meta: BTreeMap<String, String>,
}

#[derive(Clone, Copy)]
pub(crate) struct LineRec<'a> {
    pub(crate) start: usize,
    pub(crate) end: usize,
    pub(crate) text: &'a str,
}

/// Parse a Frisket Mark document, returning the AST (if structurally valid) and all syntax findings.
#[must_use]
pub fn parse_document(src: &str) -> (Option<Document>, Vec<Diagnostic>) {
    let mut diags = Vec::new();
    if src.len() > MAX_SOURCE_BYTES {
        diags.push(err("S001", "source exceeds 4 MiB limit", None, Vec::new()));
        return (None, diags);
    }
    check_raw_tabs(src, &mut diags);

    let lines = split_lines(src);
    let mut pos = 0usize;
    let Some(frontmatter) = parse_frontmatter(src, &lines, &mut pos, &mut diags) else {
        return (None, diags);
    };

    let blocks = parse_blocks(src, &lines, &mut pos, false, &mut diags);
    let source_len = u32::try_from(src.len()).unwrap_or(u32::MAX);
    let kernel_spans: Vec<ByteSpan> = blocks.iter().map(|b| b.span.into()).collect();
    if !spans_ordered(&kernel_spans, source_len) {
        diags.push(err(
            "S099",
            "internal span ordering violation",
            None,
            Vec::new(),
        ));
    }

    let doc = if diags.iter().any(|d| d.severity == Severity::Error) {
        None
    } else {
        Some(Document {
            frontmatter,
            blocks,
            source_len,
        })
    };
    (doc, diags)
}

fn check_raw_tabs(src: &str, diags: &mut Vec<Diagnostic>) {
    for (idx, b) in src.bytes().enumerate() {
        if b == b'\t' {
            let lo = u32::try_from(idx).unwrap_or(u32::MAX);
            let span = Span {
                lo,
                hi: lo.saturating_add(1),
            };
            diags.push(err(
                "S002",
                "raw tab character is forbidden in Frisket Mark; use spaces",
                Some(span),
                vec![Fix {
                    description: "replace tab with two spaces".to_owned(),
                    span,
                    replacement: "  ".to_owned(),
                }],
            ));
        }
    }
}

fn parse_frontmatter(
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
    let toml_text = &src[body_start..lines[end_line].start];
    *pos = end_line + 1;
    match toml::from_str::<RawFrontmatter>(toml_text) {
        Ok(raw) => Some(Frontmatter {
            title: raw.title,
            subtitle: raw.subtitle,
            kit: raw.kit.unwrap_or_else(|| "frisket".to_owned()),
            page: raw.page.unwrap_or_default(),
            kind: raw.kind,
            theme: raw.theme,
            slide_size: raw.slide_size,
            columns: raw.columns,
            numbering: raw.numbering,
            cite: raw.cite,
            meta: raw.meta,
        }),
        Err(e) => {
            if let Some(diag) = diagnose_frontmatter_typo(&lines[start_line + 1..end_line]) {
                diags.push(diag);
            } else {
                diags.push(err(
                    "S005",
                    &format!("invalid TOML frontmatter: {e}"),
                    Some(span_from(lines[start_line].start, lines[end_line].end)),
                    Vec::new(),
                ));
            }
            Some(default_fm)
        }
    }
}

fn diagnose_frontmatter_typo(fm_lines: &[LineRec<'_>]) -> Option<Diagnostic> {
    const TYPOS: &[(&str, &str)] = &[
        ("slide_aspect", "slide_size"),
        ("aspect", "slide_size"),
        ("page_size", "page"),
        ("paper", "page"),
        ("cols", "columns"),
    ];
    for line in fm_lines {
        let trimmed = line.text.trim_start();
        let indent = line.text.len() - trimmed.len();
        let Some((lhs, _)) = trimmed.split_once('=') else {
            continue;
        };
        let key = lhs.trim();
        for &(bad, good) in TYPOS {
            if key == bad {
                let lo = line.start + indent;
                let span = span_from(lo, lo + bad.len());
                return Some(err(
                    "S005",
                    &format!("unknown frontmatter key `{bad}`; did you mean `{good}`?"),
                    Some(span),
                    vec![Fix {
                        description: format!("rename `{bad}` to `{good}`"),
                        span,
                        replacement: good.to_owned(),
                    }],
                ));
            }
        }
    }
    None
}

fn split_lines(src: &str) -> Vec<LineRec<'_>> {
    let mut out = Vec::new();
    let bytes = src.as_bytes();
    let mut start = 0usize;
    for (i, &b) in bytes.iter().enumerate() {
        if b == b'\n' {
            let line_end = if i > start && bytes[i - 1] == b'\r' {
                i - 1
            } else {
                i
            };
            out.push(LineRec {
                start,
                end: i + 1,
                text: &src[start..line_end],
            });
            start = i + 1;
        }
    }
    if start < bytes.len() {
        out.push(LineRec {
            start,
            end: bytes.len(),
            text: &src[start..],
        });
    }
    out
}

pub(crate) fn parse_blocks(
    src: &str,
    lines: &[LineRec<'_>],
    pos: &mut usize,
    stop_on_close_dir: bool,
    diags: &mut Vec<Diagnostic>,
) -> Vec<Block> {
    let mut blocks = Vec::new();
    while *pos < lines.len() {
        let trimmed = lines[*pos].text.trim();
        if trimmed.is_empty() {
            *pos += 1;
            continue;
        }
        if stop_on_close_dir && trimmed == ":::" {
            break;
        }
        if let Some(block) = parse_next_block(src, lines, pos, stop_on_close_dir, diags) {
            blocks.push(block);
        }
    }
    blocks
}

fn parse_next_block(
    src: &str,
    lines: &[LineRec<'_>],
    pos: &mut usize,
    stop_on_close_dir: bool,
    diags: &mut Vec<Diagnostic>,
) -> Option<Block> {
    let line = lines[*pos];
    if starts_with_raw_html(line.text.trim()) {
        diags.push(err(
            "S008",
            "raw HTML is forbidden in Frisket Mark; use typed `:::` blocks",
            Some(line_span(line)),
            Vec::new(),
        ));
        *pos += 1;
        return None;
    }
    if line.text.starts_with('#') && is_heading_prefix(line.text) {
        return parse_heading(line, pos, diags);
    }
    if line.text.starts_with("```") {
        return Some(parse_code_fence(lines, pos, diags));
    }
    if line.text.starts_with("$$") {
        return Some(parse_math_block(lines, pos, diags));
    }
    if line.text.starts_with(":::") {
        return parse_directive(src, lines, pos, diags);
    }
    if is_pipe_table_start(lines, *pos) {
        return Some(parse_pipe_table(lines, pos, diags));
    }
    if line.text.starts_with("- ") {
        return Some(parse_bullet_list(lines, pos, diags));
    }
    if ordered_prefix_len(line.text).is_some() {
        return Some(parse_ordered_list(lines, pos, diags));
    }
    Some(parse_paragraph(lines, pos, stop_on_close_dir, diags))
}

fn is_heading_prefix(text: &str) -> bool {
    let hashes = text.bytes().take_while(|&b| b == b'#').count();
    text.as_bytes().get(hashes) == Some(&b' ')
}

fn parse_heading(line: LineRec<'_>, pos: &mut usize, diags: &mut Vec<Diagnostic>) -> Option<Block> {
    *pos += 1;
    let hashes = line.text.bytes().take_while(|&b| b == b'#').count();
    if hashes > 3 {
        diags.push(err(
            "S014",
            "heading depth > 3 (`####`) is forbidden; restructure under `###`",
            Some(line_span(line)),
            Vec::new(),
        ));
        return None;
    }
    let (title_part, id) = split_trailing_id(&line.text[hashes + 1..]);
    let inlines = parse_inlines(title_part, line.start + hashes + 1, diags);
    Some(Block {
        span: line_span(line),
        kind: BlockKind::Heading {
            level: u8::try_from(hashes).unwrap_or(3),
            id,
            inlines,
        },
    })
}

fn parse_code_fence(lines: &[LineRec<'_>], pos: &mut usize, diags: &mut Vec<Diagnostic>) -> Block {
    let line = lines[*pos];
    let after = line.text.strip_prefix("```").unwrap_or("");
    let (lang, attrs) = parse_fence_header(after.trim(), line.start + 3, diags);
    *pos += 1;
    let (code_lines, end_byte, closed) = collect_fenced(lines, pos, "```", line.end);
    if !closed {
        diags.push(err(
            "S003",
            "unclosed code fence (` ``` `)",
            Some(line_span(line)),
            Vec::new(),
        ));
    }
    Block {
        span: span_from(line.start, end_byte),
        kind: BlockKind::CodeFence {
            lang,
            attrs,
            code: code_lines.join("\n"),
        },
    }
}

fn parse_math_block(lines: &[LineRec<'_>], pos: &mut usize, diags: &mut Vec<Diagnostic>) -> Block {
    let line = lines[*pos];
    let after = line.text.strip_prefix("$$").unwrap_or("");
    let (_, raw_id) = split_trailing_id(after.trim());
    let id = raw_id.map(|s| s.strip_prefix("eq:").unwrap_or(&s).to_owned());
    *pos += 1;
    let (math_lines, end_byte, closed) = collect_fenced(lines, pos, "$$", line.end);
    if !closed {
        diags.push(err(
            "S003",
            "unclosed display math block (`$$`)",
            Some(line_span(line)),
            Vec::new(),
        ));
    }
    Block {
        span: span_from(line.start, end_byte),
        kind: BlockKind::MathBlock {
            id,
            body: math_lines.join("\n"),
        },
    }
}

fn collect_fenced<'a>(
    lines: &[LineRec<'a>],
    pos: &mut usize,
    fence: &str,
    default_end: usize,
) -> (Vec<&'a str>, usize, bool) {
    let mut body = Vec::new();
    let mut end_byte = default_end;
    while *pos < lines.len() {
        if lines[*pos].text.trim() == fence {
            end_byte = lines[*pos].end;
            *pos += 1;
            return (body, end_byte, true);
        }
        body.push(lines[*pos].text);
        end_byte = lines[*pos].end;
        *pos += 1;
    }
    (body, end_byte, false)
}

pub(crate) fn line_span(line: LineRec<'_>) -> Span {
    span_from(line.start, line.end)
}
