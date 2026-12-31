//! The reader of the SVG that Tympan writes. Every element and attribute it meets must be one it
//! draws.

use std::collections::BTreeMap;

use super::path::{self, numbers};
use super::{Color, Letter, Mark, Pen, Point, Segment, Shape, TympanVector};

/// One tag: its name, its attributes, and whether it closes an element.
struct Tag<'a> {
    name: &'a str,
    attributes: BTreeMap<&'a str, &'a str>,
    closing: bool,
}

impl<'a> Tag<'a> {
    fn read(inside: &'a str) -> Result<Self, String> {
        let closing = inside.starts_with('/');
        let inside = inside.trim_start_matches('/').trim_end_matches('/');
        let (name, mut rest) = inside.split_once(' ').unwrap_or((inside, ""));
        let mut attributes = BTreeMap::new();
        while let Some((key, after)) = rest.trim_start().split_once("=\"") {
            let (value, more) = after
                .split_once('"')
                .ok_or_else(|| format!("an attribute of `{name}` is not closed"))?;
            attributes.insert(key, value);
            rest = more;
        }
        Ok(Self {
            name,
            attributes,
            closing,
        })
    }

    /// Refuse an attribute that is not drawn.
    fn only(&self, known: &[&str]) -> Result<(), String> {
        match self.attributes.keys().find(|k| !known.contains(k)) {
            Some(key) => Err(format!("`{key}` of `{}` cannot be drawn", self.name)),
            None => Ok(()),
        }
    }

    fn text(&self, key: &str) -> Result<&'a str, String> {
        self.attributes
            .get(key)
            .copied()
            .ok_or_else(|| format!("`{}` has no `{key}`", self.name))
    }

    /// A number, `or` when it is not stated.
    fn number(&self, key: &str, or: f32) -> Result<f32, String> {
        match self.attributes.get(key) {
            Some(v) => v.parse().map_err(|_| format!("`{v}` is not a number")),
            None => Ok(or),
        }
    }
}

fn color(hex: &str) -> Result<Color, String> {
    let bad = || format!("`{hex}` is not a colour");
    let digits = hex.strip_prefix('#').filter(|d| d.len() == 6);
    let value = u32::from_str_radix(digits.ok_or_else(bad)?, 16).map_err(|_| bad())?;
    let [_, r, g, b] = value.to_be_bytes();
    Ok((
        f32::from(r) / 255.0,
        f32::from(g) / 255.0,
        f32::from(b) / 255.0,
    ))
}

/// What the `<g>` now open does to what it holds.
enum Group {
    None,
    Moved(Point),
    Words {
        at: Point,
        scale: Point,
        color: Color,
        letters: Vec<Letter>,
    },
}

struct Reader {
    picture: TympanVector,
    group: Group,
    defining: bool,
}

pub(super) fn read(svg: &str) -> Result<TympanVector, String> {
    let mut reader = Reader {
        picture: TympanVector {
            width: 0.0,
            height: 0.0,
            marks: Vec::new(),
            outlines: BTreeMap::new(),
        },
        group: Group::None,
        defining: false,
    };
    let mut rest = svg;
    while let Some(open) = rest.find('<') {
        let close = rest[open..]
            .find('>')
            .ok_or_else(|| "a tag is not closed".to_owned())?;
        let tag = Tag::read(&rest[open + 1..open + close])?;
        rest = &rest[open + close + 1..];
        reader.tag(&tag)?;
    }
    Ok(reader.picture)
}

impl Reader {
    fn tag(&mut self, tag: &Tag<'_>) -> Result<(), String> {
        match tag.name {
            "svg" if !tag.closing => {
                self.picture.width = tag.number("width", 0.0)?;
                self.picture.height = tag.number("height", 0.0)?;
            }
            // Their words are escaped, so they hold no tags.
            "svg" | "title" | "desc" => {}
            "defs" => self.defining = !tag.closing,
            "g" => return self.group(tag),
            "use" => return self.letter(tag),
            "rect" => return self.rect(tag),
            "circle" => return self.circle(tag),
            "path" if self.defining => return self.outline(tag),
            "path" => return self.path(tag),
            other => return Err(format!("the element `{other}` cannot be drawn")),
        }
        Ok(())
    }

    fn group(&mut self, tag: &Tag<'_>) -> Result<(), String> {
        if tag.closing {
            if let Group::Words { color, letters, .. } =
                std::mem::replace(&mut self.group, Group::None)
            {
                self.picture.marks.push(Mark::Words { color, letters });
            }
            return Ok(());
        }
        tag.only(&["transform", "fill"])?;
        let transform = tag.text("transform")?;
        let inside = |part: &str, name: &str| {
            part.strip_prefix(name)
                .and_then(|p| p.strip_suffix(')'))
                .ok_or_else(|| format!("the transform `{transform}` cannot be drawn"))
                .and_then(numbers)
        };
        let (moved, scaled) = match transform.find(" scale(") {
            Some(at) => (&transform[..at], Some(&transform[at + 1..])),
            None => (transform, None),
        };
        let &[x, y] = inside(moved, "translate(")?.as_slice() else {
            return Err(format!("the transform `{transform}` cannot be drawn"));
        };
        self.group = match scaled {
            None => Group::Moved((x, y)),
            Some(scaled) => {
                let &[across, down] = inside(scaled, "scale(")?.as_slice() else {
                    return Err(format!("the transform `{transform}` cannot be drawn"));
                };
                Group::Words {
                    at: (x, y),
                    scale: (across, -down),
                    color: color(tag.text("fill")?)?,
                    letters: Vec::new(),
                }
            }
        };
        Ok(())
    }

    /// A glyph of the words now open; its characters are filled in afterwards.
    fn letter(&mut self, tag: &Tag<'_>) -> Result<(), String> {
        tag.only(&["href", "x", "y"])?;
        let Group::Words {
            at, scale, letters, ..
        } = &mut self.group
        else {
            return Err("a glyph outside a line of words cannot be drawn".to_owned());
        };
        let id = tag.text("href")?.trim_start_matches('#').to_owned();
        let (x, y) = (tag.number("x", 0.0)?, tag.number("y", 0.0)?);
        letters.push(Letter {
            outline: Some(id),
            text: String::new(),
            upem: 1,
            at: (at.0 + x * scale.0, at.1 - y * scale.1),
            scale: *scale,
            advance: 0.0,
        });
        Ok(())
    }

    fn outline(&mut self, tag: &Tag<'_>) -> Result<(), String> {
        tag.only(&["id", "d"])?;
        self.picture
            .outlines
            .insert(tag.text("id")?.to_owned(), path::read(tag.text("d")?)?);
        Ok(())
    }

    fn rect(&mut self, tag: &Tag<'_>) -> Result<(), String> {
        tag.only(&["x", "y", "width", "height", "rx", "fill"])?;
        let at = (tag.number("x", 0.0)?, tag.number("y", 0.0)?);
        let size = (tag.number("width", 0.0)?, tag.number("height", 0.0)?);
        let segments = path::rect(at, size, tag.number("rx", 0.0)?);
        self.shape(tag, segments)
    }

    fn circle(&mut self, tag: &Tag<'_>) -> Result<(), String> {
        tag.only(&["cx", "cy", "r", "fill"])?;
        let r = tag.number("r", 0.0)?;
        let at = (tag.number("cx", 0.0)? - r, tag.number("cy", 0.0)? - r);
        self.shape(tag, path::rect(at, (2.0 * r, 2.0 * r), r))
    }

    fn path(&mut self, tag: &Tag<'_>) -> Result<(), String> {
        tag.only(&[
            "d",
            "fill",
            "fill-rule",
            "stroke",
            "stroke-width",
            "stroke-linecap",
            "stroke-linejoin",
            "stroke-dasharray",
        ])?;
        self.shape(tag, path::read(tag.text("d")?)?)
    }

    fn shape(&mut self, tag: &Tag<'_>, mut segments: Vec<Segment>) -> Result<(), String> {
        let by = match self.group {
            Group::None => (0.0, 0.0),
            Group::Moved(by) => by,
            Group::Words { .. } => return Err("a shape among words cannot be drawn".to_owned()),
        };
        path::shift(&mut segments, by);
        // SVG fills a shape black when it states no paint.
        let fill = match tag.attributes.get("fill").copied() {
            Some("none") => None,
            Some(hex) => Some(color(hex)?),
            None => Some((0.0, 0.0, 0.0)),
        };
        self.picture.marks.push(Mark::Shape(Shape {
            segments,
            fill,
            even_odd: tag.attributes.get("fill-rule") == Some(&"evenodd"),
            stroke: pen(tag)?,
        }));
        Ok(())
    }
}

fn pen(tag: &Tag<'_>) -> Result<Option<Pen>, String> {
    let Some(paint) = tag.attributes.get("stroke") else {
        return Ok(None);
    };
    let round = |key: &str| match tag.attributes.get(key) {
        None => Ok(false),
        Some(&"round") => Ok(true),
        Some(other) => Err(format!("`{key}=\"{other}\"` cannot be drawn")),
    };
    Ok(Some(Pen {
        color: color(paint)?,
        width: tag.number("stroke-width", 1.0)?,
        round_cap: round("stroke-linecap")?,
        round_join: round("stroke-linejoin")?,
        dash: numbers(tag.attributes.get("stroke-dasharray").unwrap_or(&""))?,
    }))
}
