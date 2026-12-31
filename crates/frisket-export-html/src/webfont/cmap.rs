//! A character map of only the characters of the page, so that a browser takes any other from
//! another font and never draws an emptied glyph.

use super::sfnt::{long, short};

/// A `cmap` of one format 12 subtable from pairs of code point and glyph, in code point order.
pub(super) fn write(pairs: &[(u32, u32)]) -> Vec<u8> {
    // Runs in which code points and glyphs rise together.
    let mut groups: Vec<(u32, u32, u32)> = Vec::new();
    for &(code, glyph) in pairs {
        match groups.last_mut() {
            Some((first, last, start))
                if code == *last + 1 && glyph == *start + (code - *first) =>
            {
                *last = code;
            }
            _ => groups.push((code, code, glyph)),
        }
    }
    let mut out = Vec::new();
    out.extend_from_slice(&short(0));
    out.extend_from_slice(&short(1));
    // Windows, full Unicode.
    out.extend_from_slice(&short(3));
    out.extend_from_slice(&short(10));
    out.extend_from_slice(&long(12));
    out.extend_from_slice(&short(12));
    out.extend_from_slice(&short(0));
    out.extend_from_slice(&long(16 + groups.len() * 12));
    out.extend_from_slice(&long(0));
    out.extend_from_slice(&long(groups.len()));
    for (first, last, glyph) in groups {
        out.extend_from_slice(&first.to_be_bytes());
        out.extend_from_slice(&last.to_be_bytes());
        out.extend_from_slice(&glyph.to_be_bytes());
    }
    out
}
