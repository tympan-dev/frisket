//! A Tympan figure in a PDF, drawn from Tympan's own finished picture: the SVG it writes is read
//! mark by mark and written again as PDF, so that no rule of how a figure looks is stated here.
//!
//! The reader knows the elements and attributes Tympan writes and refuses every other one, so
//! that a mark it does not understand is an error and never a mark left out. Letters stay text:
//! each outline becomes a glyph of a Type 3 font that maps back to its characters.

mod path;
mod svg;
mod text;
mod write;

use std::collections::BTreeMap;

use tympan_model::drawing::Drawing;
use tympan_model::kit::Kit;

pub(crate) use write::write_forms;

/// A point in scene units, y downwards.
pub(crate) type Point = (f32, f32);

#[derive(Clone, Copy, Debug)]
pub(crate) enum Segment {
    Move(Point),
    Line(Point),
    Cubic(Point, Point, Point),
    Close,
}

pub(crate) type Color = (f32, f32, f32);

#[derive(Clone, Debug)]
pub(crate) struct Pen {
    pub(crate) color: Color,
    pub(crate) width: f32,
    pub(crate) round_cap: bool,
    pub(crate) round_join: bool,
    pub(crate) dash: Vec<f32>,
}

#[derive(Clone, Debug)]
pub(crate) struct Shape {
    pub(crate) segments: Vec<Segment>,
    pub(crate) fill: Option<Color>,
    pub(crate) even_odd: bool,
    pub(crate) stroke: Option<Pen>,
}

/// One glyph of a line of words.
#[derive(Clone, Debug)]
pub(crate) struct Letter {
    /// The outline it is drawn with; `None` for a blank glyph.
    pub(crate) outline: Option<String>,
    /// The characters it stands for.
    pub(crate) text: String,
    pub(crate) upem: u16,
    /// Its origin.
    pub(crate) at: Point,
    /// Scene units to one font unit, across and up.
    pub(crate) scale: Point,
    /// Its advance in font units.
    pub(crate) advance: f32,
}

#[derive(Clone, Debug)]
pub(crate) enum Mark {
    Shape(Shape),
    Words { color: Color, letters: Vec<Letter> },
}

/// A verified Tympan figure as its picture draws it, ready for vector PDF emission.
#[derive(Clone, Debug)]
pub struct TympanVector {
    pub(crate) width: f32,
    pub(crate) height: f32,
    pub(crate) marks: Vec<Mark>,
    /// Glyph outlines in font units, by the id the picture gives them.
    pub(crate) outlines: BTreeMap<String, Vec<Segment>>,
}

impl TympanVector {
    /// Read the SVG Tympan wrote for `drawing`, which says what characters its outlines stand for.
    ///
    /// # Errors
    ///
    /// What in the picture cannot be drawn exactly.
    pub fn read(svg: &[u8], drawing: &Drawing, kit: &Kit) -> Result<Self, String> {
        let svg = std::str::from_utf8(svg).map_err(|_| "the picture is not UTF-8".to_owned())?;
        let mut picture = svg::read(svg)?;
        text::spell(&mut picture, drawing, kit)?;
        Ok(picture)
    }
}
