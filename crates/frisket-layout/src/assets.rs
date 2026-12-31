//! Raster PNG asset inspection: dimensions, perimeter-luminance hairline detection, and DPI check.

use frisket_kernel::typeset::{
    Rect, dpi_ok, figure_aspect_ok, figure_grid_fit_ok, figure_no_upscale_ok, figure_slot_fit_ok,
};
use frisket_kernel::{SUB_PER_SCENE, pt_to_sub};
use frisket_model::ast::{AttrValue, Block, BlockKind, LeafKind};
use frisket_model::diag::{Diagnostic, Severity};
use frisket_model::layout::{AssetMap, FigureFrame, PlacedKind, PlacedSubFigure};
use frisket_model::span::{BoxRect, Span};

use crate::microtype::typeset_prose;
use crate::type_size::{Medium, judge};

/// Decoded PNG asset metrics.
#[derive(Clone, Copy, Debug)]
pub struct PngMetrics {
    pub width_px: u32,
    pub height_px: u32,
    pub border_luminance: f64,
    pub needs_hairline: bool,
}

/// Inspect PNG bytes purely in memory (zero I/O): decode dimensions and average relative
/// luminance of the outer 2-pixel border ring. Light screenshots (`|1.0 - L| < 0.08`) trigger
/// automatic `FigureFrame::Hairline` so white screenshots never float naked on white paper.
#[must_use]
pub fn inspect_png(bytes: &[u8]) -> Option<PngMetrics> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0u8; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    let w = info.width as usize;
    let h = info.height as usize;
    if w == 0 || h == 0 {
        return None;
    }
    let stride = info.line_size;
    let bpp = match info.color_type {
        png::ColorType::Grayscale => 1,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        png::ColorType::Indexed => 1,
    };

    let mut lum_sum = 0.0_f64;
    let mut count = 0u64;
    for y in 0..h {
        let on_y_edge = y < 2 || y + 2 >= h;
        for x in 0..w {
            if !on_y_edge && x >= 2 && x + 2 < w {
                continue;
            }
            let off = y * stride + x * bpp;
            if off + bpp > buf.len() {
                continue;
            }
            let (r, g, b) = match info.color_type {
                png::ColorType::Grayscale | png::ColorType::GrayscaleAlpha => {
                    let v = buf[off];
                    (v, v, v)
                }
                png::ColorType::Rgb | png::ColorType::Rgba => {
                    (buf[off], buf[off + 1], buf[off + 2])
                }
                png::ColorType::Indexed => (buf[off], buf[off], buf[off]),
            };
            lum_sum += pixel_luminance(r, g, b);
            count += 1;
        }
    }
    let border_luminance = if count > 0 {
        lum_sum / (count as f64)
    } else {
        0.0
    };
    let needs_hairline = (1.0 - border_luminance).abs() < 0.08;
    Some(PngMetrics {
        width_px: info.width,
        height_px: info.height,
        border_luminance,
        needs_hairline,
    })
}

/// Compute placed dimensions `(width_sub, height_sub, frame)` for a PNG asset and verify the
/// Lean-4 proved `figure_no_upscale_ok`, `figure_aspect_ok`, and `>= 144 DPI` (`F002`) laws.
#[must_use]
pub fn place_png_asset(
    metrics: PngMetrics,
    scale: i32,
    requested_frame: Option<&str>,
    measure_sub: i32,
    span: Option<Span>,
    diags: &mut Vec<Diagnostic>,
) -> (i32, i32, FigureFrame) {
    place_png_in_slot(
        metrics,
        scale,
        requested_frame,
        measure_sub,
        i32::MAX / 4,
        span,
        diags,
    )
}

/// Compute aspect-preserving, no-upscale contain-fit dimensions `(width_sub, height_sub, frame)`
/// inside a `(max_w_sub, max_h_sub)` container, certified by `frisket-kernel::typeset::figure_slot_fit_ok`.
#[must_use]
pub fn place_png_in_slot(
    metrics: PngMetrics,
    scale: i32,
    requested_frame: Option<&str>,
    max_w_sub: i32,
    max_h_sub: i32,
    span: Option<Span>,
    diags: &mut Vec<Diagnostic>,
) -> (i32, i32, FigureFrame) {
    let eff_scale = scale.clamp(1, 8);
    let src_w = i64::from(metrics.width_px.max(1));
    let src_h = i64::from(metrics.height_px.max(1));
    let nat_w = (src_w * i64::from(SUB_PER_SCENE)) / i64::from(eff_scale);
    let mut placed_w = nat_w.min(i64::from(max_w_sub.max(1))).max(1);
    let mut placed_h = ((placed_w * src_h) / src_w).max(1);
    let max_h = i64::from(max_h_sub.max(1));
    if placed_h > max_h {
        placed_h = max_h;
        placed_w = ((placed_h * src_w) / src_h).max(1);
    }

    if !dpi_ok(src_w, placed_w, 144) {
        let max_pt = (metrics.width_px * 72) / 144;
        diags.push(Diagnostic {
            code: "F002".to_owned(),
            severity: Severity::Error,
            message: format!(
                "raster asset ({}px wide) drops below 144 DPI at placed width; cap width <= {max_pt} pt",
                metrics.width_px
            ),
            span,
            fixes: Vec::new(),
        });
    } else if !dpi_ok(src_w, placed_w, 192) {
        diags.push(Diagnostic {
            code: "F002".to_owned(),
            severity: Severity::Warning,
            message: format!(
                "raster asset ({}px wide) is below 192 DPI print-quality threshold",
                metrics.width_px
            ),
            span,
            fixes: Vec::new(),
        });
    } else if !figure_no_upscale_ok(src_w, i64::from(eff_scale), placed_w)
        || !figure_aspect_ok(src_w, src_h, placed_w, placed_h)
        || !figure_slot_fit_ok(
            src_w,
            src_h,
            i64::from(eff_scale),
            placed_w,
            placed_h,
            i64::from(max_w_sub.max(1)),
            max_h,
        )
    {
        diags.push(Diagnostic {
            code: "F003".to_owned(),
            severity: Severity::Error,
            message: "figure scaling failed kernel no-upscale or aspect-ratio certification"
                .to_owned(),
            span,
            fixes: Vec::new(),
        });
    }

    let frame = match requested_frame {
        Some("none") => FigureFrame::None,
        Some("hairline") => FigureFrame::Hairline,
        Some("mat") => FigureFrame::Mat,
        _ if metrics.needs_hairline => FigureFrame::Hairline,
        _ => FigureFrame::None,
    };

    (placed_w as i32, placed_h as i32, frame)
}

fn srgb_lin(v: u8) -> f64 {
    let c = f64::from(v) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        libm::pow((c + 0.055) / 1.055, 2.4)
    }
}

fn pixel_luminance(r: u8, g: u8, b: u8) -> f64 {
    0.2126 * srgb_lin(r) + 0.7152 * srgb_lin(g) + 0.0722 * srgb_lin(b)
}

/// Lay out a side-by-side `::: figure-grid` container with `14pt` gutter, certified by
/// `frisket-kernel::typeset::figure_grid_fit_ok` and `figure_slot_fit_ok`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn layout_figure_grid(
    id: Option<&str>,
    fig_n: u32,
    attrs: &std::collections::BTreeMap<String, AttrValue>,
    children: &[Block],
    bounds: Rect,
    assets: &AssetMap,
    span: Span,
    diags: &mut Vec<Diagnostic>,
) -> (i32, PlacedKind) {
    let measure = bounds.x1.saturating_sub(bounds.x0);
    let gutter = pt_to_sub(14);
    let caption = match attrs.get("caption") {
        Some(AttrValue::Str(s)) => typeset_prose(s),
        _ => String::new(),
    };

    let figs: Vec<(&std::collections::BTreeMap<String, AttrValue>, Span)> = children
        .iter()
        .filter_map(|c| match &c.kind {
            BlockKind::Leaf {
                kind: LeafKind::Figure | LeafKind::Asset,
                attrs,
                ..
            } => Some((attrs, c.span)),
            _ => None,
        })
        .collect();

    let count = figs.len().clamp(1, 4);
    let cell_w = if count >= 2 {
        (measure.saturating_sub(gutter.saturating_mul((count - 1) as i32)) / (count as i32))
            .max(pt_to_sub(80))
    } else {
        measure
    };
    if count >= 2
        && !figure_grid_fit_ok(
            count as i64,
            i64::from(cell_w),
            i64::from(gutter),
            i64::from(measure),
        )
    {
        diags.push(Diagnostic {
            code: "F003".to_owned(),
            severity: Severity::Error,
            message: "figure-grid cells exceed printable column width".to_owned(),
            span: Some(span),
            fixes: Vec::new(),
        });
    }

    let mut max_img_h = 0i32;
    let mut raw_items = Vec::with_capacity(figs.len());
    for (idx, (fattrs, fspan)) in figs.iter().take(4).enumerate() {
        let src = match fattrs.get("src") {
            Some(AttrValue::Str(s)) => s.clone(),
            _ => String::new(),
        };
        let sub_cap = match fattrs.get("caption") {
            Some(AttrValue::Str(s)) => typeset_prose(s),
            _ => String::new(),
        };
        let scale = match fattrs.get("scale") {
            Some(AttrValue::Int(n)) => (*n).clamp(1, 4) as i32,
            _ if assets.tympan_sources.contains_key(&src) => 3,
            _ => 2,
        };
        require_file(&src, assets, *fspan, diags);
        let req_frame = match fattrs.get("frame") {
            Some(AttrValue::Str(s) | AttrValue::Ident(s)) => Some(s.as_str()),
            _ => None,
        };
        let (img_w, img_h, frame) = if let Some(png_bytes) = assets.pngs.get(&src)
            && let Some(m) = inspect_png(png_bytes)
        {
            place_png_in_slot(
                m,
                scale,
                req_frame,
                cell_w,
                pt_to_sub(240),
                Some(*fspan),
                diags,
            )
        } else {
            (cell_w, pt_to_sub(110), FigureFrame::None)
        };
        judge(&src, assets, img_w, Medium::Document, *fspan, diags);
        max_img_h = max_img_h.max(img_h);
        let letter = char::from(b'a' + (idx as u8).min(3));
        raw_items.push((format!("({letter})"), src, sub_cap, img_w, img_h, frame));
    }

    let mut items = Vec::with_capacity(raw_items.len());
    for (idx, (label, src, sub_cap, img_w, img_h, frame)) in raw_items.into_iter().enumerate() {
        let cell_x0 = bounds
            .x0
            .saturating_add((idx as i32).saturating_mul(cell_w.saturating_add(gutter)));
        let img_x0 = cell_x0.saturating_add((cell_w.saturating_sub(img_w)) / 2);
        let img_y0 = (max_img_h.saturating_sub(img_h)) / 2;
        items.push(PlacedSubFigure {
            label,
            src,
            caption: sub_cap,
            img_rect: BoxRect {
                x0: img_x0,
                y0: img_y0,
                x1: img_x0.saturating_add(img_w),
                y1: img_y0.saturating_add(img_h),
            },
            frame,
        });
    }

    let sub_cap_h = pt_to_sub(18);
    let main_cap_h = if caption.is_empty() { 0 } else { pt_to_sub(18) };
    let total_h = max_img_h
        .saturating_add(sub_cap_h)
        .saturating_add(main_cap_h);
    let kind = PlacedKind::FigureGrid {
        id: id.map(ToOwned::to_owned),
        number: format!("Figure\u{00A0}{fig_n}"),
        caption,
        gutter_sub: gutter,
        items,
    };
    (total_h, kind)
}

/// Refuse a figure whose file cannot be drawn, so that none is an empty box in a passing run.
pub(crate) fn require_file(src: &str, assets: &AssetMap, span: Span, diags: &mut Vec<Diagnostic>) {
    let why = if src.is_empty() {
        "a figure needs `src`, the `.toml` or `.png` file it draws".to_owned()
    } else if assets.tympan_sources.contains_key(src) {
        // A figure that Tympan refuses has its own error.
        return;
    } else {
        match assets.pngs.get(src) {
            Some(bytes) if inspect_png(bytes).is_some() => return,
            Some(_) => format!("`{src}` is not a PNG that can be read"),
            None => format!(
                "figure file `{src}` was not read: a figure is a `.toml` or `.png` file beside the document"
            ),
        }
    };
    diags.push(Diagnostic {
        code: "F005".to_owned(),
        severity: Severity::Error,
        message: why,
        span: Some(span),
        fixes: Vec::new(),
    });
}

/// Lay out a single `::: figure` / `::: asset` block with its DPI checks.
pub(crate) fn layout_figure_block(
    id: Option<&str>,
    fig_n: u32,
    attrs: &std::collections::BTreeMap<String, AttrValue>,
    bounds: Rect,
    assets: &AssetMap,
    span: Span,
    diags: &mut Vec<Diagnostic>,
) -> (i32, PlacedKind) {
    let measure = bounds.x1.saturating_sub(bounds.x0);
    let src = match attrs.get("src") {
        Some(AttrValue::Str(s)) => s.clone(),
        _ => String::new(),
    };
    let caption = match attrs.get("caption") {
        Some(AttrValue::Str(s)) => typeset_prose(s),
        _ => String::new(),
    };
    let scale = match attrs.get("scale") {
        Some(AttrValue::Int(n)) => (*n).clamp(1, 4) as i32,
        _ if assets.tympan_sources.contains_key(&src) => 3,
        _ => 2,
    };
    let req_frame = match attrs.get("frame") {
        Some(AttrValue::Str(s) | AttrValue::Ident(s)) => Some(s.as_str()),
        _ => None,
    };

    require_file(&src, assets, span, diags);
    let (img_w, img_h, frame, px_w, px_h) =
        resolve_figure_box(&src, scale, req_frame, measure, assets, span, diags);
    judge(&src, assets, img_w, Medium::Document, span, diags);
    let img_x0 = bounds
        .x0
        .saturating_add((measure.saturating_sub(img_w)) / 2);
    let caption_h = if caption.is_empty() { 0 } else { pt_to_sub(20) };
    let img_rect = BoxRect {
        x0: img_x0,
        y0: 0,
        x1: img_x0.saturating_add(img_w),
        y1: img_h,
    };
    (
        img_h.saturating_add(caption_h),
        PlacedKind::Figure {
            id: id.map(ToOwned::to_owned),
            number: format!("Figure\u{00A0}{fig_n}"),
            src,
            caption,
            img_rect,
            frame,
            png_width_px: px_w,
            png_height_px: px_h,
        },
    )
}

fn resolve_figure_box(
    src: &str,
    scale: i32,
    req_frame: Option<&str>,
    measure: i32,
    assets: &AssetMap,
    span: Span,
    diags: &mut Vec<Diagnostic>,
) -> (i32, i32, FigureFrame, Option<u32>, Option<u32>) {
    if let Some(png_bytes) = assets.pngs.get(src)
        && let Some(m) = inspect_png(png_bytes)
    {
        let (w, h, fr) = place_png_asset(m, scale, req_frame, measure, Some(span), diags);
        return (w, h, fr, Some(m.width_px), Some(m.height_px));
    }
    (
        measure.min(pt_to_sub(420)),
        pt_to_sub(128),
        FigureFrame::Hairline,
        None,
        None,
    )
}
