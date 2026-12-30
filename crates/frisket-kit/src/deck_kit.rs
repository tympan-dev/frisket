//! 16:9 slide deck kit resolution (`light` & APCA-verified `dark` from `tympan-kit`, `#27`).

use std::collections::BTreeMap;

use frisket_kernel::{SUB_PER_PT, pt_to_sub};
use frisket_model::ast::PageSize;
use frisket_model::deck::{DeckTheme, SlideSize};
use frisket_model::diag::{Diagnostic, Severity};
use frisket_model::layout::{KitPageMetrics, KitPalette, KitSpec, RoleColors};

use crate::{resolve_kit, wcag_contrast};

/// Resolve a dual-target slide deck kit for `theme` (`light` | `dark`) and `slide_size`
/// (`gslides` `720x405 pt` | `widescreen` `960x540 pt`).
#[must_use]
pub fn resolve_deck_kit(
    kit_name: &str,
    theme_name: Option<&str>,
    size_name: Option<&str>,
) -> (KitSpec, DeckTheme, SlideSize, Vec<Diagnostic>) {
    let (mut kit, mut diags) = resolve_kit(kit_name, PageSize::Letter);
    let theme = match theme_name.unwrap_or("light") {
        "light" => DeckTheme::Light,
        "dark" => DeckTheme::Dark,
        other => {
            diags.push(Diagnostic {
                code: "K006".to_owned(),
                severity: Severity::Error,
                message: format!("unknown deck theme `{other}`; expected `light` or `dark`"),
                span: None,
                fixes: Vec::new(),
            });
            DeckTheme::Light
        }
    };
    let slide_size = match size_name.unwrap_or("gslides") {
        "gslides" | "16:9" => SlideSize::GSlides,
        "widescreen" => SlideSize::Widescreen,
        other => {
            diags.push(Diagnostic {
                code: "K007".to_owned(),
                severity: Severity::Error,
                message: format!(
                    "unknown slide_size `{other}`; expected `gslides` or `widescreen`"
                ),
                span: None,
                fixes: Vec::new(),
            });
            SlideSize::GSlides
        }
    };

    kit.page = match slide_size {
        SlideSize::GSlides => KitPageMetrics {
            width_sub: pt_to_sub(720),
            height_sub: pt_to_sub(405),
            margin_x_sub: pt_to_sub(36),
            margin_y_sub: pt_to_sub(28),
        },
        SlideSize::Widescreen => KitPageMetrics {
            width_sub: pt_to_sub(960),
            height_sub: pt_to_sub(540),
            margin_x_sub: pt_to_sub(60),
            margin_y_sub: pt_to_sub(40),
        },
    };

    // Slide back-of-room typography floors (scaled 1.25x for 960x540 Widescreen vs 720x405 GSlides).
    match slide_size {
        SlideSize::GSlides => {
            kit.scale.body_size_sub = 14 * SUB_PER_PT;
            kit.scale.body_leading_sub = 20 * SUB_PER_PT;
            kit.scale.mono_size_sub = 12 * SUB_PER_PT;
            kit.scale.caption_size_sub = 10 * SUB_PER_PT + SUB_PER_PT / 2;
            kit.scale.h1_size_sub = pt_to_sub(24);
            kit.scale.h2_size_sub = pt_to_sub(18);
            kit.scale.h3_size_sub = pt_to_sub(14);
        }
        SlideSize::Widescreen => {
            kit.scale.body_size_sub = 17 * SUB_PER_PT + SUB_PER_PT / 2;
            kit.scale.body_leading_sub = 25 * SUB_PER_PT;
            kit.scale.mono_size_sub = 15 * SUB_PER_PT;
            kit.scale.caption_size_sub = 13 * SUB_PER_PT;
            kit.scale.h1_size_sub = pt_to_sub(30);
            kit.scale.h2_size_sub = 22 * SUB_PER_PT + SUB_PER_PT / 2;
            kit.scale.h3_size_sub = 17 * SUB_PER_PT + SUB_PER_PT / 2;
        }
    }

    if theme == DeckTheme::Dark {
        apply_dark_palette(&mut kit);
        if wcag_contrast(&kit.palette.ink_hex, &kit.palette.paper_hex) < 7.0 {
            diags.push(Diagnostic {
                code: "K002".to_owned(),
                severity: Severity::Error,
                message: "dark deck palette failed AAA contrast floor".to_owned(),
                span: None,
                fixes: Vec::new(),
            });
        }
    }

    (kit, theme, slide_size, diags)
}

fn apply_dark_palette(kit: &mut KitSpec) {
    // Share Tympan's APCA-verified dark theme paper/ink/roles directly when available.
    if let Ok(tkit) = tympan_kit::builtin("dark") {
        let p = tkit.palette.paper;
        let i = tkit.palette.ink;
        kit.palette = KitPalette {
            paper_hex: format!("#{:02x}{:02x}{:02x}", p.r, p.g, p.b),
            accent_hex: "#6ea8fe".to_owned(),
            ink_hex: format!("#{:02x}{:02x}{:02x}", i.r, i.g, i.b),
            muted_hex: "#98a4bc".to_owned(),
            surface_hex: "#182030".to_owned(),
            rule_hex: "#2b364b".to_owned(),
        };
    } else {
        kit.palette = KitPalette {
            paper_hex: "#111621".to_owned(),
            accent_hex: "#6ea8fe".to_owned(),
            ink_hex: "#edf2fa".to_owned(),
            muted_hex: "#98a4bc".to_owned(),
            surface_hex: "#182030".to_owned(),
            rule_hex: "#2b364b".to_owned(),
        };
    }

    let mut roles = BTreeMap::new();
    let specs = [
        (
            "blue", "#6ea8fe", "#3b82f6", "#18253a", "#2f4e7e", "#dbeafe",
        ),
        (
            "jade", "#34d399", "#10b981", "#132a24", "#1f5a4a", "#d1fae5",
        ),
        (
            "iris", "#a78bfa", "#8b5cf6", "#231d38", "#4c3b7a", "#ede9fe",
        ),
        (
            "orange", "#fbbf24", "#f59e0b", "#2e2415", "#6e4e1a", "#fef3c7",
        ),
        ("red", "#f87171", "#ef4444", "#32191d", "#752b34", "#fee2e2"),
        (
            "green", "#4ade80", "#22c55e", "#14291c", "#265938", "#dcfce7",
        ),
        (
            "pink", "#f472b6", "#ec4899", "#2e1726", "#6b2851", "#fce7f3",
        ),
        (
            "cyan", "#38bdf8", "#0ea5e9", "#132734", "#215370", "#e0f2fe",
        ),
        (
            "slate", "#94a3b8", "#64748b", "#182030", "#334155", "#e2e8f0",
        ),
    ];
    for (name, base, solid, wash, border, text) in specs {
        roles.insert(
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
    kit.roles = roles;
}
