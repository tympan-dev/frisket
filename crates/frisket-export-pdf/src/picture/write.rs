//! A picture as a PDF form: its shapes as paths and its words as text in Type 3 fonts whose
//! glyphs are the picture's own outlines.

use std::collections::BTreeMap;

use pdf_writer::types::{LineCapStyle, LineJoinStyle, SystemInfo, UnicodeCmap};
use pdf_writer::{Content, Filter, Finish, Name, Pdf, Rect, Ref, Str};

use super::{Color, Letter, Mark, Pen, Segment, Shape, TympanVector};
use crate::images::zlib_compress;

/// Glyphs of one upem that fit one font.
struct Font {
    upem: u16,
    glyphs: Vec<(Option<String>, String, f32)>,
}

#[derive(Default)]
struct Fonts {
    list: Vec<Font>,
    codes: BTreeMap<(u16, Option<String>, String), (usize, u8)>,
}

impl Fonts {
    /// The font and code of a glyph, given out on first use.
    fn code(&mut self, letter: &Letter) -> (usize, u8) {
        let key = (letter.upem, letter.outline.clone(), letter.text.clone());
        if let Some(&known) = self.codes.get(&key) {
            return known;
        }
        let open = self
            .list
            .iter()
            .rposition(|f| f.upem == letter.upem && f.glyphs.len() < 256);
        let index = open.unwrap_or_else(|| {
            self.list.push(Font {
                upem: letter.upem,
                glyphs: Vec::new(),
            });
            self.list.len() - 1
        });
        let glyphs = &mut self.list[index].glyphs;
        let code = u8::try_from(glyphs.len()).unwrap_or(u8::MAX);
        glyphs.push((key.1.clone(), key.2.clone(), letter.advance));
        self.codes.insert(key, (index, code));
        (index, code)
    }
}

/// Write each figure as a form and name it among the page's XObjects under its source path.
pub(crate) fn write_forms(
    pdf: &mut Pdf,
    alloc: &mut impl FnMut() -> Ref,
    figures: &BTreeMap<String, TympanVector>,
    xobjects: &mut BTreeMap<String, (String, Ref)>,
) {
    for (index, (src, figure)) in figures.iter().enumerate() {
        let id = alloc();
        write_form(pdf, alloc, id, figure);
        xobjects.insert(src.clone(), (format!("Fig{}", index + 1), id));
    }
}

fn path(content: &mut Content, segments: &[Segment]) {
    for segment in segments {
        match *segment {
            Segment::Move(p) => content.move_to(p.0, p.1),
            Segment::Line(p) => content.line_to(p.0, p.1),
            Segment::Cubic(a, b, p) => content.cubic_to(a.0, a.1, b.0, b.1, p.0, p.1),
            Segment::Close => content.close_path(),
        };
    }
}

fn set_pen(content: &mut Content, pen: &Pen) {
    content.set_stroke_rgb(pen.color.0, pen.color.1, pen.color.2);
    content.set_line_width(pen.width);
    content.set_line_cap(if pen.round_cap {
        LineCapStyle::RoundCap
    } else {
        LineCapStyle::ButtCap
    });
    content.set_line_join(if pen.round_join {
        LineJoinStyle::RoundJoin
    } else {
        LineJoinStyle::MiterJoin
    });
    content.set_dash_pattern(pen.dash.iter().copied(), 0.0);
}

fn draw_shape(content: &mut Content, shape: &Shape) {
    content.save_state();
    if let Some(c) = shape.fill {
        content.set_fill_rgb(c.0, c.1, c.2);
    }
    if let Some(pen) = &shape.stroke {
        set_pen(content, pen);
    }
    if shape.fill.is_some() || shape.stroke.is_some() {
        path(content, &shape.segments);
        match (shape.fill.is_some(), shape.stroke.is_some(), shape.even_odd) {
            (true, true, false) => content.fill_nonzero_and_stroke(),
            (true, true, true) => content.fill_even_odd_and_stroke(),
            (true, false, false) => content.fill_nonzero(),
            (true, false, true) => content.fill_even_odd(),
            _ => content.stroke(),
        };
    }
    content.restore_state();
}

fn draw_words(content: &mut Content, color: Color, letters: &[Letter], fonts: &mut Fonts) {
    content.set_fill_rgb(color.0, color.1, color.2);
    content.begin_text();
    for letter in letters {
        let (font, code) = fonts.code(letter);
        let name = format!("T{font}");
        content.set_font(
            Name(name.as_bytes()),
            f32::from(letter.upem) * letter.scale.0,
        );
        let tall = letter.scale.1 / letter.scale.0;
        content.set_text_matrix([1.0, 0.0, 0.0, -tall, letter.at.0, letter.at.1]);
        content.show(Str(&[code]));
    }
    content.end_text();
}

fn write_form(pdf: &mut Pdf, alloc: &mut impl FnMut() -> Ref, id: Ref, figure: &TympanVector) {
    let mut content = Content::new();
    let mut fonts = Fonts::default();
    // SVG's limit, where PDF's own is 10.
    content.set_miter_limit(4.0);
    for mark in &figure.marks {
        match mark {
            Mark::Shape(shape) => draw_shape(&mut content, shape),
            Mark::Words { color, letters } => {
                draw_words(&mut content, *color, letters, &mut fonts);
            }
        }
    }
    let font_ids: Vec<Ref> = fonts
        .list
        .iter()
        .map(|font| write_font(pdf, alloc, font, &figure.outlines))
        .collect();

    let compressed = zlib_compress(&content.finish());
    let mut form = pdf.form_xobject(id, &compressed);
    form.filter(Filter::FlateDecode);
    form.bbox(Rect::new(0.0, 0.0, figure.width, figure.height));
    let mut resources = form.resources();
    let mut dict = resources.fonts();
    for (index, font) in font_ids.iter().enumerate() {
        dict.pair(Name(format!("T{index}").as_bytes()), *font);
    }
}

fn write_font(
    pdf: &mut Pdf,
    alloc: &mut impl FnMut() -> Ref,
    font: &Font,
    outlines: &BTreeMap<String, Vec<Segment>>,
) -> Ref {
    let (id, cmap_id) = (alloc(), alloc());
    let em = f32::from(font.upem);
    let mut procs = Vec::new();
    for (outline, _, advance) in &font.glyphs {
        let segments = outline.as_ref().and_then(|o| outlines.get(o));
        let mut glyph = Content::new();
        // A shape glyph takes the colour of the text.
        glyph.start_shape_glyph(*advance, -em, -em, 2.0 * em, 2.0 * em);
        if let Some(segments) = segments {
            path(&mut glyph, segments);
            glyph.fill_nonzero();
        }
        let proc_id = alloc();
        pdf.stream(proc_id, &zlib_compress(&glyph.finish()))
            .filter(Filter::FlateDecode);
        procs.push(proc_id);
    }
    let names: Vec<String> = (0..procs.len()).map(|code| format!("g{code}")).collect();
    let mut cmap: UnicodeCmap<u8> = UnicodeCmap::new(
        Name(b"Adobe-Identity-UCS"),
        SystemInfo {
            registry: Str(b"Adobe"),
            ordering: Str(b"UCS"),
            supplement: 0,
        },
    );
    for (code, (_, text, _)) in font.glyphs.iter().enumerate() {
        let code = u8::try_from(code).unwrap_or(u8::MAX);
        // A glyph that stands for no character of its own, such as a later part of a formula, is
        // said to be a zero-width space, or a reader makes characters up from its code.
        if text.is_empty() {
            cmap.pair(code, '\u{200B}');
        } else {
            cmap.pair_with_multiple(code, text.chars());
        }
    }
    pdf.cmap(cmap_id, &cmap.finish());

    let mut dict = pdf.type3_font(id);
    dict.matrix([1.0 / em, 0.0, 0.0, 1.0 / em, 0.0, 0.0]);
    dict.bbox(Rect::new(-em, -em, 2.0 * em, 2.0 * em));
    dict.first_char(0);
    dict.last_char(u8::try_from(procs.len().saturating_sub(1)).unwrap_or(u8::MAX));
    dict.widths(font.glyphs.iter().map(|g| g.2));
    dict.to_unicode(cmap_id);
    let mut char_procs = dict.char_procs();
    for (name, proc_id) in names.iter().zip(&procs) {
        char_procs.pair(Name(name.as_bytes()), *proc_id);
    }
    char_procs.finish();
    let mut encoding = dict.encoding_custom();
    encoding
        .differences()
        .consecutive(0, names.iter().map(|n| Name(n.as_bytes())));
    id
}
