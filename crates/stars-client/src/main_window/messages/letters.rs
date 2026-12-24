//! Writing to the other players.

use stars_formats::PlayerMessage;

use super::steps::counts;
use super::{fill, the_race};
use crate::game::Game;
use crate::gfx::{Canvas, Font, Point, Rect};
use crate::input::{Button, Event, Input, Key};
use crate::win::look::{arrow_button, Arrow, ACTIVE, BAR, HILITE, TEXT};
use crate::win::scroll::Scroll;
use crate::world::{Session, World};

const TITLE: u16 = 0x508;
const EVERYBODY: &str = "Everybody";
const TO: &str = "To:";
const FONT: Font = Font::Arial8Bold;
/// How many letters the field takes, a line's end counting as two, and how many of them are kept.
const MOST_WRITTEN: usize = 0x3c8;
const MOST_KEPT: usize = 1000;
/// How far the writing is from the edge of a field.
const MARGIN: i32 = 3;

/// What becomes of the letter in hand, and which is taken up after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Back,
    Stay,
    On,
    /// The letter is thrown away, whatever is written.
    Delete,
}

/// What the player writes with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Focus {
    Text,
    Recipient,
}

/// The state of the pane while letters are written.
pub struct Writing {
    /// Whom a new letter is for: 0 for everybody, or a player and one.
    preset: usize,
    recipient: Recipients,
    text: Field,
    focus: Option<Focus>,
}

impl Writing {
    /// Begins to write. From a letter of somebody the answer to it is taken up, or a new one to
    /// them, and `hand`, the letter in hand, goes there.
    pub fn start(hand: &mut usize, session: &Session) -> Self {
        let game = &session.game;
        let (ours, _) = counts(game);
        let shown = session.view.message.filter(|at| *at >= ours);
        let asked = shown.and_then(|at| Some((at, game.state.player_messages.get(at - ours)?)));
        let mut preset = 0;
        if let Some((at, letter)) = asked {
            let answers = |answer: &PlayerMessage| {
                answer.to - 1 == letter.from && usize::try_from(answer.in_re) == Ok(at)
            };
            let answer = game.letters.iter().position(answers);
            *hand = answer.unwrap_or(game.letters.len());
            preset = usize::try_from(letter.from + 1).unwrap_or(0);
        }
        let players = (0..game.state.players.len()).map(|player| the_race(game, player));
        let mut writing = Self {
            preset,
            recipient: Recipients {
                names: std::iter::once(EVERYBODY.to_string())
                    .chain(players)
                    .collect(),
                selected: 0,
                open: false,
                held: false,
                scroll: Scroll::default(),
            },
            text: Field::default(),
            focus: Some(Focus::Text),
        };
        writing.take_up(*hand, game);
        writing
    }

    pub fn title(&self, hand: usize, world: &World, game: &Game) -> String {
        let (letter, count) = ((hand + 1).to_string(), game.letters.len().to_string());
        fill(world.text(TITLE), &[&letter, &count])
    }

    /// Shows the letter in hand, or an empty one to whomever a new one is for.
    pub fn take_up(&mut self, hand: usize, game: &Game) {
        let letter = game.letters.get(hand);
        let to = letter.map_or(self.preset, |l| usize::try_from(l.to).unwrap_or(0));
        self.recipient.select(to);
        self.text
            .set(letter.map_or("", |letter| letter.text.as_str()));
    }

    /// Keeps what is written as the letter in hand, or throws that letter away when nothing is,
    /// and moves the hand.
    pub fn finish(&mut self, hand: &mut usize, session: &mut Session, step: Step) {
        let game = &mut session.game;
        let text = match step {
            Step::Delete => String::new(),
            _ => self.text.written(),
        };
        if text.is_empty() {
            if *hand < game.letters.len() {
                game.letters.remove(*hand);
                (game.changed, game.submitted) = (true, false);
                *hand = hand.saturating_sub(1);
            }
            match step {
                Step::Back => *hand = hand.saturating_sub(1),
                Step::On if *hand < game.letters.len() => *hand += 1,
                _ => {}
            }
            return;
        }
        let to = i16::try_from(self.recipient.selected).unwrap_or(0);
        let from = game.owner();
        let shown = session.view.message.and_then(|at| i16::try_from(at).ok());
        if let Some(letter) = game.letters.get_mut(*hand) {
            if letter.text != text || letter.to != to {
                (letter.to, letter.text) = (to, text);
                (game.changed, game.submitted) = (true, false);
            }
        } else {
            game.letters.push(PlayerMessage {
                from,
                to,
                in_re: shown.unwrap_or(-1),
                text,
            });
            (game.changed, game.submitted) = (true, false);
        }
        match step {
            Step::Back => *hand = hand.saturating_sub(1),
            Step::On => *hand += 1,
            Step::Stay | Step::Delete => {}
        }
    }

    pub fn has_keyboard(&self) -> bool {
        self.focus.is_some()
    }

    pub fn lose_keyboard(&mut self) {
        self.focus = None;
        self.recipient.open = false;
    }

    fn recipient_area(text: Rect) -> Rect {
        Rect::at(
            text.left + 30,
            text.top,
            text.width() - 84,
            FONT.height() + 7,
        )
    }

    pub fn delete_button(text: Rect) -> Rect {
        Rect::at(text.right - 50, text.top, 50, 3 * FONT.height() / 2 - 1)
    }

    fn field_area(text: Rect) -> Rect {
        Rect::new(
            text.left,
            text.top + FONT.height() + 11,
            text.right,
            text.bottom,
        )
    }

    /// How many names the list shows when it drops: what fits in the room the text has.
    fn names_shown(text: Rect) -> i32 {
        let room = text.height() - Self::recipient_area(text).height() - 2;
        (room / FONT.height()).max(1)
    }

    /// Whether the pointer is over the field that is written in.
    pub fn over_field(text: Rect, at: Point) -> bool {
        Self::field_area(text).contains(at)
    }

    pub fn draw(&self, canvas: &mut Canvas, text: Rect) {
        canvas.text_right(text.left + 26, text.top, TO, Font::System, TEXT);
        let field = Self::field_area(text);
        canvas.fill(field, HILITE);
        canvas.frame(field, TEXT);
        canvas.clipped(field.grow(-1, -1), |canvas| {
            self.text
                .draw(canvas, field, self.focus == Some(Focus::Text));
        });
        let focused = self.focus == Some(Focus::Recipient);
        let area = Self::recipient_area(text);
        self.recipient
            .draw(canvas, area, Self::names_shown(text), focused);
    }

    /// The mouse. Says whether the press was on something of the letter's.
    pub fn mouse(&mut self, input: &Input, text: Rect) -> bool {
        let (area, shown) = (Self::recipient_area(text), Self::names_shown(text));
        let field = Self::field_area(text);
        let pressed = matches!(
            input.event,
            Event::Press(Button::Left) | Event::Double(Button::Left)
        );
        if self.recipient.mouse(input, area, shown) {
            self.focus = Some(Focus::Recipient);
            return true;
        }
        if pressed && field.contains(input.at) {
            self.focus = Some(Focus::Text);
        }
        if self.focus == Some(Focus::Text) {
            return self.text.mouse(input, field) || field.contains(input.at);
        }
        false
    }

    pub fn key(&mut self, key: Key, input: &Input, text: Rect) {
        match self.focus {
            Some(Focus::Text) => self.text.key(key, input, Self::field_area(text)),
            Some(Focus::Recipient) => self.recipient.key(key),
            None => {}
        }
    }

    pub fn write(&mut self, letter: char, text: Rect) {
        match self.focus {
            Some(Focus::Text) => self.text.write(letter, Self::field_area(text)),
            Some(Focus::Recipient) => self.recipient.jump(letter),
            None => {}
        }
    }
}

/// The list of whom a letter can be for, which drops down from its field.
struct Recipients {
    names: Vec<String>,
    selected: usize,
    open: bool,
    /// Whether the mouse went down on a name and is still held.
    held: bool,
    scroll: Scroll,
}

impl Recipients {
    fn select(&mut self, to: usize) {
        self.selected = to.min(self.names.len().saturating_sub(1));
    }

    fn list(&self, area: Rect, shown: i32) -> Rect {
        let height = shown * FONT.height() + 2;
        Rect::at(area.left, area.bottom - 1, area.width(), height)
    }

    fn bar(&self, area: Rect, shown: i32) -> Option<Rect> {
        let list = self.list(area, shown);
        let more = i32::try_from(self.names.len()).unwrap_or(i32::MAX) > shown;
        more.then(|| Rect::new(list.right - BAR, list.top, list.right, list.bottom))
    }

    fn name_at(&self, at: Point, area: Rect, shown: i32) -> Option<usize> {
        let list = self.list(area, shown);
        let right = self.bar(area, shown).map_or(list.right - 1, |bar| bar.left);
        let inside = Rect::new(list.left + 1, list.top + 1, right, list.bottom - 1);
        if !inside.contains(at) {
            return None;
        }
        let line = (at.y - inside.top) / FONT.height() + self.scroll.at;
        usize::try_from(line)
            .ok()
            .filter(|at| *at < self.names.len())
    }

    fn open(&mut self, shown: i32) {
        self.open = true;
        self.scroll.total = i32::try_from(self.names.len()).unwrap_or(i32::MAX);
        self.scroll.shown = shown;
        self.reveal();
    }

    fn reveal(&mut self) {
        let at = i32::try_from(self.selected).unwrap_or(0);
        let least = at - self.scroll.shown + 1;
        self.scroll.go(self.scroll.at.clamp(least.min(at), at));
    }

    /// Says whether what happened was for the list or its field.
    fn mouse(&mut self, input: &Input, area: Rect, shown: i32) -> bool {
        let pressed = matches!(
            input.event,
            Event::Press(Button::Left) | Event::Double(Button::Left)
        );
        if !self.open {
            if pressed && area.contains(input.at) {
                self.open(shown);
                return true;
            }
            return false;
        }
        if let Some(bar) = self.bar(area, shown) {
            if self.scroll.is_held() || (pressed && bar.contains(input.at)) {
                self.scroll.handle(input, bar);
                return true;
            }
        }
        let over = self.name_at(input.at, area, shown);
        match input.event {
            _ if pressed => {
                self.held = over.is_some();
                if let Some(name) = over {
                    self.selected = name;
                } else {
                    self.open = false;
                    return area.contains(input.at);
                }
            }
            Event::Move => {
                if let (Some(name), true) = (over, self.held) {
                    self.selected = name;
                }
            }
            Event::Release(Button::Left) => {
                let chosen = std::mem::take(&mut self.held) && over.is_some();
                self.open &= !chosen;
            }
            _ => {}
        }
        true
    }

    fn key(&mut self, key: Key) {
        let last = self.names.len().saturating_sub(1);
        self.selected = match key {
            Key::Up | Key::Left => self.selected.saturating_sub(1),
            Key::Down | Key::Right => (self.selected + 1).min(last),
            Key::Home => 0,
            Key::End => last,
            Key::Escape | Key::Enter => {
                self.open = false;
                return;
            }
            _ => return,
        };
        self.reveal();
    }

    /// Selects the next name that begins with a letter.
    fn jump(&mut self, letter: char) {
        let count = self.names.len();
        let starts = |name: &String| {
            let first = name.chars().next();
            first.is_some_and(|first| first.eq_ignore_ascii_case(&letter))
        };
        let mut around = (1..=count).map(|step| (self.selected + step) % count);
        if let Some(next) = around.find(|at| starts(&self.names[*at])) {
            self.selected = next;
            self.reveal();
        }
    }

    fn draw(&self, canvas: &mut Canvas, area: Rect, shown: i32, focused: bool) {
        canvas.fill(area, HILITE);
        canvas.frame(area, TEXT);
        let button = Rect::new(area.right - BAR, area.top, area.right, area.bottom);
        let inside = Rect::new(area.left + 1, area.top + 1, button.left, area.bottom - 1);
        if focused && !self.open {
            canvas.fill(inside.grow(-1, -1), ACTIVE);
            let corner = Point::new(area.left, area.top);
            canvas.focus_frame_of(inside.grow(-1, -1), corner, TEXT);
        }
        let name = self.names.get(self.selected).map_or("", String::as_str);
        canvas.clipped(inside, |canvas| {
            canvas.text(area.left + MARGIN, area.top + MARGIN, name, FONT, TEXT);
        });
        arrow_button(canvas, button, Arrow::Drop, false, false);
        if self.open {
            self.draw_list(canvas, area, shown);
        }
    }

    fn draw_list(&self, canvas: &mut Canvas, area: Rect, shown: i32) {
        let list = self.list(area, shown);
        canvas.fill(list, HILITE);
        canvas.frame(list, TEXT);
        let bar = self.bar(area, shown);
        let right = bar.map_or(list.right - 1, |bar| bar.left);
        let first = usize::try_from(self.scroll.at).unwrap_or(0);
        let names = self.names.iter().enumerate().skip(first);
        for (line, (at, name)) in (0..shown).zip(names) {
            let top = list.top + 1 + line * FONT.height();
            let place = Rect::new(list.left + 1, top, right, top + FONT.height());
            if at == self.selected {
                canvas.fill(place, ACTIVE);
            }
            canvas.clipped(place, |canvas| {
                canvas.text(list.left + MARGIN, top, name, FONT, TEXT);
            });
        }
        if let Some(bar) = bar {
            self.scroll.draw(canvas, bar);
        }
    }
}

/// A field of several lines that is written in.
#[derive(Default)]
struct Field {
    text: Vec<char>,
    /// Where the next letter goes, and where what is selected ends.
    cursor: usize,
    other_end: usize,
    /// The first line that shows.
    top: usize,
    /// Whether the mouse went down in it and is still held.
    held: bool,
}

impl Field {
    fn set(&mut self, text: &str) {
        self.text = text.chars().filter(|letter| *letter != '\r').collect();
        (self.cursor, self.other_end, self.top) = (0, 0, 0);
    }

    /// What is written, as it is kept: lines end as Windows ends them.
    fn written(&self) -> String {
        let text: String = self.text.iter().collect();
        let text = text.replace('\n', "\r\n");
        text.chars().take(MOST_KEPT - 1).collect()
    }

    fn length(&self) -> usize {
        self.text.len() + self.text.iter().filter(|letter| **letter == '\n').count()
    }

    /// Where each line begins and ends, the letters broken where the field is too narrow.
    fn lines(&self, width: i32) -> Vec<(usize, usize)> {
        let mut lines = Vec::new();
        let (mut start, mut after_space, mut wide) = (0, None, 0);
        let mut at = 0;
        while at < self.text.len() {
            let letter = self.text[at];
            if letter == '\n' {
                lines.push((start, at));
                (start, after_space, wide) = (at + 1, None, 0);
                at += 1;
                continue;
            }
            wide += FONT.letter_width(letter);
            if letter != ' ' && wide > width && at > start {
                // A word that does not fit goes to the next line, and one longer than a line is cut.
                let end = after_space.unwrap_or(at);
                lines.push((start, end));
                (start, after_space, wide) = (end, None, 0);
                at = end;
                continue;
            }
            if letter == ' ' {
                after_space = Some(at + 1);
            }
            at += 1;
        }
        lines.push((start, self.text.len()));
        lines
    }

    fn width(area: Rect) -> i32 {
        area.width() - 2 - 2 * MARGIN
    }

    fn shown(area: Rect) -> usize {
        usize::try_from((area.height() - 2 - 2 * MARGIN) / FONT.height())
            .unwrap_or(1)
            .max(1)
    }

    /// The line a place in the text is on.
    fn line_of(lines: &[(usize, usize)], at: usize) -> usize {
        let after = lines.iter().position(|(start, _)| *start > at);
        after.unwrap_or(lines.len()).saturating_sub(1)
    }

    fn x_of(&self, from: usize, to: usize) -> i32 {
        let letters = &self.text[from.min(to)..to];
        letters
            .iter()
            .map(|letter| FONT.letter_width(*letter))
            .sum()
    }

    /// The place in a line nearest to a distance from its start.
    fn at_x(&self, (start, end): (usize, usize), x: i32) -> usize {
        let mut right = 0;
        let end = if self.text.get(end.wrapping_sub(1)) == Some(&' ') && end > start {
            end - 1
        } else {
            end
        };
        let passed = self.text[start..end].iter().take_while(|letter| {
            let width = FONT.letter_width(**letter);
            right += width;
            right - width / 2 <= x
        });
        start + passed.count()
    }

    fn follow_cursor(&mut self, area: Rect) {
        let lines = self.lines(Self::width(area));
        let line = Self::line_of(&lines, self.cursor);
        let shown = Self::shown(area);
        self.top = self.top.clamp((line + 1).saturating_sub(shown), line);
    }

    fn remove_selected(&mut self) -> bool {
        let (from, to) = (
            self.cursor.min(self.other_end),
            self.cursor.max(self.other_end),
        );
        self.text.drain(from..to);
        (self.cursor, self.other_end) = (from, from);
        from != to
    }

    fn write(&mut self, letter: char, area: Rect) {
        if letter.is_control() && letter != '\n' {
            return;
        }
        self.remove_selected();
        if self.length() + 1 + usize::from(letter == '\n') > MOST_WRITTEN {
            return;
        }
        self.text.insert(self.cursor, letter);
        self.cursor += 1;
        self.other_end = self.cursor;
        self.follow_cursor(area);
    }

    fn key(&mut self, key: Key, input: &Input, area: Rect) {
        let lines = self.lines(Self::width(area));
        let line = Self::line_of(&lines, self.cursor);
        let across = self.x_of(lines[line].0, self.cursor);
        let last = self.text.len();
        match key {
            Key::Enter => return self.write('\n', area),
            Key::Backspace | Key::Delete if self.cursor != self.other_end => {
                self.remove_selected();
            }
            Key::Backspace if self.cursor > 0 => {
                self.cursor -= 1;
                self.text.remove(self.cursor);
                self.other_end = self.cursor;
            }
            Key::Delete if self.cursor < last => {
                self.text.remove(self.cursor);
            }
            Key::Left => self.cursor = self.cursor.saturating_sub(1),
            Key::Right => self.cursor = (self.cursor + 1).min(last),
            Key::Up if line > 0 => self.cursor = self.at_x(lines[line - 1], across),
            Key::Down if line + 1 < lines.len() => {
                self.cursor = self.at_x(lines[line + 1], across);
            }
            Key::Home if input.mods.ctrl => self.cursor = 0,
            Key::End if input.mods.ctrl => self.cursor = last,
            Key::Home => self.cursor = lines[line].0,
            Key::End => self.cursor = self.at_x(lines[line], i32::MAX),
            _ => return,
        }
        let moved = !matches!(key, Key::Backspace | Key::Delete);
        if !(moved && input.mods.shift) {
            self.other_end = self.cursor;
        }
        self.follow_cursor(area);
    }

    fn place_at(&self, at: Point, area: Rect) -> usize {
        let lines = self.lines(Self::width(area));
        let line = (at.y - area.top - 1 - MARGIN).div_euclid(FONT.height());
        let line = self.top + usize::try_from(line).unwrap_or(0);
        let line = lines[line.min(lines.len() - 1)];
        self.at_x(line, at.x - area.left - 1 - MARGIN)
    }

    /// Says whether the mouse is held in the field.
    fn mouse(&mut self, input: &Input, area: Rect) -> bool {
        match input.event {
            Event::Press(Button::Left) | Event::Double(Button::Left) => {
                self.held = area.contains(input.at);
                if self.held {
                    self.cursor = self.place_at(input.at, area);
                    self.other_end = self.cursor;
                }
            }
            Event::Move if self.held => {
                self.cursor = self.place_at(input.at, area);
                self.follow_cursor(area);
            }
            Event::Release(Button::Left) => return std::mem::take(&mut self.held),
            _ => {}
        }
        self.held
    }

    fn draw(&self, canvas: &mut Canvas, area: Rect, focused: bool) {
        let lines = self.lines(Self::width(area));
        let (left, top) = (area.left + 1 + MARGIN, area.top + 1 + MARGIN);
        let selected = (
            self.cursor.min(self.other_end),
            self.cursor.max(self.other_end),
        );
        let shown = lines.iter().skip(self.top).take(Self::shown(area));
        for (row, (start, end)) in (0..).zip(shown) {
            let y = top + row * FONT.height();
            let (from, to) = (selected.0.max(*start), selected.1.min(*end));
            if focused && from < to {
                let (from, to) = (self.x_of(*start, from), self.x_of(*start, to));
                canvas.fill(
                    Rect::new(left + from, y, left + to, y + FONT.height()),
                    ACTIVE,
                );
            }
            let text: String = self.text[*start..*end].iter().collect();
            canvas.text(left, y, &text, FONT, TEXT);
            let here = (*start..=*end).contains(&self.cursor);
            let last_of_line = self.cursor == *end && lines.iter().any(|l| l.0 == *end);
            if focused && here && !(last_of_line && *end > *start && *end < self.text.len()) {
                let x = left + self.x_of(*start, self.cursor);
                canvas.fill(Rect::at(x, y, 1, FONT.height()), TEXT);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(text: &str) -> Field {
        let mut field = Field::default();
        field.set(text);
        field
    }

    #[test]
    fn a_field_breaks_lines_at_spaces_and_long_words_anywhere() {
        let field = field("one two three\nfour");
        let width = FONT.width("one two");
        let lines: Vec<String> = field
            .lines(width)
            .iter()
            .map(|(start, end)| field.text[*start..*end].iter().collect())
            .collect();
        assert_eq!(lines, ["one two ", "three", "four"]);
        let narrow = Field::lines(&self::field("abcdef"), FONT.width("abc"));
        assert_eq!(narrow, [(0, 3), (3, 6)]);
    }

    #[test]
    fn what_is_written_ends_its_lines_like_windows() {
        let mut field = field("");
        let area = Rect::at(0, 0, 300, 42);
        for letter in "hi\nyou".chars() {
            field.write(letter, area);
        }
        assert_eq!(field.written(), "hi\r\nyou");
        assert_eq!(field.length(), 7);
    }
}
