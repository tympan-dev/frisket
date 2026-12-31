//! Penalty pagination: blocks flow down columns and pages, and a paragraph that does not fit is
//! split where the widow and orphan rule of `frisket-kernel::typeset` allows it.

use frisket_kernel::pt_to_sub;
use frisket_kernel::typeset::{
    Rect, pagination_keep_next_ok, rect_in_bounds, vertical_gap_ok, widow_orphan_ok,
};
use frisket_model::diag::{Diagnostic, Severity};
use frisket_model::layout::{KitSpec, PlacedBlock, PlacedKind, PlacedLine};
use frisket_model::span::{BoxRect, Span};

use crate::blocks::MeasuredBlock;

/// Fewest lines of a split paragraph left at a column's end, and carried to the next.
const ORPHAN_MIN: u32 = 2;
const WIDOW_MIN: u32 = 2;

pub(crate) struct Flow {
    page_bounds: Rect,
    two_col: bool,
    col: u8,
    page: u32,
    cursor_y: i32,
    /// Where the second column of the first page starts: below the title banner.
    page1_top_y: i32,
    placed: Vec<PlacedBlock>,
    /// The span and room below of each of the headings `placed` ends with.
    introducing: Vec<(Span, i32)>,
}

impl Flow {
    pub(crate) fn new(page_bounds: Rect, two_col: bool) -> Self {
        Self {
            page_bounds,
            two_col,
            col: 0,
            page: 1,
            cursor_y: page_bounds.y0,
            page1_top_y: page_bounds.y0,
            placed: Vec::new(),
            introducing: Vec::new(),
        }
    }

    pub(crate) fn page(&self) -> u32 {
        self.page
    }

    pub(crate) fn place_banner(&mut self, banner: PlacedBlock, next_y: i32) {
        self.placed.push(banner);
        self.cursor_y = next_y;
        self.page1_top_y = next_y;
    }

    /// The column the next block is set in.
    pub(crate) fn column(&self) -> Rect {
        let page = self.page_bounds;
        if !self.two_col {
            return page;
        }
        let gutter = pt_to_sub(18);
        let width = ((page.x1 - page.x0) - gutter) / 2;
        let x0 = if self.col == 0 {
            page.x0
        } else {
            page.x0.saturating_add(width).saturating_add(gutter)
        };
        Rect {
            x0,
            y0: page.y0,
            x1: x0.saturating_add(width),
            y1: page.y1,
        }
    }

    pub(crate) fn finish(self) -> (Vec<PlacedBlock>, u32) {
        (self.placed, self.page)
    }

    fn next_column(&mut self) {
        if self.two_col && self.col == 0 {
            self.col = 1;
            self.cursor_y = if self.page == 1 {
                self.page1_top_y
            } else {
                self.page_bounds.y0
            };
        } else {
            self.col = 0;
            self.page = self.page.saturating_add(1);
            self.cursor_y = self.page_bounds.y0;
        }
    }

    /// Take back the headings that introduce a block of `height` which is about to leave the
    /// column, so that they leave with it. They stay if the column would be left empty, or if they
    /// and the block do not fit a column together.
    fn take_introduction(&mut self, height: i32) -> Vec<(PlacedBlock, Span, i32)> {
        let here = BoxRect::from(self.column());
        let in_column = |b: &&PlacedBlock| b.page == self.page && b.rect.x0 == here.x0;
        let kept = self
            .placed
            .iter()
            .rev()
            .take_while(|b| in_column(b) && b.keep_with_next)
            .count()
            .min(self.introducing.len());
        let at = self.placed.len() - kept;
        let top = self.placed.get(at).map_or(self.cursor_y, |b| b.rect.y0);
        let tall = self.cursor_y.saturating_sub(top).saturating_add(height);
        let column_height = self.page_bounds.y1.saturating_sub(self.page_bounds.y0);
        if tall > column_height || !self.placed[..at].iter().any(|b| in_column(&b)) {
            return Vec::new();
        }
        let room = self.introducing.split_off(self.introducing.len() - kept);
        self.placed
            .split_off(at)
            .into_iter()
            .zip(room)
            .map(|(block, (span, after))| (block, span, after))
            .collect()
    }

    /// Put taken blocks at the cursor, keeping the room between them.
    fn put_again(&mut self, carried: Vec<(PlacedBlock, Span, i32)>, diags: &mut Vec<Diagnostic>) {
        let Some(top) = carried.first().map(|(b, ..)| b.rect.y0) else {
            return;
        };
        let column = self.column();
        let start = self.cursor_y;
        for (mut block, span, space_after) in carried {
            let height = block.rect.y1.saturating_sub(block.rect.y0);
            let y0 = start.saturating_add(block.rect.y0.saturating_sub(top));
            let rect = Rect {
                x0: column.x0,
                y0,
                x1: column.x1,
                y1: y0.saturating_add(height),
            };
            if !self.two_col {
                validate_placed_rect(&self.placed, self.page, rect, span, column, diags);
            }
            block.page = self.page;
            block.rect = BoxRect::from(rect);
            self.cursor_y = rect.y1.saturating_add(space_after);
            self.introducing.push((span, space_after));
            self.placed.push(block);
        }
    }

    fn top_gap(&self, block: &MeasuredBlock) -> i32 {
        if self.cursor_y > self.page_bounds.y0 {
            block.space_before
        } else {
            0
        }
    }

    pub(crate) fn place(
        &mut self,
        mut block: MeasuredBlock,
        span: Span,
        has_next: bool,
        kit: &KitSpec,
        diags: &mut Vec<Diagnostic>,
    ) {
        let lookahead = if block.keep_with_next && has_next {
            pt_to_sub(48)
        } else {
            0
        };
        let leading = kit.scale.body_leading_sub;
        let mut continues = false;
        loop {
            let room = self
                .page_bounds
                .y1
                .saturating_sub(self.cursor_y)
                .saturating_sub(self.top_gap(&block));
            if block.height.saturating_add(lookahead) <= room {
                break;
            }
            if let Some((head, tail)) = split_paragraph(&block, room, leading) {
                self.put(head, span, continues, diags);
                block = tail;
                continues = true;
            } else if self.cursor_y <= self.page_bounds.y0 {
                break;
            } else if !continues {
                let carried = self.take_introduction(block.height);
                self.next_column();
                self.put_again(carried, diags);
                continue;
            }
            self.next_column();
        }
        self.put(block, span, continues, diags);
    }

    fn put(
        &mut self,
        mut block: MeasuredBlock,
        span: Span,
        continues: bool,
        diags: &mut Vec<Diagnostic>,
    ) {
        self.cursor_y = self.cursor_y.saturating_add(self.top_gap(&block));
        let column = self.column();
        let rect = Rect {
            x0: column.x0,
            y0: self.cursor_y,
            x1: column.x1,
            y1: self.cursor_y.saturating_add(block.height),
        };
        if !self.two_col {
            validate_placed_rect(&self.placed, self.page, rect, span, column, diags);
        }
        anchor_figures(&mut block.kind, rect);
        if block.keep_with_next {
            self.introducing.push((span, block.space_after));
        } else {
            self.introducing.clear();
        }
        self.placed.push(PlacedBlock {
            page: self.page,
            rect: BoxRect::from(rect),
            keep_with_next: block.keep_with_next,
            continues,
            kind: block.kind,
        });
        self.cursor_y = rect.y1.saturating_add(block.space_after);
    }
}

/// Lines of a paragraph of `total` to leave at the end of a column with room for `fit`, if the rule
/// allows any split.
fn split_point(fit: u32, total: u32) -> Option<u32> {
    (1..=fit.min(total.saturating_sub(1)))
        .rev()
        .find(|&first| widow_orphan_ok(first, total - first, ORPHAN_MIN, WIDOW_MIN))
}

/// Cut a paragraph that does not fit `room` into the lines that stay and the lines that follow.
fn split_paragraph(
    block: &MeasuredBlock,
    room: i32,
    leading: i32,
) -> Option<(MeasuredBlock, MeasuredBlock)> {
    let PlacedKind::Paragraph { lines } = &block.kind else {
        return None;
    };
    let fit = u32::try_from(room / leading.max(1)).unwrap_or(0);
    let first = split_point(fit, u32::try_from(lines.len()).unwrap_or(u32::MAX))? as usize;
    let first_baseline = lines.first().map_or(0, |l| l.y_baseline_sub);
    let part = |mut lines: Vec<PlacedLine>, space_after| {
        let base = lines.first().map_or(0, |l| l.y_baseline_sub) - first_baseline;
        for line in &mut lines {
            line.y_baseline_sub -= base;
        }
        MeasuredBlock {
            space_before: 0,
            space_after,
            keep_with_next: false,
            height: (lines.len() as i32).saturating_mul(leading),
            kind: PlacedKind::Paragraph { lines },
        }
    };
    Some((
        part(lines[..first].to_vec(), 0),
        part(lines[first..].to_vec(), block.space_after),
    ))
}

/// Move the image rectangles of a figure or grid to where its block was placed.
fn anchor_figures(kind: &mut PlacedKind, rect: Rect) {
    if let PlacedKind::Figure { img_rect, .. } = kind {
        let height = img_rect.y1 - img_rect.y0;
        img_rect.y0 = rect.y0;
        img_rect.y1 = rect.y0.saturating_add(height);
    } else if let PlacedKind::FigureGrid { items, .. } = kind {
        for item in items {
            item.img_rect.y0 = rect.y0.saturating_add(item.img_rect.y0);
            item.img_rect.y1 = rect.y0.saturating_add(item.img_rect.y1);
        }
    }
}

fn validate_placed_rect(
    placed: &[PlacedBlock],
    page: u32,
    rect: Rect,
    span: frisket_model::span::Span,
    bounds: Rect,
    diags: &mut Vec<Diagnostic>,
) {
    if !rect_in_bounds(rect, bounds) {
        diags.push(Diagnostic {
            code: "L001".to_owned(),
            severity: Severity::Error,
            message: format!("block exceeds printable page bounds on page {page}"),
            span: Some(span),
            fixes: Vec::new(),
        });
    }
    let Some(prev) = placed.last() else {
        return;
    };
    if prev.page == page && !vertical_gap_ok(prev.rect.into(), rect, 0) {
        diags.push(Diagnostic {
            code: "L002".to_owned(),
            severity: Severity::Error,
            message: format!("vertical block overlap detected on page {page}"),
            span: Some(span),
            fixes: Vec::new(),
        });
    }
    if !pagination_keep_next_ok(prev.keep_with_next, prev.page, page) {
        diags.push(Diagnostic {
            code: "L004".to_owned(),
            severity: Severity::Error,
            message: format!("heading stranded at bottom of page {}", prev.page),
            span: Some(span),
            fixes: Vec::new(),
        });
    }
}
