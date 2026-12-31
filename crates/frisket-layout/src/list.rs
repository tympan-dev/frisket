//! Setting the items of a list: each is indented by its depth and numbered within its own list.

use frisket_model::ast::ListItem;
use frisket_model::layout::PlacedItem;

use crate::knuth_plass::{Setting, break_paragraph};
use crate::refs::{RefLabels, inlines_to_runs};

/// Room for the marker and the indentation of each level.
#[derive(Clone, Copy)]
pub(crate) struct Indent {
    pub(crate) marker: i32,
    pub(crate) level: i32,
}

/// Set `items` in `measure`, and whether every line fits it.
pub(crate) fn set_items(
    items: &[ListItem],
    measure: i32,
    indent: Indent,
    refs: &RefLabels,
    set: Setting<'_>,
) -> (Vec<PlacedItem>, bool) {
    let mut numbers: Vec<u32> = Vec::new();
    let mut all_fit = true;
    let placed = items
        .iter()
        .map(|item| {
            let depth = usize::from(item.depth);
            numbers.resize(depth + 1, 0);
            numbers[depth] = if item.ordered { numbers[depth] + 1 } else { 0 };
            let width = measure
                .saturating_sub(indent.marker)
                .saturating_sub(indent.level.saturating_mul(i32::from(item.depth)));
            let (lines, fits) = break_paragraph(&inlines_to_runs(&item.inlines, refs), width, set);
            all_fit &= fits;
            PlacedItem {
                depth: item.depth,
                ordered: item.ordered,
                number: numbers[depth],
                lines,
            }
        })
        .collect();
    (placed, all_fit)
}
