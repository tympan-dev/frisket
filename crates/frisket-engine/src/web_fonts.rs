//! The faces a kit's HTML carries: those the layout measured it in.

use frisket_export_html::{WebFace, embed_fonts};
use frisket_kit::{
    DM_SANS_LICENCE, INTER_LICENCE, JETBRAINS_MONO_LICENCE, PLUS_JAKARTA_LICENCE,
    SOURCE_SERIF_LICENCE,
};
use frisket_model::layout::KitSpec;

use crate::layout_fonts_for;

fn licence_of(family: &str) -> &'static str {
    match family {
        "Source Serif 4" => SOURCE_SERIF_LICENCE,
        "Plus Jakarta Sans" => PLUS_JAKARTA_LICENCE,
        "DM Sans" => DM_SANS_LICENCE,
        "JetBrains Mono" => JETBRAINS_MONO_LICENCE,
        _ => INTER_LICENCE,
    }
}

/// `html` with the fonts of `kit` inside it.
pub(crate) fn with_fonts(html: &str, kit: &KitSpec) -> String {
    let bytes = layout_fonts_for(kit);
    let face = |family, bytes, bold, italic| WebFace {
        family,
        bold,
        italic,
        bytes,
        licence: licence_of(family),
    };
    let (body, heading) = (kit.fonts.body.as_str(), kit.fonts.heading.as_str());
    let mut faces = vec![
        face(body, bytes.body_regular, false, false),
        face(body, bytes.body_bold, true, false),
        face(body, bytes.body_italic, false, true),
    ];
    if heading != body {
        faces.push(face(heading, bytes.heading_regular, false, false));
        faces.push(face(heading, bytes.heading_bold, true, false));
    }
    faces.push(face(kit.fonts.mono.as_str(), bytes.mono, false, false));
    embed_fonts(html, &faces)
}
