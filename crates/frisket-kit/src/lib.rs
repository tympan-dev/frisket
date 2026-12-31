//! Dual-target editorial kits sharing exact integer sub-units and OKLab-derived palette with Tympan.

#![forbid(unsafe_code)]

mod deck_kit;

use std::collections::BTreeMap;

pub use deck_kit::resolve_deck_kit;

use frisket_kernel::{SUB_PER_PT, mm_to_sub, pt_to_sub};
use frisket_model::ast::PageSize;
use frisket_model::diag::{Diagnostic, Fix, Severity};
use frisket_model::layout::{
    KitFonts, KitPageMetrics, KitPalette, KitSpec, KitTypeScale, RoleColors,
};
use frisket_model::span::Span;

/// Bundled Inter Variable OFL font bytes shared directly from `tympan-kit`.
#[must_use]
pub fn inter_regular_ttf() -> &'static [u8] {
    tympan_kit::builtin_file("fonts/Inter-Variable.ttf").unwrap_or(&[])
}

/// Bundled Inter Italic Variable OFL font bytes shared directly from `tympan-kit`.
#[must_use]
pub fn inter_italic_ttf() -> &'static [u8] {
    tympan_kit::builtin_file("fonts/Inter-Italic-Variable.ttf").unwrap_or(&[])
}

/// Bundled JetBrains Mono Variable OFL font bytes shared directly from `tympan-kit`.
#[must_use]
pub fn jetbrains_mono_ttf() -> &'static [u8] {
    tympan_kit::builtin_file("fonts/JetBrainsMono-Variable.ttf").unwrap_or(&[])
}

/// Bundled Noto Sans Math subset OFL font bytes shared directly from `tympan-kit`.
#[must_use]
pub fn noto_sans_math_ttf() -> &'static [u8] {
    tympan_kit::builtin_file("fonts/NotoSansMath-subset.ttf").unwrap_or(&[])
}

/// Bundled Inter Bold (static `wght=700`) OFL font bytes.
pub const INTER_BOLD_TTF: &[u8] = include_bytes!("../../../kits/frisket/fonts/Inter-Bold.ttf");

/// Bundled Source Serif 4 Variable OFL font bytes (for `kit = "editorial"`).
pub const SOURCE_SERIF_REGULAR_TTF: &[u8] =
    include_bytes!("../../../kits/frisket/fonts/SourceSerif4-Variable.ttf");

/// Bundled Source Serif 4 Bold (static `wght=700`) OFL font bytes (for `kit = "editorial"`).
pub const SOURCE_SERIF_BOLD_TTF: &[u8] =
    include_bytes!("../../../kits/frisket/fonts/SourceSerif4-Bold.ttf");

/// Bundled Source Serif 4 Italic Variable OFL font bytes (for `kit = "editorial"`).
pub const SOURCE_SERIF_ITALIC_TTF: &[u8] =
    include_bytes!("../../../kits/frisket/fonts/SourceSerif4-Italic-Variable.ttf");

/// Bundled Plus Jakarta Sans Regular (static `wght=400`) OFL font bytes (for `kit = "executive"`).
pub const PLUS_JAKARTA_REGULAR_TTF: &[u8] =
    include_bytes!("../../../kits/frisket/fonts/PlusJakartaSans-Regular.ttf");

/// Bundled Plus Jakarta Sans Bold (static `wght=700`) OFL font bytes (for `kit = "executive"`).
pub const PLUS_JAKARTA_BOLD_TTF: &[u8] =
    include_bytes!("../../../kits/frisket/fonts/PlusJakartaSans-Bold.ttf");

/// Bundled DM Sans Regular (static `wght=400`) OFL font bytes.
pub const DM_SANS_REGULAR_TTF: &[u8] =
    include_bytes!("../../../kits/frisket/fonts/DMSans-Regular.ttf");

/// Bundled DM Sans Bold (static `wght=700`) OFL font bytes.
pub const DM_SANS_BOLD_TTF: &[u8] = include_bytes!("../../../kits/frisket/fonts/DMSans-Bold.ttf");

/// The licence of the Inter faces that `tympan-kit` embeds, which carries no licence text itself.
pub const INTER_LICENCE: &str = include_str!("../../../kits/frisket/fonts/Inter-OFL.txt");

/// The licence of the `JetBrains Mono` face that `tympan-kit` embeds.
pub const JETBRAINS_MONO_LICENCE: &str =
    include_str!("../../../kits/frisket/fonts/JetBrainsMono-OFL.txt");

/// The licence of the bundled Source Serif 4 faces.
pub const SOURCE_SERIF_LICENCE: &str =
    include_str!("../../../kits/frisket/fonts/SourceSerif4-OFL.txt");

/// The licence of the bundled Plus Jakarta Sans faces.
pub const PLUS_JAKARTA_LICENCE: &str =
    include_str!("../../../kits/frisket/fonts/PlusJakartaSans-OFL.txt");

/// The licence of the bundled DM Sans faces.
pub const DM_SANS_LICENCE: &str = include_str!("../../../kits/frisket/fonts/DMSans-OFL.txt");

/// Fonts verified to exist natively in Google Docs (`WeightedFontFamily`) and as OFL `.ttf`s.
pub const GOOGLE_DOCS_NATIVE_FONTS: &[&str] = &[
    "Inter",
    "DM Sans",
    "JetBrains Mono",
    "Source Serif 4",
    "IBM Plex Sans",
    "IBM Plex Mono",
    "Newsreader",
    "Plus Jakarta Sans",
    "Noto Sans Math",
];

/// Map common non-canonical color words to Tympan/Frisket role names (for tried fixes).
#[must_use]
pub fn canonical_color_word(word: &str) -> Option<&'static str> {
    match word {
        "purple" | "violet" => Some("iris"),
        "teal" => Some("cyan"),
        "navy" => Some("blue"),
        "grey" | "gray" => Some("slate"),
        "amber" => Some("orange"),
        "emerald" => Some("jade"),
        "crimson" => Some("red"),
        _ => None,
    }
}

/// Check a semantic role name used in a badge or callout; returns `K004` with a tried fix if it is
/// a known color-word synonym, or `K005` if completely unknown.
#[must_use]
pub fn check_role_name(role: &str, kit: &KitSpec, span: Option<Span>) -> Option<Diagnostic> {
    if kit.roles.contains_key(role)
        || matches!(role, "note" | "decision" | "warning" | "risk" | "tip")
    {
        return None;
    }
    if let Some(canon) = canonical_color_word(role) {
        let fixes = span
            .map(|s| {
                vec![Fix {
                    description: format!("use canonical kit role `{canon}` instead of `{role}`"),
                    span: s,
                    replacement: canon.to_owned(),
                }]
            })
            .unwrap_or_default();
        return Some(Diagnostic {
            code: "K004".to_owned(),
            severity: Severity::Error,
            message: format!("`{role}` is not a kit role; use `{canon}`"),
            span,
            fixes,
        });
    }
    Some(Diagnostic {
        code: "K005".to_owned(),
        severity: Severity::Error,
        message: format!("unknown semantic role `{role}`"),
        span,
        fixes: Vec::new(),
    })
}

/// Deterministic WCAG 2.1 contrast ratio (`1.0..=21.0`) using `libm::pow`.
#[must_use]
pub fn wcag_contrast(fg_hex: &str, bg_hex: &str) -> f64 {
    let l1 = relative_luminance(fg_hex);
    let l2 = relative_luminance(bg_hex);
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
}

/// Parse `#RRGGBB` into normalized `(r, g, b)` floats in `0.0..=1.0`.
#[must_use]
pub fn parse_hex_rgb(hex: &str) -> (f64, f64, f64) {
    let h = hex.strip_prefix('#').unwrap_or(hex);
    if h.len() != 6 {
        return (0.0, 0.0, 0.0);
    }
    let r = u8::from_str_radix(&h[0..2], 16).unwrap_or(0);
    let g = u8::from_str_radix(&h[2..4], 16).unwrap_or(0);
    let b = u8::from_str_radix(&h[4..6], 16).unwrap_or(0);
    (
        f64::from(r) / 255.0,
        f64::from(g) / 255.0,
        f64::from(b) / 255.0,
    )
}

fn srgb_to_linear(c: f64) -> f64 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        libm::pow((c + 0.055) / 1.055, 2.4)
    }
}

fn relative_luminance(hex: &str) -> f64 {
    let (r, g, b) = parse_hex_rgb(hex);
    0.2126 * srgb_to_linear(r) + 0.7152 * srgb_to_linear(g) + 0.0722 * srgb_to_linear(b)
}

fn default_scale() -> KitTypeScale {
    KitTypeScale {
        body_size_sub: 10 * SUB_PER_PT + SUB_PER_PT / 2, // 10.5 pt == Tympan Inter 14
        body_leading_sub: 15 * SUB_PER_PT + (3 * SUB_PER_PT) / 4, // 15.75 pt (1.50x)
        mono_size_sub: 9 * SUB_PER_PT,                   // 9.0 pt (0.86x optical)
        caption_size_sub: 8 * SUB_PER_PT + (3 * SUB_PER_PT) / 4, // 8.75 pt
        h1_size_sub: pt_to_sub(16),
        h2_size_sub: pt_to_sub(13),
        h3_size_sub: pt_to_sub(11),
        h1_before_sub: pt_to_sub(24),
        h1_after_sub: pt_to_sub(8),
        h2_before_sub: pt_to_sub(18),
        h2_after_sub: pt_to_sub(6),
        h3_before_sub: pt_to_sub(13),
        h3_after_sub: pt_to_sub(4),
        para_gap_sub: pt_to_sub(8),
    }
}

fn editorial_scale() -> KitTypeScale {
    KitTypeScale {
        body_size_sub: pt_to_sub(11),
        body_leading_sub: 16 * SUB_PER_PT + SUB_PER_PT / 2, // 16.5 pt (1.50x)
        mono_size_sub: 9 * SUB_PER_PT + SUB_PER_PT / 4,     // 9.25 pt
        caption_size_sub: pt_to_sub(9),
        h1_size_sub: pt_to_sub(16),
        h2_size_sub: pt_to_sub(13),
        h3_size_sub: pt_to_sub(11),
        h1_before_sub: pt_to_sub(24),
        h1_after_sub: pt_to_sub(8),
        h2_before_sub: pt_to_sub(18),
        h2_after_sub: pt_to_sub(6),
        h3_before_sub: pt_to_sub(13),
        h3_after_sub: pt_to_sub(4),
        para_gap_sub: pt_to_sub(8),
    }
}

fn default_palette() -> KitPalette {
    KitPalette {
        paper_hex: "#FFFFFF".to_owned(),
        accent_hex: "#0B6EF3".to_owned(),
        ink_hex: "#1F2430".to_owned(),
        muted_hex: "#5A657D".to_owned(),
        surface_hex: "#F6F8FB".to_owned(),
        rule_hex: "#E2E7F0".to_owned(),
    }
}

fn tympan_light_roles() -> BTreeMap<String, RoleColors> {
    let entries = [
        (
            "blue", "#1E79FF", "#0B6EF3", "#EAF2FF", "#97BDFB", "#163B7A",
        ),
        (
            "jade", "#00A887", "#00866B", "#E6F6F2", "#7FD0BE", "#0E4B3E",
        ),
        (
            "iris", "#6D37DF", "#5A27C8", "#F1ECFC", "#B89EEB", "#3B1E78",
        ),
        (
            "orange", "#ED6F14", "#C25700", "#FDF1E7", "#F0B483", "#6B3004",
        ),
        ("red", "#D02940", "#B91C34", "#FCEBED", "#E69AA5", "#6B1422"),
        (
            "green", "#247E00", "#377F00", "#EAF5E6", "#95C983", "#1C4F08",
        ),
        (
            "pink", "#D446A1", "#C73EA0", "#FBEBF5", "#E6A1CE", "#6A1D50",
        ),
        (
            "cyan", "#008A99", "#006A76", "#E6F4F6", "#83C4CC", "#0D474F",
        ),
        (
            "slate", "#5F6B85", "#47526B", "#F2F4F8", "#C4CBD8", "#2B3345",
        ),
    ];
    let mut map = BTreeMap::new();
    for (name, base, solid, wash, border, text) in entries {
        map.insert(
            name.to_owned(),
            RoleColors {
                name: name.to_owned(),
                base_hex: base.to_owned(),
                solid_hex: solid.to_owned(),
                wash_hex: wash.to_owned(),
                border_hex: border.to_owned(),
                text_hex: text.to_owned(),
            },
        );
    }
    map
}

/// Resolve a built-in kit (`frisket` or `editorial`) calibrated to `page`, running Google-Docs
/// native font checks (`K001`) and WCAG contrast verification (`K002`).
#[must_use]
pub fn resolve_kit(name: &str, page: PageSize) -> (KitSpec, Vec<Diagnostic>) {
    let mut diags = Vec::new();
    let (width_sub, height_sub, custom_mx) = match page {
        PageSize::Letter => (pt_to_sub(612), pt_to_sub(792), None),
        PageSize::A4 => (mm_to_sub(210), mm_to_sub(297), None),
        PageSize::Wide => (pt_to_sub(984), pt_to_sub(792), None),
        PageSize::Pageless => (pt_to_sub(720), pt_to_sub(792), Some(pt_to_sub(54))),
    };

    let spec = match name {
        "editorial" => KitSpec {
            name: "editorial".to_owned(),
            fonts: KitFonts {
                body: "Source Serif 4".to_owned(),
                heading: "Inter".to_owned(),
                mono: "JetBrains Mono".to_owned(),
                math: "Noto Sans Math".to_owned(),
            },
            scale: editorial_scale(),
            page: KitPageMetrics {
                width_sub,
                height_sub,
                margin_x_sub: custom_mx.unwrap_or_else(|| pt_to_sub(78)),
                margin_y_sub: pt_to_sub(72),
            },
            palette: default_palette(),
            roles: tympan_light_roles(),
        },
        "executive" => KitSpec {
            name: "executive".to_owned(),
            fonts: KitFonts {
                body: "Inter".to_owned(),
                heading: "Plus Jakarta Sans".to_owned(),
                mono: "JetBrains Mono".to_owned(),
                math: "Noto Sans Math".to_owned(),
            },
            scale: default_scale(),
            page: KitPageMetrics {
                width_sub,
                height_sub,
                margin_x_sub: custom_mx.unwrap_or_else(|| pt_to_sub(72)),
                margin_y_sub: pt_to_sub(72),
            },
            palette: default_palette(),
            roles: tympan_light_roles(),
        },
        "frisket" => KitSpec {
            name: "frisket".to_owned(),
            fonts: KitFonts {
                body: "Inter".to_owned(),
                heading: "Inter".to_owned(),
                mono: "JetBrains Mono".to_owned(),
                math: "Noto Sans Math".to_owned(),
            },
            scale: default_scale(),
            page: KitPageMetrics {
                width_sub,
                height_sub,
                margin_x_sub: custom_mx.unwrap_or_else(|| pt_to_sub(72)),
                margin_y_sub: pt_to_sub(72),
            },
            palette: default_palette(),
            roles: tympan_light_roles(),
        },
        other => {
            diags.push(Diagnostic {
                code: "K003".to_owned(),
                severity: Severity::Error,
                message: format!(
                    "unknown kit `{other}`; built-in kits are `frisket`, `editorial`, and `executive`"
                ),
                span: None,
                fixes: Vec::new(),
            });
            return (resolve_kit("frisket", page).0, diags);
        }
    };

    verify_kit_invariants(&spec, &mut diags);
    (spec, diags)
}

fn verify_kit_invariants(spec: &KitSpec, diags: &mut Vec<Diagnostic>) {
    for font in [
        &spec.fonts.body,
        &spec.fonts.heading,
        &spec.fonts.mono,
        &spec.fonts.math,
    ] {
        if !GOOGLE_DOCS_NATIVE_FONTS.contains(&font.as_str()) {
            diags.push(Diagnostic {
                code: "K001".to_owned(),
                severity: Severity::Error,
                message: format!("font `{font}` is not in the Google-Docs-native registry"),
                span: None,
                fixes: Vec::new(),
            });
        }
    }

    let pairs = [
        (
            "ink/paper",
            spec.palette.ink_hex.as_str(),
            spec.palette.paper_hex.as_str(),
            7.0,
        ),
        (
            "muted/paper",
            spec.palette.muted_hex.as_str(),
            spec.palette.paper_hex.as_str(),
            4.5,
        ),
        (
            "ink/surface",
            spec.palette.ink_hex.as_str(),
            spec.palette.surface_hex.as_str(),
            7.0,
        ),
    ];
    for (label, fg, bg, min_ratio) in pairs {
        let ratio = wcag_contrast(fg, bg);
        if ratio < min_ratio {
            diags.push(Diagnostic {
                code: "K002".to_owned(),
                severity: Severity::Error,
                message: format!(
                    "kit contrast `{label}` is {ratio:.2}:1 (needs >= {min_ratio:.1}:1)"
                ),
                span: None,
                fixes: Vec::new(),
            });
        }
    }
    for (rname, swatch) in &spec.roles {
        let ratio = wcag_contrast(&swatch.text_hex, &swatch.wash_hex);
        if ratio < 4.5 {
            diags.push(Diagnostic {
                code: "K002".to_owned(),
                severity: Severity::Error,
                message: format!(
                    "role `{rname}` contrast text/wash is {ratio:.2}:1 (needs >= 4.5:1)"
                ),
                span: None,
                fixes: Vec::new(),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_kits_pass_all_font_and_contrast_checks() {
        for kit_name in ["frisket", "editorial", "executive"] {
            let (spec, diags) = resolve_kit(kit_name, PageSize::Letter);
            assert!(diags.is_empty(), "kit {kit_name} failed checks: {diags:?}");
            assert!(wcag_contrast(&spec.palette.ink_hex, &spec.palette.paper_hex) > 14.0);
            for (name, swatch) in &spec.roles {
                let c = wcag_contrast(&swatch.text_hex, &swatch.wash_hex);
                assert!(c >= 6.0, "role {name} wash contrast too low: {c:.2}");
            }
        }
    }

    #[test]
    fn color_word_offers_canonical_fix() {
        let (spec, _) = resolve_kit("frisket", PageSize::Letter);
        let d = check_role_name("purple", &spec, Some(Span { lo: 10, hi: 16 }))
            .expect("purple should produce K004");
        assert_eq!(d.code, "K004");
        assert_eq!(d.fixes[0].replacement, "iris");
        assert!(check_role_name("iris", &spec, None).is_none());
    }
}
