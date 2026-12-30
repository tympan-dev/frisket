//! Rich Google Docs API v2 style mapping helpers (`#32`, zero `Arial` fallback).

use frisket_kernel::SUB_PER_PT;
use frisket_model::layout::{KitSpec, PlacedLine, RunStyle};
use frisket_model::patch::{DocParaStyle, DocStyledRun, DocTextStyle, LineSpacingPct};

use crate::myers::utf16_len;

/// Converts Frisket sub-units (`50_800` per pt) to tenths of a point (`10.5 pt -> 105`).
#[must_use]
pub fn sub_to_pt_x10(sub: i32) -> u32 {
    let scaled = i64::from(sub.max(0)).saturating_mul(10);
    u32::try_from(scaled / i64::from(SUB_PER_PT)).unwrap_or(110)
}

/// Converts Frisket sub-units to whole points (minimum 1).
#[must_use]
pub fn sub_to_pt(sub: i32) -> u32 {
    u32::try_from(i64::from(sub.max(0)) / i64::from(SUB_PER_PT))
        .unwrap_or(1)
        .max(1)
}

/// Explicit full-mask body text style from `kit` (prevents `DefaultArial` and style bleed).
#[must_use]
pub fn body_text_style(kit: &KitSpec) -> DocTextStyle {
    DocTextStyle {
        font_family: kit.fonts.body.clone(),
        font_weight: 400,
        font_size_pt_x10: sub_to_pt_x10(kit.scale.body_size_sub).max(95),
        bold: false,
        italic: false,
        underline: false,
        fg_hex: kit.palette.ink_hex.clone(),
        bg_hex: None,
        link_url: None,
        is_code: false,
    }
}

/// Explicit full-mask paragraph style for normal body prose.
#[must_use]
pub fn normal_para_style(kit: &KitSpec) -> DocParaStyle {
    DocParaStyle {
        named_style: "NORMAL_TEXT".to_owned(),
        alignment: "START".to_owned(),
        space_above_pt_x10: 0,
        space_below_pt_x10: sub_to_pt_x10(kit.scale.para_gap_sub).max(60),
        line_spacing_pct: LineSpacingPct::lit::<128>(),
        keep_with_next: false,
        keep_lines_together: false,
        border_bottom_hex: None,
        shading_hex: None,
        indent_start_pt_x10: 0,
    }
}

/// Flattens Knuth-Plass lines into one paragraph string plus exact UTF-16 [`DocStyledRun`]s.
#[must_use]
pub fn flatten_lines_with_runs(lines: &[PlacedLine], kit: &KitSpec) -> (String, Vec<DocStyledRun>) {
    let mut text = String::new();
    let mut runs = Vec::new();
    let mut u16_pos = 0u32;
    let base = body_text_style(kit);

    for (line_idx, line) in lines.iter().enumerate() {
        if line_idx > 0 && !text.ends_with(' ') {
            text.push(' ');
            u16_pos = u16_pos.saturating_add(1);
        }
        if line.runs.is_empty() {
            let len = utf16_len(&line.text);
            if len > 0 {
                runs.push(DocStyledRun {
                    start_offset: u16_pos,
                    end_offset: u16_pos.saturating_add(len),
                    style: base.clone(),
                });
                text.push_str(&line.text);
                u16_pos = u16_pos.saturating_add(len);
            }
            continue;
        }
        for run in &line.runs {
            let len = utf16_len(&run.text);
            if len == 0 {
                continue;
            }
            let style = style_for_run(run.style, run.role.as_deref(), kit, &base);
            runs.push(DocStyledRun {
                start_offset: u16_pos,
                end_offset: u16_pos.saturating_add(len),
                style,
            });
            text.push_str(&run.text);
            u16_pos = u16_pos.saturating_add(len);
        }
    }
    (text, runs)
}

fn style_for_run(
    kind: RunStyle,
    role: Option<&str>,
    kit: &KitSpec,
    base: &DocTextStyle,
) -> DocTextStyle {
    let mut st = base.clone();
    match kind {
        RunStyle::Regular => {}
        RunStyle::Bold => {
            st.bold = true;
            st.font_weight = 600;
        }
        RunStyle::Italic => st.italic = true,
        RunStyle::Code => {
            st.font_family = kit.fonts.mono.clone();
            st.font_size_pt_x10 = sub_to_pt_x10(kit.scale.mono_size_sub).max(85);
            st.is_code = true;
            if let Some(rc) = role.and_then(|r| kit.role(r)) {
                st.fg_hex = rc.text_hex.clone();
                st.bg_hex = Some(rc.wash_hex.clone());
            } else {
                st.bg_hex = Some(kit.palette.surface_hex.clone());
            }
        }
        RunStyle::Math => {
            st.font_family = kit.fonts.math.clone();
            st.italic = true;
        }
        RunStyle::Link => {
            st.fg_hex = kit.palette.accent_hex.clone();
            st.underline = true;
        }
        RunStyle::Badge => {
            st.font_family = kit.fonts.mono.clone();
            st.font_size_pt_x10 = sub_to_pt_x10(kit.scale.mono_size_sub).max(85);
            st.bold = true;
            st.font_weight = 600;
            if let Some(rc) = role.and_then(|r| kit.role(r)) {
                st.fg_hex = rc.text_hex.clone();
                st.bg_hex = Some(rc.wash_hex.clone());
            } else {
                st.bg_hex = Some(kit.palette.surface_hex.clone());
            }
        }
    }
    st
}
