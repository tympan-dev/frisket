//! Compositor micro-typography: smart quotes, dashes, minus signs, and non-breaking unit ties.

const UNITS: &[&str] = &[
    "ms", "s", "us", "ns", "KiB", "MiB", "GiB", "TiB", "KB", "MB", "GB", "pt", "in", "mm", "px",
    "DPI",
];

/// Apply deterministic editorial micro-typography to prose text (never applied to `code` or `math`).
#[must_use]
pub fn typeset_prose(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 8);
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0usize;

    while i < chars.len() {
        let ch = chars[i];
        let prev = if i > 0 { Some(chars[i - 1]) } else { None };

        // Em-dash (`---`) and en-dash (`--`).
        if ch == '-' && i + 2 < chars.len() && chars[i + 1] == '-' && chars[i + 2] == '-' {
            out.push('\u{2014}');
            i += 3;
            continue;
        }
        if ch == '-' && i + 1 < chars.len() && chars[i + 1] == '-' {
            out.push('\u{2013}');
            i += 2;
            continue;
        }

        // `~` is a space that does not break, in an attribute as in the text.
        if ch == '~' {
            out.push('\u{00A0}');
            i += 1;
            continue;
        }

        // Smart double quotes (preserve prime after ASCII digits, e.g. 6.5").
        if ch == '"' {
            if prev.is_some_and(|p| p.is_ascii_digit()) {
                out.push('"');
            } else if prev.is_none()
                || prev.is_some_and(|p| p.is_whitespace() || matches!(p, '(' | '[' | '\u{2014}'))
            {
                out.push('\u{201C}');
            } else {
                out.push('\u{201D}');
            }
            i += 1;
            continue;
        }

        // Smart single quotes / apostrophes (preserve foot prime after digits, e.g. 5').
        if ch == '\'' {
            if prev.is_some_and(|p| p.is_ascii_digit()) {
                out.push('\'');
            } else if prev.is_none()
                || prev.is_some_and(|p| p.is_whitespace() || matches!(p, '(' | '['))
            {
                out.push('\u{2018}');
            } else {
                out.push('\u{2019}');
            }
            i += 1;
            continue;
        }

        out.push(ch);
        i += 1;
    }

    // Bind spaces between a number and a known unit (`50 ms` -> `50\u{00A0}ms`).
    bind_unit_ties(&out)
}

/// Optical left-margin hanging punctuation offset in sub-units (`#19`): opening curly quotes hang
/// `-35% em` into the left margin so body columns align visually along letter stems.
#[must_use]
pub fn hanging_left_offset_sub(first_char: char, em_sub: i32) -> i32 {
    match first_char {
        '\u{201C}' | '\u{2018}' => -(em_sub.saturating_mul(35) / 100),
        _ => 0,
    }
}

fn bind_unit_ties(s: &str) -> String {
    let words: Vec<&str> = s.split(' ').collect();
    if words.len() <= 1 {
        return s.to_owned();
    }
    let mut out = String::with_capacity(s.len());
    for (idx, w) in words.iter().enumerate() {
        if idx > 0 {
            let prev = words[idx - 1];
            let prev_ends_digit = prev.chars().last().is_some_and(|c| c.is_ascii_digit());
            let clean_unit = w.trim_end_matches(['.', ',', ';', ':', ')', ']']);
            if prev_ends_digit && UNITS.contains(&clean_unit) {
                out.push('\u{00A0}');
            } else {
                out.push(' ');
            }
        }
        out.push_str(w);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn microtype_quotes_dashes_and_ties() {
        assert_eq!(
            typeset_prose("Cut latency -- under 50 ms."),
            "Cut latency \u{2013} under 50\u{00A0}ms."
        );
        assert_eq!(
            typeset_prose("\"hello\" and 6.5\" page"),
            "\u{201C}hello\u{201D} and 6.5\" page"
        );
        assert_eq!(typeset_prose("a---b"), "a\u{2014}b");
    }
}
