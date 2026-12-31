//! Pure pipeline orchestrator (`effects = []`): parse → sema → kit → layout → PDF / HTML / GDocs.

#![forbid(unsafe_code)]

pub mod before;
pub mod deck_pipe;
pub mod fix;
pub mod guide;
pub mod reconcile;
mod tympan_bridge;

use frisket_export_docx::render_docx;
use frisket_export_gdocs::encode_patch_bundle;
use frisket_export_html::{render_html_with_assets, render_html_workbench_with_assets};
use frisket_export_pdf::{PdfFonts, plan_pdf_pages, render_pdf_with_drawings};
use frisket_kit::{
    DM_SANS_BOLD_TTF, DM_SANS_REGULAR_TTF, INTER_BOLD_TTF, PLUS_JAKARTA_BOLD_TTF,
    PLUS_JAKARTA_REGULAR_TTF, SOURCE_SERIF_BOLD_TTF, SOURCE_SERIF_ITALIC_TTF,
    SOURCE_SERIF_REGULAR_TTF, check_role_name, inter_italic_ttf, inter_regular_ttf,
    jetbrains_mono_ttf, resolve_kit,
};
use frisket_layout::layout_document;
use frisket_layout::measure::FontBundle;
use frisket_model::ast::{AttrValue, Block, BlockKind, Document, Inline};
use frisket_model::diag::{Diagnostic, Fix, Report, Severity};
use frisket_model::layout::{AssetMap, KitSpec, PlacedDoc};
use frisket_model::patch::{LiveSnapshot, PatchBundle};
use frisket_model::span::Span;
use frisket_source::{check_semantics, fmt_document, parse_document};

pub use before::{changed_block_indices, check_against_before};
pub use deck_pipe::{
    check_deck_with_assets, is_deck_source, render_deck_html_with_assets,
    render_deck_pdf_with_assets, render_deck_pptx_with_assets,
};
pub use fix::{HARD_MAX_ROUNDS, fix_source};
pub use guide::{GUIDE, GUIDE_SLIDES};
pub use reconcile::{
    reconcile_doc_empty, reconcile_doc_snapshot, reconcile_doc_snapshot_for_tab,
    reconcile_slide_snapshot, reconcile_snapshot_json, reconcile_snapshot_json_for_tab,
    render_source_typst,
};

pub(crate) fn layout_fonts_for(kit: &KitSpec) -> FontBundle<'static> {
    let (body_regular, body_bold, body_italic) = match kit.fonts.body.as_str() {
        "Source Serif 4" => (
            SOURCE_SERIF_REGULAR_TTF,
            SOURCE_SERIF_BOLD_TTF,
            SOURCE_SERIF_ITALIC_TTF,
        ),
        _ => (inter_regular_ttf(), INTER_BOLD_TTF, inter_italic_ttf()),
    };
    let (heading_regular, heading_bold) = match kit.fonts.heading.as_str() {
        "Plus Jakarta Sans" => (PLUS_JAKARTA_REGULAR_TTF, PLUS_JAKARTA_BOLD_TTF),
        "DM Sans" => (DM_SANS_REGULAR_TTF, DM_SANS_BOLD_TTF),
        "Source Serif 4" => (SOURCE_SERIF_REGULAR_TTF, SOURCE_SERIF_BOLD_TTF),
        _ => (inter_regular_ttf(), INTER_BOLD_TTF),
    };
    FontBundle {
        body_regular,
        body_bold,
        body_italic,
        heading_regular,
        heading_bold,
        mono: jetbrains_mono_ttf(),
    }
}

pub(crate) fn pdf_fonts_for(kit: &KitSpec) -> PdfFonts<'static> {
    let b = layout_fonts_for(kit);
    PdfFonts {
        body_regular: b.body_regular,
        body_bold: b.body_bold,
        body_italic: b.body_italic,
        heading_regular: b.heading_regular,
        heading_bold: b.heading_bold,
        mono: b.mono,
    }
}

/// Collect all figure/asset `src` paths referenced in a document (used by CLI edge to preload bytes).
#[must_use]
pub fn collect_asset_paths(src: &str) -> Vec<String> {
    let (Some(doc), _) = parse_document(src) else {
        return Vec::new();
    };
    let mut paths = Vec::new();
    collect_paths_in_blocks(&doc.blocks, &mut paths);
    paths
}

fn collect_paths_in_blocks(blocks: &[Block], out: &mut Vec<String>) {
    for b in blocks {
        match &b.kind {
            BlockKind::Leaf { attrs, .. } => {
                if let Some(AttrValue::Str(p)) = attrs.get("src") {
                    out.push(p.clone());
                }
            }
            BlockKind::Container { children, .. } => collect_paths_in_blocks(children, out),
            _ => {}
        }
    }
}

/// Check a Frisket Mark document end-to-end with empty asset map.
#[must_use]
pub fn check_source(src: &str) -> (Option<PlacedDoc>, Report) {
    check_source_with_assets(src, &AssetMap::default())
}

/// Check a Frisket Mark document end-to-end with pre-loaded PNG & Tympan assets.
#[tauten::pure]
#[must_use]
pub fn check_source_with_assets(src: &str, assets: &AssetMap) -> (Option<PlacedDoc>, Report) {
    let (placed, report, _) = evaluate_with_tympan(src, assets);
    (placed, report)
}

fn evaluate_with_tympan(
    src: &str,
    assets: &AssetMap,
) -> (Option<PlacedDoc>, Report, tympan_bridge::CompiledTympan) {
    let compiled = tympan_bridge::compile_tympan_assets(assets, "light");
    let (doc_opt, mut diags) = parse_document(src);
    let Some(doc) = doc_opt else {
        return (
            None,
            Report::new("frisket".to_owned(), 0, Vec::new(), diags),
            compiled,
        );
    };

    diags.extend(check_semantics(&doc));
    diags.extend(compiled.diagnostics.iter().cloned());
    let (kit, kit_diags) = resolve_kit(&doc.frontmatter.kit, doc.frontmatter.page);
    diags.extend(kit_diags);
    check_doc_roles(src, &doc, &kit, &mut diags);

    let (placed, reading, layout_diags) =
        layout_document(&doc, &kit, layout_fonts_for(&kit), &compiled.assets);
    diags.extend(layout_diags);

    let pages = plan_pdf_pages(&placed);
    let report = Report::new(kit.name.clone(), pages, reading, diags);
    let out_doc = if report.ok { Some(placed) } else { None };
    (out_doc, report, compiled)
}

fn check_doc_roles(src: &str, doc: &Document, kit: &KitSpec, diags: &mut Vec<Diagnostic>) {
    for b in &doc.blocks {
        check_block_roles(src, b, kit, diags);
    }
}

fn find_token_span(src: &str, container: Span, token: &str) -> Span {
    let lo = container.lo as usize;
    let hi = container.hi as usize;
    if lo <= hi
        && hi <= src.len()
        && let Some(slice) = src.get(lo..hi)
        && let Some(pos) = slice.find(token)
    {
        return Span {
            lo: (lo + pos) as u32,
            hi: (lo + pos + token.len()) as u32,
        };
    }
    container
}

fn check_block_roles(src: &str, block: &Block, kit: &KitSpec, diags: &mut Vec<Diagnostic>) {
    match &block.kind {
        BlockKind::Container {
            attrs, children, ..
        } => {
            if let Some(AttrValue::Ident(r) | AttrValue::Str(r)) = attrs.get("role")
                && let Some(d) = check_role_name(r, kit, Some(find_token_span(src, block.span, r)))
            {
                diags.push(d);
            }
            for c in children {
                check_block_roles(src, c, kit, diags);
            }
        }
        BlockKind::Paragraph { inlines } | BlockKind::Heading { inlines, .. } => {
            check_inline_roles(src, inlines, kit, block.span, diags);
        }
        BlockKind::PipeTable { headers, rows, .. } => {
            for cell in headers {
                check_inline_roles(src, cell, kit, block.span, diags);
            }
            for row in rows {
                for cell in row {
                    check_inline_roles(src, cell, kit, block.span, diags);
                }
            }
        }
        BlockKind::List { items, .. } => {
            for item in items {
                check_inline_roles(src, item, kit, block.span, diags);
            }
        }
        _ => {}
    }
}

fn check_inline_roles(
    src: &str,
    inlines: &[Inline],
    kit: &KitSpec,
    span: Span,
    diags: &mut Vec<Diagnostic>,
) {
    for inline in inlines {
        match inline {
            Inline::RoleSpan { attrs, text } => {
                for (key, val) in attrs {
                    check_role_span_attr(src, key, val, kit, span, diags);
                }
                check_inline_roles(src, text, kit, span, diags);
            }
            Inline::Strong(inner) | Inline::Emph(inner) | Inline::Link { text: inner, .. } => {
                check_inline_roles(src, inner, kit, span, diags);
            }
            _ => {}
        }
    }
}

fn check_role_span_attr(
    src: &str,
    key: &str,
    val: &AttrValue,
    kit: &KitSpec,
    span: Span,
    diags: &mut Vec<Diagnostic>,
) {
    if matches!(key, "badge" | "service" | "code" | "chip") {
        if let AttrValue::Ident(r) | AttrValue::Str(r) = val
            && let Some(d) = check_role_name(r, kit, Some(find_token_span(src, span, r)))
        {
            diags.push(d);
        }
        return;
    }
    let key_span = find_token_span(src, span, key);
    let fixes = if key == "role" {
        vec![Fix {
            description: "replace inline `role` attribute with `service`".to_owned(),
            span: key_span,
            replacement: "service".to_owned(),
        }]
    } else {
        Vec::new()
    };
    diags.push(Diagnostic {
        code: "K005".to_owned(),
        severity: Severity::Error,
        message: format!(
            "unknown inline span attribute `{key}`; expected `badge`, `service`, `code`, or `chip`"
        ),
        span: Some(key_span),
        fixes,
    });
}

/// Format a Frisket Mark document canonically.
#[tauten::pure]
#[must_use]
pub fn format_source(src: &str) -> (Option<String>, Report) {
    let (doc_opt, diags) = parse_document(src);
    match doc_opt {
        Some(doc) => {
            let formatted = fmt_document(&doc);
            (
                Some(formatted),
                Report::new(doc.frontmatter.kit, 0, Vec::new(), diags),
            )
        }
        None => (
            None,
            Report::new("frisket".to_owned(), 0, Vec::new(), diags),
        ),
    }
}

/// Check and render a Frisket Mark document to calibrated HTML.
#[must_use]
pub fn render_source_html(src: &str) -> (Option<String>, Report) {
    render_source_html_with_assets(src, &AssetMap::default())
}

/// Check and render a Frisket Mark document with assets to calibrated HTML.
#[must_use]
pub fn render_source_html_with_assets(src: &str, assets: &AssetMap) -> (Option<String>, Report) {
    let (placed, report, compiled) = evaluate_with_tympan(src, assets);
    let html = placed
        .as_ref()
        .map(|doc| render_html_with_assets(doc, &compiled.assets));
    (html, report)
}

/// Render an HTML Diff-Hunk Clipboard Workbench highlighting blocks changed since `before_src`.
#[tauten::pure]
#[must_use]
pub fn render_source_html_workbench(
    before_name: &str,
    before_src: &str,
    after_src: &str,
    assets: &AssetMap,
) -> (Option<String>, Report) {
    let (before_placed, _) = check_source_with_assets(before_src, assets);
    let (after_placed, report) = check_against_before(before_name, before_src, after_src, assets);
    let compiled = tympan_bridge::compile_tympan_assets(assets, "light");
    let html = after_placed.as_ref().map(|after| {
        let changed = before_placed
            .as_ref()
            .map(|before| changed_block_indices(before, after))
            .unwrap_or_default();
        render_html_workbench_with_assets(after, &compiled.assets, &changed, Some(before_name))
    });
    (html, report)
}

/// Check and render a Frisket Mark document with assets to deterministic native vector PDF bytes.
#[tauten::pure]
#[must_use]
pub fn render_source_pdf_with_assets(src: &str, assets: &AssetMap) -> (Option<Vec<u8>>, Report) {
    let (placed, report, compiled) = evaluate_with_tympan(src, assets);
    let pdf = placed.as_ref().map(|doc| {
        render_pdf_with_drawings(
            doc,
            pdf_fonts_for(&doc.kit),
            &compiled.assets,
            &compiled.vectors,
        )
    });
    (pdf, report)
}

/// Check and render a Frisket Mark document with assets to deterministic OOXML `.docx` bytes
/// for 100%-deterministic Google Docs / Word import (zero network, explicit kit fonts, exact EMUs).
#[tauten::pure]
#[must_use]
pub fn render_source_docx_with_assets(src: &str, assets: &AssetMap) -> (Option<Vec<u8>>, Report) {
    let (placed, report, compiled) = evaluate_with_tympan(src, assets);
    let docx = placed
        .as_ref()
        .map(|doc| render_docx(doc, &compiled.assets));
    (docx, report)
}

/// Compute a comment-safe patch bundle against a live Google Docs snapshot.
#[must_use]
pub fn diff_against_live(live: &LiveSnapshot, target_text: &str) -> (PatchBundle, Report) {
    let (bundle, diags) = frisket_diff::diff_plain_text(live, target_text);
    let _encoded_ok = encode_patch_bundle(&bundle).is_ok();
    let report = Report::new("frisket".to_owned(), 0, Vec::new(), diags);
    (bundle, report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use frisket_model::layout::PlacedKind;

    #[test]
    fn widow_orphan_at_page_end() {
        // One word per line. The opening paragraph leaves exactly `room` lines.
        let (doc, _) = parse_document("Clouds gather slowly.\n\nSpring summer autumn winter.");
        let doc = doc.unwrap();
        let (mut kit, _) = resolve_kit("frisket", doc.frontmatter.page);
        kit.page.width_sub = 2 * kit.page.margin_x_sub + frisket_kernel::pt_to_sub(42);
        let leading = kit.scale.body_leading_sub;
        for (room, expected) in [
            (1, &[(2, 4)][..]), // No orphan on the first page.
            (2, &[(1, 2), (2, 2)][..]),
            (3, &[(1, 2), (2, 2)][..]), // Back up a line to avoid a widow.
            (4, &[(1, 4)][..]),
        ] {
            kit.page.height_sub =
                2 * kit.page.margin_y_sub + (3 + room) * leading + kit.scale.para_gap_sub;
            let (placed, _, diags) =
                layout_document(&doc, &kit, layout_fonts_for(&kit), &AssetMap::default());
            assert!(diags.is_empty(), "{diags:?}");
            let mut parts = Vec::new();
            let mut text = Vec::new();
            for block in &placed.blocks[1..] {
                let PlacedKind::Paragraph { lines } = &block.kind else {
                    panic!("expected paragraph");
                };
                parts.push((block.page, lines.len()));
                assert_eq!(block.rect.y1 - block.rect.y0, lines.len() as i32 * leading);
                for (i, line) in lines.iter().enumerate() {
                    assert_eq!(
                        line.y_baseline_sub,
                        kit.scale.body_size_sub + i as i32 * leading
                    );
                    text.push(line.text.as_str());
                }
            }
            assert_eq!(parts, expected, "room for {room} lines");
            assert_eq!(text, ["Spring", "summer", "autumn", "winter."]);
        }
    }

    #[test]
    fn paragraph_continues_across_columns_and_pages() {
        let (doc, _) = parse_document(
            "+++\ncolumns = 2\n+++\n\nSpring summer autumn winter spring summer autumn.\n\nClouds",
        );
        let doc = doc.unwrap();
        let (mut kit, _) = resolve_kit("frisket", doc.frontmatter.page);
        // Three lines per column, plus room for a gap before the next paragraph.
        let leading = kit.scale.body_leading_sub;
        let gap = kit.scale.para_gap_sub;
        kit.page.width_sub = 2 * kit.page.margin_x_sub + frisket_kernel::pt_to_sub(42 * 2 + 18);
        kit.page.height_sub = 2 * kit.page.margin_y_sub + 3 * leading + gap;
        let (placed, _, diags) =
            layout_document(&doc, &kit, layout_fonts_for(&kit), &AssetMap::default());
        assert!(diags.is_empty(), "{diags:?}");
        let [left, right, last, next] = placed.blocks.as_slice() else {
            panic!("expected three fragments and a following paragraph");
        };
        assert_eq!((left.page, right.page, last.page, next.page), (1, 1, 2, 2));
        assert!(left.rect.x1 < right.rect.x0);
        assert_eq!(last.rect.x0, left.rect.x0);
        for (part, count) in [(left, 3), (right, 2), (last, 2)] {
            assert_eq!(part.rect.y0, kit.page.margin_y_sub);
            assert_eq!(part.rect.y1 - part.rect.y0, count * leading);
        }
        assert_eq!(next.rect.y0, last.rect.y1 + gap);
    }

    #[test]
    fn guide_example_compiles_to_deterministic_pdf_and_html() {
        let start = GUIDE.find("+++\n").expect("frontmatter start in GUIDE");
        let end = GUIDE
            .find("\n## Google Docs Live Sync")
            .expect("live sync heading in GUIDE");
        let example = &GUIDE[start..end];

        let (pdf1, rep1) = render_source_pdf_with_assets(example, &AssetMap::default());
        let (pdf2, _) = render_source_pdf_with_assets(example, &AssetMap::default());
        assert!(rep1.ok, "GUIDE failed check: {:#?}", rep1.diagnostics);
        let pdf1 = pdf1.expect("PDF bytes");
        let pdf2 = pdf2.expect("PDF bytes 2");
        assert!(pdf1.starts_with(b"%PDF-1.7"), "expected PDF 1.7 header");
        assert_eq!(pdf1, pdf2, "PDF output must be byte-for-byte deterministic");

        let (html, rep_h) = render_source_html(example);
        assert!(rep_h.ok);
        assert!(html.expect("HTML").contains("copyHunk"));
    }

    #[test]
    fn rejects_non_canonical_color_word_with_fix() {
        let src = "+++\ntitle = \"Bad Role\"\nkit = \"frisket\"\n+++\n\n# A\n\n[Oops]{ badge = purple }\n";
        let (_, rep) = check_source(src);
        assert!(!rep.ok);
        assert_eq!(rep.diagnostics[0].code, "K004");
        assert_eq!(rep.diagnostics[0].fixes[0].replacement, "iris");
    }
}
