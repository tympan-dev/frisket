//! The marks of a figure, read twice over and apart from the exporter: from Tympan's SVG and from
//! the form a PDF draws it in.

use std::collections::BTreeMap;
use std::io::Read;

type Point = (f64, f64);

#[derive(Debug, Default)]
pub struct Shape {
    /// The points the outline passes through: the end of every segment.
    pub through: Vec<Point>,
    /// How many separate pieces the outline has: a dashed line or a crossing gap makes more.
    pub pieces: usize,
    /// The box of a rectangle or circle, which the two sides build differently.
    pub bounds: Option<[f64; 4]>,
    pub fill: Option<[f64; 3]>,
    pub stroke: Option<([f64; 3], f64)>,
    pub dash: Vec<f64>,
}

#[derive(Debug)]
pub struct Glyph {
    pub at: Point,
    /// The end of every segment of its outline, in font units.
    pub outline: Vec<Point>,
}

#[derive(Debug, Default)]
pub struct Figure {
    pub shapes: Vec<Shape>,
    pub glyphs: Vec<Glyph>,
    pub curved_strokes: usize,
    pub text: String,
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.02
}

fn same(a: Point, b: Point) -> bool {
    near(a.0, b.0) && near(a.1, b.1)
}

fn all_near(a: &[f64], b: &[f64]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(&a, &b)| near(a, b))
}

fn box_of(points: &[Point]) -> [f64; 4] {
    let mut out = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for &(x, y) in points {
        out = [out[0].min(x), out[1].min(y), out[2].max(x), out[3].max(y)];
    }
    out
}

pub fn same_shape(want: &Shape, got: &Shape, which: &str) {
    let paint = |s: &Shape| (s.fill.is_some(), s.stroke.is_some());
    assert_eq!(paint(want), paint(got), "{which}: {want:?} {got:?}");
    if let (Some(a), Some(b)) = (want.fill, got.fill) {
        assert!(all_near(&a, &b), "{which}: fill {a:?} {b:?}");
    }
    if let (Some(a), Some(b)) = (want.stroke, got.stroke) {
        assert!(
            all_near(&a.0, &b.0) && near(a.1, b.1),
            "{which}: {a:?} {b:?}"
        );
    }
    assert!(
        want.bounds.is_some() || want.pieces == got.pieces,
        "{which}: {} pieces, not {}",
        got.pieces,
        want.pieces
    );
    assert!(
        all_near(&want.dash, &got.dash),
        "{which}: dashes {:?} {:?}",
        want.dash,
        got.dash
    );
    if let Some(bounds) = want.bounds {
        let drawn = box_of(&got.through);
        assert!(all_near(&bounds, &drawn), "{which}: {bounds:?} {drawn:?}");
        return;
    }
    // A long arc is drawn in two curves, so the page may pass through more points.
    let mut through = got.through.iter();
    for &point in &want.through {
        assert!(
            through.any(|&p| same(p, point)),
            "{which}: {point:?} is not passed through: {:?}",
            got.through
        );
    }
    let last = |s: &Shape| s.through.last().copied().unwrap_or_default();
    assert!(same(last(want), last(got)), "{which}: {want:?} {got:?}");
}

pub fn same_glyphs(want: &[Glyph], got: &[Glyph], name: &str) {
    assert_eq!(want.len(), got.len(), "{name}: the number of glyphs");
    for (index, (a, b)) in want.iter().zip(got).enumerate() {
        assert!(
            same(a.at, b.at),
            "{name}: glyph {index}: {:?} {:?}",
            a.at,
            b.at
        );
        assert!(
            a.outline.len() == b.outline.len()
                && a.outline.iter().zip(&b.outline).all(|(&a, &b)| same(a, b)),
            "{name}: glyph {index} has another outline"
        );
    }
}

fn numbers(text: &str) -> Vec<f64> {
    text.split_whitespace()
        .map(|n| n.parse().expect("a number"))
        .collect()
}

fn attribute<'a>(tag: &'a str, key: &str) -> Option<&'a str> {
    let after = &tag[tag.find(&format!(" {key}=\""))? + key.len() + 3..];
    Some(&after[..after.find('"')?])
}

fn value(tag: &str, key: &str) -> f64 {
    attribute(tag, key).map_or(0.0, |v| v.parse().expect("a number"))
}

fn hex(color: &str) -> [f64; 3] {
    let n = u32::from_str_radix(&color[1..], 16).expect("a colour");
    [16, 8, 0].map(|shift| f64::from((n >> shift) & 255) / 255.0)
}

/// The ends of the segments of SVG path data.
fn ends(data: &str, by: Point) -> Vec<Point> {
    data.split_inclusive(|c: char| c.is_ascii_alphabetic())
        .flat_map(|piece| {
            let values = piece.trim_end_matches(|c: char| c.is_ascii_alphabetic());
            let values = numbers(values);
            values
                .len()
                .checked_sub(2)
                .map(|at| (values[at] + by.0, values[at + 1] + by.1))
        })
        .collect()
}

pub fn of_svg(svg: &str) -> Figure {
    let mut out = Figure::default();
    let mut outlines: BTreeMap<String, Vec<Point>> = BTreeMap::new();
    let (mut defining, mut moved, mut scale) = (false, (0.0, 0.0), (1.0, 1.0));
    for tag in svg.split('<').skip(1) {
        let tag = &tag[..tag.find('>').expect("a closed tag")];
        let name = tag.split([' ', '/']).find(|w| !w.is_empty()).unwrap_or("");
        match name {
            "defs" => defining = !tag.starts_with('/'),
            "g" if tag.starts_with('/') => moved = (0.0, 0.0),
            "g" => {
                let transform = attribute(tag, "transform").expect("a transform");
                let mut parts = transform.split(['(', ')']);
                let at = numbers(parts.nth(1).expect("translate"));
                moved = (at[0], at[1]);
                scale = parts.nth(1).map_or((1.0, 1.0), |s| {
                    let s = numbers(s);
                    (s[0], s[1])
                });
            }
            "use" => {
                let id = &attribute(tag, "href").expect("href")[1..];
                out.glyphs.push(Glyph {
                    at: (
                        moved.0 + value(tag, "x") * scale.0,
                        moved.1 + value(tag, "y") * scale.1,
                    ),
                    outline: outlines[id].clone(),
                });
            }
            "path" if defining => {
                let data = attribute(tag, "d").expect("d");
                let id = attribute(tag, "id").expect("id").to_owned();
                outlines.insert(id, ends(data, (0.0, 0.0)));
            }
            "path" | "rect" | "circle" => out.shapes.push(svg_shape(tag, name, moved)),
            _ => {}
        }
    }
    out
}

fn svg_shape(tag: &str, name: &str, by: Point) -> Shape {
    let bounds = match name {
        "rect" => {
            let (x, y) = (value(tag, "x") + by.0, value(tag, "y") + by.1);
            Some([x, y, x + value(tag, "width"), y + value(tag, "height")])
        }
        "circle" => {
            let (x, y, r) = (
                value(tag, "cx") + by.0,
                value(tag, "cy") + by.1,
                value(tag, "r"),
            );
            Some([x - r, y - r, x + r, y + r])
        }
        _ => None,
    };
    Shape {
        through: attribute(tag, "d").map_or_else(Vec::new, |d| ends(d, by)),
        bounds,
        pieces: attribute(tag, "d").map_or(0, |d| d.matches('M').count()),
        fill: match attribute(tag, "fill") {
            Some("none") => None,
            Some(color) => Some(hex(color)),
            None => Some([0.0; 3]),
        },
        stroke: attribute(tag, "stroke").map(|c| {
            let width = attribute(tag, "stroke-width").map_or(1.0, |w| w.parse().expect("width"));
            (hex(c), width)
        }),
        dash: attribute(tag, "stroke-dasharray").map_or_else(Vec::new, numbers),
    }
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

/// Every object of the file by its number: its dictionary, and its stream inflated.
fn objects(pdf: &[u8]) -> BTreeMap<u32, (String, String)> {
    let mut out = BTreeMap::new();
    let mut rest = pdf;
    while let Some(at) = find(rest, b" 0 obj\n") {
        let digits = rest[..at]
            .iter()
            .rev()
            .take_while(|b| b.is_ascii_digit())
            .count();
        let id = std::str::from_utf8(&rest[at - digits..at]).expect("a number");
        let body = &rest[at + 7..];
        let end = find(body, b"endobj").expect("endobj");
        let body_of = &body[..end];
        let (dict, stream) = match find(body_of, b"stream\n") {
            Some(start) => {
                let data = &body_of[start + 7..find(body_of, b"\nendstream").expect("its end")];
                // A CMap is stored as it is; a font program is no text either way.
                let mut text = String::new();
                if flate2::read::ZlibDecoder::new(data)
                    .read_to_string(&mut text)
                    .is_err()
                {
                    text = String::from_utf8_lossy(data).into_owned();
                }
                (&body_of[..start], text)
            }
            None => (body_of, String::new()),
        };
        let dict = String::from_utf8_lossy(dict).into_owned();
        out.insert(id.parse().expect("a number"), (dict, stream));
        rest = &body[end..];
    }
    out
}

/// The words of the list or dictionary after `key`.
fn after<'a>(dict: &'a str, key: &str, open: &str, close: &str) -> Vec<&'a str> {
    let rest = &dict[dict.find(key).expect("the key") + key.len()..];
    let rest = &rest[rest.find(open).expect("its start") + open.len()..];
    rest[..rest.find(close).expect("its end")]
        .split_whitespace()
        .collect()
}

struct Font {
    outlines: Vec<Vec<Point>>,
    unicode: BTreeMap<u8, String>,
}

fn font(objects: &BTreeMap<u32, (String, String)>, id: &str) -> Font {
    let dict = &objects[&id.parse().expect("a reference")].0;
    let procs = after(dict, "/CharProcs", "<<", ">>");
    let outlines = procs
        .chunks(4)
        .map(|entry| {
            let glyph = &objects[&entry[1].parse().expect("a reference")].1;
            paint(glyph).0.pop().map_or_else(Vec::new, |s| s.through)
        })
        .collect();
    let cmap = after(dict, "/ToUnicode", "", "0 R");
    let cmap = &objects[&cmap[0].parse().expect("a reference")].1;
    let mut unicode = BTreeMap::new();
    for line in cmap.lines() {
        let parts: Vec<&str> = line
            .split(['<', '>', ' '])
            .filter(|s| !s.is_empty())
            .collect();
        if line.starts_with('<') && parts.len() == 2 {
            let code = u8::from_str_radix(parts[0], 16).expect("a code");
            let units: Vec<u16> = (0..parts[1].len() / 4)
                .map(|i| u16::from_str_radix(&parts[1][4 * i..4 * i + 4], 16).expect("a unit"))
                .collect();
            unicode.insert(code, String::from_utf16_lossy(&units));
        }
    }
    Font { outlines, unicode }
}

/// One `Tj`: the font, the code and where it stands.
struct Shown {
    font: String,
    code: u8,
    at: Point,
}

fn code_of(string: &str) -> u8 {
    if let Some(hex) = string.strip_prefix('<') {
        return u8::from_str_radix(hex.trim_end_matches('>'), 16).expect("a code");
    }
    let inside = &string.as_bytes()[1..string.len() - 1];
    match inside {
        [b'\\', b'n'] => b'\n',
        [b'\\', b'r'] => b'\r',
        [b'\\', b't'] => b'\t',
        [b'\\', b'b'] => 8,
        [b'\\', b'f'] => 12,
        [b'\\', other] => *other,
        [b'\\', octal @ ..] => octal.iter().fold(0, |v, b| v * 8 + (b - b'0')),
        [byte] => *byte,
        _ => panic!("one code at a time: {string:?}"),
    }
}

/// Read a content stream: the shapes it paints and the glyphs it shows.
fn paint(content: &str) -> (Vec<Shape>, Vec<Shown>, usize) {
    let mut shapes = Vec::new();
    let mut shown = Vec::new();
    let mut curved = 0;
    let mut state = Shape::default();
    let (mut fill, mut color, mut width) = ([0.0; 3], [0.0; 3], 1.0);
    let (mut curves, mut font, mut at) = (false, String::new(), (0.0, 0.0));
    for line in content.lines() {
        // A string may hold a space, so `Tj` is read from the line as a whole.
        if let Some(string) = line.strip_suffix(" Tj") {
            shown.push(Shown {
                font: font.clone(),
                code: code_of(string),
                at,
            });
            continue;
        }
        let mut words: Vec<&str> = line.split(' ').collect();
        let operator = words.pop().unwrap_or("");
        let values: Vec<f64> = words.iter().filter_map(|w| w.parse().ok()).collect();
        let painted = |f: bool, s: bool| (f.then_some(()), s.then_some(()));
        let paints = match operator {
            "f" | "f*" => Some(painted(true, false)),
            "S" => Some(painted(false, true)),
            "B" | "B*" => Some(painted(true, true)),
            _ => None,
        };
        if let Some((filled, stroked)) = paints {
            let mut shape = std::mem::take(&mut state);
            state.dash = shape.dash.clone();
            shape.fill = filled.map(|()| fill);
            shape.stroke = stroked.map(|()| (color, width));
            if stroked.is_none() {
                shape.dash = Vec::new();
            }
            curved += usize::from(curves && stroked.is_some() && filled.is_none());
            curves = false;
            shapes.push(shape);
            continue;
        }
        match operator {
            "m" | "l" => {
                state.pieces += usize::from(operator == "m");
                state.through.push((values[0], values[1]));
            }
            "c" => {
                curves = true;
                state.through.push((values[4], values[5]));
            }
            "rg" => fill = [values[0], values[1], values[2]],
            "RG" => color = [values[0], values[1], values[2]],
            "w" => width = values[0],
            "d" => {
                let inside = &line[line.find('[').expect("[") + 1..line.find(']').expect("]")];
                state.dash = numbers(inside);
            }
            "Tf" => words[0].clone_into(&mut font),
            "Tm" => at = (values[4], values[5]),
            "Q" => state.dash = Vec::new(),
            _ => {}
        }
    }
    (shapes, shown, curved)
}

/// The figure a PDF draws as a form.
pub fn of_pdf(pdf: &[u8]) -> Figure {
    let objects = objects(pdf);
    let (dict, content) = objects
        .values()
        .find(|(dict, _)| dict.contains("/Subtype /Form"))
        .expect("the figure's form");
    let list = after(dict, "/Font", "<<", ">>");
    let fonts: BTreeMap<String, Font> = list
        .chunks(4)
        .map(|e| (e[0].to_owned(), font(&objects, e[1])))
        .collect();
    let (shapes, shown, curved_strokes) = paint(content);
    let mut out = Figure {
        shapes,
        curved_strokes,
        ..Figure::default()
    };
    for glyph in shown {
        let font = &fonts[&glyph.font];
        let code = usize::from(glyph.code);
        out.text
            .push_str(font.unicode.get(&glyph.code).map_or("", String::as_str));
        if !font.outlines[code].is_empty() {
            out.glyphs.push(Glyph {
                at: glyph.at,
                outline: font.outlines[code].clone(),
            });
        }
    }
    out
}
