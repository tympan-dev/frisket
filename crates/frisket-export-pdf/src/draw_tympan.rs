//! Native vector PDF renderer for verified `tympan_model::drawing::Drawing` display lists (`#24`).
//!
//! Emits PDF vector paths, cubic Bézier curves (`OpKind::Curve`), rounded rectangles, arrowheads,
//! and variable-font glyph outlines (`tympan_text::Fonts`) clipped strictly to the figure box.

use pdf_writer::Content;
use tympan_kernel::{CurveKind, CurvePiece};
use tympan_model::drawing::{Drawing, Op, OpKind, area_outline};
use tympan_model::geom::{PathCommand, Point};
use tympan_model::kit::{Kit, Paint, Rgb8, Shape};
use tympan_model::text::{Outlines, Part, Run};
use tympan_text::Fonts;

/// A verified Tympan display list paired with its resolved kit font table for vector PDF emission.
#[derive(Clone, Debug)]
pub struct TympanVector {
    pub drawing: Drawing,
    pub kit: Kit,
}

struct Xform {
    x0: f32,
    top: f32,
    scale: f32,
}

impl Xform {
    fn pt(&self, x: i32, y: i32) -> (f32, f32) {
        (
            self.x0 + (x as f32) * self.scale,
            self.top - (y as f32) * self.scale,
        )
    }

    fn len(&self, d: i32) -> f32 {
        (d as f32) * self.scale
    }
}

fn rgb(c: Rgb8) -> (f32, f32, f32) {
    (
        f32::from(c.r) / 255.0,
        f32::from(c.g) / 255.0,
        f32::from(c.b) / 255.0,
    )
}

/// Draw a verified Tympan [`TympanVector`] natively into a PDF content stream inside `[fx0, fx0+fw] x [fbot, fbot+fh]`.
pub(crate) fn draw_tympan_vector(
    content: &mut Content,
    vec_fig: &TympanVector,
    fx0: f32,
    fbot: f32,
    fw: f32,
    fh: f32,
) {
    let drawing = &vec_fig.drawing;
    if drawing.width <= 0 || drawing.height <= 0 || fw <= 0.0 || fh <= 0.0 {
        return;
    }
    let scale = (fw / (drawing.width as f32)).min(fh / (drawing.height as f32));
    let drawn_w = (drawing.width as f32) * scale;
    let drawn_h = (drawing.height as f32) * scale;
    let ox = fx0 + (fw - drawn_w) * 0.5;
    let top = fbot + fh - (fh - drawn_h) * 0.5;
    let xf = Xform { x0: ox, top, scale };
    let fonts = Fonts::new(&vec_fig.kit.typography.fonts);

    content.save_state();
    // Clip strictly to the kernel-validated figure rectangle so no vector mark can escape.
    content.rect(fx0, fbot, fw, fh).clip_nonzero().end_path();

    let bg = rgb(drawing.background);
    content.set_fill_rgb(bg.0, bg.1, bg.2);
    content
        .rect(ox, top - drawn_h, drawn_w, drawn_h)
        .fill_nonzero();

    for op in &drawing.ops {
        draw_op(content, op, &xf, &fonts);
    }

    content.restore_state();
}

fn draw_op(content: &mut Content, op: &Op, xf: &Xform, fonts: &Fonts) {
    match &op.kind {
        OpKind::Rect {
            rect,
            radius,
            fill,
            stroke,
            ..
        } => draw_rounded_rect(content, xf, *rect, *radius, *fill, stroke.as_ref()),
        OpKind::Outline {
            rect,
            shape,
            unit,
            radius,
            fill,
            stroke,
            dash,
        } => {
            let shapes = shape.painted(*rect, *unit, *radius, *fill, *stroke, dash.as_ref());
            draw_symbol(content, xf, Point { x: 0, y: 0 }, &shapes);
        }
        OpKind::Route {
            points,
            width,
            color,
            ..
        }
        | OpKind::Line {
            points,
            width,
            color,
            ..
        } => draw_polyline(content, xf, points, *width, *color),
        OpKind::Curve {
            pieces,
            width,
            color,
            ..
        } => draw_curve_pieces(content, xf, pieces, *width, *color),
        OpKind::Polygon { points, fill } => draw_polygon(content, xf, points, *fill),
        OpKind::Area {
            upper, lower, fill, ..
        } => {
            let poly = area_outline(upper, lower);
            draw_polygon(content, xf, &poly, *fill);
        }
        OpKind::Rule {
            from,
            to,
            width,
            color,
            ..
        } => draw_polyline(content, xf, &[*from, *to], *width, *color),
        OpKind::Dot {
            centre,
            radius,
            color,
            ..
        } => draw_circle_fill(content, xf, *centre, *radius, *color),
        OpKind::Glyphs {
            line,
            origin,
            color,
        } => draw_glyph_line(content, xf, fonts, line, *origin, *color),
        OpKind::Head {
            tip,
            direction,
            size,
            color,
            ..
        } => draw_head(content, xf, *tip, *direction, *size, *color),
        OpKind::Symbol { origin, shapes } => draw_symbol(content, xf, *origin, shapes),
    }
}

fn draw_rounded_rect(
    content: &mut Content,
    xf: &Xform,
    rect: tympan_kernel::Rect,
    radius: i32,
    fill: Option<Rgb8>,
    stroke: Option<&tympan_model::kit::Stroke<Rgb8>>,
) {
    let (x0, y_top) = xf.pt(rect.x0, rect.y0);
    let (x1, y_bot) = xf.pt(rect.x1, rect.y1);
    let w = (x1 - x0).max(0.0);
    let h = (y_top - y_bot).max(0.0);
    let r = xf.len(radius).min(w * 0.5).min(h * 0.5).max(0.0);

    if let Some(c) = fill {
        let fc = rgb(c);
        content.set_fill_rgb(fc.0, fc.1, fc.2);
        emit_rounded_rect_path(content, x0, y_bot, w, h, r);
        content.fill_nonzero();
    }
    if let Some(st) = stroke {
        let sc = rgb(st.color);
        content.set_stroke_rgb(sc.0, sc.1, sc.2);
        content.set_line_width(xf.len(st.width).max(0.4));
        emit_rounded_rect_path(content, x0, y_bot, w, h, r);
        content.stroke();
    }
}

pub(crate) fn emit_rounded_rect_path(
    content: &mut Content,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    r: f32,
) {
    if r <= 0.1 {
        content.rect(x, y, w, h);
        return;
    }
    let k = r * 0.552_284_8;
    content.move_to(x + r, y);
    content.line_to(x + w - r, y);
    content.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
    content.line_to(x + w, y + h - r);
    content.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
    content.line_to(x + r, y + h);
    content.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
    content.line_to(x, y + r);
    content.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    content.close_path();
}

fn draw_polyline(content: &mut Content, xf: &Xform, points: &[Point], width: i32, color: Rgb8) {
    let Some(first) = points.first() else {
        return;
    };
    let sc = rgb(color);
    content.set_stroke_rgb(sc.0, sc.1, sc.2);
    content.set_line_width(xf.len(width).max(0.5));
    let (x0, y0) = xf.pt(first.x, first.y);
    content.move_to(x0, y0);
    for p in points.iter().skip(1) {
        let (x, y) = xf.pt(p.x, p.y);
        content.line_to(x, y);
    }
    content.stroke();
}

fn draw_curve_pieces(
    content: &mut Content,
    xf: &Xform,
    pieces: &[CurvePiece],
    width: i32,
    color: Rgb8,
) {
    if pieces.is_empty() {
        return;
    }
    let sc = rgb(color);
    content.set_stroke_rgb(sc.0, sc.1, sc.2);
    content.set_line_width(xf.len(width).max(0.5));
    for piece in pieces {
        let (x0, y0) = xf.pt(piece.p0.x, piece.p0.y);
        let (x3, y3) = xf.pt(piece.p3.x, piece.p3.y);
        match piece.kind {
            CurveKind::Line => {
                content.move_to(x0, y0).line_to(x3, y3);
            }
            CurveKind::Quad { ctrl } => {
                let (x1, y1) = xf.pt(ctrl.x, ctrl.y);
                let c1x = x0 + (2.0 / 3.0) * (x1 - x0);
                let c1y = y0 + (2.0 / 3.0) * (y1 - y0);
                let c2x = x3 + (2.0 / 3.0) * (x1 - x3);
                let c2y = y3 + (2.0 / 3.0) * (y1 - y3);
                content.move_to(x0, y0).cubic_to(c1x, c1y, c2x, c2y, x3, y3);
            }
            CurveKind::Cubic { c1, c2 } => {
                let (x1, y1) = xf.pt(c1.x, c1.y);
                let (x2, y2) = xf.pt(c2.x, c2.y);
                content.move_to(x0, y0).cubic_to(x1, y1, x2, y2, x3, y3);
            }
        }
    }
    content.stroke();
}

fn draw_polygon(content: &mut Content, xf: &Xform, points: &[Point], fill: Rgb8) {
    let Some(first) = points.first() else {
        return;
    };
    let fc = rgb(fill);
    content.set_fill_rgb(fc.0, fc.1, fc.2);
    let (x0, y0) = xf.pt(first.x, first.y);
    content.move_to(x0, y0);
    for p in points.iter().skip(1) {
        let (x, y) = xf.pt(p.x, p.y);
        content.line_to(x, y);
    }
    content.close_path().fill_nonzero();
}

fn draw_circle_fill(content: &mut Content, xf: &Xform, centre: Point, radius: i32, color: Rgb8) {
    let (cx, cy) = xf.pt(centre.x, centre.y);
    let r = xf.len(radius).max(0.5);
    let fc = rgb(color);
    content.set_fill_rgb(fc.0, fc.1, fc.2);
    emit_rounded_rect_path(content, cx - r, cy - r, r * 2.0, r * 2.0, r);
    content.fill_nonzero();
}

fn draw_head(
    content: &mut Content,
    xf: &Xform,
    tip: Point,
    dir: (i32, i32),
    size: tympan_model::head::HeadSize,
    color: Rgb8,
) {
    let len = size.length;
    let half = size.width / 2;
    let base = Point {
        x: tip.x.saturating_sub(dir.0.saturating_mul(len)),
        y: tip.y.saturating_sub(dir.1.saturating_mul(len)),
    };
    let p1 = Point {
        x: base.x.saturating_sub(dir.1.saturating_mul(half)),
        y: base.y.saturating_add(dir.0.saturating_mul(half)),
    };
    let p2 = Point {
        x: base.x.saturating_add(dir.1.saturating_mul(half)),
        y: base.y.saturating_sub(dir.0.saturating_mul(half)),
    };
    draw_polygon(content, xf, &[tip, p1, p2], color);
}

fn draw_symbol(content: &mut Content, xf: &Xform, origin: Point, shapes: &[Shape<Rgb8>]) {
    for shape in shapes {
        if let Some(paint) = &shape.fill {
            let color = match paint {
                Paint::Solid(c) => Some(*c),
                Paint::Linear { stops, .. } => stops.first().map(|s| s.color),
            };
            if let Some(c) = color {
                let fc = rgb(c);
                content.set_fill_rgb(fc.0, fc.1, fc.2);
                emit_mapped_path(content, &shape.path, |p| {
                    xf.pt(origin.x + p.x, origin.y + p.y)
                });
                content.fill_nonzero();
            }
        }
        if let Some(st) = shape.stroke {
            let sc = rgb(st.color);
            content.set_stroke_rgb(sc.0, sc.1, sc.2);
            content.set_line_width(xf.len(st.width).max(0.4));
            emit_mapped_path(content, &shape.path, |p| {
                xf.pt(origin.x + p.x, origin.y + p.y)
            });
            content.stroke();
        }
    }
}

fn emit_mapped_path(
    content: &mut Content,
    cmds: &[PathCommand],
    map: impl Fn(Point) -> (f32, f32),
) {
    let mut cur = (0.0f32, 0.0f32);
    for cmd in cmds {
        match *cmd {
            PathCommand::MoveTo(p) => {
                let pt = map(p);
                content.move_to(pt.0, pt.1);
                cur = pt;
            }
            PathCommand::LineTo(p) => {
                let pt = map(p);
                content.line_to(pt.0, pt.1);
                cur = pt;
            }
            PathCommand::QuadTo(p1, p2) => {
                let q1 = map(p1);
                let q2 = map(p2);
                let c1 = (
                    cur.0 + (2.0 / 3.0) * (q1.0 - cur.0),
                    cur.1 + (2.0 / 3.0) * (q1.1 - cur.1),
                );
                let c2 = (
                    q2.0 + (2.0 / 3.0) * (q1.0 - q2.0),
                    q2.1 + (2.0 / 3.0) * (q1.1 - q2.1),
                );
                content.cubic_to(c1.0, c1.1, c2.0, c2.1, q2.0, q2.1);
                cur = q2;
            }
            PathCommand::CubicTo(p1, p2, p3) => {
                let c1 = map(p1);
                let c2 = map(p2);
                let c3 = map(p3);
                content.cubic_to(c1.0, c1.1, c2.0, c2.1, c3.0, c3.1);
                cur = c3;
            }
            PathCommand::Close => {
                content.close_path();
            }
        }
    }
}

fn draw_glyph_line(
    content: &mut Content,
    xf: &Xform,
    fonts: &Fonts,
    line: &tympan_model::text::Line,
    origin: Point,
    color: Rgb8,
) {
    let fc = rgb(color);
    content.set_fill_rgb(fc.0, fc.1, fc.2);
    for part in &line.parts {
        match part {
            Part::Run { at, run } => {
                let run_origin = Point {
                    x: origin.x.saturating_add(at.x),
                    y: origin.y.saturating_add(at.y),
                };
                draw_glyph_run(content, xf, fonts, run, run_origin);
            }
            Part::Rule { rect } => {
                let (rx0, ry_top) = xf.pt(origin.x + rect.x0, origin.y + rect.y0);
                let (rx1, ry_bot) = xf.pt(origin.x + rect.x1, origin.y + rect.y1);
                content
                    .rect(
                        rx0,
                        ry_bot,
                        (rx1 - rx0).max(0.2),
                        (ry_top - ry_bot).max(0.2),
                    )
                    .fill_nonzero();
            }
        }
    }
}

fn draw_glyph_run(content: &mut Content, xf: &Xform, fonts: &Fonts, run: &Run, origin: Point) {
    let upem = f32::from(run.upem.max(1));
    let fu_scale = (run.size as f32) / upem;
    for glyph in &run.glyphs {
        let Some(outline) = fonts.outline(run.instance, glyph.id) else {
            continue;
        };
        let gx = origin.x as f32 + (glyph.x as f32) * fu_scale;
        let gy = origin.y as f32 - (glyph.y as f32) * fu_scale;
        emit_mapped_path(content, &outline.commands, |p| {
            let sx = gx + (p.x as f32) * fu_scale;
            let sy = gy - (p.y as f32) * fu_scale;
            (xf.x0 + sx * xf.scale, xf.top - sy * xf.scale)
        });
        content.fill_nonzero();
    }
}
