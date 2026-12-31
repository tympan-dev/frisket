//! Structural diff against an earlier revision (`frisket check --before`, `#15`).

use frisket_model::diag::{Report, StructuralChanges};
use frisket_model::layout::{AssetMap, PlacedBlock, PlacedDoc, PlacedKind, format_heading_plain};

use crate::check_source_with_assets;

/// Check `after_src` and populate `report.changes` by comparing against `before_src`.
#[tauten::pure]
#[must_use]
pub fn check_against_before(
    before_name: &str,
    before_src: &str,
    after_src: &str,
    assets: &AssetMap,
) -> (Option<PlacedDoc>, Report) {
    let (before_placed, before_report) = check_source_with_assets(before_src, assets);
    let (after_placed, mut after_report) = check_source_with_assets(after_src, assets);

    let changes = build_structural_changes(
        before_name,
        before_placed.map(|doc| doc.unpaginated()).as_ref(),
        &before_report,
        after_placed.as_ref().map(PlacedDoc::unpaginated).as_ref(),
        &after_report,
    );
    after_report.changes = Some(changes);
    (after_placed, after_report)
}

/// Compare two placed documents and return indices of blocks in `after` that changed or were added.
#[must_use]
pub fn changed_block_indices(before: &PlacedDoc, after: &PlacedDoc) -> Vec<usize> {
    let mut out = Vec::new();
    for (idx, block) in after.blocks.iter().enumerate() {
        let changed = before
            .blocks
            .get(idx)
            .is_none_or(|old| block_fingerprint(old) != block_fingerprint(block));
        if changed {
            out.push(idx);
        }
    }
    out
}

fn build_structural_changes(
    before_name: &str,
    before_placed: Option<&PlacedDoc>,
    before_report: &Report,
    after_placed: Option<&PlacedDoc>,
    after_report: &Report,
) -> StructuralChanges {
    let mut summary = Vec::new();
    if before_report.pages != after_report.pages {
        summary.push(format!(
            "pages: {} -> {}",
            before_report.pages, after_report.pages
        ));
    }
    let errors_delta = (after_report.errors as i64) - (before_report.errors as i64);
    let warnings_delta = (after_report.warnings as i64) - (before_report.warnings as i64);
    if errors_delta != 0 {
        summary.push(format!(
            "errors: {} -> {}",
            before_report.errors, after_report.errors
        ));
    }
    if warnings_delta != 0 {
        summary.push(format!(
            "warnings: {} -> {}",
            before_report.warnings, after_report.warnings
        ));
    }

    let (blocks_changed, blocks_added, blocks_removed) = match (before_placed, after_placed) {
        (Some(b), Some(a)) => diff_blocks(b, a, &mut summary),
        _ => (0, 0, 0),
    };

    if summary.is_empty() {
        summary.push("no structural changes".to_owned());
    }

    StructuralChanges {
        before_name: before_name.to_owned(),
        pages_before: before_report.pages,
        pages_after: after_report.pages,
        errors_delta,
        warnings_delta,
        blocks_changed,
        blocks_added,
        blocks_removed,
        summary,
    }
}

fn diff_blocks(
    before: &PlacedDoc,
    after: &PlacedDoc,
    summary: &mut Vec<String>,
) -> (usize, usize, usize) {
    let shared = before.blocks.len().min(after.blocks.len());
    let mut changed = 0usize;
    for i in 0..shared {
        let old_fp = block_fingerprint(&before.blocks[i]);
        let new_fp = block_fingerprint(&after.blocks[i]);
        if old_fp != new_fp {
            changed += 1;
            if summary.len() < 12 {
                summary.push(format!(
                    "block #{} updated ({})",
                    i + 1,
                    block_label(&after.blocks[i])
                ));
            }
        }
    }
    let added = after.blocks.len().saturating_sub(before.blocks.len());
    let removed = before.blocks.len().saturating_sub(after.blocks.len());
    if added > 0 {
        summary.push(format!("{added} block(s) added"));
    }
    if removed > 0 {
        summary.push(format!("{removed} block(s) removed"));
    }
    (changed, added, removed)
}

fn block_label(block: &PlacedBlock) -> String {
    match &block.kind {
        PlacedKind::TitleBanner { title, .. } => format!("banner `{title}`"),
        PlacedKind::Heading { number, text, .. } => {
            format!("heading `{}`", format_heading_plain(number, text))
        }
        PlacedKind::Paragraph { .. } => "paragraph".to_owned(),
        PlacedKind::Code { .. } => "code".to_owned(),
        PlacedKind::Math { .. } => "math".to_owned(),
        PlacedKind::Callout { role, .. } => format!("callout({role})"),
        PlacedKind::Table { rows, .. } => format!("table({} rows)", rows.len()),
        PlacedKind::Figure { src, .. } => format!("figure({src})"),
        PlacedKind::FigureGrid { items, .. } => format!("figure-grid({} items)", items.len()),
        PlacedKind::List { items, .. } => format!("list({} items)", items.len()),
        PlacedKind::Divider => "divider".to_owned(),
    }
}

fn block_fingerprint(block: &PlacedBlock) -> String {
    match &block.kind {
        PlacedKind::TitleBanner {
            eyebrow,
            title,
            subtitle,
            meta,
        } => format!("B:{eyebrow:?}|{title}|{subtitle:?}|{meta:?}"),
        PlacedKind::Heading {
            level,
            number,
            text,
            ..
        } => format!("H:{level}|{number}|{text}"),
        PlacedKind::Paragraph { lines } => {
            let joined: String = lines.iter().map(|l| l.text.as_str()).collect();
            format!("P:{joined}")
        }
        PlacedKind::Code { lang, lines } => format!("C:{lang:?}|{}", lines.join("\n")),
        PlacedKind::Math { body, number, .. } => format!("M:{number:?}|{body}"),
        PlacedKind::Callout {
            role,
            title,
            paragraphs,
        } => {
            let joined: String = paragraphs
                .iter()
                .flat_map(|p| p.iter())
                .map(|l| l.text.as_str())
                .collect();
            format!("Q:{role}|{title}|{joined}")
        }
        PlacedKind::Table { rows, .. } => {
            let mut s = String::from("T:");
            for r in rows {
                for c in &r.cells {
                    for l in &c.lines {
                        s.push_str(&l.text);
                    }
                    s.push('|');
                }
                s.push('\n');
            }
            s
        }
        PlacedKind::Figure {
            src,
            caption,
            frame,
            ..
        } => format!("F:{src}|{caption}|{frame:?}"),
        PlacedKind::FigureGrid { caption, items, .. } => {
            let srcs: Vec<&str> = items.iter().map(|i| i.src.as_str()).collect();
            format!("FG:{caption}|{}", srcs.join(","))
        }
        PlacedKind::List { ordered, items } => {
            let mut s = format!("L:{ordered}|");
            for item in items {
                s.push_str(&format!("{}{} ", item.depth, item.marker()));
                for l in &item.lines {
                    s.push_str(&l.text);
                }
                s.push(';');
            }
            s
        }
        PlacedKind::Divider => "D".to_owned(),
    }
}
