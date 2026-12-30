//! Base64 (RFC 4648, the standard alphabet), as figures are embedded in HTML and as files cross
//! the MCP server.

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Encode raw bytes as standard Base64 without line breaks.
#[must_use]
pub fn encode_base64(input: &[u8]) -> String {
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    let (chunks, rem) = input.as_chunks::<3>();
    for chunk in chunks {
        let n = (u32::from(chunk[0]) << 16) | (u32::from(chunk[1]) << 8) | u32::from(chunk[2]);
        out.push(ALPHABET[((n >> 18) & 63) as usize] as char);
        out.push(ALPHABET[((n >> 12) & 63) as usize] as char);
        out.push(ALPHABET[((n >> 6) & 63) as usize] as char);
        out.push(ALPHABET[(n & 63) as usize] as char);
    }
    if rem.len() == 1 {
        let n = u32::from(rem[0]) << 16;
        out.push(ALPHABET[((n >> 18) & 63) as usize] as char);
        out.push(ALPHABET[((n >> 12) & 63) as usize] as char);
        out.push('=');
        out.push('=');
    } else if rem.len() == 2 {
        let n = (u32::from(rem[0]) << 16) | (u32::from(rem[1]) << 8);
        out.push(ALPHABET[((n >> 18) & 63) as usize] as char);
        out.push(ALPHABET[((n >> 12) & 63) as usize] as char);
        out.push(ALPHABET[((n >> 6) & 63) as usize] as char);
        out.push('=');
    }
    out
}

/// The six bits a character of the alphabet stands for.
fn bits(character: u8) -> Option<u8> {
    match character {
        b'A'..=b'Z' => Some(character - b'A'),
        b'a'..=b'z' => Some(character - b'a' + 26),
        b'0'..=b'9' => Some(character - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

/// The bytes that `input` stands for. White space is passed over and the padding at the end may be
/// left out. Text that is cut off, or has padding or anything else within, is refused.
#[must_use]
pub fn decode_base64(input: &str) -> Option<Vec<u8>> {
    let mut text: Vec<u8> = input.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    let length = text.len();
    while text.last() == Some(&b'=') {
        text.pop();
    }
    let padding = length - text.len();
    // Padding fills the last group of four, never more; one character alone holds no byte.
    if padding > 2 || (padding > 0 && !length.is_multiple_of(4)) || text.len() % 4 == 1 {
        return None;
    }
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    for group in text.chunks(4) {
        let mut word = 0u32;
        for n in 0..4 {
            let value = group.get(n).map_or(Some(0), |&c| bits(c))?;
            word = (word << 6) | u32::from(value);
        }
        let [_, bytes @ ..] = word.to_be_bytes();
        out.extend_from_slice(&bytes[..group.len() - 1]);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_length_comes_back() {
        let bytes: Vec<u8> = (0..=255).collect();
        for length in 0..bytes.len() {
            let encoded = encode_base64(&bytes[..length]);
            assert_eq!(decode_base64(&encoded).as_deref(), Some(&bytes[..length]));
            let bare = encoded.trim_end_matches('=');
            assert_eq!(decode_base64(bare).as_deref(), Some(&bytes[..length]));
        }
        assert_eq!(encode_base64(b"foob"), "Zm9vYg==");
        assert_eq!(
            decode_base64(" Zm9v\nYg== ").as_deref(),
            Some(b"foob".as_slice())
        );
    }

    #[test]
    fn text_that_is_cut_off_or_mixed_up_is_refused() {
        for text in [
            "A", "Zm9vY", "Zm=9", "Zg===", "Zg=", "Zm9v=", "Zm9v!", "====",
        ] {
            assert_eq!(decode_base64(text), None, "{text}");
        }
    }
}
