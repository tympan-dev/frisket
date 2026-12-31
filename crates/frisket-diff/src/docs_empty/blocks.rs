//! Paragraph, heading, banner, list, divider, and single-figure lowering for Build-from-Empty.

use std::collections::BTreeMap;

use frisket_model::layout::{KitSpec, PlacedKind, format_figure_caption, format_heading_plain};
use frisket_model::patch::{DocStyledRun, DocTableCellSpec, ImageTargetSlot, NewTableSpec};

use crate::docs_styles::{
    body_text_style, flatten_lines_with_runs, normal_para_style, sub_to_pt, sub_to_pt_x10,
};
use crate::myers::utf16_len;

use super::tables::{lower_callout, lower_code_or_math, lower_figure_grid, lower_table};
use super::{EmittedElement, PendingImage, ensure_table_guard};

pub(super) fn lower_block(
    kind: &PlacedKind,
    kit: &KitSpec,
    elements: &mut Vec<EmittedElement>,
    pending_imgs: &mut Vec<PendingImage>,
    table_ordinal: &mut u32,
) {
    match kind {
        PlacedKind::TitleBanner {
            eyebrow,
            title,
            subtitle,
            meta,
        } => {
            lower_title_banner(
                eyebrow.as_deref(),
                title,
                subtitle.as_deref(),
                meta,
                kit,
                elements,
                table_ordinal,
            );
        }
        PlacedKind::Heading {
            level,
            number,
            text,
            ..
        } => lower_heading(*level, number, text, kit, elements),
        PlacedKind::Paragraph { lines } => {
            let (text, runs) = flatten_lines_with_runs(lines, kit);
            elements.push(EmittedElement::Para {
                text,
                para_style: normal_para_style(kit),
                runs,
                bullet: None,
            });
        }
        PlacedKind::List { ordered, items } => {
            for item in items {
                let (text, runs) = flatten_lines_with_runs(&item.lines, kit);
                let mut p = normal_para_style(kit);
                p.space_below_pt_x10 = 35;
                elements.push(EmittedElement::Para {
                    text,
                    para_style: p,
                    runs,
                    bullet: Some(*ordered),
                });
            }
        }
        PlacedKind::Divider => {
            let mut p = normal_para_style(kit);
            p.border_bottom_hex = Some(kit.palette.rule_hex.clone());
            p.space_above_pt_x10 = 80;
            p.space_below_pt_x10 = 100;
            elements.push(EmittedElement::Para {
                text: String::new(),
                para_style: p,
                runs: Vec::new(),
                bullet: None,
            });
        }
        PlacedKind::Code { lang, lines } => {
            lower_code_or_math(
                lang.as_deref(),
                &lines.join("\n"),
                true,
                kit,
                elements,
                table_ordinal,
            );
        }
        PlacedKind::Math { number, body, .. } => {
            lower_code_or_math(number.as_deref(), body, false, kit, elements, table_ordinal);
        }
        PlacedKind::Callout {
            role,
            title,
            paragraphs,
        } => lower_callout(role, title, paragraphs, kit, elements, table_ordinal),
        PlacedKind::Table {
            col_widths_sub,
            rows,
            ..
        } => lower_table(col_widths_sub, rows, kit, elements, table_ordinal),
        PlacedKind::Figure {
            number,
            src,
            caption,
            img_rect,
            ..
        } => {
            let child_idx = u32::try_from(elements.len()).unwrap_or(0);
            let mut p = normal_para_style(kit);
            p.alignment = "CENTER".to_owned();
            p.keep_with_next = true;
            p.space_above_pt_x10 = 80;
            p.space_below_pt_x10 = 40;
            elements.push(EmittedElement::Para {
                text: String::new(),
                para_style: p,
                runs: Vec::new(),
                bullet: None,
            });
            pending_imgs.push(PendingImage {
                frisket_key: src.clone(),
                src: src.clone(),
                slot: ImageTargetSlot::BodyParagraph {
                    child_index: child_idx,
                    replace_existing: true,
                },
                width_pt: sub_to_pt(img_rect.x1 - img_rect.x0) as i32,
                height_pt: sub_to_pt(img_rect.y1 - img_rect.y0) as i32,
                alt_desc: if caption.is_empty() {
                    src.clone()
                } else {
                    caption.clone()
                },
            });
            if !caption.is_empty() {
                push_caption_para(&format_figure_caption(number, caption), kit, elements);
            }
        }
        PlacedKind::FigureGrid {
            number,
            caption,
            items,
            ..
        } => lower_figure_grid(
            number,
            caption,
            items,
            kit,
            elements,
            pending_imgs,
            table_ordinal,
        ),
    }
}

pub(super) fn push_caption_para(text: &str, kit: &KitSpec, elements: &mut Vec<EmittedElement>) {
    let mut p = normal_para_style(kit);
    p.alignment = "CENTER".to_owned();
    p.space_below_pt_x10 = 100;
    let mut st = body_text_style(kit);
    st.font_size_pt_x10 = sub_to_pt_x10(kit.scale.caption_size_sub).max(85);
    st.fg_hex = kit.palette.muted_hex.clone();
    elements.push(EmittedElement::Para {
        runs: vec![DocStyledRun {
            start_offset: 0,
            end_offset: utf16_len(text),
            style: st,
        }],
        text: text.to_owned(),
        para_style: p,
        bullet: None,
    });
}

fn lower_title_banner(
    eyebrow: Option<&str>,
    title: &str,
    subtitle: Option<&str>,
    meta: &BTreeMap<String, String>,
    kit: &KitSpec,
    elements: &mut Vec<EmittedElement>,
    table_ordinal: &mut u32,
) {
    if let Some(eb) = eyebrow {
        let up = eb.to_uppercase();
        let mut st = body_text_style(kit);
        st.font_family = kit.fonts.heading.clone();
        st.font_size_pt_x10 = 90;
        st.bold = true;
        st.font_weight = 700;
        st.fg_hex = kit.palette.accent_hex.clone();
        let mut p = normal_para_style(kit);
        p.space_below_pt_x10 = 20;
        elements.push(EmittedElement::Para {
            runs: vec![DocStyledRun {
                start_offset: 0,
                end_offset: utf16_len(&up),
                style: st,
            }],
            text: up,
            para_style: p,
            bullet: None,
        });
    }
    let title_clean = title.replace('\n', " ");
    let title_clean = title_clean.trim().to_owned();
    let mut t_st = body_text_style(kit);
    t_st.font_family = kit.fonts.heading.clone();
    t_st.font_size_pt_x10 = 240;
    t_st.bold = true;
    t_st.font_weight = 700;
    let mut tp = normal_para_style(kit);
    tp.named_style = "TITLE".to_owned();
    tp.space_below_pt_x10 = 40;
    elements.push(EmittedElement::Para {
        runs: vec![DocStyledRun {
            start_offset: 0,
            end_offset: utf16_len(&title_clean),
            style: t_st,
        }],
        text: title_clean,
        para_style: tp,
        bullet: None,
    });
    if let Some(sub) = subtitle {
        let sub_clean = sub.replace('\n', " ");
        let sub_clean = sub_clean.trim().to_owned();
        let mut s_st = body_text_style(kit);
        s_st.font_size_pt_x10 = 120;
        s_st.fg_hex = kit.palette.muted_hex.clone();
        let mut sp = normal_para_style(kit);
        sp.named_style = "SUBTITLE".to_owned();
        sp.space_below_pt_x10 = 80;
        elements.push(EmittedElement::Para {
            runs: vec![DocStyledRun {
                start_offset: 0,
                end_offset: utf16_len(&sub_clean),
                style: s_st,
            }],
            text: sub_clean,
            para_style: sp,
            bullet: None,
        });
    }
    if !meta.is_empty() {
        ensure_table_guard(elements, kit);
        let cols = u32::try_from(meta.len()).unwrap_or(1).max(1);
        let col_w =
            (sub_to_pt(kit.page.width_sub - 2 * kit.page.margin_x_sub).max(400) / cols).max(60);
        let cells = meta
            .iter()
            .enumerate()
            .map(|(c_idx, (k, v))| {
                let txt = format!("{k}: {v}");
                let mut k_st = body_text_style(kit);
                k_st.font_size_pt_x10 = 85;
                k_st.bold = true;
                k_st.fg_hex = kit.palette.muted_hex.clone();
                let mut v_st = body_text_style(kit);
                v_st.font_size_pt_x10 = 90;
                let k_len = utf16_len(k).saturating_add(2);
                DocTableCellSpec {
                    row: 0,
                    col: u32::try_from(c_idx).unwrap_or(0),
                    runs: vec![
                        DocStyledRun {
                            start_offset: 0,
                            end_offset: k_len,
                            style: k_st,
                        },
                        DocStyledRun {
                            start_offset: k_len,
                            end_offset: utf16_len(&txt),
                            style: v_st,
                        },
                    ],
                    text: txt,
                    para_style: normal_para_style(kit),
                    bg_hex: Some(kit.palette.surface_hex.clone()),
                    pad_pt: 6,
                }
            })
            .collect();
        elements.push(EmittedElement::Table(NewTableSpec {
            insert_index: 1,
            rows: 1,
            cols,
            col_widths_pt: vec![col_w; cols as usize],
            border_hex: Some(kit.palette.rule_hex.clone()),
            accent_left_hex: None,
            borderless: false,
            cells,
            table_ordinal: *table_ordinal,
        }));
        *table_ordinal = table_ordinal.saturating_add(1);
    }
}

fn lower_heading(
    level: u8,
    number: &str,
    text: &str,
    kit: &KitSpec,
    elements: &mut Vec<EmittedElement>,
) {
    let full = format_heading_plain(number, text);
    let (named, size_sub, before_sub, after_sub) = match level {
        1 => (
            "HEADING_1",
            kit.scale.h1_size_sub,
            kit.scale.h1_before_sub,
            kit.scale.h1_after_sub,
        ),
        2 => (
            "HEADING_2",
            kit.scale.h2_size_sub,
            kit.scale.h2_before_sub,
            kit.scale.h2_after_sub,
        ),
        _ => (
            "HEADING_3",
            kit.scale.h3_size_sub,
            kit.scale.h3_before_sub,
            kit.scale.h3_after_sub,
        ),
    };
    let mut p = normal_para_style(kit);
    p.named_style = named.to_owned();
    p.space_above_pt_x10 = sub_to_pt_x10(before_sub);
    p.space_below_pt_x10 = sub_to_pt_x10(after_sub);
    p.keep_with_next = true;
    let mut st = body_text_style(kit);
    st.font_family = kit.fonts.heading.clone();
    st.font_size_pt_x10 = sub_to_pt_x10(size_sub);
    st.bold = true;
    st.font_weight = 700;
    elements.push(EmittedElement::Para {
        runs: vec![DocStyledRun {
            start_offset: 0,
            end_offset: utf16_len(&full),
            style: st,
        }],
        text: full,
        para_style: p,
        bullet: None,
    });
}
