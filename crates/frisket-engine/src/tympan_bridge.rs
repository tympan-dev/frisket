//! Pure in-process Tympan compilation bridge (`#24`): `.toml` -> native vector `TympanVector` + 3x PNG.

use std::collections::BTreeMap;

use frisket_export_pdf::TympanVector;
use frisket_model::diag::{Diagnostic, Severity};
use frisket_model::layout::AssetMap;
use tympan_engine::{Bare, Options, Want, run, run_drawing};
use tympan_model::chart::NoData;

/// Compiled Tympan figures for one document run.
pub(crate) struct CompiledTympan {
    pub(crate) assets: AssetMap,
    pub(crate) vectors: BTreeMap<String, TympanVector>,
    pub(crate) diagnostics: Vec<Diagnostic>,
}

/// Compile every `.toml` figure in `assets.tympan_sources` in-memory via `tympan_engine`.
///
/// Produces:
/// - `vectors`: verified [`TympanVector`] display lists for native vector PDF embedding.
/// - `assets.pngs`: 3x transparent (`Bare::Png`) PNGs for HTML/Docs/Slides and exact aspect sizing.
/// - `diagnostics`: `F003` errors if any Tympan figure fails Tympan's own checker.
#[must_use]
pub(crate) fn compile_tympan_assets(assets: &AssetMap, theme: &str) -> CompiledTympan {
    if assets.tympan_sources.is_empty() {
        return CompiledTympan {
            assets: assets.clone(),
            vectors: BTreeMap::new(),
            diagnostics: Vec::new(),
        };
    }

    let mut enriched = assets.clone();
    let mut vectors = BTreeMap::new();
    let mut diagnostics = Vec::new();

    for (src_path, toml_bytes) in &assets.tympan_sources {
        let svg_opts = Options {
            theme,
            want: Want::Svg,
            geometry: false,
        };
        let (outcome, checked) = run_drawing(src_path, toml_bytes, None, &NoData, &svg_opts);
        if !outcome.report.ok() {
            refused(
                src_path,
                &outcome.report.findings().diagnostics,
                &mut diagnostics,
            );
            continue;
        }
        if let (Some(cd), Some(svg)) = (checked, outcome.artifact) {
            match TympanVector::read(&svg, &cd.drawing, &cd.kit) {
                Ok(vector) => {
                    vectors.insert(src_path.clone(), vector);
                }
                Err(why) => diagnostics.push(figure_error(format!(
                    "tympan figure `{src_path}` cannot be drawn in PDF: {why}"
                ))),
            }
        }
        let png_opts = Options {
            theme,
            want: Want::Bare(Bare::Png {
                width: None,
                scale: 3,
                upscale: false,
            }),
            geometry: false,
        };
        let png_out = run(src_path, toml_bytes, None, &png_opts);
        if let Some(png_bytes) = png_out.artifact {
            enriched.pngs.insert(src_path.clone(), png_bytes);
        }
    }

    CompiledTympan {
        assets: enriched,
        vectors,
        diagnostics,
    }
}

fn figure_error(message: String) -> Diagnostic {
    Diagnostic {
        code: "F003".to_owned(),
        severity: Severity::Error,
        message,
        span: None,
        fixes: Vec::new(),
    }
}

/// Say what Tympan refused a figure for.
fn refused(src_path: &str, found: &[tympan_model::diag::Diagnostic], out: &mut Vec<Diagnostic>) {
    let before = out.len();
    for d in found.iter().filter(|d| d.blocks) {
        out.push(figure_error(format!(
            "tympan figure `{src_path}` ({}): {}",
            d.slug(),
            d.message
        )));
    }
    if out.len() == before {
        out.push(figure_error(format!(
            "tympan figure `{src_path}` failed verification"
        )));
    }
}
