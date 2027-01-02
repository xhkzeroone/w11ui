//! Minimap (VS Code style): the whole text drawn small beside the scroll bar, a line 2 px high
//! and a character 1 px wide, in the colors the app gives (syntax), with blocks behind
//! (search hits, marks). The part in view is a shaded slider: a click elsewhere brings that
//! part into the middle of the view, dragging the slider scrolls. When the text is taller than
//! the minimap, the minimap scrolls along with the view.
//!
//! The app says what to draw through [`Lines`] (only the lines on screen are asked for, so a
//! text of millions of lines costs the same as a short one), gives the lines in view
//! ([`View`]), and scrolls to the line [`show`] returns. Design: `docs/design/components/Minimap`.

use std::ops::Range;

use egui::{Color32, Rect, Sense, Ui, pos2, vec2};

/// Width of the minimap (so also the most columns drawn).
pub const WIDTH: f32 = 110.0;
/// Room kept right of it for the floating scroll bar.
pub const RIGHT: f32 = 14.0;
/// Height of a line.
pub const LH: f32 = 2.0;
const TAB: usize = 4;

/// The text, as the minimap needs it.
pub trait Lines {
    fn total(&self) -> usize;
    /// Text of line `i` (no line end); `None` when it is not at hand (left blank).
    fn line(&self, i: usize) -> Option<&str>;
    /// Colored runs of line `i` (byte ranges of `text`, in order); the rest is the text color.
    fn colors(&self, _i: usize, _text: &str, _out: &mut Vec<(Range<usize>, Color32)>) {}
    /// Blocks behind line `i` (byte ranges of `text`): marks, search hits.
    fn blocks(&self, _i: usize, _text: &str, _out: &mut Vec<(Range<usize>, Color32)>) {}
}

/// Lines in view: the first (with its fraction) and how many.
#[derive(Clone, Copy, Debug)]
pub struct View {
    pub first: f32,
    pub count: f32,
}

/// Where the slider was taken by the pointer (kept between frames by the app).
#[derive(Clone, Copy, Default, Debug)]
pub struct Drag {
    grab: Option<f32>,
}

/// The lines `show` may ask for, for a minimap `h` high: to prepare them in advance.
pub fn lines_needed(h: f32, view: &View, total: usize) -> Range<usize> {
    let span = (h / LH).ceil() as usize + 2;
    let first = view.first.max(0.0) as usize;
    first.saturating_sub(span).min(total)..(first + view.count.ceil() as usize + span).min(total)
}

/// Rect of the minimap at the right of a text area (left of the scroll bar).
pub fn rect_in(area: Rect) -> Rect {
    Rect::from_min_max(
        pos2(area.max.x - RIGHT - WIDTH, area.min.y),
        pos2(area.max.x - RIGHT, area.max.y),
    )
}

/// Room a text area keeps at its right for the minimap and the scroll bar.
pub const RESERVE: f32 = WIDTH + RIGHT + 8.0;

/// Draw the minimap in `rect`. Returns the first line to scroll to, when clicked or dragged.
pub fn show(
    ui: &mut Ui,
    rect: Rect,
    src: &dyn Lines,
    view: &View,
    drag: &mut Drag,
    text_color: Color32,
    bg: Color32,
) -> Option<f32> {
    let total_n = src.total();
    let total = total_n.max(1) as f32;
    let h = rect.height();
    let fits = total * LH <= h;
    let vis = view.count.max(1.0);
    let scroll_range = (total - vis).max(1.0);
    let frac = (view.first / scroll_range).clamp(0.0, 1.0);
    let map_top = if fits { 0.0 } else { frac * (total - h / LH) };
    let slider_h = (vis * LH).max(6.0).min(h);
    let slider_y = if fits {
        rect.min.y + view.first * LH
    } else {
        rect.min.y + frac * (h - slider_h)
    };

    let resp = ui.interact(rect, ui.scope_id().with("w11ui_minimap"), Sense::click_and_drag());
    let p = ui.painter().with_clip_rect(rect);
    p.rect_filled(rect, 0.0, bg);

    let first = map_top.floor() as usize;
    let n = (h / LH).ceil() as usize + 1;
    let cols = WIDTH as usize;
    let mut runs = vec![];
    let mut blocks = vec![];
    for line in first..(first + n).min(total_n) {
        let y = rect.min.y + (line as f32 - map_top) * LH;
        let Some(t) = src.line(line) else { continue };
        runs.clear();
        blocks.clear();
        src.colors(line, t, &mut runs);
        src.blocks(line, t, &mut blocks);
        draw_line(&p, rect.min.x, y, t, &runs, &blocks, text_color, cols);
    }

    // the part in view
    let hovered = resp.hovered() || resp.dragged();
    let shade = if ui.visuals().dark_mode {
        Color32::from_white_alpha(if hovered { 34 } else { 18 })
    } else {
        Color32::from_black_alpha(if hovered { 30 } else { 16 })
    };
    let slider = Rect::from_min_size(pos2(rect.min.x, slider_y), vec2(rect.width(), slider_h));
    p.rect_filled(slider, 0.0, shade);

    let mut go = None;
    if let Some(pp) = resp.interact_pointer_pos() {
        if resp.drag_started() || resp.clicked() || (resp.is_pointer_button_down_on() && drag.grab.is_none()) {
            // on the slider: drag it from where it was taken; elsewhere: that line to the
            // middle of the view, then drag from there
            drag.grab = Some(if slider.contains(pp) { pp.y - slider.min.y } else { slider_h / 2.0 });
        }
        if let Some(g) = drag.grab {
            let top = pp.y - g - rect.min.y;
            let line = if fits {
                top / LH
            } else {
                (top / (h - slider_h).max(1.0)).clamp(0.0, 1.0) * scroll_range
            };
            go = Some(line.clamp(0.0, scroll_range));
        }
    }
    if !resp.is_pointer_button_down_on() && !resp.dragged() {
        drag.grab = None;
    }
    go
}

#[allow(clippy::too_many_arguments)]
fn draw_line(
    p: &egui::Painter,
    x0: f32,
    y: f32,
    t: &str,
    runs: &[(Range<usize>, Color32)],
    blocks: &[(Range<usize>, Color32)],
    text_color: Color32,
    cols: usize,
) {
    for (r, c) in blocks {
        let (a, b) = (col_of(t, r.start), col_of(t, r.end));
        if a < cols {
            p.rect_filled(
                Rect::from_min_max(pos2(x0 + a as f32, y), pos2(x0 + b.min(cols) as f32, y + LH)),
                0.0,
                *c,
            );
        }
    }
    let mut ri = 0;
    let mut col = 0;
    let mut run: Option<(usize, usize, Color32)> = None;
    let flush = |run: &mut Option<(usize, usize, Color32)>| {
        if let Some((a, b, c)) = run.take() {
            p.rect_filled(
                Rect::from_min_max(pos2(x0 + a as f32, y + 0.25), pos2(x0 + b as f32, y + LH - 0.25)),
                0.0,
                c,
            );
        }
    };
    for (i, ch) in t.char_indices() {
        if col >= cols {
            break;
        }
        let w = if ch == '\t' { TAB - col % TAB } else { 1 };
        if ch.is_whitespace() {
            flush(&mut run);
            col += w;
            continue;
        }
        while ri < runs.len() && runs[ri].0.end <= i {
            ri += 1;
        }
        let c = runs
            .get(ri)
            .filter(|r| r.0.start <= i)
            .map_or(text_color, |r| r.1)
            .gamma_multiply(0.7);
        match &mut run {
            Some((_, b, rc)) if *b == col && *rc == c => *b += w,
            _ => {
                flush(&mut run);
                run = Some((col, col + w, c));
            }
        }
        col += w;
    }
    flush(&mut run);
}

/// Column of byte `b` of a line (tabs to the next multiple of 4).
fn col_of(t: &str, b: usize) -> usize {
    let mut col = 0;
    for (i, ch) in t.char_indices() {
        if i >= b {
            break;
        }
        col += if ch == '\t' { TAB - col % TAB } else { 1 };
    }
    col
}

/// Byte offset of each line of `text`.
pub fn line_starts(text: &str) -> Vec<usize> {
    std::iter::once(0)
        .chain(memchr::memchr_iter(b'\n', text.as_bytes()).map(|i| i + 1))
        .collect()
}

/// Byte offset of lines `want` of `text` (and of the line after them), found from a line
/// whose start is known (`at_line` starts at byte `at_byte`): only the text in between is walked.
pub fn line_starts_near(text: &str, at_line: usize, at_byte: usize, want: Range<usize>) -> Vec<usize> {
    let b = text.as_bytes();
    let first = if want.start >= at_line {
        let k = want.start - at_line;
        if k == 0 {
            at_byte
        } else {
            match memchr::memchr_iter(b'\n', &b[at_byte..]).nth(k - 1) {
                Some(i) => at_byte + i + 1,
                None => return vec![],
            }
        }
    } else {
        let k = at_line - want.start;
        memchr::memrchr_iter(b'\n', &b[..at_byte]).nth(k).map_or(0, |i| i + 1)
    };
    let mut out = vec![first];
    out.extend(
        memchr::memchr_iter(b'\n', &b[first..])
            .take(want.len())
            .map(|i| first + i + 1),
    );
    out
}

/// [`Lines`] of a `&str` with its line starts (some of them: from line `first`), for apps that
/// keep the text in one string. Colors and blocks come from the closures.
pub struct TextLines<'a> {
    pub text: &'a str,
    /// Byte offset of the lines from `first` on.
    pub starts: &'a [usize],
    pub first: usize,
    pub total: usize,
    pub colors: Option<&'a dyn Fn(usize, &str, &mut Vec<(Range<usize>, Color32)>)>,
    pub blocks: Option<&'a dyn Fn(usize, &str, &mut Vec<(Range<usize>, Color32)>)>,
}

impl Lines for TextLines<'_> {
    fn total(&self) -> usize {
        self.total
    }
    fn line(&self, i: usize) -> Option<&str> {
        let k = i.checked_sub(self.first)?;
        let s = *self.starts.get(k)?;
        let e = match self.starts.get(k + 1) {
            Some(&e) => e.saturating_sub(1),
            None if i + 1 == self.total => self.text.len(),
            None => return None,
        };
        self.text.get(s..e.max(s))
    }
    fn colors(&self, i: usize, t: &str, out: &mut Vec<(Range<usize>, Color32)>) {
        if let Some(f) = self.colors {
            f(i, t, out);
        }
    }
    fn blocks(&self, i: usize, t: &str, out: &mut Vec<(Range<usize>, Color32)>) {
        if let Some(f) = self.blocks {
            f(i, t, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_and_starts() {
        assert_eq!(col_of("\tab", 2), 5);
        assert_eq!(line_starts("a\nbc\n"), vec![0, 2, 5]);
        let t: String = (0..100).map(|i| format!("{i}\n")).collect();
        let all = line_starts(&t);
        for (at, want) in [(50, 10..20), (50, 60..70), (50, 50..52), (0, 0..5), (99, 95..101)] {
            let got = line_starts_near(&t, at, all[at], want.clone());
            let end = (want.end + 1).min(all.len());
            assert_eq!(got, all[want.start..end], "{at} {want:?}");
        }
        let tl = TextLines { text: &t, starts: &all[10..], first: 10, total: all.len(), colors: None, blocks: None };
        assert_eq!(tl.line(12), Some("12"));
        assert_eq!(tl.line(9), None);
        assert_eq!(tl.line(100), Some(""));
    }
}
