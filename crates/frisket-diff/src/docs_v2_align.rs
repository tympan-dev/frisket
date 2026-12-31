//! Structural paragraph & table collectors and named-style alignment for Docs v2 (`#36`).

use std::collections::BTreeMap;

use frisket_model::layout::{
    KitSpec, PlacedDoc, PlacedKind, format_figure_caption, format_heading_plain,
    format_subfigure_caption,
};
use frisket_model::patch::{DocTextStyle, LiveDocBlock, LiveTableCell};

use crate::docs_styles::{body_text_style, flatten_lines_with_runs};

pub(crate) struct TargetPara {
    pub named_style: &'static str,
    pub text: String,
    pub style: DocTextStyle,
}

pub(crate) struct TargetTable {
    pub rows: u32,
    pub cols: u32,
    pub cells: BTreeMap<(u32, u32), String>,
}

pub(crate) struct LivePara<'a> {
    pub start_index: u32,
    pub end_index: u32,
    pub named_style: &'a str,
    pub text: &'a str,
}

pub(crate) struct LiveTable<'a> {
    pub rows: u32,
    pub cols: u32,
    pub cells: &'a [LiveTableCell],
}

/// Collects every non-spacer body paragraph emitted by `docs_empty` in exact document order,
/// preserving `named_style` (`TITLE`, `SUBTITLE`, `HEADING_1..3`, `NORMAL_TEXT`).
pub(crate) fn collect_target_paragraphs(doc: &PlacedDoc, kit: &KitSpec) -> Vec<TargetPara> {
    let mut out = Vec::new();
    let body_st = body_text_style(kit);
    for b in &doc.blocks {
        match &b.kind {
            PlacedKind::TitleBanner {
                eyebrow,
                title,
                subtitle,
                ..
            } => {
                if let Some(eb) = eyebrow {
                    let mut st = body_st.clone();
                    st.font_family = kit.fonts.heading.clone();
                    st.bold = true;
                    out.push(TargetPara {
                        named_style: "NORMAL_TEXT",
                        text: eb.to_uppercase(),
                        style: st,
                    });
                }
                let mut h = body_st.clone();
                h.font_family = kit.fonts.heading.clone();
                h.bold = true;
                out.push(TargetPara {
                    named_style: "TITLE",
                    text: title.replace('\n', " ").trim().to_owned(),
                    style: h,
                });
                if let Some(sub) = subtitle {
                    out.push(TargetPara {
                        named_style: "SUBTITLE",
                        text: sub.replace('\n', " ").trim().to_owned(),
                        style: body_st.clone(),
                    });
                }
            }
            PlacedKind::Heading {
                level,
                number,
                text,
                ..
            } => {
                let mut h = body_st.clone();
                h.font_family = kit.fonts.heading.clone();
                h.bold = true;
                let named_style = match level {
                    1 => "HEADING_1",
                    2 => "HEADING_2",
                    _ => "HEADING_3",
                };
                out.push(TargetPara {
                    named_style,
                    text: format_heading_plain(number, text),
                    style: h,
                });
            }
            PlacedKind::Paragraph { lines } => {
                let (txt, _) = flatten_lines_with_runs(lines, kit);
                out.push(TargetPara {
                    named_style: "NORMAL_TEXT",
                    text: txt,
                    style: body_st.clone(),
                });
            }
            PlacedKind::List { items, .. } => {
                for item in items {
                    let (txt, _) = flatten_lines_with_runs(&item.lines, kit);
                    out.push(TargetPara {
                        named_style: "NORMAL_TEXT",
                        text: txt,
                        style: body_st.clone(),
                    });
                }
            }
            PlacedKind::Figure {
                number, caption, ..
            }
            | PlacedKind::FigureGrid {
                number, caption, ..
            } if !caption.is_empty() => {
                out.push(TargetPara {
                    named_style: "NORMAL_TEXT",
                    text: format_figure_caption(number, caption),
                    style: body_st.clone(),
                });
            }
            _ => {}
        }
    }
    out
}

/// Aligns live non-empty paragraphs against target paragraphs using `named_style` anchors so
/// optional paragraphs (such as `TitleBanner.eyebrow` or captions) never shift headings onto prose.
pub(crate) fn align_paragraphs<'a>(
    live: &'a [LivePara<'a>],
    target: &'a [TargetPara],
) -> Vec<(&'a LivePara<'a>, &'a TargetPara)> {
    let mut pairs = Vec::new();
    let mut t_idx = 0usize;
    for lp in live {
        if t_idx >= target.len() {
            break;
        }
        if lp.named_style == target[t_idx].named_style {
            pairs.push((lp, &target[t_idx]));
            t_idx += 1;
            continue;
        }
        // Look ahead for a matching structural anchor (`TITLE`, `SUBTITLE`, `HEADING_*`).
        if let Some(rel) = target[t_idx..]
            .iter()
            .position(|tp| tp.named_style == lp.named_style)
        {
            t_idx += rel;
            pairs.push((lp, &target[t_idx]));
            t_idx += 1;
        }
    }
    pairs
}

/// Collects every table-backed block emitted by `docs_empty` (`[meta]`, `Code`, `Math`,
/// `Callout`, pipe `Table`, `FigureGrid`) in document order so table pairing never shifts.
pub(crate) fn collect_target_tables(doc: &PlacedDoc, kit: &KitSpec) -> Vec<TargetTable> {
    let mut tables = Vec::new();
    for b in &doc.blocks {
        match &b.kind {
            PlacedKind::TitleBanner { meta, .. } if !meta.is_empty() => {
                let cols = u32::try_from(meta.len()).unwrap_or(1).max(1);
                let mut cells = BTreeMap::new();
                for (c_idx, (k, v)) in meta.iter().enumerate() {
                    cells.insert((0, u32::try_from(c_idx).unwrap_or(0)), format!("{k}: {v}"));
                }
                tables.push(TargetTable {
                    rows: 1,
                    cols,
                    cells,
                });
            }
            PlacedKind::Code { lang, lines } => {
                let body = lines.join("\n");
                let txt = match lang.as_deref() {
                    Some(h) if !h.is_empty() => format!("{h}\n{body}"),
                    _ => body,
                };
                let mut cells = BTreeMap::new();
                cells.insert((0, 0), txt);
                tables.push(TargetTable {
                    rows: 1,
                    cols: 1,
                    cells,
                });
            }
            PlacedKind::Math { number, body, .. } => {
                let txt = match number.as_deref() {
                    Some(h) if !h.is_empty() => format!("{h}\n{body}"),
                    _ => body.clone(),
                };
                let mut cells = BTreeMap::new();
                cells.insert((0, 0), txt);
                tables.push(TargetTable {
                    rows: 1,
                    cols: 1,
                    cells,
                });
            }
            PlacedKind::Callout {
                title, paragraphs, ..
            } => {
                let mut full = title.clone();
                for para in paragraphs {
                    let (ptxt, _) = flatten_lines_with_runs(para, kit);
                    if ptxt.is_empty() {
                        continue;
                    }
                    if !full.is_empty() {
                        full.push('\n');
                    }
                    full.push_str(&ptxt);
                }
                let mut cells = BTreeMap::new();
                cells.insert((0, 0), full);
                tables.push(TargetTable {
                    rows: 1,
                    cols: 1,
                    cells,
                });
            }
            PlacedKind::Table { rows, .. } if !rows.is_empty() => {
                let mut map = BTreeMap::new();
                let mut max_cols = 0u32;
                for (r, row) in rows.iter().enumerate() {
                    max_cols = max_cols.max(u32::try_from(row.cells.len()).unwrap_or(0));
                    for (c, cell) in row.cells.iter().enumerate() {
                        let (txt, _) = flatten_lines_with_runs(&cell.lines, kit);
                        map.insert(
                            (u32::try_from(r).unwrap_or(0), u32::try_from(c).unwrap_or(0)),
                            txt,
                        );
                    }
                }
                tables.push(TargetTable {
                    rows: u32::try_from(rows.len()).unwrap_or(1),
                    cols: max_cols.max(1),
                    cells: map,
                });
            }
            PlacedKind::FigureGrid { items, .. } if !items.is_empty() => {
                let cols = u32::try_from(items.len()).unwrap_or(1);
                let mut cells = BTreeMap::new();
                for (c_idx, item) in items.iter().enumerate() {
                    cells.insert(
                        (0, u32::try_from(c_idx).unwrap_or(0)),
                        format_subfigure_caption(&item.label, &item.caption),
                    );
                }
                tables.push(TargetTable {
                    rows: 1,
                    cols,
                    cells,
                });
            }
            _ => {}
        }
    }
    tables
}

/// Extracts live non-empty paragraphs (excluding image-only paragraphs) with `named_style`.
pub(crate) fn extract_live_paragraphs(blocks: &[LiveDocBlock]) -> Vec<LivePara<'_>> {
    blocks
        .iter()
        .filter_map(|b| match b {
            LiveDocBlock::Paragraph {
                start_index,
                end_index,
                named_style,
                text,
                inline_images,
                ..
            } if inline_images.is_empty() && !text.trim().is_empty() => Some(LivePara {
                start_index: *start_index,
                end_index: *end_index,
                named_style: named_style.as_str(),
                text: text.as_str(),
            }),
            _ => None,
        })
        .collect()
}

/// Extracts live tables with their `(rows, cols)` dimensions.
pub(crate) fn extract_live_tables(blocks: &[LiveDocBlock]) -> Vec<LiveTable<'_>> {
    blocks
        .iter()
        .filter_map(|b| match b {
            LiveDocBlock::Table {
                rows, cols, cells, ..
            } => Some(LiveTable {
                rows: *rows,
                cols: *cols,
                cells: cells.as_slice(),
            }),
            _ => None,
        })
        .collect()
}

/// Aligns live tables to target tables in structural order by compatible `(rows, cols)`.
pub(crate) fn align_tables<'a>(
    live: &'a [LiveTable<'a>],
    target: &'a [TargetTable],
) -> Vec<(&'a LiveTable<'a>, &'a TargetTable)> {
    let mut pairs = Vec::new();
    let mut t_idx = 0usize;
    for lt in live {
        if let Some(rel) = target[t_idx..]
            .iter()
            .position(|tt| tt.rows == lt.rows && tt.cols == lt.cols)
        {
            t_idx += rel;
            pairs.push((lt, &target[t_idx]));
            t_idx += 1;
        }
    }
    pairs
}
