//! Every finding points somewhere: one that the kit or a figure compiler raised without a place
//! is given the place in the source that brought it about.

use frisket_model::diag::Diagnostic;
use frisket_model::span::Span;

/// Give each finding without a span the place it is about, or the first line.
pub(crate) fn place_findings(src: &str, diags: &mut [Diagnostic]) {
    for d in diags.iter_mut().filter(|d| d.span.is_none()) {
        d.span = Some(place_of(src, d));
    }
}

fn place_of(src: &str, d: &Diagnostic) -> Span {
    let found = match d.code.as_str() {
        "K001" | "K002" | "K003" | "L012" => key_value(src, "kit"),
        "K006" => key_value(src, "theme"),
        "K007" => key_value(src, "slide_size"),
        "S012" => key_value(src, "kind"),
        "F003" => quoted_path(src, &d.message),
        _ => None,
    };
    found.unwrap_or(Span { lo: 0, hi: 0 })
}

/// The first line that sets `key`.
fn key_value(src: &str, key: &str) -> Option<Span> {
    let mut lo = 0usize;
    for line in src.split_inclusive('\n') {
        if line
            .strip_prefix(key)
            .is_some_and(|rest| rest.trim_start().starts_with('='))
        {
            return span(lo, lo + line.trim_end().len());
        }
        lo += line.len();
    }
    None
}

/// Where the source names the file a figure compiler's message is about.
fn quoted_path(src: &str, message: &str) -> Option<Span> {
    let path = message.split('`').nth(1)?;
    let at = src.find(path)?;
    span(at, at + path.len())
}

fn span(lo: usize, hi: usize) -> Option<Span> {
    Some(Span {
        lo: u32::try_from(lo).ok()?,
        hi: u32::try_from(hi).ok()?,
    })
}
