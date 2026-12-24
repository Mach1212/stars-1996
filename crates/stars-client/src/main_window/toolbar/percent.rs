//! The field on the bar that says how well scanners are taken to work, and the list that drops from
//! it: a combo box of Windows 3.1. The game takes the percentage from it when the list closes or
//! Enter is pressed, and gives up what is written for Escape.

use super::{field_places, Tips};
use crate::gfx::{Canvas, Font, Point, Rect, Size, SCREEN};
use crate::input::{Button, Event, Input, Key};
use crate::win::look::{arrow_button, Arrow, ACTIVE, HILITE, TEXT};
use crate::win::{Answer, Frame, Reply, Window};
use crate::world::World;

const FONT: Font = Font::Arial8Bold;
/// The list offers 100% down to 10%, and is a line higher than that.
const LINES: usize = 10;
const ROWS: i32 = 11;
/// How wide the letters may run in the field: five digits. The caret stays within that too.
const TEXT_ROOM: i32 = 30;
/// How far the letters are from the field's left edge.
const MARGIN: i32 = 3;

fn line_text(line: usize) -> Vec<char> {
    format!("{}%", 100 - 10 * line.min(LINES - 1))
        .chars()
        .collect()
}

/// What is written in the field, and the line of the list that goes with it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Field {
    text: Vec<char>,
    /// Whether the field shows `text` instead of the percentage in force: it does from the time it
    /// takes the keyboard until the percentage is taken from it or given up. Losing the keyboard
    /// to a press elsewhere leaves standing what was written.
    written: bool,
    /// Where the next letter goes, and where what is selected ends.
    cursor: usize,
    other_end: usize,
    /// The first letter that shows, of a text too long for the field.
    first: usize,
    pub focused: bool,
    /// The line of the list that is chosen. Writing leaves none.
    line: Option<usize>,
}

impl Field {
    /// Takes the keyboard, with all that is written selected.
    pub fn focus(&mut self, percent: i32) {
        if !self.written {
            self.text = format!("{percent}%").chars().collect();
            let line = usize::try_from((100 - percent) / 10).unwrap_or(0);
            self.line = Some(line.min(LINES - 1));
            self.written = true;
        }
        self.select_all();
        self.focused = true;
    }

    /// The letters that show: as many from the first one as fit whole.
    fn shown(&self) -> std::ops::Range<usize> {
        let fits = |end: &usize| self.x(*end) - self.x(self.first) <= TEXT_ROOM;
        let end = (self.first..=self.text.len()).take_while(fits).last();
        self.first..end.unwrap_or(self.first)
    }

    pub fn set_text(&mut self, text: &str) {
        self.text = text.chars().collect();
        self.first = 0;
        self.select_all();
    }

    fn select_all(&mut self) {
        (self.other_end, self.cursor) = (0, self.text.len());
        self.show_caret();
    }

    /// Loses the keyboard: what is written stays, and shows from its start.
    pub fn blur(&mut self) {
        (self.focused, self.first) = (false, 0);
    }

    /// Moves a text too long for the field by whole letters, as far as it takes to show the caret.
    fn show_caret(&mut self) {
        self.first = self.first.min(self.cursor);
        while self.x(self.cursor) - self.x(self.first) > TEXT_ROOM {
            self.first += 1;
        }
    }

    fn range(&self) -> std::ops::Range<usize> {
        self.cursor.min(self.other_end)..self.cursor.max(self.other_end)
    }

    fn x(&self, end: usize) -> i32 {
        self.text[..end].iter().map(|c| FONT.letter_width(*c)).sum()
    }

    /// The gap between letters nearest to a place, which is counted from the field's left edge.
    fn letter_at(&self, x: i32) -> usize {
        let x = x - MARGIN + self.x(self.first);
        let mut end = 0;
        let middles = self.text.iter().map(|letter| {
            let width = FONT.letter_width(*letter);
            end += width;
            end - width / 2
        });
        middles.take_while(|middle| *middle <= x).count()
    }

    /// A press in the field while it has the keyboard puts the caret there. A double one selects
    /// the word there with the spaces after it.
    pub fn press(&mut self, x: i32, double: bool) {
        self.cursor = self.letter_at(x);
        self.other_end = self.cursor;
        if double {
            let space = |letter: &char| *letter == ' ';
            let before = self.text[..self.cursor].iter().rev();
            self.other_end -= before.take_while(|letter| !space(letter)).count();
            let rest = &self.text[self.cursor..];
            let word = rest.iter().take_while(|letter| !space(letter)).count();
            let spaces = rest[word..].iter().take_while(|l| space(l)).count();
            self.cursor += word + spaces;
        }
        self.show_caret();
    }

    pub fn drag(&mut self, x: i32) {
        self.cursor = self.letter_at(x);
        self.show_caret();
    }

    pub fn write(&mut self, letter: char) {
        let range = self.range();
        self.cursor = range.start;
        self.text.drain(range);
        self.text.insert(self.cursor, letter);
        self.cursor += 1;
        self.other_end = self.cursor;
        self.line = None;
        self.show_caret();
    }

    pub fn key(&mut self, key: Key, shift: bool) {
        let last = self.text.len();
        match key {
            Key::Up | Key::Down | Key::PageUp | Key::PageDown => return self.step(key),
            Key::Backspace | Key::Delete if !self.range().is_empty() => {
                let range = self.range();
                self.cursor = range.start;
                self.text.drain(range);
            }
            Key::Backspace if self.cursor > 0 => {
                self.cursor -= 1;
                self.text.remove(self.cursor);
            }
            Key::Delete if self.cursor < last => {
                self.text.remove(self.cursor);
            }
            Key::Left => self.cursor = self.cursor.saturating_sub(1),
            Key::Right => self.cursor = (self.cursor + 1).min(last),
            Key::Home => self.cursor = 0,
            Key::End => self.cursor = last,
            _ => return,
        }
        if !shift || matches!(key, Key::Backspace | Key::Delete) {
            self.other_end = self.cursor;
        }
        if self.text.len() != last {
            self.line = None;
        }
        self.show_caret();
    }

    /// The line that begins with what is written.
    fn matching(&self) -> Option<usize> {
        (0..LINES).find(|line| line_text(*line).starts_with(&self.text))
    }

    /// Goes to another line, as the arrows and the page keys do with the list dropped or not. After
    /// something was written, an arrow only takes the line that begins with it, or the first one.
    fn step(&mut self, key: Key) {
        let line = match (self.line, key) {
            (_, Key::PageUp) => 0,
            (_, Key::PageDown) => LINES - 1,
            (None, _) => self.matching().unwrap_or(0),
            (Some(line), Key::Up) => line.saturating_sub(1),
            (Some(line), _) => (line + 1).min(LINES - 1),
        };
        self.take(line);
    }

    fn take(&mut self, line: usize) {
        self.text = line_text(line);
        (self.line, self.first) = (Some(line), 0);
        self.select_all();
    }

    /// The list drops: it shows the line that begins with what is written, which the field takes
    /// in full, or else its first line.
    fn drop_down(&mut self) {
        match self.matching() {
            Some(line) => self.take(line),
            None => self.line = Some(0),
        }
    }

    /// The percentage that is written: digits, and after them nothing or the sign.
    pub fn percent(&self) -> i32 {
        let digits = self.text.iter().take_while(|c| c.is_ascii_digit());
        let rest = self.text.iter().find(|c| !c.is_ascii_digit());
        let value = digits.fold(0i32, |value, digit| {
            let digit = digit.to_digit(10).and_then(|d| i32::try_from(d).ok());
            value.saturating_mul(10).saturating_add(digit.unwrap_or(0))
        });
        let value = if matches!(rest, None | Some('%')) {
            value
        } else {
            0
        };
        value.clamp(2, 100)
    }
}

/// Draws the field and the button beside it. `percent` is the one in force.
pub fn draw(canvas: &mut Canvas, (field, button): (Rect, Rect), state: &Field, percent: i32) {
    canvas.fill(field, HILITE);
    canvas.frame(field, TEXT);
    let (left, top) = (field.left + MARGIN, field.top + 3);
    let line = FONT.height() + 1;
    let shown = state.shown();
    let (first, last) = (shown.start, shown.end);
    let x = |letter: usize| left + state.x(letter.clamp(first, last)) - state.x(first);
    let range = state.range();
    if state.focused && !range.is_empty() {
        let selected = Rect::new(x(range.start), top, x(range.end), top + line);
        canvas.fill(selected, ACTIVE);
    }
    let text: String = if state.written {
        state.text[shown].iter().collect()
    } else {
        format!("{percent}%")
    };
    canvas.text(left, top, &text, FONT, TEXT);
    if state.focused {
        let caret = x(state.cursor).min(left + TEXT_ROOM - 1);
        canvas.fill(Rect::at(caret, top, 1, line), TEXT);
    }
    arrow_button(canvas, button, Arrow::Drop, false, false);
}

/// The list of percentages, dropped below the field. While it is open the field is its own: it
/// replies with what is written there as [`Reply::Text`], or with [`Reply::Cancel`] for Escape.
pub struct PercentList {
    field: Field,
    /// Where the bar's corner is on the screen, and the field and its button.
    bar: Point,
    places: (Rect, Rect),
    /// The tips of the bar's buttons, which go on showing while the list is dropped.
    tips: Tips,
    held: bool,
    /// Whether the pointer was on the list since the button went down: letting go closes it then.
    tracked: bool,
    /// Whether the button went down in the field instead, and selects there as the pointer moves.
    selecting: bool,
    /// The line the pointer is on, or none where it is beside them, once it said so with the
    /// button down.
    pointed: Option<Option<usize>>,
}

impl PercentList {
    /// `bar` is the bar's corner on the screen, and `held` says that the button of the mouse is
    /// down, which dropped the list.
    pub fn new(mut field: Field, bar: Point, held: bool, tips: Tips) -> Self {
        field.drop_down();
        let (place, button) = field_places();
        Self {
            field,
            bar,
            places: (place.shift(bar.x, bar.y), button.shift(bar.x, bar.y)),
            tips,
            held,
            tracked: false,
            selecting: false,
            pointed: None,
        }
    }

    fn area(&self) -> Rect {
        let field = self.places.0;
        let height = ROWS * FONT.height() + 2;
        Rect::at(field.left + 8, field.bottom - 1, field.width() + 16, height)
    }

    fn line_at(&self, at: Point) -> Option<usize> {
        let inside = self.area().grow(-1, -1);
        let line = usize::try_from((at.y - inside.top) / FONT.height()).ok()?;
        (inside.contains(at) && line < LINES).then_some(line)
    }

    fn taken(&self) -> Answer {
        Answer::Close(Reply::Text(self.field.text.iter().collect()))
    }
}

impl Window for PercentList {
    fn frame(&self) -> Frame {
        Frame::Bare
    }

    fn title(&self, _world: &World) -> String {
        String::new()
    }

    fn size(&self) -> Size {
        SCREEN
    }

    fn activates(&self) -> bool {
        false
    }

    fn draw(&mut self, canvas: &mut Canvas, world: &World) {
        draw(canvas, self.places, &self.field, self.field.percent());
        let area = self.area();
        canvas.fill(area, HILITE);
        canvas.frame(area, TEXT);
        let inside = area.grow(-1, -1);
        let line = FONT.height();
        // With the button down the bar is where the pointer is, and nowhere while that is elsewhere.
        let lit = self.pointed.unwrap_or(self.field.line);
        for at in 0..LINES {
            let top = inside.top + line * i32::try_from(at).unwrap_or(0);
            if Some(at) == lit {
                canvas.fill(Rect::at(inside.left, top, inside.width(), line), ACTIVE);
            }
            let text: String = line_text(at).into_iter().collect();
            canvas.text(inside.left + 2, top, &text, FONT, TEXT);
        }
        self.tips.draw(canvas, world);
    }

    fn handle(&mut self, input: &Input, _world: &mut World) -> Answer {
        let line = self.line_at(input.screen);
        let field = self.places.0;
        let on_field = field.contains(input.screen);
        match input.event {
            Event::Press(_) | Event::Double(_) => self.tips.hide(input.now),
            Event::Move | Event::Tick if !self.held && !self.selecting => {
                self.tips.follow(&input.relative_to(self.bar));
            }
            _ => {}
        }
        match input.event {
            // The field stays what it is while the list is dropped.
            Event::Press(Button::Left) | Event::Double(Button::Left) if on_field => {
                let double = input.event == Event::Double(Button::Left);
                self.field.press(input.screen.x - field.left, double);
                self.selecting = true;
            }
            // A press beside the list closes it, and is for what lies there as well.
            Event::Press(_) | Event::Double(_) if !self.area().contains(input.screen) => {
                return self.taken();
            }
            Event::Press(Button::Left) | Event::Double(Button::Left) => {
                (self.held, self.tracked, self.pointed) = (true, true, Some(line));
            }
            Event::Move if self.selecting => self.field.drag(input.screen.x - field.left),
            Event::Move if self.held => {
                self.tracked |= line.is_some();
                self.pointed = Some(line);
            }
            Event::Release(Button::Left) if self.selecting => self.selecting = false,
            Event::Release(Button::Left) if self.held => {
                (self.held, self.pointed) = (false, None);
                if !self.tracked {
                    return Answer::Nothing;
                }
                // Beside the lines the list keeps the one it had.
                if let Some(line) = line.or(self.field.line) {
                    self.field.take(line);
                }
                return self.taken();
            }
            Event::Key(Key::Escape) => return Answer::Close(Reply::Cancel),
            Event::Key(Key::Enter) => return self.taken(),
            Event::Key(Key::Up | Key::Down) if input.mods.alt => return self.taken(),
            Event::Key(key) => self.field.key(key, input.mods.shift),
            Event::Text(letter) if !letter.is_control() => self.field.write(letter),
            _ => {}
        }
        Answer::Nothing
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(text: &str) -> Field {
        Field {
            text: text.chars().collect(),
            ..Field::default()
        }
    }

    fn written(field: &Field) -> String {
        field.text.iter().collect()
    }

    #[test]
    fn a_percentage_is_digits_and_perhaps_the_sign() {
        assert_eq!(field("45%").percent(), 45);
        assert_eq!(field("45").percent(), 45);
        assert_eq!(field("1").percent(), 2);
        assert_eq!(field("250%").percent(), 100);
        assert_eq!(field("45 %").percent(), 2);
        assert_eq!(field("70%7").percent(), 70);
        assert_eq!(field("").percent(), 2);
    }

    #[test]
    fn arrows_go_through_the_lines_from_the_one_in_force() {
        let mut field = Field::default();
        field.focus(45);
        assert_eq!((written(&field).as_str(), field.range()), ("45%", 0..3));
        field.key(Key::Down, false);
        assert_eq!(written(&field), "40%");
        field.key(Key::Up, false);
        field.key(Key::Up, false);
        assert_eq!(written(&field), "60%");
        field.key(Key::PageDown, false);
        field.key(Key::Down, false);
        assert_eq!(written(&field), "10%");
        field.key(Key::PageUp, false);
        field.key(Key::Up, false);
        assert_eq!((written(&field).as_str(), field.range()), ("100%", 0..4));
    }

    #[test]
    fn the_first_arrow_after_writing_takes_the_line_that_begins_with_it() {
        let mut field = Field::default();
        field.focus(80);
        field.write('5');
        field.key(Key::Up, false);
        assert_eq!(written(&field), "50%");
        field.key(Key::Down, false);
        assert_eq!(written(&field), "40%");
        field.write('4');
        field.write('5');
        field.key(Key::Down, false);
        assert_eq!(written(&field), "100%");
        field.key(Key::End, false);
        field.key(Key::Backspace, false);
        field.key(Key::Down, false);
        assert_eq!(written(&field), "100%", "100 begins the first line");
        field.key(Key::Left, false);
        field.key(Key::Down, false);
        assert_eq!(written(&field), "90%", "moving the caret writes nothing");
    }

    #[test]
    fn the_dropped_list_takes_the_line_that_begins_with_what_is_written() {
        let mut field = Field::default();
        field.focus(80);
        field.write('3');
        field.drop_down();
        assert_eq!((written(&field).as_str(), field.line), ("30%", Some(7)));
        field.write('3');
        field.write('3');
        field.drop_down();
        assert_eq!((written(&field).as_str(), field.line), ("33", Some(0)));
    }

    #[test]
    fn a_double_press_selects_a_word_and_the_spaces_after_it() {
        let mut field = field("4 5");
        field.press(MARGIN + 1, true);
        assert_eq!(field.range(), 0..2);
        field.press(40, true);
        assert_eq!(field.range(), 2..3);
    }

    #[test]
    fn a_long_text_moves_by_whole_letters_to_show_the_caret() {
        let mut field = Field::default();
        field.focus(100);
        for digit in "1234567".chars() {
            field.write(digit);
        }
        assert_eq!(field.first, 2);
        field.key(Key::Left, false);
        assert_eq!(field.first, 2);
        field.key(Key::Home, false);
        assert_eq!(field.first, 0);
        field.key(Key::End, false);
        assert_eq!(field.first, 2);
        field.blur();
        assert_eq!(
            field.first, 0,
            "without the keyboard it shows from its start"
        );
        field.focus(100);
        assert_eq!(field.first, 2);
        field.key(Key::Down, false);
        assert_eq!((written(&field).as_str(), field.first), ("100%", 0));
    }
}
