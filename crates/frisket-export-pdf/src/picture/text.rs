//! What each outline of the picture spells. Tympan writes its words run by run in drawing order,
//! one `<use>` for every glyph that has an outline; the drawing says what characters those were.

use tympan_model::drawing::{Drawing, OpKind};
use tympan_model::kit::Kit;
use tympan_model::text::{Outlines, Part, Run};
use tympan_text::Fonts;

use super::{Letter, Mark, TympanVector};

/// Give every line of words its characters, and its blank glyphs, so that words stay apart.
pub(super) fn spell(
    picture: &mut TympanVector,
    drawing: &Drawing,
    kit: &Kit,
) -> Result<(), String> {
    let fonts = Fonts::new(&kit.typography.fonts);
    let runs = drawing.ops.iter().flat_map(|op| match &op.kind {
        OpKind::Glyphs { line, .. } => line.parts.iter(),
        _ => [].iter(),
    });
    let mut words = picture.marks.iter_mut().filter_map(|mark| match mark {
        Mark::Words { letters, .. } => Some(letters),
        Mark::Shape(_) => None,
    });
    let differ = || "the picture's words are not the drawing's".to_owned();
    for part in runs {
        let Part::Run { run, .. } = part else {
            continue;
        };
        let inked: Vec<bool> = run
            .glyphs
            .iter()
            .map(|g| {
                fonts
                    .outline(run.instance, g.id)
                    .is_some_and(|o| !o.commands.is_empty())
            })
            .collect();
        if !inked.contains(&true) {
            continue;
        }
        let letters = words.next().ok_or_else(differ)?;
        if letters.len() != inked.iter().filter(|&&i| i).count() {
            return Err(differ());
        }
        *letters = spelled(run, &inked, std::mem::take(letters)).ok_or_else(differ)?;
    }
    match words.next() {
        Some(_) => Err(differ()),
        None => Ok(()),
    }
}

/// The glyphs of `run` in order: those the picture drew, and between them the blank ones.
fn spelled(run: &Run, inked: &[bool], drawn: Vec<Letter>) -> Option<Vec<Letter>> {
    let (first_at, scale) = drawn.first().map(|l| (l.at, l.scale))?;
    let first = run.glyphs.get(inked.iter().position(|&i| i)?)?;
    let origin = (
        first_at.0 - first.x as f32 * scale.0,
        first_at.1 + first.y as f32 * scale.1,
    );
    let end = run.advance as f32 / run.size.max(1) as f32 * f32::from(run.upem);
    let mut drawn = drawn.into_iter();
    let mut out = Vec::with_capacity(run.glyphs.len());
    for (index, (glyph, &ink)) in run.glyphs.iter().zip(inked).enumerate() {
        let next = run.glyphs.get(index + 1);
        let mut letter = if ink {
            drawn.next()?
        } else {
            Letter {
                outline: None,
                text: String::new(),
                upem: 1,
                at: (
                    origin.0 + glyph.x as f32 * scale.0,
                    origin.1 - glyph.y as f32 * scale.1,
                ),
                scale,
                advance: 0.0,
            }
        };
        letter.upem = run.upem.max(1);
        letter.advance = next.map_or(end, |n| n.x as f32) - glyph.x as f32;
        letter.text = characters(run, index).to_owned();
        out.push(letter);
    }
    Some(out)
}

/// The characters glyph `index` stands for: those of its cluster, given to the cluster's first
/// glyph.
fn characters(run: &Run, index: usize) -> &str {
    let Some(start) = run.glyphs.get(index).map(|g| g.cluster) else {
        return "";
    };
    let repeats = index
        .checked_sub(1)
        .and_then(|i| run.glyphs.get(i))
        .is_some_and(|g| g.cluster == start);
    if repeats {
        return "";
    }
    let end = run
        .glyphs
        .iter()
        .map(|g| g.cluster)
        .filter(|&c| c > start)
        .min()
        .unwrap_or(run.text.len());
    run.text.get(start..end).unwrap_or("")
}
