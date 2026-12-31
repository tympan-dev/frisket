//! Knuth-Plass optimal paragraph line-breaking over integer sub-units (`1 pt = 1,280`).

use frisket_kernel::pt_to_sub;
use frisket_kernel::typeset::line_fits_measure;
use frisket_model::layout::{KitSpec, PlacedLine, PlacedRun, RunStyle};

use crate::measure::{FaceKind, Measurer};

/// A styled token (word) input to Knuth-Plass breaking.
#[derive(Clone, Debug)]
pub struct StyledWord {
    pub text: String,
    pub style: RunStyle,
    pub role: Option<String>,
    pub width_sub: i32,
    /// Advance of the space that follows, in the face that space is drawn in.
    pub space_sub: i32,
    pub space_after: bool,
}

/// Which families a run is drawn in: prose uses the body family, table cells the heading family.
/// Lines must be measured in the faces the exporters draw, so this is the measuring side of that rule.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Family {
    Prose,
    Table,
}

impl Family {
    fn regular(self) -> FaceKind {
        match self {
            Self::Prose => FaceKind::Regular,
            Self::Table => FaceKind::HeadingRegular,
        }
    }

    /// The face a run of `style` is drawn in.
    fn face(self, style: RunStyle) -> FaceKind {
        match style {
            RunStyle::Regular | RunStyle::Link => self.regular(),
            RunStyle::Bold if self == Self::Table => FaceKind::HeadingBold,
            RunStyle::Bold => FaceKind::Bold,
            RunStyle::Italic => FaceKind::Italic,
            RunStyle::Code | RunStyle::Math => FaceKind::Mono,
            RunStyle::Badge => FaceKind::HeadingBold,
        }
    }
}

/// What the measurer needs to know about the place a run is set in.
#[derive(Clone, Copy)]
pub struct Setting<'a> {
    pub size_sub: i32,
    pub family: Family,
    pub kit: &'a KitSpec,
    pub measurer: &'a Measurer<'a>,
}

/// Break styled runs into optimal lines minimizing squared raggedness + short-widow penalties.
#[must_use]
pub fn break_paragraph(
    runs: &[PlacedRun],
    measure_sub: i32,
    set: Setting<'_>,
) -> (Vec<PlacedLine>, bool) {
    let words = tokenize_runs(runs, set);
    if words.is_empty() {
        return (Vec::new(), true);
    }
    let breaks = solve_dp(&words, measure_sub);
    emit_lines(&words, &breaks, measure_sub)
}

/// The width of the runs set on one line, and the width of their widest word.
#[must_use]
pub fn content_widths(runs: &[PlacedRun], set: Setting<'_>) -> (i32, i32) {
    let words = tokenize_runs(runs, set);
    let widest = words.iter().map(|w| w.width_sub).max().unwrap_or(0);
    (span_width(&words, 0, words.len()), widest)
}

fn span_width(words: &[StyledWord], i: usize, j: usize) -> i32 {
    let mut w: i32 = 0;
    for (k, word) in words.iter().enumerate().take(j).skip(i) {
        w = w.saturating_add(word.width_sub);
        if k + 1 < j && word.space_after {
            w = w.saturating_add(word.space_sub);
        }
    }
    w
}

fn solve_dp(words: &[StyledWord], measure_sub: i32) -> Vec<(usize, usize)> {
    const INF: i128 = i128::MAX / 4;
    let n = words.len();
    let mut dp = vec![INF; n + 1];
    let mut prev = vec![0usize; n + 1];
    dp[0] = 0;

    for j in 1..=n {
        let is_last = j == n;
        for i in (0..j).rev() {
            let w = span_width(words, i, j);
            if w > measure_sub && j > i + 1 {
                break;
            }
            if dp[i] == INF {
                continue;
            }
            let cand = dp[i].saturating_add(line_badness(w, measure_sub, i, j, is_last));
            if cand < dp[j] {
                dp[j] = cand;
                prev[j] = i;
            }
        }
    }

    let mut breaks = Vec::new();
    let mut cur = n;
    while cur > 0 {
        let start = prev[cur];
        breaks.push((start, cur));
        cur = start;
    }
    breaks.reverse();
    breaks
}

fn line_badness(w: i32, measure_sub: i32, i: usize, j: usize, is_last: bool) -> i128 {
    if w > measure_sub {
        let over = i128::from(w - measure_sub);
        return 10_000_000_000_000_000_000_i128 + over * over;
    }
    if is_last {
        if i > 0 && j == i + 1 && w < measure_sub / 5 {
            let deficit = i128::from(measure_sub / 4 - w);
            return deficit * deficit;
        }
        return 0;
    }
    let slack = i128::from(measure_sub - w);
    slack * slack
}

fn emit_lines(
    words: &[StyledWord],
    breaks: &[(usize, usize)],
    measure_sub: i32,
) -> (Vec<PlacedLine>, bool) {
    let mut all_fit = true;
    let mut lines = Vec::with_capacity(breaks.len());
    for &(start, end) in breaks {
        let w = span_width(words, start, end);
        if !line_fits_measure(w, measure_sub) {
            all_fit = false;
        }
        lines.push(build_line(words, start, end, w));
    }
    (lines, all_fit)
}

fn build_line(words: &[StyledWord], start: usize, end: usize, width_sub: i32) -> PlacedLine {
    let mut line_text = String::new();
    let mut line_runs: Vec<PlacedRun> = Vec::new();
    for (k, word) in words.iter().enumerate().take(end).skip(start) {
        let needs_sp = k + 1 < end && word.space_after;
        line_text.push_str(&word.text);
        if needs_sp {
            line_text.push(' ');
        }
        push_word_run(&mut line_runs, word, needs_sp);
    }
    PlacedLine {
        text: line_text,
        runs: line_runs,
        width_sub,
        y_baseline_sub: 0,
    }
}

fn push_word_run(runs: &mut Vec<PlacedRun>, word: &StyledWord, needs_sp: bool) {
    let is_pill = matches!(word.style, RunStyle::Badge | RunStyle::Code);
    if is_pill {
        runs.push(PlacedRun {
            text: word.text.clone(),
            style: word.style,
            role: word.role.clone(),
            width_sub: word.width_sub,
        });
        if needs_sp {
            runs.push(PlacedRun {
                text: " ".to_owned(),
                style: RunStyle::Regular,
                role: None,
                width_sub: word.space_sub,
            });
        }
        return;
    }

    let piece = if needs_sp {
        format!("{} ", word.text)
    } else {
        word.text.clone()
    };
    let piece_w = if needs_sp {
        word.width_sub.saturating_add(word.space_sub)
    } else {
        word.width_sub
    };
    if let Some(last) = runs.last_mut()
        && last.style == word.style
        && last.role == word.role
    {
        last.text.push_str(&piece);
        last.width_sub = last.width_sub.saturating_add(piece_w);
    } else {
        runs.push(PlacedRun {
            text: piece,
            style: word.style,
            role: word.role.clone(),
            width_sub: piece_w,
        });
    }
}

fn tokenize_runs(runs: &[PlacedRun], set: Setting<'_>) -> Vec<StyledWord> {
    let mut words = Vec::new();
    for run in runs {
        tokenize_single_run(run, set, &mut words);
    }
    if let Some(last) = words.last_mut() {
        last.space_after = false;
    }
    words
}

/// A code chip or badge is one unbreakable word; the space after it is drawn as ordinary text.
fn pill_word(run: &PlacedRun, set: Setting<'_>) -> StyledWord {
    let scale = &set.kit.scale;
    let (size, pad) = if run.style == RunStyle::Code {
        (scale.mono_size_sub, pt_to_sub(6))
    } else {
        (scale.caption_size_sub, pt_to_sub(11))
    };
    let face = set.family.face(run.style);
    StyledWord {
        text: run.text.clone(),
        style: run.style,
        role: run.role.clone(),
        width_sub: set
            .measurer
            .width_sub(&run.text, face, size)
            .saturating_add(pad),
        space_sub: set
            .measurer
            .width_sub(" ", set.family.regular(), set.size_sub),
        space_after: false,
    }
}

fn tokenize_single_run(run: &PlacedRun, set: Setting<'_>, words: &mut Vec<StyledWord>) {
    if matches!(run.style, RunStyle::Badge | RunStyle::Code) {
        words.push(pill_word(run, set));
        return;
    }
    let face = set.family.face(run.style);
    let space_sub = set.measurer.width_sub(" ", face, set.size_sub);
    let pieces: Vec<&str> = run.text.split(' ').collect();
    for (idx, piece) in pieces.iter().enumerate() {
        if piece.is_empty() {
            if let Some(prev) = words.last_mut() {
                prev.space_after = true;
            }
            continue;
        }
        words.push(StyledWord {
            text: (*piece).to_owned(),
            style: run.style,
            role: run.role.clone(),
            width_sub: set.measurer.width_sub(piece, face, set.size_sub),
            space_sub,
            space_after: idx + 1 < pieces.len(),
        });
    }
}
