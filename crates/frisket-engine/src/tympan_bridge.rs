//! Pure in-process Tympan compilation bridge (`#24`): `.toml` -> native vector `TympanVector` + 3x PNG.

use std::collections::BTreeMap;

use frisket_export_pdf::TympanVector;
use frisket_model::diag::{Diagnostic, Severity};
use frisket_model::layout::{AssetMap, FigureType};
use tympan_engine::{Bare, Options, Want, run, run_drawing};
use tympan_model::chart::NoData;
use tympan_model::drawing::{Drawing, OpKind};

/// Compiled Tympan figures for one document run.
pub(crate) struct CompiledTympan {
    pub(crate) assets: AssetMap,
    theme: String,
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
    let mut compiled = CompiledTympan {
        assets: assets.clone(),
        theme: theme.to_owned(),
        vectors: BTreeMap::new(),
        diagnostics: Vec::new(),
    };
    for (src_path, toml_bytes) in &assets.tympan_sources {
        if let Err(why) = compile_figure(&mut compiled, src_path, toml_bytes, 3) {
            compiled
                .diagnostics
                .extend(why.into_iter().map(|w| Diagnostic {
                    code: "F003".to_owned(),
                    severity: Severity::Error,
                    message: format!("tympan figure `{src_path}` {w}"),
                    span: None,
                    fixes: Vec::new(),
                }));
        }
    }
    compiled
}

/// Compile one figure under `name` at `scale` pixels per unit, or say why Tympan refused it.
pub(crate) fn compile_figure(
    compiled: &mut CompiledTympan,
    name: &str,
    toml_bytes: &[u8],
    scale: u32,
) -> Result<(), Vec<String>> {
    let svg_opts = Options {
        theme: &compiled.theme,
        want: Want::Svg,
        geometry: false,
    };
    let (outcome, checked) = run_drawing(name, toml_bytes, None, &NoData, &svg_opts);
    if !outcome.report.ok() {
        let mut why: Vec<String> = outcome
            .report
            .findings()
            .diagnostics
            .iter()
            .filter(|d| d.blocks)
            .map(|d| format!("({}): {}", d.slug(), d.message))
            .collect();
        if why.is_empty() {
            why.push("failed verification".to_owned());
        }
        return Err(why);
    }
    if let (Some(cd), Some(svg)) = (checked, outcome.artifact) {
        let vector = TympanVector::read(&svg, &cd.drawing, &cd.kit)
            .map_err(|why| vec![format!("cannot be drawn in PDF: {why}")])?;
        compiled.vectors.insert(name.to_owned(), vector);
        if let Some(smallest_em) = smallest_type(&cd.drawing) {
            let canvas = cd.drawing.width;
            let size = FigureType {
                canvas,
                smallest_em,
            };
            compiled.assets.figure_types.insert(name.to_owned(), size);
        }
    }
    let png_opts = Options {
        theme: &compiled.theme,
        want: Want::Bare(Bare::Png {
            width: None,
            scale,
            upscale: false,
        }),
        geometry: false,
    };
    if let Some(png) = run(name, toml_bytes, None, &png_opts).artifact {
        compiled.assets.pngs.insert(name.to_owned(), png);
    }
    Ok(())
}

/// The smallest text, a line counting at the size it is set in and not at that of its scripts, as
/// Tympan counts it.
fn smallest_type(drawing: &Drawing) -> Option<i32> {
    drawing
        .ops
        .iter()
        .filter_map(|op| match &op.kind {
            OpKind::Glyphs { line, .. } => Some(line.em),
            _ => None,
        })
        .min()
}
