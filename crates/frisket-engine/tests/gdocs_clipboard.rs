//! Regression tests for Google Docs rich clipboard HTML fidelity:
//! - Inline `font-family` (with Google-Docs-native fallbacks) + `font-size` + `color` on every
//!   inner `<span>` run so Google Docs preserves Inter / Source Serif 4 / DM Sans / JetBrains Mono.
//! - Document Outline 1:1 mapping (`data-frisket-role="title"` `<p>`, `#` -> `<h1>`, `##` -> `<h2>`).
//! - Clean unnumbered headings by default for RFCs/docs, with opt-in `numbering = true` /
//!   `kind = "paper"` using explicit non-breaking spaces (`&#160;&#160;`).
//! - Explicit `0pt solid` table borders (never `border-*:none` which Kix turns black), `600 -> 700`
//!   weight normalization, non-adjacent table separator, crisp sans tables in `editorial`, and
//!   `user-select:none` on workbench chrome.

#[path = "common/png.rs"]
mod png_file;

use frisket_engine::{render_source_docx_with_assets, render_source_html_with_assets};
use frisket_model::layout::AssetMap;

#[test]
fn rfc_html_workbench_emits_gdocs_inline_fonts_and_clean_unnumbered_headings() {
    let src = r#"+++
title = "Order Pipeline v2"
subtitle = "Event-driven settlement"
kit = "editorial"
kind = "rfc"

[meta]
author = "Tarek"
status = "Accepted"
+++

# Executive Summary {#summary}

Replaces polling with a `ledger-queue` and [Accepted]{ badge = jade } sign-off.

::: callout { role = decision, title = "TL;DR" }
Zero schema-breaking changes.
:::

| Stage | Target |
| --- | ---: |
| Ingest | 40~ms |

```rust
let q = Queue::new();
```
"#;
    let (html, report) = render_source_html_with_assets(src, &AssetMap::default());
    assert!(report.ok, "report failed: {:?}", report.diagnostics);
    let html = html.expect("html string");

    // 1. Google Docs clipboard wrapper, Kix weight normalizer, non-adjacent table joiner, and single primary fonts.
    assert!(html.contains("docs-internal-guid-frisket"));
    assert!(html.contains("font-weight:700"));
    assert!(html.contains("joinHunks"));
    assert!(html.contains("font-family:'Source Serif 4',serif;font-size:11pt;"));
    assert!(html.contains("font-family:'Inter',sans-serif;font-size:16pt;font-weight:700;"));
    assert!(html.contains("font-family:'JetBrains Mono',monospace;font-size:9pt;"));
    assert!(
        !html.contains("'Inter','Roboto'"),
        "secondary built-in fonts cause Google Docs to silently downgrade Inter to Roboto"
    );

    // 2. Document Outline 1:1 mapping + eyebrow kicker + unnumbered RFC heading.
    assert!(html.contains("REQUEST FOR COMMENTS"));
    assert!(html.contains("data-frisket-role=\"title\""));
    assert!(
        !html.contains(">1&#160;&#160;</span>"),
        "RFC headings must not emit section numbers by default"
    );
    assert!(html.contains(">Executive Summary</span></h1>"));

    // 3. Explicit 0pt solid borders (no Kix black-border bug), sans table cells in editorial, padded badges, non-selectable chrome.
    assert!(
        html.contains("border-top:0pt solid #EAF2FF;border-right:0pt solid #EAF2FF;border-bottom:0pt solid #EAF2FF;border-left:3.5pt solid")
    );
    assert!(html.contains("font-family:'Inter',sans-serif;font-size:9.5pt;font-weight:400;font-style:normal;color:#1F2430;background-color:transparent;\">Ingest</span>"));
    assert!(html.contains("&#160;Accepted&#160;"));
    assert!(html.contains("user-select:none;"));
}

#[test]
fn academic_paper_keeps_spaced_section_numbers() {
    let src = r#"+++
title = "Integer Calculi"
kit = "editorial"
kind = "paper"
+++

# Introduction {#intro}

Body text.
"#;
    let (html, report) = render_source_html_with_assets(src, &AssetMap::default());
    assert!(report.ok, "report failed: {:?}", report.diagnostics);
    let html = html.expect("html string");
    assert!(
        html.contains(">1&#160;&#160;</span><span"),
        "academic papers must separate section numbers with non-breaking spaces"
    );
}

#[test]
fn pageless_mode_emits_fluid_percentage_tables() {
    let src = r#"+++
title = "Pageless Architecture RFC"
kit = "frisket"
page = "pageless"
kind = "rfc"
+++

# Benchmarks

| Stage | Baseline | Target |
| --- | ---: | ---: |
| Ingest | 180~ms | 40~ms |
"#;
    let (html, report) = render_source_html_with_assets(src, &AssetMap::default());
    assert!(
        report.ok,
        "pageless report failed: {:?}",
        report.diagnostics
    );
    let html = html.expect("html");
    assert!(
        html.contains("<th style=\"width:") && html.contains("%;text-align:"),
        "tables must emit proportional % widths for Google Docs Pageless mode"
    );
    assert!(
        !html.contains("<th style=\"width:112pt"),
        "tables must not hardcode narrow fixed pt widths"
    );
}

#[test]
fn executive_kit_uses_plus_jakarta_sans_inter_and_colored_service_chips() {
    let src = r#"+++
title = "Order Pipeline v2"
kit = "executive"
page = "pageless"
kind = "rfc"
+++

# Service Topology

Requests enter [edge-gateway]{ service = blue }, enqueue in [ledger-queue]{ chip = iris },
and commit via [append-ledger]{ code = jade }.
"#;
    let (html, report) = render_source_html_with_assets(src, &AssetMap::default());
    assert!(
        report.ok,
        "executive report failed: {:?}",
        report.diagnostics
    );
    let html = html.expect("html");
    assert!(
        html.contains("font-family:'Plus Jakarta Sans',sans-serif;font-size:16pt;font-weight:700;")
    );
    assert!(html.contains("font-family:'Inter',sans-serif;font-size:10.5pt;"));
    assert!(html.contains("font-family:'JetBrains Mono',monospace;font-size:9pt;font-weight:700;color:#163B7A;background-color:#EAF2FF;\">&#160;edge-gateway&#160;</span>"));
    assert!(html.contains("font-family:'JetBrains Mono',monospace;font-size:9pt;font-weight:700;color:#3B1E78;background-color:#F1ECFC;\">&#160;ledger-queue&#160;</span>"));
    assert!(html.contains("font-family:'JetBrains Mono',monospace;font-size:9pt;font-weight:700;color:#0E4B3E;background-color:#E6F6F2;\">&#160;append-ledger&#160;</span>"));
    assert!(
        html.contains("execCopyHtml") && html.contains("font-family:\"$1\""),
        "HTML workbench must normalize font stacks for Kix and provide offline file:// execCommand fallback"
    );
}

fn inflate_zip_entry(zip: &[u8], target: &str) -> Option<String> {
    let mut pos = 0usize;
    while pos + 30 <= zip.len() && &zip[pos..pos + 4] == b"PK\x03\x04" {
        let method = u16::from_le_bytes([zip[pos + 8], zip[pos + 9]]);
        let comp_len =
            u32::from_le_bytes([zip[pos + 18], zip[pos + 19], zip[pos + 20], zip[pos + 21]])
                as usize;
        let name_len = u16::from_le_bytes([zip[pos + 26], zip[pos + 27]]) as usize;
        let extra_len = u16::from_le_bytes([zip[pos + 28], zip[pos + 29]]) as usize;
        let name_start = pos + 30;
        let data_start = name_start + name_len + extra_len;
        let name = std::str::from_utf8(&zip[name_start..name_start + name_len]).ok()?;
        let payload = &zip[data_start..data_start + comp_len];
        if name == target {
            if method == 0 {
                return String::from_utf8(payload.to_vec()).ok();
            }
            let mut dec = flate2::read::DeflateDecoder::new(payload);
            let mut s = String::new();
            std::io::Read::read_to_string(&mut dec, &mut s).ok()?;
            return Some(s);
        }
        pos = data_start + comp_len;
    }
    None
}

#[test]
fn docx_export_is_deterministic_explicit_font_on_every_run_and_exact_emu() {
    let src = r#"+++
title = "Order Pipeline v2 Architecture RFC"
subtitle = "Cut p99 settlement latency below 300 ms"
kit = "executive"
page = "pageless"
kind = "rfc"

[meta]
author = "Tympan Press Engineering"
date = "2026-12-29"
status = "Accepted"
+++

# Executive Summary {#summary}

Requests enter [edge-gateway]{ service = blue }, enqueue in [ledger-queue]{ chip = iris },
and commit via [append-ledger]{ code = jade }.

::: callout { role = decision, title = "Architecture Decision" }
Zero schema-breaking changes with [Accepted]{ badge = jade } sign-off.
:::

| Service | Target |
| --- | ---: |
| [edge-gateway]{ service = blue } | 40~ms |
| [append-ledger]{ code = jade } | 140~ms |

```rust
let q = Queue::new();
```
"#;
    let (docx1, rep1) = render_source_docx_with_assets(src, &AssetMap::default());
    let (docx2, _) = render_source_docx_with_assets(src, &AssetMap::default());
    assert!(rep1.ok, "docx check failed: {:?}", rep1.diagnostics);
    let docx1 = docx1.expect("docx bytes");
    let docx2 = docx2.expect("docx bytes 2");
    assert_eq!(
        docx1, docx2,
        ".docx output must be byte-for-byte deterministic"
    );
    assert!(docx1.starts_with(b"PK\x03\x04"), "must be valid ZIP/OOXML");

    let doc_xml = inflate_zip_entry(&docx1, "word/document.xml").expect("word/document.xml");
    let styles_xml = inflate_zip_entry(&docx1, "word/styles.xml").expect("word/styles.xml");

    // Explicit Google-Docs-native fonts declared in styles & every single text run.
    assert!(styles_xml.contains("w:ascii=\"Inter\""));
    assert!(styles_xml.contains("w:ascii=\"Plus Jakarta Sans\""));
    assert!(doc_xml.contains("w:ascii=\"Plus Jakarta Sans\""));
    assert!(doc_xml.contains("w:ascii=\"Inter\""));
    assert!(doc_xml.contains("w:ascii=\"JetBrains Mono\""));
    assert!(!doc_xml.contains("Arial"), "must never emit Arial");
    assert!(!doc_xml.contains("Roboto"), "must never shadow with Roboto");

    // Every `<w:r>` containing `<w:t` must carry an explicit `<w:rFonts` binding.
    for segment in doc_xml.split("<w:r>").skip(1) {
        let run = segment.split("</w:r>").next().unwrap_or("");
        if run.contains("<w:t") {
            assert!(
                run.contains("<w:rFonts "),
                "text run missing explicit <w:rFonts>: {run}"
            );
        }
    }

    // Never emit two adjacent top-level `</w:tbl><w:tbl>` without a separating `<w:p>`.
    assert!(
        !doc_xml.contains("</w:tbl>\n<w:tbl>") && !doc_xml.contains("</w:tbl><w:tbl>"),
        "adjacent tables must be separated by a paragraph"
    );

    // Colored service chip shading + Document Outline Heading1 style present.
    assert!(doc_xml.contains("w:pStyle w:val=\"Heading1\""));
    assert!(doc_xml.contains("w:fill=\"EAF2FF\""));
    assert!(doc_xml.contains("w:fill=\"F1ECFC\""));
    assert!(doc_xml.contains("w:fill=\"E6F6F2\""));
}

#[test]
fn figure_grid_and_metrics_slide_compile_deterministically_across_all_backends() {
    let doc_src = r#"+++
title = "Figure Grid Verification"
kit = "executive"
page = "pageless"
kind = "rfc"
+++

# Comparison

::: figure-grid comp { caption = "Side-by-side latency comparison" }
::: figure a { src = "a.png", caption = "Before migration" }
::: figure b { src = "b.png", caption = "After migration" }
:::
"#;
    let mut assets = AssetMap::default();
    for name in ["a.png", "b.png"] {
        assets.pngs.insert(
            name.to_owned(),
            png_file::solid_png(960, 480, [40, 90, 160]),
        );
    }
    let (pdf, r_pdf) = frisket_engine::render_source_pdf_with_assets(doc_src, &assets);
    let (docx, r_docx) = render_source_docx_with_assets(doc_src, &assets);
    let (html, r_html) = render_source_html_with_assets(doc_src, &assets);
    assert!(r_pdf.ok && r_docx.ok && r_html.ok);
    assert!(pdf.expect("pdf").starts_with(b"%PDF-1.7"));
    let docx_xml = inflate_zip_entry(&docx.expect("docx"), "word/document.xml").expect("xml");
    assert!(docx_xml.contains("(a)") && docx_xml.contains("(b)"));
    assert!(docx_xml.contains("Side-by-side latency comparison"));
    let html = html.expect("html");
    assert!(html.contains("(a)") && html.contains("(b)"));

    let deck_src = r#"+++
title = "Executive KPI Deck"
kit = "executive"
kind = "deck"
theme = "light"
slide_size = "gslides"
+++

::: slide kpis { template = metrics, title = "Quarterly Impact" }
::: card-grid
::: card { role = blue, metric = "280 ms", title = "p99 Settlement" }
Down from 3.9 s polling baseline.
:::

::: card { role = jade, metric = "14x", title = "Throughput Gain" }
Sustained across peak settlement bursts.
:::

::: card { role = iris, metric = "0", title = "Lost Comments" }
Every reviewer anchor verified in Lean 4.
:::
:::
:::
"#;
    let (pptx, r_pptx) =
        frisket_engine::render_deck_pptx_with_assets(deck_src, &AssetMap::default());
    let (dpdf, r_dpdf) =
        frisket_engine::render_deck_pdf_with_assets(deck_src, &AssetMap::default());
    let (dhtml, r_dhtml) =
        frisket_engine::render_deck_html_with_assets(deck_src, &AssetMap::default());
    assert!(r_pptx.ok && r_dpdf.ok && r_dhtml.ok);
    assert!(dpdf.expect("deck pdf").starts_with(b"%PDF-1.7"));
    let slide1 =
        inflate_zip_entry(&pptx.expect("pptx"), "ppt/slides/slide1.xml").expect("slide1.xml");
    assert!(slide1.contains("280"), "missing 280 in: {slide1}");
    assert!(slide1.contains("14"), "missing 14 in: {slide1}");
    assert!(
        slide1.contains("Lost Comments"),
        "missing Lost Comments in: {slide1}"
    );
    let dhtml = dhtml.expect("deck html");
    assert!(dhtml.contains("280") && dhtml.contains("font-size:38px"));
}
