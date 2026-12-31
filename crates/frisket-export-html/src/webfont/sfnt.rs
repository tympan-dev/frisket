//! The container of a TrueType font: its table directory, and reading and writing numbers.

pub(super) type Tag = [u8; 4];

pub(super) fn u16_at(data: &[u8], at: usize) -> Option<u16> {
    let bytes = data.get(at..at.checked_add(2)?)?;
    Some(u16::from_be_bytes(bytes.try_into().ok()?))
}

pub(super) fn u32_at(data: &[u8], at: usize) -> Option<u32> {
    let bytes = data.get(at..at.checked_add(4)?)?;
    Some(u32::from_be_bytes(bytes.try_into().ok()?))
}

/// An offset or length of a table, which fits a `u32` in any font that could be read.
pub(super) fn long(value: usize) -> [u8; 4] {
    u32::try_from(value).unwrap_or(u32::MAX).to_be_bytes()
}

pub(super) fn short(value: usize) -> [u8; 2] {
    u16::try_from(value).unwrap_or(u16::MAX).to_be_bytes()
}

/// The tables of a font by their tags, in the order of the tags.
pub(super) fn tables(font: &[u8]) -> Option<Vec<(Tag, &[u8])>> {
    let count = usize::from(u16_at(font, 4)?);
    let mut out = Vec::with_capacity(count);
    for index in 0..count {
        let record = 12 + index * 16;
        let tag: Tag = font.get(record..record + 4)?.try_into().ok()?;
        let at = usize::try_from(u32_at(font, record + 8)?).ok()?;
        let len = usize::try_from(u32_at(font, record + 12)?).ok()?;
        out.push((tag, font.get(at..at.checked_add(len)?)?));
    }
    out.sort_by_key(|t| t.0);
    Some(out)
}

fn checksum(data: &[u8]) -> u32 {
    data.chunks(4).fold(0u32, |sum, chunk| {
        let mut word = [0; 4];
        word[..chunk.len()].copy_from_slice(chunk);
        sum.wrapping_add(u32::from_be_bytes(word))
    })
}

/// Write `tables`, which are in the order of their tags, as a font.
pub(super) fn write(tables: &[(Tag, Vec<u8>)]) -> Vec<u8> {
    let count = tables.len();
    let power = count.checked_ilog2().unwrap_or(0);
    let range = 16 << power;
    let mut out = vec![0, 1, 0, 0];
    out.extend_from_slice(&short(count));
    out.extend_from_slice(&short(range));
    out.extend_from_slice(&short(power as usize));
    out.extend_from_slice(&short(count * 16 - range));
    let mut at = 12 + count * 16;
    let mut head_at = None;
    for (tag, data) in tables {
        out.extend_from_slice(tag);
        out.extend_from_slice(&checksum(data).to_be_bytes());
        out.extend_from_slice(&long(at));
        out.extend_from_slice(&long(data.len()));
        if tag == b"head" {
            head_at = Some(at);
        }
        at += data.len().next_multiple_of(4);
    }
    for (_, data) in tables {
        out.extend_from_slice(data);
        out.resize(out.len().next_multiple_of(4), 0);
    }
    // The checksum of the whole file, with its own field still nought.
    if let Some(at) = head_at {
        let adjustment = 0xB1B0_AFBA_u32.wrapping_sub(checksum(&out));
        if let Some(field) = out.get_mut(at + 8..at + 12) {
            field.copy_from_slice(&adjustment.to_be_bytes());
        }
    }
    out
}
