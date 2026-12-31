//! OOXML package boilerplate (`[Content_Types].xml`, `.rels`, `styles.xml`, `numbering.xml`)
//! and exact integer unit/hex helpers for WordprocessingML.

use frisket_kernel::{SUB_PER_EMU, SUB_PER_PT, SUB_PER_TWIP};
use frisket_model::layout::KitSpec;

const XML_DECL: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";
const W_NS: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const R_NS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";

/// Escape XML text and attribute values.
#[must_use]
pub(crate) fn escape_xml(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Strip leading `#` and uppercase a 6-char hex color for OOXML attributes.
#[must_use]
pub(crate) fn hex6(hex: &str) -> String {
    let clean = hex.trim().trim_start_matches('#');
    if clean.len() == 6 {
        clean.to_ascii_uppercase()
    } else {
        "1F2430".to_owned()
    }
}

/// Convert sub-units (`1 pt = 50,800`, `1 twip = 2,540`) to exact OOXML twips (rounded).
#[must_use]
pub(crate) fn sub_to_twip(sub: i32) -> i32 {
    let half = SUB_PER_TWIP / 2;
    let clamped = sub.max(0);
    (i64::from(clamped) + i64::from(half))
        .checked_div(i64::from(SUB_PER_TWIP))
        .unwrap_or(0) as i32
}

/// Convert sub-units (`1 pt = 50,800`, `1 half-pt = 25,400`) to exact OOXML half-points.
#[must_use]
pub(crate) fn sub_to_half_pt(sub: i32) -> i32 {
    let half_pt_sub = SUB_PER_PT / 2;
    let half = half_pt_sub / 2;
    let clamped = sub.max(0);
    (i64::from(clamped) + i64::from(half))
        .checked_div(i64::from(half_pt_sub))
        .unwrap_or(20) as i32
}

/// Convert sub-units (`1 EMU = 4 sub`) to exact DrawingML EMUs.
#[must_use]
pub(crate) fn sub_to_emu(sub: i32) -> i64 {
    i64::from(sub.max(0)) / i64::from(SUB_PER_EMU)
}

#[must_use]
pub(crate) fn content_types_xml(has_images: bool) -> String {
    let png_ext = if has_images {
        "  <Default Extension=\"png\" ContentType=\"image/png\"/>\n"
    } else {
        ""
    };
    format!(
        "{XML_DECL}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\n\
         \x20 <Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\n\
         \x20 <Default Extension=\"xml\" ContentType=\"application/xml\"/>\n\
         {png_ext}\
         \x20 <Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/>\n\
         \x20 <Override PartName=\"/word/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml\"/>\n\
         \x20 <Override PartName=\"/word/numbering.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml\"/>\n\
         </Types>\n"
    )
}

#[must_use]
pub(crate) fn root_rels_xml() -> String {
    format!(
        "{XML_DECL}<Relationships xmlns=\"{R_NS}\">\n\
         \x20 <Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"word/document.xml\"/>\n\
         </Relationships>\n"
    )
}

#[must_use]
pub(crate) fn document_rels_xml(image_rels: &[(String, String)]) -> String {
    let mut out = format!(
        "{XML_DECL}<Relationships xmlns=\"{R_NS}\">\n\
         \x20 <Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/>\n\
         \x20 <Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/numbering\" Target=\"numbering.xml\"/>\n"
    );
    for (rid, file) in image_rels {
        out.push_str(&format!(
            "  <Relationship Id=\"{rid}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/image\" Target=\"media/{file}\"/>\n"
        ));
    }
    out.push_str("</Relationships>\n");
    out
}

#[must_use]
pub(crate) fn styles_xml(kit: &KitSpec) -> String {
    let body_font = escape_xml(&kit.fonts.body);
    let head_font = escape_xml(&kit.fonts.heading);
    let ink = hex6(&kit.palette.ink_hex);
    let body_sz = sub_to_half_pt(kit.scale.body_size_sub);
    format!(
        "{XML_DECL}<w:styles xmlns:w=\"{W_NS}\">\n\
         \x20 <w:docDefaults>\n\
         \x20   <w:rPrDefault><w:rPr>\n\
         \x20     <w:rFonts w:ascii=\"{body_font}\" w:hAnsi=\"{body_font}\" w:cs=\"{body_font}\"/>\n\
         \x20     <w:color w:val=\"{ink}\"/>\n\
         \x20     <w:sz w:val=\"{body_sz}\"/><w:szCs w:val=\"{body_sz}\"/>\n\
         \x20   </w:rPr></w:rPrDefault>\n\
         \x20   <w:pPrDefault><w:pPr><w:spacing w:after=\"160\" w:line=\"348\" w:lineRule=\"auto\"/></w:pPr></w:pPrDefault>\n\
         \x20 </w:docDefaults>\n\
         \x20 <w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\">\n\
         \x20   <w:name w:val=\"Normal\"/>\n\
         \x20   <w:rPr><w:rFonts w:ascii=\"{body_font}\" w:hAnsi=\"{body_font}\" w:cs=\"{body_font}\"/><w:color w:val=\"{ink}\"/><w:sz w:val=\"{body_sz}\"/><w:szCs w:val=\"{body_sz}\"/></w:rPr>\n\
         \x20 </w:style>\n\
         \x20 <w:style w:type=\"paragraph\" w:styleId=\"Heading1\">\n\
         \x20   <w:name w:val=\"heading 1\"/><w:basedOn w:val=\"Normal\"/><w:next w:val=\"Normal\"/>\n\
         \x20   <w:pPr><w:keepNext/><w:spacing w:before=\"360\" w:after=\"120\"/><w:outlineLvl w:val=\"0\"/></w:pPr>\n\
         \x20   <w:rPr><w:rFonts w:ascii=\"{head_font}\" w:hAnsi=\"{head_font}\" w:cs=\"{head_font}\"/><w:b/><w:color w:val=\"{ink}\"/><w:sz w:val=\"32\"/><w:szCs w:val=\"32\"/></w:rPr>\n\
         \x20 </w:style>\n\
         \x20 <w:style w:type=\"paragraph\" w:styleId=\"Heading2\">\n\
         \x20   <w:name w:val=\"heading 2\"/><w:basedOn w:val=\"Normal\"/><w:next w:val=\"Normal\"/>\n\
         \x20   <w:pPr><w:keepNext/><w:spacing w:before=\"280\" w:after=\"100\"/><w:outlineLvl w:val=\"1\"/></w:pPr>\n\
         \x20   <w:rPr><w:rFonts w:ascii=\"{head_font}\" w:hAnsi=\"{head_font}\" w:cs=\"{head_font}\"/><w:b/><w:color w:val=\"{ink}\"/><w:sz w:val=\"26\"/><w:szCs w:val=\"26\"/></w:rPr>\n\
         \x20 </w:style>\n\
         \x20 <w:style w:type=\"paragraph\" w:styleId=\"Heading3\">\n\
         \x20   <w:name w:val=\"heading 3\"/><w:basedOn w:val=\"Normal\"/><w:next w:val=\"Normal\"/>\n\
         \x20   <w:pPr><w:keepNext/><w:spacing w:before=\"220\" w:after=\"80\"/><w:outlineLvl w:val=\"2\"/></w:pPr>\n\
         \x20   <w:rPr><w:rFonts w:ascii=\"{head_font}\" w:hAnsi=\"{head_font}\" w:cs=\"{head_font}\"/><w:b/><w:color w:val=\"{ink}\"/><w:sz w:val=\"22\"/><w:szCs w:val=\"22\"/></w:rPr>\n\
         \x20 </w:style>\n\
         </w:styles>\n"
    )
}

/// Nine levels of bullets and of decimal numbers, and a numbering for each numbered list.
#[must_use]
pub(crate) fn numbering_xml(kit: &KitSpec, numbered_lists: u32) -> String {
    let body_font = escape_xml(&kit.fonts.body);
    let level = |depth: u32, format: &str, text: &str| {
        let left = 540 + 360 * depth;
        format!(
            "<w:lvl w:ilvl=\"{depth}\"><w:start w:val=\"1\"/><w:numFmt w:val=\"{format}\"/>\
             <w:lvlText w:val=\"{text}\"/><w:lvlJc w:val=\"left\"/>\
             <w:pPr><w:ind w:left=\"{left}\" w:hanging=\"270\"/></w:pPr>\
             <w:rPr><w:rFonts w:ascii=\"{body_font}\" w:hAnsi=\"{body_font}\" w:cs=\"{body_font}\"/></w:rPr></w:lvl>\n"
        )
    };
    let bullets: String = (0..9)
        .map(|d| {
            let mark = match d {
                0 => "&#x2022;",
                1 => "&#x25E6;",
                _ => "&#x2013;",
            };
            level(d, "bullet", mark)
        })
        .collect();
    let decimals: String = (0..9)
        .map(|d| level(d, "decimal", &format!("%{}.", d + 1)))
        .collect();
    let instances: String = (0..numbered_lists)
        .map(|i| {
            let restarts: String = (0..9)
                .map(|d| {
                    format!(
                        "<w:lvlOverride w:ilvl=\"{d}\"><w:startOverride w:val=\"1\"/></w:lvlOverride>"
                    )
                })
                .collect();
            format!(
                "<w:num w:numId=\"{}\"><w:abstractNumId w:val=\"1\"/>{restarts}</w:num>\n",
                i + 2
            )
        })
        .collect();
    format!(
        "{XML_DECL}<w:numbering xmlns:w=\"{W_NS}\">\n\
         <w:abstractNum w:abstractNumId=\"0\">{bullets}</w:abstractNum>\n\
         <w:abstractNum w:abstractNumId=\"1\">{decimals}</w:abstractNum>\n\
         <w:num w:numId=\"1\"><w:abstractNumId w:val=\"0\"/></w:num>\n\
         {instances}</w:numbering>\n"
    )
}
