//! Path data, arcs, rounded rectangles and circles as lines and cubic curves.

use super::{Point, Segment};

/// The cubic that stands for a quarter circle has its control points this far along the tangents.
const QUARTER: f32 = 0.552_284_8;

/// Read path data of the commands `M L Q C A Z`, all absolute.
pub(super) fn read(data: &str) -> Result<Vec<Segment>, String> {
    let mut out = Vec::new();
    let mut here = (0.0, 0.0);
    let mut start = (0.0, 0.0);
    let mut rest = data.trim();
    while let Some(command) = rest.chars().next() {
        let tail = &rest[command.len_utf8()..];
        let end = tail
            .find(|c: char| c.is_ascii_alphabetic())
            .unwrap_or(tail.len());
        let numbers = numbers(&tail[..end])?;
        rest = &tail[end..];
        here = match (command, numbers.as_slice()) {
            ('M', &[x, y]) => {
                start = (x, y);
                out.push(Segment::Move((x, y)));
                (x, y)
            }
            ('L', &[x, y]) => {
                out.push(Segment::Line((x, y)));
                (x, y)
            }
            ('Q', &[cx, cy, x, y]) => {
                let c1 = toward(here, (cx, cy), 2.0 / 3.0);
                let c2 = toward((x, y), (cx, cy), 2.0 / 3.0);
                out.push(Segment::Cubic(c1, c2, (x, y)));
                (x, y)
            }
            ('C', &[ax, ay, bx, by, x, y]) => {
                out.push(Segment::Cubic((ax, ay), (bx, by), (x, y)));
                (x, y)
            }
            // A short circular arc, which is all Tympan writes.
            ('A', &[r, ry, turn, large, sweep, x, y]) if r == ry && turn == 0.0 && large == 0.0 => {
                arc(&mut out, here, (x, y), r, sweep > 0.5);
                (x, y)
            }
            ('Z', []) => {
                out.push(Segment::Close);
                start
            }
            _ => return Err(format!("path command `{command}` cannot be drawn")),
        };
    }
    Ok(out)
}

pub(super) fn numbers(text: &str) -> Result<Vec<f32>, String> {
    text.split_whitespace()
        .map(|n| n.parse().map_err(|_| format!("`{n}` is not a number")))
        .collect()
}

fn toward(from: Point, to: Point, part: f32) -> Point {
    (
        from.0 + (to.0 - from.0) * part,
        from.1 + (to.1 - from.1) * part,
    )
}

/// The arc of radius `r` from `from` to `to`, at most half a turn, in cubics of at most a quarter.
fn arc(out: &mut Vec<Segment>, from: Point, to: Point, r: f32, clockwise: bool) {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let half_chord = (dx * dx + dy * dy).sqrt() * 0.5;
    if half_chord <= f32::EPSILON || r <= 0.0 {
        out.push(Segment::Line(to));
        return;
    }
    let r = r.max(half_chord);
    let to_centre = (r * r - half_chord * half_chord).max(0.0).sqrt();
    let side = if clockwise { 1.0 } else { -1.0 };
    // The unit normal of the chord, on the side of the centre.
    let normal = (
        -dy / (2.0 * half_chord) * side,
        dx / (2.0 * half_chord) * side,
    );
    let middle = toward(from, to, 0.5);
    let centre = (
        middle.0 + normal.0 * to_centre,
        middle.1 + normal.1 * to_centre,
    );
    let sagitta = r - to_centre;
    // More than a quarter turn: halve it at the middle of the arc.
    if to_centre < half_chord * 0.999 {
        let apex = (middle.0 - normal.0 * sagitta, middle.1 - normal.1 * sagitta);
        arc(out, from, apex, r, clockwise);
        arc(out, apex, to, r, clockwise);
        return;
    }
    // tan of a quarter of the angle is the sagitta over half the chord.
    let k = 4.0 / 3.0 * sagitta / half_chord;
    let tangent = |p: Point| (-(p.1 - centre.1) * side, (p.0 - centre.0) * side);
    let (a, b) = (tangent(from), tangent(to));
    out.push(Segment::Cubic(
        (from.0 + a.0 * k, from.1 + a.1 * k),
        (to.0 - b.0 * k, to.1 - b.1 * k),
        to,
    ));
}

/// A rectangle with corners of radius `r`, which may be nought.
pub(super) fn rect((x, y): Point, (w, h): Point, r: f32) -> Vec<Segment> {
    let r = r.min(w * 0.5).min(h * 0.5).max(0.0);
    let (x1, y1) = (x + w, y + h);
    if r <= 0.0 {
        return vec![
            Segment::Move((x, y)),
            Segment::Line((x1, y)),
            Segment::Line((x1, y1)),
            Segment::Line((x, y1)),
            Segment::Close,
        ];
    }
    let k = r * QUARTER;
    vec![
        Segment::Move((x + r, y)),
        Segment::Line((x1 - r, y)),
        Segment::Cubic((x1 - r + k, y), (x1, y + r - k), (x1, y + r)),
        Segment::Line((x1, y1 - r)),
        Segment::Cubic((x1, y1 - r + k), (x1 - r + k, y1), (x1 - r, y1)),
        Segment::Line((x + r, y1)),
        Segment::Cubic((x + r - k, y1), (x, y1 - r + k), (x, y1 - r)),
        Segment::Line((x, y + r)),
        Segment::Cubic((x, y + r - k), (x + r - k, y), (x + r, y)),
        Segment::Close,
    ]
}

/// Move every point of a path by `by`.
pub(super) fn shift(segments: &mut [Segment], by: Point) {
    let at = |p: &mut Point| {
        p.0 += by.0;
        p.1 += by.1;
    };
    for segment in segments {
        match segment {
            Segment::Move(p) | Segment::Line(p) => at(p),
            Segment::Cubic(a, b, p) => {
                at(a);
                at(b);
                at(p);
            }
            Segment::Close => {}
        }
    }
}
