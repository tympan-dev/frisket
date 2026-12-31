//! Calibrated HTML preview & Google-Docs-compatible rich clipboard workbench.

#![forbid(unsafe_code)]

mod base64;
mod deck;
mod gdocs_html;
mod gdocs_runs;
mod webfont;

pub use deck::render_deck_html;
pub use webfont::{WebFace, embed_fonts};

use frisket_kernel::SUB_PER_PT;
use frisket_model::layout::{AssetMap, KitSpec, PlacedDoc};

use crate::gdocs_html::render_block_html;
use crate::gdocs_runs::{body_font, escape_html};

/// Render a kernel-validated [`PlacedDoc`] into a standalone, calibrated HTML preview with
/// per-section **Copy for Google Docs** buttons (`ClipboardItem` `text/html` + `text/plain`).
#[must_use]
pub fn render_html(doc: &PlacedDoc) -> String {
    render_html_workbench_with_assets(doc, &AssetMap::default(), &[], None)
}

/// Render a calibrated HTML preview with embedded base64 PNGs / 3x Tympan figures.
#[must_use]
pub fn render_html_with_assets(doc: &PlacedDoc, assets: &AssetMap) -> String {
    render_html_workbench_with_assets(doc, assets, &[], None)
}

/// Render a standalone HTML Diff-Hunk Clipboard Workbench highlighting `changed_hunks`.
#[must_use]
pub fn render_html_workbench(
    doc: &PlacedDoc,
    changed_hunks: &[usize],
    before_label: Option<&str>,
) -> String {
    render_html_workbench_with_assets(doc, &AssetMap::default(), changed_hunks, before_label)
}

/// Render a standalone HTML Diff-Hunk Clipboard Workbench with inline 3x PNG figure assets.
#[must_use]
pub fn render_html_workbench_with_assets(
    doc: &PlacedDoc,
    assets: &AssetMap,
    changed_hunks: &[usize],
    before_label: Option<&str>,
) -> String {
    let kit = &doc.kit;
    let col_px = ((kit.page.width_sub - 2 * kit.page.margin_x_sub) as f64 / f64::from(SUB_PER_PT))
        * (96.0 / 72.0);
    let mut out = String::new();
    out.push_str("<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n");
    out.push_str("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n");
    out.push_str(&format!(
        "<title>{}</title>\n",
        escape_html(doc.title.as_deref().unwrap_or("Frisket Document"))
    ));
    write_workbench_styles(&mut out, kit, col_px);
    out.push_str("</head>\n<body>\n");
    write_workbench_toolbar(&mut out, doc, changed_hunks.len(), before_label);
    out.push_str("<main class=\"page\" id=\"doc-root\">\n");

    for (idx, block) in doc.blocks.iter().enumerate() {
        let is_changed = changed_hunks.contains(&idx);
        let cls = if is_changed {
            "hunk hunk-changed"
        } else {
            "hunk"
        };
        out.push_str(&format!("<div class=\"{cls}\" data-hunk=\"{idx}\">"));
        out.push_str("<div class=\"hunk-bar\">");
        if is_changed {
            out.push_str("<span class=\"hunk-badge\">Changed</span>");
        }
        out.push_str(&format!(
            "<button class=\"copy-btn\" onclick=\"copyHunk({idx},this)\" title=\"Copy rich HTML for Google Docs\">Copy hunk</button>"
        ));
        out.push_str("</div>");
        out.push_str(&format!("<div class=\"hunk-body\" id=\"hunk-{idx}\">"));
        render_block_html(&block.kind, kit, assets, &mut out);
        out.push_str("</div></div>\n");
    }

    out.push_str("</main>\n<div id=\"toast\" class=\"toast\" role=\"status\" aria-live=\"polite\"></div>\n<script>\n");
    out.push_str("function showToast(m){const t=document.getElementById('toast');t.textContent=m;t.classList.add('show');setTimeout(()=>t.classList.remove('show'),1800);}\n");
    out.push_str("function wrapGdocs(h){const norm=h.replace(/font-weight:\\s*600/gi,'font-weight:700').replace(/font-family:\\s*'([^']+)'\\s*,\\s*(?:sans-serif|serif|monospace)/gi,'font-family:\"$1\"');return '<meta charset=\"utf-8\"><b style=\"font-weight:normal;\" id=\"docs-internal-guid-frisket\">'+norm+'</b>';}\n");
    out.push_str("function joinHunks(parts){const sep='<p dir=\"ltr\" style=\"margin-top:0pt;margin-bottom:0pt;line-height:1.0;font-size:2pt;\">&#160;</p>';let out='';for(let i=0;i<parts.length;i++){const cur=parts[i].trim();if(i>0&&out.endsWith('</table>')&&cur.startsWith('<table')){out+=sep;}out+=(i>0?'\\n':'')+cur;}return out;}\n");
    out.push_str("function execCopyHtml(wrapped){const box=document.createElement('div');box.contentEditable='true';box.style.cssText='position:fixed;left:-99999px;top:0;opacity:0;';box.innerHTML=wrapped;document.body.appendChild(box);const r=document.createRange();r.selectNodeContents(box);const s=window.getSelection();s.removeAllRanges();s.addRange(r);const ok=document.execCommand('copy');s.removeAllRanges();document.body.removeChild(box);return ok;}\n");
    out.push_str("async function copyHtml(html,txt,label){const wrapped=wrapGdocs(html);try{if(navigator.clipboard&&window.ClipboardItem){await navigator.clipboard.write([new ClipboardItem({'text/html':new Blob([wrapped],{type:'text/html'}),'text/plain':new Blob([txt],{type:'text/plain'})})]);showToast('Copied '+label+' for Google Docs');return;}}catch(_e){}if(execCopyHtml(wrapped)){showToast('Copied '+label+' for Google Docs');}else{showToast('Copy failed — select text and press Ctrl+C');}}\n");
    out.push_str("async function copyHunk(i){const el=document.getElementById('hunk-'+i);await copyHtml(el.innerHTML,el.innerText,'hunk #'+(i+1));}\n");
    out.push_str("async function copyAll(){const parts=[...document.querySelectorAll('.hunk-body')];await copyHtml(joinHunks(parts.map(e=>e.innerHTML)),parts.map(e=>e.innerText).join('\\n\\n'),'full document');}\n");
    out.push_str("</script>\n</body>\n</html>\n");
    out
}

fn write_workbench_styles(out: &mut String, kit: &KitSpec, col_px: f64) {
    let bf = body_font(kit);
    out.push_str("<style>\n");
    out.push_str("*{box-sizing:border-box;}\n");
    out.push_str(&format!(
        "body{{font-family:{bf};color:{};background:#eef1f6;margin:0;padding:16px;line-height:1.48;font-size:10.5pt;}}\n",
        kit.palette.ink_hex
    ));
    out.push_str(&format!(
        ".toolbar{{max-width:{:.0}px;margin:0 auto 14px auto;padding:10px 16px;background:#fff;border:1px solid {};border-radius:6px;display:flex;flex-wrap:wrap;gap:10px;align-items:center;justify-content:space-between;font-size:13px;user-select:none;-webkit-user-select:none;}}\n",
        col_px + 144.0,
        kit.palette.rule_hex
    ));
    out.push_str(&format!(
        ".tb-meta{{color:{};font-size:12px;}}\n.tb-btn{{background:{};color:#fff;border:0;border-radius:4px;padding:6px 12px;font-size:12px;font-weight:600;cursor:pointer;}}\n",
        kit.palette.muted_hex, kit.palette.accent_hex
    ));
    out.push_str(&format!(
        ".page{{max-width:{:.0}px;margin:0 auto;background:#fff;padding:48px 64px;border-radius:6px;box-shadow:0 2px 18px rgba(0,0,0,.07);overflow-wrap:anywhere;}}\n",
        col_px + 128.0
    ));
    out.push_str(".hunk{position:relative;border-radius:4px;padding:2px 4px;margin:0 -4px;}\n");
    out.push_str(".hunk-changed{background:#fffbeb;border-left:3px solid #d97706;padding-left:10px;margin-left:-13px;}\n");
    out.push_str(".hunk-bar{display:flex;gap:6px;justify-content:flex-end;margin-bottom:2px;min-height:18px;user-select:none;-webkit-user-select:none;}\n");
    out.push_str(".hunk-badge{font-size:10px;font-weight:600;color:#92400e;background:#fef3c7;border:1px solid #f59e0b;border-radius:999px;padding:1px 7px;}\n");
    out.push_str(".copy-btn{font-size:11px;padding:2px 7px;border:1px solid #d7dbe4;background:#fff;color:#454d61;border-radius:4px;cursor:pointer;opacity:0.45;}\n");
    out.push_str(".hunk:hover .copy-btn,.hunk-changed .copy-btn{opacity:1;}\n");
    out.push_str(".toast{position:fixed;right:18px;bottom:18px;background:#1d2433;color:#fff;padding:8px 14px;border-radius:6px;font-size:12px;opacity:0;pointer-events:none;transition:opacity .2s;user-select:none;}\n");
    out.push_str(".toast.show{opacity:1;}\n");
    out.push_str("@media (max-width:640px){body{padding:8px;}.page{padding:20px 18px;}.toolbar{padding:10px 12px;}.copy-btn{opacity:0.9;}}\n");
    out.push_str("</style>\n");
}

fn write_workbench_toolbar(
    out: &mut String,
    doc: &PlacedDoc,
    changed_count: usize,
    before_label: Option<&str>,
) {
    let title = doc.title.as_deref().unwrap_or("Frisket Document");
    out.push_str("<header class=\"toolbar\"><div><strong>");
    out.push_str(&escape_html(title));
    out.push_str("</strong><div class=\"tb-meta\">");
    out.push_str(&format!(
        "Kit: {} · {} page(s) · {} hunk(s)",
        escape_html(&doc.kit.name),
        doc.page_count,
        doc.blocks.len()
    ));
    if let Some(before) = before_label {
        out.push_str(&format!(
            " · {changed_count} changed vs {}",
            escape_html(before)
        ));
    }
    out.push_str("</div></div><button class=\"tb-btn\" onclick=\"copyAll()\">Copy All for Google Docs</button></header>\n");
}
