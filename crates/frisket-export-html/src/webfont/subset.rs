//! Cut a TrueType font to the glyphs of some characters. Glyphs keep their numbers: the outlines
//! and variations of the others are emptied.

use std::collections::BTreeSet;

use skrifa::MetadataProvider;
use skrifa::raw::FontRef;

use super::cmap;
use super::sfnt::{self, Tag, long, u16_at, u32_at};

/// Tables a subset keeps as they are. Substitution and positioning are left out.
const KEPT: &[&Tag] = &[
    b"HVAR", b"MVAR", b"OS/2", b"STAT", b"avar", b"cvt ", b"fpgm", b"fvar", b"gasp", b"head",
    b"hhea", b"hmtx", b"maxp", b"name", b"prep",
];

/// The subset, or nothing for a font without TrueType outlines.
pub(super) fn subset(font: &[u8], used: &BTreeSet<char>) -> Option<Vec<u8>> {
    let tables = sfnt::tables(font)?;
    let table = |tag: &Tag| tables.iter().find(|t| t.0 == *tag).map(|t| t.1);
    let outlines = outlines(table(b"head")?, table(b"loca")?, table(b"glyf")?)?;

    let reference = FontRef::new(font).ok()?;
    let charmap = reference.charmap();
    let pairs: Vec<(u32, u32)> = used
        .iter()
        .filter_map(|&c| charmap.map(c).map(|g| (u32::from(c), g.to_u32())))
        .collect();
    let mut glyphs: BTreeSet<usize> = pairs.iter().map(|p| p.1 as usize).collect();
    glyphs.insert(0);
    close_over_components(&mut glyphs, &outlines);

    let mut glyf = Vec::new();
    let mut loca = Vec::new();
    for (glyph, data) in outlines.iter().enumerate() {
        loca.extend_from_slice(&long(glyf.len()));
        if glyphs.contains(&glyph) {
            glyf.extend_from_slice(data);
            glyf.resize(glyf.len().next_multiple_of(4), 0);
        }
    }
    loca.extend_from_slice(&long(glyf.len()));

    let mut out: Vec<(Tag, Vec<u8>)> = tables
        .iter()
        .filter(|t| KEPT.contains(&&t.0))
        .map(|t| (t.0, t.1.to_vec()))
        .collect();
    let head = &mut out.iter_mut().find(|t| t.0 == *b"head")?.1;
    // No checksum yet, and long offsets in `loca`.
    head.get_mut(8..12)?.fill(0);
    head.get_mut(50..52)?.copy_from_slice(&1u16.to_be_bytes());
    out.push((*b"cmap", cmap::write(&pairs)));
    out.push((*b"glyf", glyf));
    out.push((*b"loca", loca));
    // Version 3 of `post` names no glyphs; its other fields are those of the font.
    let mut post = table(b"post")?.get(..32)?.to_vec();
    post[..4].copy_from_slice(&0x0003_0000_u32.to_be_bytes());
    out.push((*b"post", post));
    if let Some(gvar) = table(b"gvar") {
        out.push((*b"gvar", variations(gvar, &glyphs)?));
    }
    out.sort_by_key(|t| t.0);
    Some(sfnt::write(&out))
}

/// The outline of each glyph.
fn outlines<'a>(head: &[u8], loca: &[u8], glyf: &'a [u8]) -> Option<Vec<&'a [u8]>> {
    let longs = u16_at(head, 50)? == 1;
    let offsets: Vec<usize> = if longs {
        loca.as_chunks::<4>()
            .0
            .iter()
            .map(|&c| u32::from_be_bytes(c) as usize)
            .collect()
    } else {
        loca.as_chunks::<2>()
            .0
            .iter()
            .map(|&c| usize::from(u16::from_be_bytes(c)) * 2)
            .collect()
    };
    offsets.windows(2).map(|w| glyf.get(w[0]..w[1])).collect()
}

/// Add the glyphs that composite glyphs are made of.
fn close_over_components(glyphs: &mut BTreeSet<usize>, outlines: &[&[u8]]) {
    let mut open: Vec<usize> = glyphs.iter().copied().collect();
    while let Some(glyph) = open.pop() {
        for part in outlines.get(glyph).map_or_else(Vec::new, |o| components(o)) {
            if glyphs.insert(part) {
                open.push(part);
            }
        }
    }
}

fn components(outline: &[u8]) -> Vec<usize> {
    const WORDS: u16 = 0x0001;
    const SCALE: u16 = 0x0008;
    const MORE: u16 = 0x0020;
    const X_Y_SCALE: u16 = 0x0040;
    const TWO_BY_TWO: u16 = 0x0080;
    let mut out = Vec::new();
    // A composite glyph says it has -1 contours.
    if u16_at(outline, 0) != Some(0xFFFF) {
        return out;
    }
    let mut at = 10;
    while let (Some(flags), Some(glyph)) = (u16_at(outline, at), u16_at(outline, at + 2)) {
        out.push(usize::from(glyph));
        at += 4 + if flags & WORDS != 0 { 4 } else { 2 };
        at += match flags {
            f if f & SCALE != 0 => 2,
            f if f & X_Y_SCALE != 0 => 4,
            f if f & TWO_BY_TWO != 0 => 8,
            _ => 0,
        };
        if flags & MORE == 0 {
            break;
        }
    }
    out
}

/// `gvar` with the variations of the kept glyphs alone, addressed by long offsets.
fn variations(gvar: &[u8], glyphs: &BTreeSet<usize>) -> Option<Vec<u8>> {
    const HEADER: usize = 20;
    let axes = usize::from(u16_at(gvar, 4)?);
    let shared = usize::from(u16_at(gvar, 6)?);
    let shared_at = u32_at(gvar, 8)? as usize;
    let count = usize::from(u16_at(gvar, 12)?);
    let longs = u16_at(gvar, 14)? & 1 == 1;
    let data_at = u32_at(gvar, 16)? as usize;
    let offset = |index: usize| -> Option<usize> {
        if longs {
            Some(u32_at(gvar, HEADER + index * 4)? as usize)
        } else {
            Some(usize::from(u16_at(gvar, HEADER + index * 2)?) * 2)
        }
    };
    let tuples = gvar.get(shared_at..shared_at + shared * axes * 2)?;
    let mut offsets = Vec::new();
    let mut data = Vec::new();
    for glyph in 0..count {
        offsets.extend_from_slice(&long(data.len()));
        if glyphs.contains(&glyph) {
            data.extend_from_slice(
                gvar.get(data_at + offset(glyph)?..data_at + offset(glyph + 1)?)?,
            );
            data.resize(data.len().next_multiple_of(2), 0);
        }
    }
    offsets.extend_from_slice(&long(data.len()));
    let tuples_at = HEADER + offsets.len();
    let mut out = gvar.get(..8)?.to_vec();
    out.extend_from_slice(&long(tuples_at));
    out.extend_from_slice(gvar.get(12..14)?);
    out.extend_from_slice(&1u16.to_be_bytes());
    out.extend_from_slice(&long(tuples_at + tuples.len()));
    out.extend_from_slice(&offsets);
    out.extend_from_slice(tuples);
    out.extend_from_slice(&data);
    Some(out)
}
