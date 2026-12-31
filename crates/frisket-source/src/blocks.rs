//! Block-level parsers for directives, pipe tables, lists, and paragraphs.

use std::collections::BTreeMap;

use frisket_model::ast::{
    AttrValue, Block, BlockKind, ContainerKind, Inline, LeafKind, ListItem, TableAlign,
};
use frisket_model::diag::{Diagnostic, Fix};

use crate::attrs::{
    err, ordered_prefix_len, parse_id_and_attrs, span_from, split_first_word, starts_with_raw_html,
};
use crate::inline::{parse_inlines, refuse_inner_directive};
use crate::near::nearest;
use crate::parse::{LineRec, line_span, parse_blocks};
use crate::schema::{PLACES, check_attrs};

pub(crate) fn parse_directive(
    src: &str,
    lines: &[LineRec<'_>],
    pos: &mut usize,
    diags: &mut Vec<Diagnostic>,
) -> Option<Block> {
    let header_line = lines[*pos];
    let header = header_line.text.trim_start_matches(":::").trim();
    if header.is_empty() {
        diags.push(err(
            "S004",
            "unexpected closing `:::` without an open directive",
            Some(line_span(header_line)),
            Vec::new(),
        ));
        *pos += 1;
        return None;
    }
    let (kind_str, rest) = split_first_word(header);
    let (word_at, rest_at) = (
        header_line.text.find(kind_str).unwrap_or(0),
        header_line.text.trim_end().len() - rest.len(),
    );
    let known =
        container_kind(kind_str).is_some() || leaf_kind(kind_str).is_some() || kind_str == "table";
    if !known {
        diags.push(unknown_directive(kind_str, header_line.start + word_at));
        *pos += 1;
        return None;
    }
    let raw = parse_id_and_attrs(rest, header_line.start + rest_at, diags);
    let (id, attrs) = check_attrs(kind_str, raw, diags);
    if let Some(ckind) = container_kind(kind_str) {
        return Some(parse_container_dir(
            src,
            lines,
            pos,
            header_line,
            kind_str,
            ckind,
            id,
            attrs,
            diags,
        ));
    }
    if kind_str == "table" {
        return parse_table_dir(lines, pos, id, attrs, diags);
    }
    leaf_kind(kind_str).map(|lkind| parse_leaf_dir(pos, header_line, lkind, id, attrs))
}

fn unknown_directive(word: &str, lo: usize) -> Diagnostic {
    let names: Vec<&str> = PLACES
        .iter()
        .map(|p| p.name)
        .filter(|n| container_kind(n).is_some() || leaf_kind(n).is_some() || *n == "table")
        .collect();
    let span = span_from(lo, lo + word.len());
    let near = nearest(word, &names);
    let hint = near.map_or_else(String::new, |n| format!("; did you mean `{n}`?"));
    let fixes = near
        .map(|n| {
            vec![Fix {
                description: format!("rename `{word}` to `{n}`"),
                span,
                replacement: n.to_owned(),
            }]
        })
        .unwrap_or_default();
    err(
        "S009",
        &format!("unknown directive `::: {word}`{hint}"),
        Some(span),
        fixes,
    )
}

#[allow(clippy::too_many_arguments)]
fn parse_container_dir(
    src: &str,
    lines: &[LineRec<'_>],
    pos: &mut usize,
    header_line: LineRec<'_>,
    kind_str: &str,
    kind: ContainerKind,
    id: Option<String>,
    attrs: BTreeMap<String, AttrValue>,
    diags: &mut Vec<Diagnostic>,
) -> Block {
    *pos += 1;
    let children = parse_blocks(src, lines, pos, true, diags);
    let end_byte = if *pos < lines.len() && lines[*pos].text.trim() == ":::" {
        let eb = lines[*pos].end;
        *pos += 1;
        eb
    } else {
        diags.push(err(
            "S004",
            &format!("unclosed `::: {kind_str}` directive (missing closing `:::`)"),
            Some(line_span(header_line)),
            Vec::new(),
        ));
        lines.last().map_or(header_line.end, |l| l.end)
    };
    Block {
        span: span_from(header_line.start, end_byte),
        kind: BlockKind::Container {
            kind,
            id,
            attrs,
            children,
        },
    }
}

fn parse_leaf_dir(
    pos: &mut usize,
    header_line: LineRec<'_>,
    kind: LeafKind,
    id: Option<String>,
    attrs: BTreeMap<String, AttrValue>,
) -> Block {
    *pos += 1;
    Block {
        span: line_span(header_line),
        kind: BlockKind::Leaf {
            kind,
            id,
            attrs,
            body: None,
        },
    }
}

/// `::: table id { caption = "..." }`, one pipe table, `:::`: the way to name a table.
fn parse_table_dir(
    lines: &[LineRec<'_>],
    pos: &mut usize,
    id: Option<String>,
    mut attrs: BTreeMap<String, AttrValue>,
    diags: &mut Vec<Diagnostic>,
) -> Option<Block> {
    let header = lines[*pos];
    *pos += 1;
    skip_blank(lines, pos);
    let table = (*pos < lines.len() && is_pipe_table_start(lines, *pos))
        .then(|| parse_pipe_table(lines, pos, diags));
    skip_blank(lines, pos);
    let end = lines.get(*pos).filter(|l| l.text.trim() == ":::");
    let (Some(mut table), Some(end)) = (table, end) else {
        diags.push(err(
            "S017",
            "`::: table` holds one pipe table and closes with `:::`",
            Some(line_span(header)),
            Vec::new(),
        ));
        while *pos < lines.len() && lines[*pos].text.trim() != ":::" {
            *pos += 1;
        }
        *pos += 1;
        return None;
    };
    *pos += 1;
    table.span = span_from(header.start, end.end);
    if let BlockKind::PipeTable {
        id: table_id,
        caption,
        ..
    } = &mut table.kind
    {
        *table_id = id;
        if let Some(AttrValue::Str(words)) = attrs.remove("caption") {
            *caption = Some(words);
        }
    }
    Some(table)
}

fn skip_blank(lines: &[LineRec<'_>], pos: &mut usize) {
    while *pos < lines.len() && lines[*pos].text.trim().is_empty() {
        *pos += 1;
    }
}

fn container_kind(s: &str) -> Option<ContainerKind> {
    match s {
        "callout" => Some(ContainerKind::Callout),
        "theorem" => Some(ContainerKind::Theorem),
        "lemma" => Some(ContainerKind::Lemma),
        "proof" => Some(ContainerKind::Proof),
        "decision" => Some(ContainerKind::Decision),
        "figure-grid" => Some(ContainerKind::FigureGrid),
        "slide" => Some(ContainerKind::Slide),
        "slot" => Some(ContainerKind::Slot),
        "card" => Some(ContainerKind::Card),
        "card-grid" => Some(ContainerKind::CardGrid),
        "notes" => Some(ContainerKind::Notes),
        _ => None,
    }
}

fn leaf_kind(s: &str) -> Option<LeafKind> {
    match s {
        "figure" => Some(LeafKind::Figure),
        "asset" => Some(LeafKind::Asset),
        "divider" => Some(LeafKind::Divider),
        _ => None,
    }
}

pub(crate) fn is_pipe_table_start(lines: &[LineRec<'_>], pos: usize) -> bool {
    let t = lines[pos].text;
    t.starts_with('|')
        && t.ends_with('|')
        && pos + 1 < lines.len()
        && is_pipe_align_row(lines[pos + 1].text)
}

pub(crate) fn parse_pipe_table(
    lines: &[LineRec<'_>],
    pos: &mut usize,
    diags: &mut Vec<Diagnostic>,
) -> Block {
    let start_byte = lines[*pos].start;
    let headers = parse_pipe_row(lines[*pos], diags);
    *pos += 1;
    let aligns = parse_pipe_aligns(lines[*pos].text);
    let mut end_byte = lines[*pos].end;
    *pos += 1;
    let mut rows = Vec::new();
    while *pos < lines.len() && lines[*pos].text.starts_with('|') && lines[*pos].text.ends_with('|')
    {
        let row = parse_pipe_row(lines[*pos], diags);
        if row.len() > headers.len() {
            diags.push(err(
                "S017",
                &format!(
                    "this row has {} cells and the header {}; the cells past the last column would not be drawn (write a `|` inside a cell as words)",
                    row.len(),
                    headers.len()
                ),
                Some(line_span(lines[*pos])),
                Vec::new(),
            ));
        }
        rows.push(row);
        end_byte = lines[*pos].end;
        *pos += 1;
    }
    Block {
        span: span_from(start_byte, end_byte),
        kind: BlockKind::PipeTable {
            id: None,
            caption: None,
            headers,
            aligns,
            rows,
        },
    }
}

fn parse_pipe_row(line: LineRec<'_>, diags: &mut Vec<Diagnostic>) -> Vec<Vec<Inline>> {
    let inner = line.text.trim_start_matches('|');
    let mut at = line.start + line.text.len() - inner.len();
    inner
        .trim_end_matches('|')
        .split('|')
        .map(|cell| {
            let lo = at + cell.len() - cell.trim_start().len();
            at += cell.len() + 1;
            parse_inlines(cell.trim(), lo, diags)
        })
        .collect()
}

fn parse_pipe_aligns(line: &str) -> Vec<TableAlign> {
    line.trim_start_matches('|')
        .trim_end_matches('|')
        .split('|')
        .map(|cell| {
            let t = cell.trim();
            match (t.starts_with(':'), t.ends_with(':')) {
                (true, true) => TableAlign::Center,
                (false, true) => TableAlign::Right,
                _ => TableAlign::Left,
            }
        })
        .collect()
}

fn is_pipe_align_row(line: &str) -> bool {
    if !line.starts_with('|') || !line.ends_with('|') {
        return false;
    }
    let cells: Vec<&str> = line
        .trim_start_matches('|')
        .trim_end_matches('|')
        .split('|')
        .collect();
    !cells.is_empty()
        && cells.iter().all(|c| {
            let core = c.trim().trim_start_matches(':').trim_end_matches(':');
            core.len() >= 3 && core.bytes().all(|b| b == b'-')
        })
}

/// Deepest nesting level; a marker indented further stays at this depth.
const MAX_LIST_DEPTH: usize = 8;

/// An item as read: where its marker stands and its text with continuation lines joined.
struct RawItem {
    depth: u8,
    ordered: bool,
    text: String,
    offset: usize,
}

/// The marker of a list line: how far it is indented, whether it numbers, and where its text starts.
fn list_marker(line: &str) -> Option<(usize, bool, usize)> {
    let rest = line.trim_start_matches(' ');
    let indent = line.len() - rest.len();
    if rest.starts_with("- ") {
        return Some((indent, false, indent + 2));
    }
    ordered_prefix_len(rest).map(|len| (indent, true, indent + len))
}

/// Whether an indented line goes on with the text of the item above it.
fn continues_item(line: &str) -> bool {
    let rest = line.trim_start_matches(' ');
    line.len() - rest.len() >= 2
        && !rest.is_empty()
        && !starts_block(rest)
        && !starts_with_raw_html(rest)
}

/// A list and the lists indented under its items. `ordered` is the kind of the outermost items; a
/// marker of the other kind at the margin begins another list.
pub(crate) fn parse_list(
    lines: &[LineRec<'_>],
    pos: &mut usize,
    ordered: bool,
    diags: &mut Vec<Diagnostic>,
) -> Block {
    let start_byte = lines[*pos].start;
    let mut end_byte = lines[*pos].end;
    let mut raw: Vec<RawItem> = Vec::new();
    // The indentation of each open list.
    let mut indents = vec![0usize];
    while let Some(line) = lines.get(*pos) {
        match list_marker(line.text) {
            Some((0, kind, _)) if kind != ordered => break,
            Some((indent, kind, text_at)) => {
                while indents.len() > 1 && indents.last().is_some_and(|&open| indent < open) {
                    indents.pop();
                }
                let nests = indents.last().is_some_and(|&open| indent >= open + 2);
                if nests && !raw.is_empty() && indents.len() <= MAX_LIST_DEPTH {
                    indents.push(indent);
                }
                raw.push(RawItem {
                    depth: u8::try_from(indents.len() - 1).unwrap_or(u8::MAX),
                    ordered: kind,
                    text: line.text[text_at..].to_owned(),
                    offset: line.start + text_at,
                });
            }
            None => {
                let Some(item) = raw.last_mut().filter(|_| continues_item(line.text)) else {
                    break;
                };
                item.text.push(' ');
                item.text.push_str(line.text.trim_start_matches(' '));
            }
        }
        end_byte = line.end;
        *pos += 1;
    }
    let items = raw
        .into_iter()
        .map(|item| ListItem {
            depth: item.depth,
            ordered: item.ordered,
            inlines: parse_inlines(&item.text, item.offset, diags),
        })
        .collect();
    Block {
        span: span_from(start_byte, end_byte),
        kind: BlockKind::List { ordered, items },
    }
}

pub(crate) fn parse_paragraph(
    lines: &[LineRec<'_>],
    pos: &mut usize,
    stop_on_close_dir: bool,
    diags: &mut Vec<Diagnostic>,
) -> Block {
    let start_byte = lines[*pos].start;
    let mut end_byte = lines[*pos].end;
    let mut para_text = String::new();
    if lines[*pos].text.starts_with("{#") {
        diags.push(err(
            "S017",
            "an `{#id}` stands on a heading or `$$` line; a table takes its id from `::: table id` around it",
            Some(line_span(lines[*pos])),
            Vec::new(),
        ));
    }
    while *pos < lines.len() {
        let cur = lines[*pos];
        let t = cur.text.trim();
        if cur.text.starts_with(": ") {
            diags.push(err(
                "S017",
                "definition lists are not set; write `**Term.** meaning`, or a two-column table",
                Some(line_span(cur)),
                Vec::new(),
            ));
        }
        if t.is_empty()
            || (stop_on_close_dir && t == ":::")
            || starts_block(cur.text)
            || starts_with_raw_html(t)
        {
            break;
        }
        if !para_text.is_empty() {
            refuse_inner_directive(cur.text, cur.start, diags);
            para_text.push(' ');
        }
        para_text.push_str(cur.text);
        end_byte = cur.end;
        *pos += 1;
    }
    let inlines = parse_inlines(&para_text, start_byte, diags);
    Block {
        span: span_from(start_byte, end_byte),
        kind: BlockKind::Paragraph { inlines },
    }
}

fn starts_block(line: &str) -> bool {
    line.starts_with('#')
        || line.starts_with("```")
        || line.starts_with("$$")
        || line.starts_with(":::")
        || line.starts_with("- ")
        || ordered_prefix_len(line).is_some()
        || (line.starts_with('|') && line.ends_with('|'))
}
