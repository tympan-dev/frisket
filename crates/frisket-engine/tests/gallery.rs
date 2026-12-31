use std::fs;
use std::path::Path;

use frisket_engine::{
    collect_asset_paths, render_source_docx_with_assets, render_source_html_with_assets,
    render_source_pdf_with_assets,
};
use frisket_model::layout::{AssetMap, FigureFrame, PlacedKind};

fn make_solid_png(w: u32, h: u32, rgb: [u8; 3]) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, w, h);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header().expect("png header");
        let row: Vec<u8> = (0..w).flat_map(|_| rgb).collect();
        let data: Vec<u8> = (0..h).flat_map(|_| row.iter().copied()).collect();
        writer.write_image_data(&data).expect("png data");
    }
    out
}

#[test]
fn all_five_gallery_docs_compile_to_deterministic_pdf_and_html() {
    let gallery_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../gallery");
    let expected = [
        "rfc-order-pipeline.md",
        "editorial-essay.md",
        "incident-postmortem.md",
        "architecture-adr.md",
        "product-prd.md",
    ];
    for name in expected {
        let path = gallery_dir.join(name);
        let src = fs::read_to_string(&path).expect("read gallery doc");
        let mut assets = AssetMap::default();
        for file in collect_asset_paths(&src) {
            let bytes = fs::read(gallery_dir.join(&file)).expect("read gallery figure");
            assets.tympan_sources.insert(file, bytes);
        }

        let (pdf1, rep1) = render_source_pdf_with_assets(&src, &assets);
        let (pdf2, _) = render_source_pdf_with_assets(&src, &assets);
        assert!(rep1.ok, "{name} failed check: {:#?}", rep1.diagnostics);
        assert!(rep1.pages >= 1);

        let pdf1 = pdf1.expect("pdf bytes");
        assert!(
            pdf1.starts_with(b"%PDF-1.7"),
            "{name}: missing PDF 1.7 header"
        );
        assert!(
            pdf1.len() > 2_000,
            "{name}: PDF unexpectedly tiny ({})",
            pdf1.len()
        );
        assert_eq!(
            pdf1,
            pdf2.expect("pdf2"),
            "{name}: PDF must be deterministic"
        );

        let (html, rep_h) = render_source_html_with_assets(&src, &assets);
        assert!(rep_h.ok);
        let html = html.expect("html");
        assert!(html.contains("<!doctype html>"));
        assert!(html.contains("copyHunk"));

        let (docx1, rep_d) = render_source_docx_with_assets(&src, &assets);
        let (docx2, _) = render_source_docx_with_assets(&src, &assets);
        assert!(rep_d.ok);
        let docx1 = docx1.expect("docx");
        assert!(
            docx1.starts_with(b"PK\x03\x04"),
            "{name}: missing ZIP/DOCX header"
        );
        assert_eq!(
            docx1,
            docx2.expect("docx2"),
            "{name}: DOCX must be deterministic"
        );
    }
}

#[test]
fn light_screenshot_auto_frames_with_hairline_and_rejects_low_dpi() {
    let white_hi_res = make_solid_png(960, 480, [252, 253, 255]);
    let mut assets = AssetMap::default();
    assets.pngs.insert("assets/ui.png".to_owned(), white_hi_res);

    let doc = "\
+++
title = \"Asset Test\"
kit = \"frisket\"
+++

# Screenshot {#shot}

::: figure ui { src = \"assets/ui.png\", scale = 2, caption = \"Light browser capture\" }
";
    let (placed, rep) = frisket_engine::check_source_with_assets(doc, &assets);
    assert!(
        rep.ok,
        "high-res light screenshot should pass: {:#?}",
        rep.diagnostics
    );
    let placed = placed.expect("placed doc");
    let fig_frame = placed.blocks.iter().find_map(|b| match &b.kind {
        PlacedKind::Figure { frame, .. } => Some(*frame),
        _ => None,
    });
    assert_eq!(
        fig_frame,
        Some(FigureFrame::Hairline),
        "white screenshot must auto-frame with hairline"
    );

    let (pdf, _) = render_source_pdf_with_assets(doc, &assets);
    assert!(pdf.expect("pdf with image").starts_with(b"%PDF-1.7"));

    // Low-DPI asset (`600px` at `scale = 1` -> 96 DPI < 144 DPI) must trigger F002 error.
    let low_res = make_solid_png(600, 300, [252, 253, 255]);
    assets.pngs.insert("assets/low.png".to_owned(), low_res);
    let low_dpi_doc = "\
+++
title = \"Low DPI\"
kit = \"frisket\"
+++

# Blurry {#blur}

::: figure ui { src = \"assets/low.png\", scale = 1, caption = \"Too low DPI\" }
";
    let (_, bad_rep) = frisket_engine::check_source_with_assets(low_dpi_doc, &assets);
    assert!(!bad_rep.ok);
    assert!(bad_rep.diagnostics.iter().any(|d| d.code == "F002"));
}
