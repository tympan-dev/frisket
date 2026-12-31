//! A reader for the PDFs Frisket writes: what each text operator draws, where, and how wide.

use std::collections::BTreeMap;
use std::io::Read;

/// One `Tj`: the characters, the start of the baseline and the sum of the glyph advances, in points.
#[derive(Debug, Clone)]
pub struct Draw {
    pub text: String,
    pub x: f64,
    pub width: f64,
}

struct Font {
    widths: BTreeMap<u16, f64>,
    default_width: f64,
    unicode: BTreeMap<u16, String>,
}

pub fn draws(pdf: &[u8]) -> Vec<Draw> {
    let objects = objects(pdf);
    let fonts = fonts(&objects);
    let mut out = Vec::new();
    for body in objects.values() {
        let Some(stream) = stream(body) else { continue };
        // Page content, and not a font program or a CMap.
        if !contains(&stream, b" rg\n") {
            continue;
        }
        page_draws(&stream, &fonts, &mut out);
    }
    out
}

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    find(hay, needle).is_some()
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

fn objects(pdf: &[u8]) -> BTreeMap<u32, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut rest = pdf;
    while let Some(at) = find(rest, b" 0 obj\n") {
        let digits = rest[..at]
            .iter()
            .rev()
            .take_while(|b| b.is_ascii_digit())
            .count();
        let id: u32 = std::str::from_utf8(&rest[at - digits..at])
            .expect("object number")
            .parse()
            .expect("object number");
        let body = &rest[at + 7..];
        let end = find(body, b"endobj").expect("endobj");
        out.insert(id, body[..end].to_vec());
        rest = &body[end..];
    }
    out
}

fn stream(body: &[u8]) -> Option<Vec<u8>> {
    let start = find(body, b"stream\n")? + 7;
    let end = find(body, b"\nendstream")?;
    let mut out = Vec::new();
    flate2::read::ZlibDecoder::new(&body[start..end])
        .read_to_end(&mut out)
        .ok()?;
    Some(out)
}

/// The number after `key`, if the dictionary has it.
fn reference(dict: &str, key: &str) -> Option<u32> {
    let after = &dict[dict.find(key)? + key.len()..];
    after
        .trim_start_matches([' ', '[', '\n'])
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

fn fonts(objects: &BTreeMap<u32, Vec<u8>>) -> BTreeMap<String, Font> {
    let text = |id: u32| String::from_utf8_lossy(&objects[&id]).into_owned();
    let page = objects
        .keys()
        .map(|&id| text(id))
        .find(|d| d.contains("/Font <<"))
        .expect("a page with fonts");
    let list = &page[page.find("/Font <<").expect("fonts") + 8..];
    let list = &list[..list.find(">>").expect("end of fonts")];
    let words: Vec<&str> = list.split_whitespace().collect();
    let mut out = BTreeMap::new();
    for entry in words.chunks(4) {
        let type0 = text(entry[1].parse().expect("font reference"));
        let cid = text(reference(&type0, "/DescendantFonts").expect("descendant"));
        let cmap = objects[&reference(&type0, "/ToUnicode").expect("cmap")].clone();
        out.insert(
            entry[0].to_owned(),
            Font {
                widths: widths(&cid),
                default_width: reference(&cid, "/DW").map_or(1000.0, f64::from),
                unicode: unicode(&stream(&cmap).expect("cmap stream")),
            },
        );
    }
    out
}

fn widths(cid: &str) -> BTreeMap<u16, f64> {
    let at = cid.find("/W [").expect("widths") + 4;
    let mut words = cid[at..].split_whitespace();
    let mut out = BTreeMap::new();
    while let Some(word) = words.next() {
        let Ok(gid) = word.parse::<u16>() else { break };
        let width = words.next().expect("width list");
        let width = width.trim_matches(['[', ']']);
        out.insert(gid, width.parse().expect("width"));
    }
    out
}

fn unicode(cmap: &[u8]) -> BTreeMap<u16, String> {
    let mut out = BTreeMap::new();
    for line in String::from_utf8_lossy(cmap).lines() {
        let parts: Vec<&str> = line
            .split(['<', '>', ' '])
            .filter(|s| !s.is_empty())
            .collect();
        if line.starts_with('<') && parts.len() == 2 {
            let gid = u16::from_str_radix(parts[0], 16).expect("gid");
            let units: Vec<u16> = (0..parts[1].len() / 4)
                .map(|i| u16::from_str_radix(&parts[1][4 * i..4 * i + 4], 16).expect("unit"))
                .collect();
            out.insert(gid, String::from_utf16_lossy(&units));
        }
    }
    out
}

/// The bytes of a literal or hexadecimal string that starts `s`.
fn pdf_string(s: &[u8]) -> Vec<u8> {
    if s[0] == b'<' {
        let end = find(s, b">").expect("end of hex string");
        let hex = std::str::from_utf8(&s[1..end]).expect("hex");
        return (0..hex.len() / 2)
            .map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).expect("hex byte"))
            .collect();
    }
    let mut out = Vec::new();
    let mut i = 1;
    let mut depth = 0;
    while i < s.len() {
        match s[i] {
            b'\\' => {
                i += 1;
                let octal = s[i..]
                    .iter()
                    .take(3)
                    .take_while(|b| (b'0'..=b'7').contains(b));
                let n = octal.clone().count();
                if n > 0 {
                    out.push(octal.fold(0u8, |v, b| v.wrapping_mul(8).wrapping_add(b - b'0')));
                    i += n;
                    continue;
                }
                out.push(match s[i] {
                    b'n' => b'\n',
                    b'r' => b'\r',
                    b't' => b'\t',
                    b'b' => 8,
                    b'f' => 12,
                    other => other,
                });
            }
            b'(' => {
                depth += 1;
                out.push(b'(');
            }
            b')' if depth == 0 => break,
            b')' => {
                depth -= 1;
                out.push(b')');
            }
            other => out.push(other),
        }
        i += 1;
    }
    out
}

fn page_draws(stream: &[u8], fonts: &BTreeMap<String, Font>, out: &mut Vec<Draw>) {
    let mut rest = stream;
    while let Some(at) = find(rest, b"BT\n/") {
        rest = &rest[at + 3..];
        let tf = find(rest, b" Tf\n").expect("Tf");
        let head = String::from_utf8_lossy(&rest[..tf]).into_owned();
        let (name, size) = head.split_once(' ').expect("font and size");
        let font = &fonts[name];
        let size: f64 = size.parse().expect("size");
        rest = &rest[tf + 4..];
        let td = find(rest, b" Td\n").expect("Td");
        let head = String::from_utf8_lossy(&rest[..td]).into_owned();
        let (x, _) = head.split_once(' ').expect("position");
        rest = &rest[td + 4..];
        let bytes = pdf_string(rest);
        let gids = bytes.chunks(2).map(|c| u16::from_be_bytes([c[0], c[1]]));
        out.push(Draw {
            text: gids
                .clone()
                .map(|g| font.unicode.get(&g).map_or("\u{FFFD}", String::as_str))
                .collect(),
            x: x.parse().expect("x"),
            width: gids
                .map(|g| font.widths.get(&g).copied().unwrap_or(font.default_width))
                .sum::<f64>()
                * size
                / 1000.0,
        });
    }
}
