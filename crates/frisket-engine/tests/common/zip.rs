//! Reading the DOCX and PPTX packages Frisket writes.

use std::io::Read;

/// One file of a ZIP package, as text.
pub fn zip_entry(zip: &[u8], name: &str) -> String {
    let mut at = 0;
    while zip[at..].starts_with(b"PK\x03\x04") {
        let number = |from: usize, len: usize| {
            (0..len)
                .rev()
                .fold(0usize, |v, i| v << 8 | usize::from(zip[at + from + i]))
        };
        let (method, size, name_len, extra) =
            (number(8, 2), number(18, 4), number(26, 2), number(28, 2));
        let start = at + 30 + name_len + extra;
        if &zip[at + 30..at + 30 + name_len] == name.as_bytes() {
            let data = &zip[start..start + size];
            let mut out = Vec::new();
            if method == 8 {
                flate2::read::DeflateDecoder::new(data)
                    .read_to_end(&mut out)
                    .expect("deflate");
            } else {
                out.extend_from_slice(data);
            }
            return String::from_utf8(out).expect("UTF-8 entry");
        }
        at = start + size;
    }
    panic!("no `{name}` in the package");
}
