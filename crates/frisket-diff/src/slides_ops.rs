//! Per-element Slides patch emission and rich run lowering (`#29`, `#33`).

use std::collections::BTreeMap;

use frisket_model::deck::{PlacedSlideElement, SlideElementKind};
use frisket_model::diag::{Diagnostic, Severity};
use frisket_model::layout::{AssetMap, KitSpec, PlacedItem, PlacedLine, PlacedRow, RunStyle};
use frisket_model::patch::{
    EncodedBlob, LiveSlideElement, SlideImageOp, SlidePatchOp, SlidePatchOpV2, SlideRunStyle,
};
use frisket_model::sha256::{format_slide_tag, sha256_hex};

use crate::b64::encode_b64;
use crate::docs_styles::sub_to_pt_x10;
use crate::myers::utf16_len;

pub(crate) struct SlidePatchSink<'a> {
    pub is_v2: bool,
    pub ops: &'a mut Vec<SlidePatchOp>,
    pub v2_ops: &'a mut Vec<SlidePatchOpV2>,
    pub image_ops: &'a mut Vec<SlideImageOp>,
    pub blobs: &'a mut BTreeMap<String, EncodedBlob>,
    pub diags: &'a mut Vec<Diagnostic>,
}

pub(crate) fn emit_element_patch(
    slide_id: &str,
    el: &PlacedSlideElement,
    live_el: &LiveSlideElement,
    kit: &KitSpec,
    assets: &AssetMap,
    sink: &mut SlidePatchSink<'_>,
) {
    match &el.kind {
        SlideElementKind::Figure { src, caption, .. } => {
            emit_figure_patch(slide_id, el, live_el, src, caption, assets, sink);
        }
        SlideElementKind::Table { rows, .. } => {
            emit_table_patch(slide_id, el, live_el, rows, kit, sink);
        }
        SlideElementKind::Card {
            metric,
            title_lines,
            paragraphs,
            bullets,
            body_size_sub,
            ..
        } => {
            let (text, runs) = build_rich_slot(
                metric.as_deref(),
                title_lines,
                paragraphs,
                bullets,
                kit,
                *body_size_sub,
            );
            push_shape_text(slide_id, live_el, text, runs, sink);
        }
        SlideElementKind::TextSlot {
            paragraphs,
            bullets,
            body_size_sub,
            ..
        } => {
            let (text, runs) = build_rich_slot(None, &[], paragraphs, bullets, kit, *body_size_sub);
            push_shape_text(slide_id, live_el, text, runs, sink);
        }
        SlideElementKind::HeroTitle {
            title_lines,
            subtitle,
            ..
        } => emit_hero_title_patch(
            slide_id,
            live_el,
            title_lines,
            subtitle.as_deref(),
            kit,
            sink,
        ),
    }
}

fn emit_figure_patch(
    slide_id: &str,
    el: &PlacedSlideElement,
    live_el: &LiveSlideElement,
    src: &str,
    caption: &str,
    assets: &AssetMap,
    sink: &mut SlidePatchSink<'_>,
) {
    let Some(png) = assets.pngs.get(src) else {
        return;
    };
    let sha = sha256_hex(png);
    let unchanged = live_el.blob_sha256.as_deref() == Some(sha.as_str());
    if sink.is_v2 {
        if !unchanged {
            sink.blobs
                .entry(sha.clone())
                .or_insert_with(|| EncodedBlob {
                    mime: "image/png".to_owned(),
                    base64: encode_b64(png),
                    byte_len: u32::try_from(png.len()).unwrap_or(u32::MAX),
                });
        }
        sink.image_ops.push(SlideImageOp {
            slide_id: slide_id.to_owned(),
            object_id: live_el.object_id.clone(),
            alt_title: format_slide_tag(&el.object_id, Some(&sha)),
            frisket_key: el.object_id.clone(),
            blob_sha256: sha,
            alt_desc: if caption.is_empty() {
                src.to_owned()
            } else {
                caption.to_owned()
            },
            unchanged,
        });
    } else if !unchanged {
        sink.ops.push(SlidePatchOp::ReplaceImageBlob {
            slide_id: slide_id.to_owned(),
            object_id: live_el.object_id.clone(),
            mime: "image/png".to_owned(),
            base64: encode_b64(png),
        });
    }
}

fn emit_table_patch(
    slide_id: &str,
    el: &PlacedSlideElement,
    live_el: &LiveSlideElement,
    rows: &[PlacedRow],
    kit: &KitSpec,
    sink: &mut SlidePatchSink<'_>,
) {
    for (r_idx, row) in rows.iter().enumerate() {
        for (c_idx, cell) in row.cells.iter().enumerate() {
            let r = u32::try_from(r_idx).unwrap_or(0);
            let c = u32::try_from(c_idx).unwrap_or(0);
            if let (Some(lr), Some(lc)) = (live_el.rows, live_el.cols)
                && (r >= lr || c >= lc)
            {
                sink.diags.push(Diagnostic {
                    code: "C007".to_owned(),
                    severity: Severity::Error,
                    message: format!(
                        "table `{}` target cell ({r},{c}) exceeds live table bounds ({lr}x{lc})",
                        el.object_id
                    ),
                    span: None,
                    fixes: Vec::new(),
                });
                continue;
            }
            let (text, runs) = slide_lines_runs(&cell.lines, kit, row.is_header, 120);
            if sink.is_v2 {
                sink.v2_ops.push(SlidePatchOpV2::UpdateTableCellRichText {
                    slide_id: slide_id.to_owned(),
                    object_id: live_el.object_id.clone(),
                    row: r,
                    col: c,
                    text,
                    runs,
                });
            } else {
                sink.ops.push(SlidePatchOp::UpdateTableCell {
                    slide_id: slide_id.to_owned(),
                    object_id: live_el.object_id.clone(),
                    row: r_idx,
                    col: c_idx,
                    text,
                });
            }
        }
    }
}

fn emit_hero_title_patch(
    slide_id: &str,
    live_el: &LiveSlideElement,
    title_lines: &[String],
    subtitle: Option<&str>,
    kit: &KitSpec,
    sink: &mut SlidePatchSink<'_>,
) {
    let mut parts = title_lines.to_vec();
    if let Some(sub) = subtitle {
        parts.push(sub.to_owned());
    }
    let text = parts.join("\n");
    let mut runs = Vec::new();
    let mut pos = 0u32;
    for (idx, part) in parts.iter().enumerate() {
        if idx > 0 {
            pos = pos.saturating_add(1);
        }
        let len = utf16_len(part);
        let is_sub = subtitle.is_some() && idx.saturating_add(1) == parts.len();
        runs.push(SlideRunStyle {
            start: pos,
            end: pos.saturating_add(len),
            font_family: if is_sub {
                kit.fonts.body.clone()
            } else {
                kit.fonts.heading.clone()
            },
            font_size_pt_x10: if is_sub { 145 } else { 280 },
            bold: !is_sub,
            italic: false,
            fg_hex: if is_sub {
                kit.palette.muted_hex.clone()
            } else {
                kit.palette.ink_hex.clone()
            },
        });
        pos = pos.saturating_add(len);
    }
    push_shape_text(slide_id, live_el, text, runs, sink);
}

fn push_shape_text(
    slide_id: &str,
    live_el: &LiveSlideElement,
    text: String,
    runs: Vec<SlideRunStyle>,
    sink: &mut SlidePatchSink<'_>,
) {
    if live_el.text.as_deref() == Some(text.as_str()) {
        return;
    }
    if sink.is_v2 {
        sink.v2_ops.push(SlidePatchOpV2::UpdateShapeRichText {
            slide_id: slide_id.to_owned(),
            object_id: live_el.object_id.clone(),
            text,
            runs,
        });
    } else {
        sink.ops.push(SlidePatchOp::UpdateShapeText {
            slide_id: slide_id.to_owned(),
            object_id: live_el.object_id.clone(),
            text,
        });
    }
}

fn build_rich_slot(
    metric: Option<&str>,
    title_lines: &[String],
    paragraphs: &[Vec<PlacedLine>],
    bullets: &[PlacedItem],
    kit: &KitSpec,
    body_size_sub: i32,
) -> (String, Vec<SlideRunStyle>) {
    let mut parts = Vec::new();
    let mut runs = Vec::new();
    let mut cursor = 0u32;
    let body_sz = sub_to_pt_x10(body_size_sub).max(120);

    let mut push_part = |txt: String, mut part_runs: Vec<SlideRunStyle>| {
        if !parts.is_empty() {
            cursor = cursor.saturating_add(1);
        }
        for r in &mut part_runs {
            r.start = cursor.saturating_add(r.start);
            r.end = cursor.saturating_add(r.end);
        }
        runs.extend(part_runs);
        cursor = cursor.saturating_add(utf16_len(&txt));
        parts.push(txt);
    };

    if let Some(m) = metric {
        let len = utf16_len(m);
        push_part(
            m.to_owned(),
            vec![SlideRunStyle {
                start: 0,
                end: len,
                font_family: kit.fonts.heading.clone(),
                font_size_pt_x10: 280,
                bold: true,
                italic: false,
                fg_hex: kit.palette.ink_hex.clone(),
            }],
        );
    }
    for tl in title_lines {
        let len = utf16_len(tl);
        push_part(
            tl.clone(),
            vec![SlideRunStyle {
                start: 0,
                end: len,
                font_family: kit.fonts.heading.clone(),
                font_size_pt_x10: 140,
                bold: true,
                italic: false,
                fg_hex: kit.palette.ink_hex.clone(),
            }],
        );
    }
    for p in paragraphs {
        let (txt, pr) = slide_lines_runs(p, kit, false, body_sz);
        push_part(txt, pr);
    }
    for item in bullets {
        let (txt, mut pr) = slide_lines_runs(&item.lines, kit, false, body_sz);
        let lead = format!("{}{} ", "  ".repeat(usize::from(item.depth)), item.marker());
        for r in &mut pr {
            r.start = r.start.saturating_add(utf16_len(&lead));
            r.end = r.end.saturating_add(utf16_len(&lead));
        }
        push_part(format!("{lead}{txt}"), pr);
    }
    (parts.join("\n"), runs)
}

fn slide_lines_runs(
    lines: &[PlacedLine],
    kit: &KitSpec,
    is_header: bool,
    size_pt_x10: u32,
) -> (String, Vec<SlideRunStyle>) {
    let mut text = String::new();
    let mut runs = Vec::new();
    let mut pos = 0u32;
    for (idx, line) in lines.iter().enumerate() {
        if idx > 0 && !text.ends_with(' ') {
            text.push(' ');
            pos = pos.saturating_add(1);
        }
        if line.runs.is_empty() {
            let len = utf16_len(&line.text);
            if len > 0 {
                runs.push(SlideRunStyle {
                    start: pos,
                    end: pos.saturating_add(len),
                    font_family: if is_header {
                        kit.fonts.heading.clone()
                    } else {
                        kit.fonts.body.clone()
                    },
                    font_size_pt_x10: size_pt_x10,
                    bold: is_header,
                    italic: false,
                    fg_hex: kit.palette.ink_hex.clone(),
                });
                text.push_str(&line.text);
                pos = pos.saturating_add(len);
            }
            continue;
        }
        for r in &line.runs {
            let len = utf16_len(&r.text);
            if len == 0 {
                continue;
            }
            let mono = matches!(r.style, RunStyle::Code | RunStyle::Badge);
            let fg = r
                .role
                .as_deref()
                .and_then(|role| kit.role(role))
                .map_or_else(|| kit.palette.ink_hex.clone(), |rc| rc.text_hex.clone());
            runs.push(SlideRunStyle {
                start: pos,
                end: pos.saturating_add(len),
                font_family: if mono {
                    kit.fonts.mono.clone()
                } else if is_header {
                    kit.fonts.heading.clone()
                } else {
                    kit.fonts.body.clone()
                },
                font_size_pt_x10: size_pt_x10,
                bold: is_header || matches!(r.style, RunStyle::Bold | RunStyle::Badge),
                italic: matches!(r.style, RunStyle::Italic | RunStyle::Math),
                fg_hex: fg,
            });
            text.push_str(&r.text);
            pos = pos.saturating_add(len);
        }
    }
    (text, runs)
}
