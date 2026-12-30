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
        let vec_opts = Options {
            theme,
            want: Want::ReportOnly,
            geometry: false,
        };
        let (outcome, checked) = run_drawing(src_path, toml_bytes, None, &NoData, &vec_opts);
        if !outcome.report.ok() {
            for d in &outcome.report.findings().diagnostics {
                if d.blocks {
                    diagnostics.push(Diagnostic {
                        code: "F003".to_owned(),
                        severity: Severity::Error,
                        message: format!(
                            "tympan figure `{src_path}` ({}): {}",
                            d.slug(),
                            d.message
                        ),
                        span: None,
                        fixes: Vec::new(),
                    });
                }
            }
            if diagnostics.is_empty() {
                diagnostics.push(Diagnostic {
                    code: "F003".to_owned(),
                    severity: Severity::Error,
                    message: format!("tympan figure `{src_path}` failed verification"),
                    span: None,
                    fixes: Vec::new(),
                });
            }
            continue;
        }
        if let Some(cd) = checked {
            vectors.insert(
                src_path.clone(),
                TympanVector {
                    drawing: cd.drawing,
                    kit: cd.kit,
                },
            );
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
