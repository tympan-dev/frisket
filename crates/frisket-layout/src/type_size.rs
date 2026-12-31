//! The size a figure's smallest type has where the figure is placed, judged by Tympan's own proved
//! check against the least size of the medium.

use frisket_kernel::slide::SLIDE_MIN_CAPTION_SUB;
use frisket_kernel::{SUB_PER_PT, mm_to_sub};
use frisket_model::diag::{Diagnostic, Severity};
use frisket_model::layout::{AssetMap, FigureType};
use frisket_model::span::Span;
use tympan_kernel::print_size_holds;

/// What a figure is placed in, and the least type size that can be read there.
#[derive(Clone, Copy)]
pub(crate) enum Medium {
    /// A page read in the hand: 6 pt.
    Document,
    /// A slide read across a room: the least size of any slide text.
    Slide,
}

impl Medium {
    fn floor_sub(self) -> i32 {
        match self {
            Self::Document => 6 * SUB_PER_PT,
            Self::Slide => SLIDE_MIN_CAPTION_SUB,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Document => "a document",
            Self::Slide => "a slide",
        }
    }
}

/// Refuse the figure `src`, placed `width_sub` wide, if its type would be under the floor.
pub(crate) fn judge(
    src: &str,
    assets: &AssetMap,
    width_sub: i32,
    medium: Medium,
    span: Span,
    diags: &mut Vec<Diagnostic>,
) {
    // Only Tympan's figures say how large their type is.
    let Some(&FigureType {
        canvas,
        smallest_em,
    }) = assets.figure_types.get(src)
    else {
        return;
    };
    let floor = medium.floor_sub();
    // Tympan's lengths are fixed-point numbers of 1024 to one. The width is rounded down and the
    // floor up, so that rounding never passes a figure.
    let width_mm = i64::from(width_sub) * 1024 / i64::from(mm_to_sub(1));
    let min_pt = (i64::from(floor) * 1024 + i64::from(SUB_PER_PT) - 1) / i64::from(SUB_PER_PT);
    let width_mm = i32::try_from(width_mm).unwrap_or(i32::MAX);
    let min_pt = i32::try_from(min_pt).unwrap_or(i32::MAX);
    if print_size_holds(smallest_em, width_mm, min_pt, canvas) {
        return;
    }
    let (em, canvas, width) = (
        i64::from(smallest_em.max(1)),
        i64::from(canvas.max(1)),
        i64::from(width_sub),
    );
    let tenths = |sub: i64| {
        let t = sub * 10 / i64::from(SUB_PER_PT);
        format!("{}.{}", t / 10, t % 10)
    };
    let needed =
        (i64::from(floor) * canvas + em * i64::from(SUB_PER_PT) - 1) / (em * i64::from(SUB_PER_PT));
    diags.push(Diagnostic {
        code: "F006".to_owned(),
        severity: Severity::Error,
        message: format!(
            "`{src}` is placed {} pt wide, where its smallest type is {} pt; {} needs {} pt. \
             Give it at least {needed} pt of width, or draw it with fewer things across",
            tenths(width),
            tenths(width * em / canvas),
            medium.name(),
            tenths(i64::from(floor)),
        ),
        span: Some(span),
        fixes: Vec::new(),
    });
}
