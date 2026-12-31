//! The nearest accepted name to a mistyped one.

/// Other languages' names for a key, tried before spelling distance.
const ALIASES: &[(&str, &str)] = &[
    ("color", "role"),
    ("colour", "role"),
    ("type", "template"),
    ("layout", "template"),
    ("name", "title"),
    ("heading", "title"),
    ("alt", "caption"),
    ("path", "src"),
    ("file", "src"),
    ("width", "scene_width"),
    ("height", "scene_height"),
    ("slide_aspect", "slide_size"),
    ("aspect", "slide_size"),
    ("page_size", "page"),
    ("paper", "page"),
    ("cols", "columns"),
];

/// The accepted name that `word` most likely stands for.
pub(crate) fn nearest<'a>(word: &str, names: &[&'a str]) -> Option<&'a str> {
    let lower = word.to_ascii_lowercase();
    if let Some(found) = names
        .iter()
        .copied()
        .find(|n| *n == lower || ALIASES.iter().any(|(a, b)| *a == lower && b == n))
    {
        return Some(found);
    }
    names
        .iter()
        .copied()
        .map(|n| (distance(&lower, n), n))
        .filter(|(d, n)| *d <= 2 && *d * 2 < n.len())
        .min()
        .map(|(_, n)| n)
}

/// Levenshtein distance over bytes.
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<u8> = b.bytes().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.bytes().enumerate() {
        let mut diagonal = i;
        let mut left = i + 1;
        for (cell, cb) in row.iter_mut().skip(1).zip(&b) {
            let above = *cell;
            let value = (diagonal + usize::from(ca != *cb))
                .min(above + 1)
                .min(left + 1);
            diagonal = above;
            left = value;
            *cell = value;
        }
        if let Some(first) = row.first_mut() {
            *first = i + 1;
        }
    }
    row.last().copied().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::nearest;

    #[test]
    fn typos_and_aliases_find_their_key() {
        assert_eq!(nearest("titel", &["title", "role"]), Some("title"));
        assert_eq!(nearest("color", &["title", "role"]), Some("role"));
        assert_eq!(nearest("frobnicate", &["title", "role"]), None);
    }
}
