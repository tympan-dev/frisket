//! Displayed formulas: each is set as a small drawing that the caller compiles and passes back in
//! the asset map, numbered here so that both sides agree.

use frisket_kernel::typeset::Rect;
use frisket_kernel::{SUB_PER_SCENE, pt_to_sub};
use frisket_model::ast::{BlockKind, Document};
use frisket_model::diag::{Diagnostic, Severity};
use frisket_model::layout::{AssetMap, FigureFrame, PlacedKind};
use frisket_model::span::{BoxRect, Span};

use crate::assets::inspect_png;

/// Pixels per scene unit of a formula's raster.
pub const FORMULA_SCALE: u32 = 3;

/// The formula is set in Tympan's regular annotation size (12 units) and placed at the size of the
/// body text (14 units).
const BODY_UNITS: i64 = 14;
const SET_UNITS: i64 = 12;

/// One displayed formula to compile.
pub struct FormulaRequest {
    /// Its name in the asset map.
    pub key: String,
    /// The formula on one line, without dollars.
    pub body: String,
    /// The equation number, when it has an id.
    pub number: Option<u32>,
    pub span: Span,
}

fn one_line(body: &str) -> String {
    body.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn formula_key(body: &str, number: Option<u32>) -> String {
    let line = one_line(body);
    match number {
        Some(n) => format!("formula ({n}): {line}"),
        None => format!("formula: {line}"),
    }
}

/// The displayed formulas of a document, numbered as they are laid out.
#[must_use]
pub fn formula_requests(doc: &Document) -> Vec<FormulaRequest> {
    let mut number = 0u32;
    let mut out = Vec::new();
    for block in &doc.blocks {
        let BlockKind::MathBlock { id, body } = &block.kind else {
            continue;
        };
        let mine = id.as_ref().map(|_| {
            number += 1;
            number
        });
        out.push(FormulaRequest {
            key: formula_key(body, mine),
            body: one_line(body),
            number: mine,
            span: block.span,
        });
    }
    out
}

/// Place a compiled formula, centred in the column at its natural size.
pub(crate) fn layout_formula(
    id: Option<&str>,
    body: &str,
    number: Option<u32>,
    bounds: Rect,
    assets: &AssetMap,
    span: Span,
    diags: &mut Vec<Diagnostic>,
) -> (i32, PlacedKind) {
    let key = formula_key(body, number);
    let metrics = assets.pngs.get(&key).and_then(|png| inspect_png(png));
    let side = |px: u32| {
        let placed = i64::from(px) * i64::from(SUB_PER_SCENE) * BODY_UNITS;
        i32::try_from(placed / (i64::from(FORMULA_SCALE) * SET_UNITS)).unwrap_or(i32::MAX)
    };
    // A formula that did not compile has been reported by the compiler's caller.
    let (width, height) = metrics.map_or((0, pt_to_sub(16)), |m| {
        (side(m.width_px), side(m.height_px))
    });
    let measure = bounds.x1.saturating_sub(bounds.x0);
    if width > measure {
        diags.push(Diagnostic {
            code: "L014".to_owned(),
            severity: Severity::Error,
            message: "displayed formula is wider than the column; break it into two formulas"
                .to_owned(),
            span: Some(span),
            fixes: Vec::new(),
        });
    }
    let x0 = bounds.x0.saturating_add(measure.saturating_sub(width) / 2);
    let kind = PlacedKind::Figure {
        id: id.map(ToOwned::to_owned),
        number: String::new(),
        src: key,
        caption: String::new(),
        img_rect: BoxRect {
            x0,
            y0: 0,
            x1: x0.saturating_add(width),
            y1: height,
        },
        frame: FigureFrame::None,
        png_width_px: metrics.map(|m| m.width_px),
        png_height_px: metrics.map(|m| m.height_px),
    };
    (height, kind)
}
