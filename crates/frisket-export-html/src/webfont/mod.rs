//! The fonts a page is measured in, carried inside it: a subset of each face as a `data:` font, with
//! the licence it is shared under.
//!
//! A subset has the glyphs of the characters of the page and no substitution or positioning table,
//! so that a browser sets the advances the layout measured: no kerning and no ligatures.

mod cmap;
mod sfnt;
mod subset;

use std::collections::BTreeSet;

use frisket_model::base64::encode_base64;

/// One face a page declares.
#[derive(Clone, Copy)]
pub struct WebFace<'a> {
    pub family: &'a str,
    pub bold: bool,
    pub italic: bool,
    /// A TrueType font, static or variable.
    pub bytes: &'a [u8],
    /// The text of its licence, with the copyright notice.
    pub licence: &'a str,
}

/// Declare `faces` in the head of `html`, each cut to the characters the page holds. A face that
/// cannot be cut is embedded whole.
#[must_use]
pub fn embed_fonts(html: &str, faces: &[WebFace<'_>]) -> String {
    let used = characters(html);
    let mut style = String::from("<style>\n");
    let mut licences = BTreeSet::new();
    for face in faces {
        if licences.insert(face.licence) {
            style.push_str("/* The fonts of this page are subsets of ");
            style.push_str(face.family);
            style.push_str(", shared under this licence.\n\n");
            style.push_str(&face.licence.replace("*/", "* /").replace("</", "< /"));
            style.push_str("\n*/\n");
        }
    }
    for face in faces {
        let subset = subset::subset(face.bytes, &used);
        style.push_str(&format!(
            "@font-face{{font-family:'{}';font-weight:{};font-style:{};src:url(data:font/ttf;base64,{}) format('truetype');}}\n",
            face.family,
            if face.bold { 700 } else { 400 },
            if face.italic { "italic" } else { "normal" },
            encode_base64(subset.as_deref().unwrap_or(face.bytes)),
        ));
    }
    // The layout measures the default optical size.
    style.push_str("body{font-optical-sizing:none;}\n</style>\n");
    match html.split_once("</head>") {
        Some((head, rest)) => format!("{head}{style}</head>{rest}"),
        None => format!("{style}{html}"),
    }
}

/// Every character the page can show: those written in it, those it writes as numbers, their
/// capitals for `text-transform`, and what a browser adds for list markers and its own buttons.
fn characters(html: &str) -> BTreeSet<char> {
    let mut used: BTreeSet<char> = (' '..='~').collect();
    used.extend("\u{00A0}•◦▪–—‘’“”…·".chars());
    used.extend(html.chars());
    for numbered in html.split("&#").skip(1) {
        let digits = numbered.split(';').next().unwrap_or("");
        let value = match digits.strip_prefix('x') {
            Some(hex) => u32::from_str_radix(hex, 16).ok(),
            None => digits.parse().ok(),
        };
        used.extend(value.and_then(char::from_u32));
    }
    let capitals: Vec<char> = used.iter().flat_map(|c| c.to_uppercase()).collect();
    used.extend(capitals);
    used.retain(|c| !c.is_control());
    used
}
