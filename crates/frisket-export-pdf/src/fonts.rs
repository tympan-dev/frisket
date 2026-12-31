//! Font subsetting, glyph width tables, and ToUnicode CMap generation for 6 embedded PDF Type0 fonts.

use std::collections::{BTreeMap, BTreeSet};

use frisket_model::deck::PlacedDeck;
use frisket_model::layout::PlacedDoc;
use pdf_writer::types::{CidFontType, FontFlags, SystemInfo};
use pdf_writer::{Filter, Finish, Name, Pdf, Rect as PdfRect, Ref, Str};
use skrifa::MetadataProvider;
use skrifa::instance::{LocationRef, Size};
use skrifa::raw::FontRef;
use subsetter::{GlyphRemapper, subset};

use crate::font_collect::{collect_deck_chars, collect_doc_chars, seeded_char_map};
use crate::images::zlib_compress;

/// Five PDF object references for a single embedded Type0 CID font.
pub(crate) type FontRefTuple = (Ref, Ref, Ref, Ref, Ref);

/// Six font cuts provided by `frisket-engine` from `frisket-kit`.
#[derive(Clone, Copy)]
pub struct PdfFonts<'a> {
    pub body_regular: &'a [u8],
    pub body_bold: &'a [u8],
    pub body_italic: &'a [u8],
    pub heading_regular: &'a [u8],
    pub heading_bold: &'a [u8],
    pub mono: &'a [u8],
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum PdfFontSlot {
    BodyRegular,
    BodyBold,
    BodyItalic,
    HeadingRegular,
    HeadingBold,
    Mono,
}

impl PdfFontSlot {
    pub(crate) const ALL: [Self; 6] = [
        Self::BodyRegular,
        Self::BodyBold,
        Self::BodyItalic,
        Self::HeadingRegular,
        Self::HeadingBold,
        Self::Mono,
    ];

    pub(crate) fn pdf_name(self) -> &'static [u8] {
        match self {
            Self::BodyRegular => b"F1",
            Self::BodyBold => b"F2",
            Self::BodyItalic => b"F3",
            Self::HeadingRegular => b"F4",
            Self::HeadingBold => b"F5",
            Self::Mono => b"F6",
        }
    }

    pub(crate) fn base_name(self) -> &'static str {
        match self {
            Self::BodyRegular => "FrisketBody",
            Self::BodyBold => "FrisketBodyBold",
            Self::BodyItalic => "FrisketBodyItalic",
            Self::HeadingRegular => "FrisketHeading",
            Self::HeadingBold => "FrisketHeadingBold",
            Self::Mono => "FrisketMono",
        }
    }

    fn bytes<'a>(self, fonts: PdfFonts<'a>) -> &'a [u8] {
        match self {
            Self::BodyRegular => fonts.body_regular,
            Self::BodyBold => fonts.body_bold,
            Self::BodyItalic => fonts.body_italic,
            Self::HeadingRegular => fonts.heading_regular,
            Self::HeadingBold => fonts.heading_bold,
            Self::Mono => fonts.mono,
        }
    }
}

pub(crate) struct SubsetFont {
    pub(crate) slot: PdfFontSlot,
    pub(crate) subset_bytes: Vec<u8>,
    pub(crate) remapper: GlyphRemapper,
    pub(crate) gid_to_char: BTreeMap<u16, char>,
    pub(crate) widths_1000: BTreeMap<u16, f32>,
    pub(crate) ascent: f32,
    pub(crate) descent: f32,
    pub(crate) bbox: PdfRect,
}

pub(crate) struct FontEncoder<'a> {
    subsets: BTreeMap<PdfFontSlot, SubsetFont>,
    refs: BTreeMap<PdfFontSlot, FontRef<'a>>,
}

impl<'a> FontEncoder<'a> {
    pub(crate) fn build(doc: &PlacedDoc, fonts: PdfFonts<'a>) -> Self {
        let mut chars_used = seeded_char_map();
        collect_doc_chars(doc, &mut chars_used);
        Self::from_chars(fonts, &chars_used)
    }

    pub(crate) fn build_for_deck(deck: &PlacedDeck, fonts: PdfFonts<'a>) -> Self {
        let mut chars_used = seeded_char_map();
        collect_deck_chars(deck, &mut chars_used);
        Self::from_chars(fonts, &chars_used)
    }

    fn from_chars(fonts: PdfFonts<'a>, chars_used: &BTreeMap<PdfFontSlot, BTreeSet<char>>) -> Self {
        let mut subsets = BTreeMap::new();
        let mut refs = BTreeMap::new();
        for slot in PdfFontSlot::ALL {
            let raw = slot.bytes(fonts);
            let empty = BTreeSet::new();
            let set = chars_used.get(&slot).unwrap_or(&empty);
            subsets.insert(slot, build_subset_font(slot, raw, set));
            if let Ok(fr) = FontRef::new(raw) {
                refs.insert(slot, fr);
            }
        }
        Self { subsets, refs }
    }

    pub(crate) fn encode(&self, slot: PdfFontSlot, text: &str) -> Vec<u8> {
        let Some(sf) = self.subsets.get(&slot) else {
            return Vec::new();
        };
        let Some(font) = self.refs.get(&slot) else {
            return Vec::new();
        };
        let mut bytes = Vec::with_capacity(text.len() * 2);
        let cm = font.charmap();
        for ch in text.chars() {
            let old_gid = cm.map(ch).map(|g| g.to_u32() as u16).unwrap_or(0);
            let new_gid = sf.remapper.get(old_gid).unwrap_or(0);
            bytes.extend_from_slice(&new_gid.to_be_bytes());
        }
        bytes
    }

    /// Measure exact text advance width in points for right-alignment and centering.
    pub(crate) fn measure_width_pt(&self, slot: PdfFontSlot, size_pt: f32, text: &str) -> f32 {
        let Some(font) = self.refs.get(&slot) else {
            return (text.chars().count() as f32) * size_pt * 0.55;
        };
        let cm = font.charmap();
        let metrics = font.glyph_metrics(Size::new(size_pt), LocationRef::default());
        let mut total = 0.0_f32;
        for ch in text.chars() {
            let gid = cm.map(ch).unwrap_or_default();
            total += metrics.advance_width(gid).unwrap_or(size_pt * 0.55);
        }
        total
    }

    pub(crate) fn subset(&self, slot: PdfFontSlot) -> &SubsetFont {
        &self.subsets[&slot]
    }
}

fn build_subset_font(slot: PdfFontSlot, raw_ttf: &[u8], chars: &BTreeSet<char>) -> SubsetFont {
    let mut remapper = GlyphRemapper::new();
    let mut gid_to_char = BTreeMap::new();
    let mut widths_1000 = BTreeMap::new();
    let mut ascent = 800.0_f32;
    let mut descent = -200.0_f32;
    let mut bbox = PdfRect::new(-200.0, -250.0, 1200.0, 1000.0);

    if let Ok(font) = FontRef::new(raw_ttf) {
        let cm = font.charmap();
        let metrics = font.metrics(Size::new(1000.0), LocationRef::default());
        ascent = metrics.ascent;
        descent = metrics.descent;
        if let Some(b) = metrics.bounds {
            bbox = PdfRect::new(b.x_min, b.y_min, b.x_max, b.y_max);
        }
        let gmetrics = font.glyph_metrics(Size::new(1000.0), LocationRef::default());
        let missing = remapper.remap(0);
        // A character the face does not have is drawn as glyph 0 and measured by its advance.
        if let Some(w) = gmetrics.advance_width(Default::default()) {
            widths_1000.insert(missing, w);
        }
        for &ch in chars {
            if let Some(gid) = cm.map(ch) {
                let old_id = gid.to_u32() as u16;
                let new_id = remapper.remap(old_id);
                gid_to_char.entry(new_id).or_insert(ch);
                let w = gmetrics.advance_width(gid).unwrap_or(550.0);
                widths_1000.insert(new_id, w);
            }
        }
    }

    let subset_bytes = subset(raw_ttf, 0, &remapper).unwrap_or_else(|_| raw_ttf.to_vec());
    SubsetFont {
        slot,
        subset_bytes,
        remapper,
        gid_to_char,
        widths_1000,
        ascent,
        descent,
        bbox,
    }
}

pub(crate) fn write_embedded_font(pdf: &mut Pdf, refs: FontRefTuple, sf: &SubsetFont) {
    let (type0_id, cid_id, desc_id, stream_id, cmap_id) = refs;
    let base_name = Name(sf.slot.base_name().as_bytes());
    let compressed_font = zlib_compress(&sf.subset_bytes);
    pdf.stream(stream_id, &compressed_font)
        .filter(Filter::FlateDecode)
        .pair(Name(b"Length1"), sf.subset_bytes.len() as i32)
        .finish();

    let stem_v = match sf.slot {
        PdfFontSlot::BodyBold | PdfFontSlot::HeadingBold => 120.0,
        _ => 80.0,
    };
    let mut desc = pdf.font_descriptor(desc_id);
    desc.name(base_name)
        .flags(FontFlags::NON_SYMBOLIC)
        .bbox(sf.bbox)
        .italic_angle(if sf.slot == PdfFontSlot::BodyItalic {
            -10.0
        } else {
            0.0
        })
        .ascent(sf.ascent)
        .descent(sf.descent)
        .cap_height(sf.ascent * 0.72)
        .stem_v(stem_v)
        .font_file2(stream_id);
    desc.finish();

    let mut cid = pdf.cid_font(cid_id);
    cid.subtype(CidFontType::Type2)
        .base_font(base_name)
        .system_info(SystemInfo {
            registry: Str(b"Adobe"),
            ordering: Str(b"Identity"),
            supplement: 0,
        })
        .font_descriptor(desc_id)
        .default_width(550.0);
    let mut w_arr = cid.widths();
    for (&gid, &w) in &sf.widths_1000 {
        w_arr.consecutive(gid, [w]);
    }
    w_arr.finish();
    cid.cid_to_gid_map_predefined(Name(b"Identity"));
    cid.finish();

    let cmap_bytes = build_tounicode_cmap(&sf.gid_to_char);
    let compressed_cmap = zlib_compress(&cmap_bytes);
    pdf.stream(cmap_id, &compressed_cmap)
        .filter(Filter::FlateDecode)
        .finish();

    pdf.type0_font(type0_id)
        .base_font(base_name)
        .encoding_predefined(Name(b"Identity-H"))
        .descendant_font(cid_id)
        .to_unicode(cmap_id)
        .finish();
}

fn build_tounicode_cmap(map: &BTreeMap<u16, char>) -> Vec<u8> {
    let mut out = String::new();
    out.push_str("/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n");
    out.push_str("/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n");
    out.push_str("/CMapName /Adobe-Identity-UCS def\n/CMapType 2 def\n");
    out.push_str("1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n");
    let entries: Vec<(u16, char)> = map.iter().map(|(&k, &v)| (k, v)).collect();
    for chunk in entries.chunks(100) {
        out.push_str(&format!("{} beginbfchar\n", chunk.len()));
        for (gid, ch) in chunk {
            let mut u16_buf = [0u16; 2];
            let units = ch.encode_utf16(&mut u16_buf);
            let hex: String = units.iter().map(|u| format!("{u:04X}")).collect();
            out.push_str(&format!("<{gid:04X}> <{hex}>\n"));
        }
        out.push_str("endbfchar\n");
    }
    out.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
    out.into_bytes()
}
