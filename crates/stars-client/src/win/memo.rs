//! A field of several lines: the multi-line edit control of Windows, which takes every key as its own,
//! Enter and Escape included.

use std::ops::Range;

use super::look::{ACTIVE, BAR, FACE, TEXT};
use super::scroll::Scroll;
use crate::gfx::{Canvas, Color, Font, Point, Rect};
use crate::input::{Button, Event, Input, Key};

const FONT: Font = Font::Dialog;
/// Windows writes three pixels in from the frame of a field of several lines, one more than in a
/// field of one line.
const INSET: i32 = 3;
/// How far one step of the sideways bar goes, where the lines run on.
const STEP: i32 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Held {
    Text,
    Down,
    Across,
}

/// One line as shown: which letters, and whether it ends at a line break of the text itself
/// rather than at the field's edge.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Line {
    range: Range<usize>,
    hard: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Memo {
    text: Vec<char>,
    /// Where the next letter goes, and where what is selected ends.
    cursor: usize,
    anchor: usize,
    /// Whether the lines break at the field's edge; else they run on and the field scrolls sideways.
    wrap: bool,
    /// Whether it has a bar at the right, and one along the foot.
    bars: (bool, bool),
    /// How far down it is, in lines, and how far across, in pixels.
    down: Scroll,
    across: Scroll,
    lines: Vec<Line>,
    /// What is inside its frame.
    inside: Rect,
    /// Whether the lines are broken for the text and the width as they are.
    settled: bool,
    pub limit: usize,
    held: Option<Held>,
}

impl Memo {
    #[must_use]
    pub fn new(wrap: bool, bars: (bool, bool), inside: Rect) -> Self {
        let mut down = Scroll::default();
        down.ready = true;
        let mut across = Scroll::default();
        across.ready = true;
        across.line = STEP;
        let mut memo = Self {
            text: Vec::new(),
            cursor: 0,
            anchor: 0,
            wrap,
            bars,
            down,
            across,
            lines: Vec::new(),
            inside,
            settled: false,
            limit: usize::MAX,
            held: None,
        };
        memo.settle(inside);
        memo
    }

    #[must_use]
    pub fn text(&self) -> String {
        self.text.iter().collect()
    }

    pub fn set_text(&mut self, text: &str) {
        self.text = text.chars().filter(|c| *c != '\r').collect();
        self.cursor = 0;
        self.anchor = 0;
        self.settle_again();
    }

    /// Where the caret goes, selecting nothing.
    pub fn put_caret(&mut self, at: usize) {
        self.cursor = at.min(self.text.len());
        self.anchor = self.cursor;
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    fn range(&self) -> Range<usize> {
        self.cursor.min(self.anchor)..self.cursor.max(self.anchor)
    }

    /// What is selected, with Windows' line ends.
    #[must_use]
    pub fn selected(&self) -> String {
        let text: String = self.text[self.range()].iter().collect();
        text.replace('\n', "\r\n")
    }

    #[must_use]
    pub fn has_selection(&self) -> bool {
        !self.range().is_empty()
    }

    fn text_area(&self) -> Rect {
        let (down, across) = self.bars;
        let inside = self.inside;
        Rect::new(
            inside.left,
            inside.top,
            inside.right - if down { BAR } else { 0 },
            inside.bottom - if across { BAR } else { 0 },
        )
    }

    fn bar_down(&self) -> Option<Rect> {
        let (text, inside) = (self.text_area(), self.inside);
        self.bars
            .0
            .then(|| Rect::new(text.right, inside.top, inside.right, text.bottom))
    }

    fn bar_across(&self) -> Option<Rect> {
        let (text, inside) = (self.text_area(), self.inside);
        self.bars
            .1
            .then(|| Rect::new(inside.left, text.bottom, text.right, inside.bottom))
    }

    fn settle_again(&mut self) {
        self.settled = false;
        self.settle(self.inside);
    }

    /// Breaks the lines anew for the frame it is inside, when that or the text changed.
    pub fn settle(&mut self, inside: Rect) {
        if self.settled && self.inside == inside {
            return;
        }
        self.inside = inside;
        self.settled = true;
        let text = self.text_area();
        let room = text.width() - 2 * INSET;
        self.lines = if self.wrap {
            self.wrapped(room)
        } else {
            self.unwrapped()
        };
        let widest = self
            .lines
            .iter()
            .map(|line| self.width_of(line.range.clone()))
            .max()
            .unwrap_or(0);
        self.down.total = i32::try_from(self.lines.len()).unwrap_or(i32::MAX);
        self.down.shown = (text.height() / FONT.height()).max(1);
        self.down.go(self.down.at);
        self.across.total = widest + 2 * INSET;
        self.across.shown = text.width();
        self.across.go(self.across.at);
    }

    fn unwrapped(&self) -> Vec<Line> {
        let mut lines = Vec::new();
        let mut start = 0;
        for (at, letter) in self.text.iter().enumerate() {
            if *letter == '\n' {
                lines.push(Line {
                    range: start..at,
                    hard: true,
                });
                start = at + 1;
            }
        }
        lines.push(Line {
            range: start..self.text.len(),
            hard: true,
        });
        lines
    }

    /// Lines no wider than `room`, broken after a space where they can be, and anywhere in a word
    /// that is wider by itself.
    fn wrapped(&self, room: i32) -> Vec<Line> {
        let mut lines = Vec::new();
        let mut start = 0;
        let mut width = 0;
        let mut last_space = None;
        let mut at = 0;
        while at < self.text.len() {
            let letter = self.text[at];
            if letter == '\n' {
                lines.push(Line {
                    range: start..at,
                    hard: true,
                });
                start = at + 1;
                width = 0;
                last_space = None;
                at += 1;
                continue;
            }
            let letter_width = FONT.letter_width(letter);
            if width + letter_width > room && at > start && letter != ' ' {
                let end = last_space.map_or(at, |space| space + 1);
                lines.push(Line {
                    range: start..end,
                    hard: false,
                });
                start = end;
                width = self.width_of(start..at);
                last_space = None;
            }
            if letter == ' ' {
                last_space = Some(at);
            }
            width += letter_width;
            at += 1;
        }
        lines.push(Line {
            range: start..self.text.len(),
            hard: true,
        });
        lines
    }

    fn width_of(&self, range: Range<usize>) -> i32 {
        self.text[range].iter().map(|c| FONT.letter_width(*c)).sum()
    }

    /// The line a place in the text shows on: at the edge of a line that broke for want of room,
    /// the next one.
    fn line_of(&self, at: usize) -> usize {
        let found = self
            .lines
            .iter()
            .position(|line| at < line.range.end || (line.hard && at == line.range.end));
        found.unwrap_or(self.lines.len().saturating_sub(1))
    }

    fn point_of(&self, at: usize) -> Point {
        let line = self.line_of(at);
        let start = self.lines.get(line).map_or(0, |l| l.range.start);
        let x = self.width_of(start..at.max(start));
        Point::new(x, i32::try_from(line).unwrap_or(0) * FONT.height())
    }

    fn at_point(&self, point: Point) -> usize {
        let last = self.lines.len().saturating_sub(1);
        let line = usize::try_from(point.y.div_euclid(FONT.height())).unwrap_or(0);
        let Some(line) = self.lines.get(line.min(last)) else {
            return 0;
        };
        let mut end = 0;
        let letters = self.text[line.range.clone()].iter().map(|letter| {
            let width = FONT.letter_width(*letter);
            end += width;
            end - width / 2
        });
        let within = letters.take_while(|middle| *middle <= point.x).count();
        // Past a line's end that is a break of the text itself a place stays before the break.
        let end = if line.hard {
            line.range.end
        } else {
            line.range.end.saturating_sub(1).max(line.range.start)
        };
        (line.range.start + within).min(end)
    }

    fn origin(&self) -> Point {
        let text = self.text_area();
        Point::new(
            text.left + INSET - self.across.at,
            text.top + INSET - self.down.at * FONT.height(),
        )
    }

    pub fn reveal(&mut self, inside: Rect) {
        self.settle(inside);
        let text = self.text_area();
        let at = self.point_of(self.cursor);
        let line = at.y / FONT.height();
        if line < self.down.at {
            self.down.go(line);
        } else if line >= self.down.at + self.down.shown {
            self.down.go(line - self.down.shown + 1);
        }
        let room = text.width() - 2 * INSET;
        if at.x < self.across.at {
            self.across.go(at.x);
        } else if at.x > self.across.at + room {
            self.across.go(at.x - room);
        }
    }

    fn remove_selected(&mut self) -> bool {
        let range = self.range();
        let some = !range.is_empty();
        self.cursor = range.start;
        self.anchor = range.start;
        self.text.drain(range);
        self.settle_again();
        some
    }

    pub fn write(&mut self, letter: char) -> bool {
        let removed = self.remove_selected();
        if self.text.len() >= self.limit {
            return removed;
        }
        self.text.insert(self.cursor, letter);
        self.cursor += 1;
        self.anchor = self.cursor;
        self.settle_again();
        true
    }

    pub fn key(&mut self, key: Key, input: &Input, inside: Rect) -> bool {
        self.settle(inside);
        let last = self.text.len();
        let page = (self.down.shown - 1).max(1);
        let by_lines = |memo: &Self, lines: i32| {
            let at = memo.point_of(memo.cursor);
            memo.at_point(Point::new(at.x, at.y + lines * FONT.height()))
        };
        let changed = match key {
            Key::Backspace | Key::Delete if !self.range().is_empty() => {
                return self.remove_selected();
            }
            Key::Backspace if self.cursor > 0 => {
                self.cursor -= 1;
                self.text.remove(self.cursor);
                true
            }
            Key::Delete if self.cursor < last => {
                self.text.remove(self.cursor);
                true
            }
            Key::Enter => return self.write('\n'),
            Key::Left => {
                self.cursor = self.cursor.saturating_sub(1);
                false
            }
            Key::Right => {
                self.cursor = (self.cursor + 1).min(last);
                false
            }
            Key::Up => {
                self.cursor = by_lines(self, -1);
                false
            }
            Key::Down => {
                self.cursor = by_lines(self, 1);
                false
            }
            Key::PageUp => {
                self.cursor = by_lines(self, -page);
                false
            }
            Key::PageDown => {
                self.cursor = by_lines(self, page);
                false
            }
            Key::Home if input.mods.ctrl => {
                self.cursor = 0;
                false
            }
            Key::End if input.mods.ctrl => {
                self.cursor = last;
                false
            }
            Key::Home => {
                self.cursor = self.lines[self.line_of(self.cursor)].range.start;
                false
            }
            Key::End => {
                let line = &self.lines[self.line_of(self.cursor)];
                self.cursor = if line.hard {
                    line.range.end
                } else {
                    line.range.end.saturating_sub(1).max(line.range.start)
                };
                false
            }
            _ => return false,
        };
        if changed {
            self.settle_again();
            self.anchor = self.cursor;
        } else if !input.mods.shift {
            self.anchor = self.cursor;
        }
        true
    }

    pub fn press(&mut self, input: &Input, inside: Rect) {
        self.settle(inside);
        if let Some(bar) = self.bar_down().filter(|bar| bar.contains(input.at)) {
            self.down.handle(input, bar);
            self.held = Some(Held::Down);
            return;
        }
        if let Some(bar) = self.bar_across().filter(|bar| bar.contains(input.at)) {
            self.across.handle(input, bar);
            self.held = Some(Held::Across);
            return;
        }
        if !self.text_area().contains(input.at) {
            return;
        }
        let origin = self.origin();
        let at = self.at_point(Point::new(input.at.x - origin.x, input.at.y - origin.y));
        self.cursor = at;
        if input.event == Event::Double(Button::Left) {
            let word = |c: &char| !c.is_whitespace();
            let before = self.text[..at].iter().rev().take_while(|c| word(c)).count();
            let after = self.text[at..].iter().take_while(|c| word(c)).count();
            self.anchor = at - before;
            self.cursor = at + after;
        } else if !input.mods.shift {
            self.anchor = at;
        }
        self.held = Some(Held::Text);
    }

    /// Whatever happens while the mouse is held down on it, and the wheel over it.
    pub fn follow(&mut self, input: &Input, inside: Rect) {
        self.settle(inside);
        if let Event::Wheel(notches) = input.event {
            self.down.go(self.down.at - notches * 3);
            return;
        }
        match self.held {
            Some(Held::Down) => {
                if let Some(bar) = self.bar_down() {
                    self.down.handle(input, bar);
                }
            }
            Some(Held::Across) => {
                if let Some(bar) = self.bar_across() {
                    self.across.handle(input, bar);
                }
            }
            Some(Held::Text) if input.event == Event::Move => {
                let text = self.text_area();
                // Dragging past the top or the foot scrolls the text along a line at a time.
                if input.at.y < text.top {
                    self.down.go(self.down.at - 1);
                } else if input.at.y >= text.bottom {
                    self.down.go(self.down.at + 1);
                }
                let origin = self.origin();
                let y = input.at.y.clamp(text.top, text.bottom - 1) - origin.y;
                self.cursor = self.at_point(Point::new(input.at.x - origin.x, y));
            }
            Some(Held::Text) | None => {}
        }
        if input.released() {
            self.held = None;
        }
    }

    #[must_use]
    pub fn is_held(&self) -> bool {
        self.held.is_some()
    }

    /// Draws it inside its frame, the text's corner two pixels in; what is selected on a light ground
    /// as far as the letters go, and the caret when the field has the keyboard.
    pub fn draw(&self, canvas: &mut Canvas, focused: bool, color: Color) {
        let (inside, text) = (self.inside, self.text_area());
        let origin = self.origin();
        let height = FONT.height();
        let selected = self.range();
        canvas.clipped(text, |canvas| {
            let first = usize::try_from(self.down.at).unwrap_or(0);
            let shown = usize::try_from(self.down.shown + 1).unwrap_or(0);
            for (i, line) in self.lines.iter().enumerate().skip(first).take(shown) {
                let y = origin.y + i32::try_from(i).unwrap_or(0) * height;
                let x = |at: usize| origin.x + self.width_of(line.range.start..at);
                let (from, to) = (
                    selected.start.max(line.range.start),
                    selected.end.min(line.range.end),
                );
                if focused && from < to {
                    canvas.fill(Rect::new(x(from), y, x(to), y + height + 1), ACTIVE);
                }
                let words: String = self.text[line.range.clone()].iter().collect();
                canvas.text(origin.x, y, &words, FONT, color);
            }
            if focused {
                let at = self.point_of(self.cursor);
                let caret = Rect::at(origin.x + at.x, origin.y + at.y, 1, height);
                canvas.caret(caret, TEXT);
            }
        });
        if let Some(bar) = self.bar_down() {
            self.down.draw(canvas, bar);
        }
        if let Some(bar) = self.bar_across() {
            self.across.draw(canvas, bar);
        }
        if self.bars == (true, true) {
            let corner = Rect::new(text.right, text.bottom, inside.right, inside.bottom);
            canvas.fill(corner, FACE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::Mods;

    fn memo(text: &str, wrap: bool) -> Memo {
        let mut memo = Memo::new(wrap, (true, !wrap), Rect::at(0, 0, 200, 100));
        memo.set_text(text);
        memo
    }

    fn key(memo: &mut Memo, key: Key, shift: bool) {
        let input = Input {
            event: Event::Key(key),
            at: Point::default(),
            screen: Point::default(),
            mods: Mods {
                shift,
                ..Mods::default()
            },
            now: 0.0,
        };
        memo.key(key, &input, Rect::at(0, 0, 200, 100));
    }

    #[test]
    fn lines_break_after_a_space_and_at_a_break_of_the_text() {
        let mut memo = memo("one two three\nfour", true);
        memo.settle(Rect::at(0, 0, 60 + BAR + 2 + 2 * INSET, 100));
        let lines: Vec<(String, bool)> = memo
            .lines
            .iter()
            .map(|l| (memo.text[l.range.clone()].iter().collect(), l.hard))
            .collect();
        assert_eq!(lines[0], ("one two ".to_string(), false));
        assert_eq!(lines[1], ("three".to_string(), true));
        assert_eq!(lines[2], ("four".to_string(), true));
    }

    #[test]
    fn lines_run_on_without_wrapping_and_the_field_knows_how_wide() {
        let mut memo = memo("a rather long line that runs on\nb", false);
        memo.settle(Rect::at(0, 0, 60, 100));
        assert_eq!(memo.lines.len(), 2);
        assert!(memo.across.total > 60);
    }

    #[test]
    fn shift_and_the_end_key_select_to_the_end_of_the_line_and_enter_breaks_it() {
        let mut memo = memo("first\nsecond", true);
        key(&mut memo, Key::End, true);
        assert_eq!(memo.selected(), "first");
        key(&mut memo, Key::Down, false);
        assert_eq!(memo.line_of(memo.cursor), 1);
        key(&mut memo, Key::Home, false);
        key(&mut memo, Key::Enter, false);
        assert_eq!(memo.text(), "first\n\nsecond");
    }

    #[test]
    fn what_is_selected_has_windows_line_ends() {
        let mut memo = memo("one\ntwo", true);
        key(&mut memo, Key::End, true);
        key(&mut memo, Key::Down, true);
        assert_eq!(memo.selected(), "one\r\ntwo");
    }
}
