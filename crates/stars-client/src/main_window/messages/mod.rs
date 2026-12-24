//! The year's messages.

mod letters;
pub(super) mod marks;
mod news;
mod steps;
mod target;
mod wording;

use std::collections::VecDeque;

use stars_formats::game_flag;

use self::letters::{Step, Writing};
use self::marks::Marks;
use self::steps::{after, any_filtered, before, counts, is_filtered, toggle_filtered};
use self::target::Target;
use super::pane::{Pane, Request};
use crate::art::pointer;
use crate::game::Game;
use crate::gfx::{Canvas, Font, Point, Rect, Size};
use crate::input::{Button, Event, Input, Key};
use crate::view::Object;
use crate::win::look::{push_button, thin_frame, State, BAR, FACE, HILITE, SHADOW, TEXT};
use crate::win::scroll::Scroll;
use crate::win::slant;
use crate::win::text::lines;
use crate::win::Answer;
use crate::world::{Session, World};

pub use self::steps::{first, unfiltered_after};

/// The texts shown in place of a message of a filtered kind, and of all when all are filtered.
const KIND_FILTERED: u16 = 0x21;
const ALL_FILTERED: u16 = 0x22;
/// The word across a message of a filtered kind.
const FILTERED: &str = "FILTERED";
const TITLE: u16 = 0x228;
const TITLE_NONE: u16 = 0x229;
/// What stands before a letter of another player: who wrote it, and to whom.
const FROM: &str = "From:  ";
const TO: &str = "To:  ";
const EVERYBODY: &str = "Everybody";
/// The pointer over a field that is written in, which the original leaves to Windows.
const BEAM: &str = "text";
/// How far the letter of a game with other people is from the right end of the bar, and how wide
/// the part beside the glass is that takes a click on it.
const LETTER: i32 = 45;
const LETTER_STRIP: i32 = 24;
/// The room kept free for the marks beside the title.
const BESIDE_TITLE: i32 = 48;
const FONT: Font = Font::System;
const BUTTON_FONT: Font = Font::Arial8Bold;
/// What the field of a long message keeps free between its text and its scroll bar.
const FIELD_MARGIN: i32 = 3;

/// The buttons from the top, and the one that only shows while a letter is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Choice {
    Previous,
    Middle,
    Next,
    Delete,
}

/// What a click in the bar above the message is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mark {
    Filter,
    Glass,
    Letter,
}

/// What the middle button does for the message that is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Middle {
    /// Nothing: there is nowhere to go.
    Dead,
    Goto,
    /// The second press on a battle or a queue.
    View,
    Reply,
    Done,
}

impl Middle {
    const fn label(self) -> &'static str {
        match self {
            Self::Dead | Self::Goto => "Goto",
            Self::View => "View",
            Self::Reply => "Reply",
            Self::Done => "Done",
        }
    }
}

/// Where everything is in a pane of a size.
struct Places {
    title: Rect,
    frame: Rect,
    /// Where the message is written, within its frame.
    text: Rect,
    buttons: [Rect; 3],
}

impl Places {
    fn new(size: Size) -> Self {
        let line = Font::Arial8.height();
        let frame = Rect::new(4, 2 * line + 3, size.width - 52, size.height - 4);
        let button = |i: i32| {
            let top = (3 * line / 2 + 2) * i + 3 + 2 * line;
            Rect::at(size.width - 48, top, 44, 3 * line / 2 - 1)
        };
        Self {
            title: Rect::new(4, 4, size.width - 4, 2 * line - 4),
            frame,
            text: frame.grow(-4, -4),
            buttons: [0, 1, 2].map(button),
        }
    }
}

/// A message too long for its frame, in the field with a scroll bar that the original shows then.
struct Long {
    lines: Vec<String>,
    bar: Rect,
}

impl Long {
    /// The text broken for the field, if it does not fit the frame as it is.
    fn of(text: &str, places: &Places) -> Option<Self> {
        let area = places.text;
        let whole = lines(text, FONT, area.width());
        let tall = FONT.height() * i32::try_from(whole.len()).unwrap_or(i32::MAX);
        let wide = whole.iter().map(|line| FONT.width(line)).max().unwrap_or(0);
        if tall <= area.height() && wide <= area.width() {
            return None;
        }
        let frame = places.frame;
        let bar = Rect::new(frame.right - BAR, frame.top, frame.right, frame.bottom);
        let width = bar.left - FIELD_MARGIN - area.left;
        Some(Self {
            lines: lines(text, FONT, width),
            bar,
        })
    }

    /// How many whole lines the field shows.
    fn fits(places: &Places) -> i32 {
        (places.frame.bottom - 1 - places.text.top) / FONT.height()
    }
}

#[derive(Default)]
pub struct MessagesPane {
    /// The turn the pane last showed: the game by its number, the year and the player.
    turn: Option<(u32, i16, usize)>,
    marks: Option<Marks>,
    /// How far a long message is scrolled, and which message that is.
    scroll: Scroll,
    scrolled: Option<usize>,
    /// The button the mouse went down on, and whether the pointer is still on it.
    held: Option<(Choice, bool)>,
    /// Whether Goto has shown where the message is about, so that the next press opens it.
    seen: bool,
    /// The letter in hand among those the player wrote this year, one past the last for a new one.
    letter: usize,
    writing: Option<Writing>,
    /// The original leaves the keyboard with the field that was written in when that is put
    /// away, until a button here or another part of the window is pressed.
    put_away: bool,
    /// What Goto asks of the main window, one after the other.
    requests: VecDeque<Request>,
}

fn has_others(game: &Game) -> bool {
    game.info.flags & game_flag::SINGLE_PLAYER == 0
}

/// The message of the host that is shown, if it is one and not a letter.
fn shown(session: &Session) -> Option<usize> {
    let (ours, _) = counts(&session.game);
    session.view.message.filter(|at| *at < ours)
}

/// Whether there is no message left to go on to.
#[must_use]
pub fn all_read(session: &Session) -> bool {
    let (game, view) = (&session.game, &session.view);
    after(game, view.filtered_messages, view.message, false).is_none()
}

/// Goes to the last message. With every message filtered the original still lands on the last one.
pub fn read_all(session: &mut Session) {
    let (game, view) = (&session.game, &mut session.view);
    let (_, count) = counts(game);
    let last = before(game, view.filtered_messages, Some(count), false);
    view.message = last.or(view.message).or(count.checked_sub(1));
}

/// The planet or fleet the message that is shown points at.
#[must_use]
pub fn pointed_at(session: &Session) -> Option<Object> {
    let message = session.game.state.messages.get(shown(session)?)?;
    match target::of(&session.game, message) {
        Target::Planet(id) => Some(Object::Planet(id)),
        Target::Fleet(word) => Some(Object::Fleet(word)),
        _ => None,
    }
}

impl MessagesPane {
    /// Forgets what belonged to another turn when the one shown has changed.
    fn settle(&mut self, session: &Session) {
        let game = &session.game;
        let turn = Some((game.info.id, game.state.turn, game.me));
        if self.turn != turn {
            let marks = self.marks.take();
            *self = Self {
                turn,
                marks,
                ..Self::default()
            };
        }
    }

    fn middle(&self, session: &Session) -> Middle {
        let (game, view) = (&session.game, &session.view);
        let (ours, all) = counts(game);
        if self.writing.is_some() {
            return Middle::Done;
        }
        match view.message {
            Some(at) if at >= ours && at < all => Middle::Reply,
            Some(at) if view.filtered_messages || !is_filtered(game, at) => {
                let message = game.state.messages.get(at);
                match message.map(|message| target::of(game, message)) {
                    None | Some(Target::Nothing) => Middle::Dead,
                    Some(_) if self.seen => Middle::View,
                    Some(_) => Middle::Goto,
                }
            }
            _ => Middle::Dead,
        }
    }

    fn is_enabled(&self, choice: Choice, session: &Session) -> bool {
        let (game, view) = (&session.game, &session.view);
        let all = view.filtered_messages;
        match (choice, &self.writing) {
            (Choice::Previous, Some(_)) => self.letter > 0,
            (_, Some(_)) => true,
            (Choice::Previous, None) => before(game, all, view.message, false).is_some(),
            (Choice::Next, None) => after(game, all, view.message, false).is_some(),
            (Choice::Middle, None) => self.middle(session) != Middle::Dead,
            (Choice::Delete, None) => false,
        }
    }

    fn title(&self, world: &World, session: &Session) -> String {
        let game = &session.game;
        if let Some(writing) = &self.writing {
            return writing.title(self.letter, world, game);
        }
        let star = if game.changed { "*" } else { " " };
        let year = game.year().to_string();
        let (_, all) = counts(game);
        if all == 0 {
            return fill(world.text(TITLE_NONE), &[&year, star]);
        }
        let number = session.view.message.map_or(0, |at| at + 1).to_string();
        fill(world.text(TITLE), &[&year, star, &number, &all.to_string()])
    }

    /// The mark at a place in the bar, if a click there does anything.
    fn mark_at(&self, at: Point, places: &Places, session: &Session) -> Option<Mark> {
        let title = places.title;
        if !title.contains(at) {
            return None;
        }
        let writing = self.writing.is_some();
        let square = title.height();
        if at.x < title.left + square && shown(session).is_some() && !writing {
            return Some(Mark::Filter);
        }
        if at.x >= title.right - square && !writing {
            return any_filtered(&session.game).then_some(Mark::Glass);
        }
        let strip = at.x >= title.right - square - LETTER_STRIP;
        (has_others(&session.game) && strip).then_some(Mark::Letter)
    }

    fn click_mark(&mut self, mark: Mark, session: &mut Session) {
        match mark {
            Mark::Filter => {
                let message = shown(session).and_then(|at| session.game.state.messages.get(at));
                if let Some(kind) = message.map(|message| message.id) {
                    session.game.toggle_filter(kind);
                }
                if !any_filtered(&session.game) {
                    session.view.filtered_messages = false;
                }
            }
            Mark::Glass => {
                toggle_filtered(session);
                self.seen = false;
            }
            Mark::Letter => self.toggle_writing(session),
        }
    }

    /// Goes from reading to writing letters and back.
    fn toggle_writing(&mut self, session: &mut Session) {
        match self.writing.take() {
            Some(mut writing) => writing.finish(&mut self.letter, session, Step::Stay),
            None => self.writing = Some(Writing::start(&mut self.letter, session)),
        }
        self.put_away = self.writing.is_none();
    }

    fn press(&mut self, choice: Choice, to_end: bool, session: &mut Session) {
        self.put_away = false;
        if let Some(writing) = &mut self.writing {
            let step = match choice {
                Choice::Previous => Step::Back,
                Choice::Next => Step::On,
                Choice::Delete => Step::Delete,
                Choice::Middle => return self.toggle_writing(session),
            };
            writing.finish(&mut self.letter, session, step);
            writing.take_up(self.letter, &session.game);
            writing.blur();
            return;
        }
        match choice {
            Choice::Previous => self.step(session, false, to_end),
            Choice::Next => self.step(session, true, to_end),
            Choice::Middle => self.go(session),
            Choice::Delete => {}
        }
    }

    /// Shows the message before or after the one that is shown, or the first or last of all.
    fn step(&mut self, session: &mut Session, on: bool, to_end: bool) {
        let (game, view) = (&session.game, &mut session.view);
        let all = view.filtered_messages;
        let (_, count) = counts(game);
        let found = match (on, to_end) {
            (true, false) => after(game, all, view.message, false),
            (false, false) => before(game, all, view.message, false),
            (true, true) => before(game, all, Some(count), false),
            (false, true) => after(game, all, None, false),
        };
        if found.is_some() || (!on && to_end) {
            view.message = found;
        }
        self.seen = false;
    }

    fn go(&mut self, session: &mut Session) {
        match self.middle(session) {
            Middle::Dead | Middle::Done => {}
            Middle::Reply => self.toggle_writing(session),
            Middle::Goto | Middle::View => {
                let message = shown(session).and_then(|at| session.game.state.messages.get(at));
                if let Some(message) = message.cloned() {
                    let (asked, seen) = target::go(session, &message, self.seen);
                    self.requests.extend(asked);
                    self.seen = seen;
                }
            }
        }
    }

    /// The keys the original hands to the messages wherever the player is. Says whether it was one.
    fn key(&mut self, key: Key, input: &Input, session: &mut Session) -> bool {
        let reading = self.writing.is_none();
        match key {
            Key::Down => self.press(Choice::Next, input.mods.shift, session),
            Key::Up => self.press(Choice::Previous, input.mods.shift, session),
            Key::Enter => self.press(Choice::Middle, false, session),
            Key::Home if reading => self.step(session, false, true),
            Key::End if reading => {
                read_all(session);
                self.seen = false;
            }
            Key::Home | Key::End => {}
            _ => return false,
        }
        true
    }

    fn button_at(&self, at: Point, places: &Places) -> Option<Choice> {
        let choices = [Choice::Previous, Choice::Middle, Choice::Next];
        let hit = places.buttons.iter().position(|area| area.contains(at));
        let delete = || {
            let over = Writing::delete_button(places.text).contains(at);
            (self.writing.is_some() && over).then_some(Choice::Delete)
        };
        hit.map(|i| choices[i]).or_else(delete)
    }

    fn mouse(&mut self, input: &Input, places: &Places, session: &mut Session) {
        if let Some(writing) = &mut self.writing {
            if self.held.is_none() && writing.mouse(input, places.text) {
                return;
            }
        }
        let over = self.button_at(input.at, places);
        match input.event {
            Event::Press(Button::Left) | Event::Double(Button::Left) => {
                if let Some(mark) = self.mark_at(input.at, places, session) {
                    self.click_mark(mark, session);
                } else if let Some(choice) = over.filter(|c| self.is_enabled(*c, session)) {
                    self.held = Some((choice, true));
                }
            }
            Event::Move => {
                if let Some((choice, on)) = &mut self.held {
                    *on = over == Some(*choice);
                }
            }
            Event::Release(Button::Left) => {
                if let Some((choice, _)) = self.held.take() {
                    if over == Some(choice) {
                        self.press(choice, input.mods.shift, session);
                    }
                }
            }
            _ => {}
        }
    }

    fn draw_title(
        &mut self,
        canvas: &mut Canvas,
        places: &Places,
        world: &World,
        session: &Session,
    ) {
        let (game, view) = (&session.game, &session.view);
        let title = places.title;
        thin_frame(canvas, title, false);
        let mut text = self.title(world, session);
        while FONT.width(&text) > title.width() - BESIDE_TITLE && text.pop().is_some() {}
        canvas.text_in(title, &text, FONT, TEXT);
        if self.marks.is_none() {
            self.marks = Marks::new(&world.art);
        }
        if let (Some(marks), None) = (&self.marks, &self.writing) {
            if let Some(at) = shown(session) {
                let middle = title.top + (title.height() - 11) / 2;
                marks.draw_filter(canvas, Point::new(middle, middle), is_filtered(game, at));
            }
            if any_filtered(game) {
                let left = title.right - title.height() - 1;
                canvas.fill(Rect::at(left, title.top, 1, title.height()), SHADOW);
                canvas.fill(Rect::at(left + 1, title.top, 1, title.height()), HILITE);
                let top = title.top + (title.height() - 15) / 2;
                let at = Point::new(title.right - (title.bottom - top), top);
                marks.draw_glass(canvas, at, view.filtered_messages);
            }
        }
        if has_others(game) {
            let top = title.top + (title.height() - 7) / 2;
            marks::draw_letter(canvas, &world.art, Point::new(title.right - LETTER, top));
        }
    }

    /// The long message that is shown, if it is one, with the scroll bar set for it.
    fn long(&mut self, places: &Places, world: &World, session: &Session) -> Option<Long> {
        let long = Long::of(&text(world, session), places)?;
        if self.scrolled != session.view.message {
            self.scrolled = session.view.message;
            self.scroll.at = 0;
        }
        // The field scrolls until its last line is the top one, as if empty lines followed.
        let fits = Long::fits(places);
        self.scroll.shown = fits;
        self.scroll.hundredths = true;
        self.scroll.total = i32::try_from(long.lines.len()).unwrap_or(0) + fits - 1;
        self.scroll.go(self.scroll.at);
        Some(long)
    }

    fn draw_message(
        &mut self,
        canvas: &mut Canvas,
        places: &Places,
        world: &World,
        session: &Session,
    ) {
        let area = places.text;
        let row = |canvas: &mut Canvas, row: i32, line: &str| {
            canvas.text(area.left, area.top + row * FONT.height(), line, FONT, TEXT);
        };
        if let Some(long) = self.long(places, world, session) {
            canvas.fill(places.frame, FACE);
            canvas.frame(places.frame, TEXT);
            self.scroll.draw(canvas, long.bar);
            let from = usize::try_from(self.scroll.at).unwrap_or(0);
            let fits = usize::try_from(self.scroll.shown).unwrap_or(0);
            for (at, line) in (0..).zip(long.lines.iter().skip(from).take(fits)) {
                row(canvas, at, line);
            }
            return;
        }
        let (game, view) = (&session.game, &session.view);
        let (ours, _) = counts(game);
        let filtered = shown(session).is_some_and(|at| is_filtered(game, at));
        if filtered || (view.message.is_none() && ours > 0) {
            slant::draw(canvas, area, FILTERED, HILITE);
        }
        for (at, line) in (0..).zip(lines(&text(world, session), FONT, area.width())) {
            row(canvas, at, &line);
        }
    }

    fn draw_buttons(&self, canvas: &mut Canvas, places: &Places, session: &Session) {
        let labels = ["Prev", self.middle(session).label(), "Next"];
        let choices = [Choice::Previous, Choice::Middle, Choice::Next];
        let delete = (
            Choice::Delete,
            "Delete",
            Writing::delete_button(places.text),
        );
        let three = choices.into_iter().zip(labels).zip(places.buttons);
        let three = three.map(|((choice, label), area)| (choice, label, area));
        for (choice, label, area) in three.chain(self.writing.is_some().then_some(delete)) {
            let state = State {
                down: self.held == Some((choice, true)),
                focused: self.held == Some((choice, true)),
                disabled: !self.is_enabled(choice, session),
                default: false,
            };
            push_button(canvas, area, label, BUTTON_FONT, state, HILITE);
        }
    }
}

impl Pane for MessagesPane {
    fn draw(&mut self, canvas: &mut Canvas, size: Size, world: &World) {
        let Some(session) = &world.session else {
            return;
        };
        self.settle(session);
        let places = Places::new(size);
        self.draw_title(canvas, &places, world, session);
        let Rect {
            left,
            top,
            right,
            bottom,
        } = places.frame;
        thin_frame(canvas, Rect::new(left, top, right - 1, bottom - 1), true);
        match &self.writing {
            Some(writing) => writing.draw(canvas, places.text),
            None => self.draw_message(canvas, &places, world, session),
        }
        self.draw_buttons(canvas, &places, session);
    }

    fn handle(&mut self, input: &Input, size: Size, world: &mut World) -> Answer {
        if let Some(session) = &world.session {
            self.settle(session);
        }
        let places = Places::new(size);
        if self.scrolls(input, &places, world) {
            return Answer::Nothing;
        }
        let Some(session) = &mut world.session else {
            return Answer::Nothing;
        };
        let writes = self.writing.as_ref().is_some_and(Writing::has_keyboard);
        match (input.event, &mut self.writing) {
            (Event::Key(_) | Event::Text(_), _) if self.put_away => {}
            (Event::Key(key), Some(writing)) if writes => writing.key(key, input, places.text),
            (Event::Text(letter), Some(writing)) if writes => writing.write(letter, places.text),
            (Event::Key(key), _) => {
                self.key(key, input, session);
            }
            (Event::Text(_) | Event::Tick | Event::Wheel(_), _) => {}
            _ => self.mouse(input, &places, session),
        }
        Answer::Nothing
    }

    fn pointer(&self, at: Point, size: Size, world: &World) -> Option<&'static str> {
        let session = world.session.as_ref()?;
        let places = Places::new(size);
        if self.mark_at(at, &places, session).is_some() {
            return Some(pointer::HAND);
        }
        (self.writing.is_some() && Writing::over_field(places.text, at)).then_some(BEAM)
    }

    fn request(&mut self) -> Option<Request> {
        self.requests.pop_front()
    }

    fn has_keyboard(&self) -> bool {
        self.put_away || self.writing.as_ref().is_some_and(Writing::has_keyboard)
    }

    fn took_keyboard(&self) -> bool {
        self.has_keyboard() || self.held.is_some()
    }

    fn blur(&mut self) {
        self.put_away = false;
        if let Some(writing) = &mut self.writing {
            writing.blur();
        }
    }
}

impl MessagesPane {
    /// Hands the scroll bar of a long message what happens on it. Says whether it took it.
    fn scrolls(&mut self, input: &Input, places: &Places, world: &World) -> bool {
        let reading = self.writing.is_none() && self.held.is_none();
        let Some(session) = world.session.as_ref().filter(|_| reading) else {
            return false;
        };
        let Some(long) = self.long(places, world, session) else {
            return false;
        };
        let on_it = input.pressed() && long.bar.contains(input.at);
        if !on_it && !self.scroll.is_held() {
            return false;
        }
        self.scroll.handle(input, long.bar);
        input.event != Event::Tick
    }
}

/// What stands in the frame: the message, a letter, or why there is nothing to read.
fn text(world: &World, session: &Session) -> String {
    let (game, view) = (&session.game, &session.view);
    let (ours, _) = counts(game);
    let filtered = shown(session).is_some_and(|at| is_filtered(game, at));
    match view.message {
        None if ours > 0 => world.text(ALL_FILTERED).to_string(),
        None => String::new(),
        Some(at) if at >= ours => letter(game, at - ours),
        Some(_) if filtered && !view.filtered_messages => world.text(KIND_FILTERED).to_string(),
        Some(at) => game
            .state
            .messages
            .get(at)
            .map_or_else(String::new, |message| {
                wording::wording(world, game, message)
            }),
    }
}

/// A letter of another player as it is shown: who wrote it, to whom, and what.
fn letter(game: &Game, at: usize) -> String {
    let Some(letter) = game.state.player_messages.get(at) else {
        return String::new();
    };
    let name = |player: i16| the_race(game, usize::try_from(player).unwrap_or(0));
    let to = match letter.to {
        0 => EVERYBODY.to_string(),
        to => name(to - 1),
    };
    format!("{FROM}{}\n{TO}{to}\n{}", name(letter.from), letter.text)
}

/// The people of a race as a list names them: "The" before those that have a name.
pub(super) fn the_race(game: &Game, player: usize) -> String {
    let name = game.race_name(player, true);
    let named = game.state.players.get(player);
    if named.is_some_and(|player| !player.name.is_empty()) {
        format!("The {name}")
    } else {
        name
    }
}

/// A text of the original with each `%d`, `%ld`, `%s` or `%c` replaced by the next of `values`.
pub(super) fn fill(pattern: &str, values: &[&str]) -> String {
    let mut values = values.iter();
    let mut text = String::new();
    let mut letters = pattern.chars().peekable();
    while let Some(letter) = letters.next() {
        if letter != '%' {
            text.push(letter);
        } else if letters.next_if_eq(&'%').is_some() {
            text.push('%');
        } else {
            letters.next_if_eq(&'l');
            letters.next();
            text.push_str(values.next().copied().unwrap_or(""));
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session() -> Option<Session> {
        let game = steps::tests::game(&[0x35], &[], 0)?;
        let view = crate::view::View::new(&game);
        Some(Session {
            name: String::new(),
            game,
            view,
            origin: crate::world::Origin::default(),
        })
    }

    #[test]
    fn the_field_keeps_the_keyboard_when_it_is_put_away() {
        let Some(mut session) = session() else {
            return;
        };
        let mut pane = MessagesPane::default();
        pane.toggle_writing(&mut session);
        assert!(pane.writing.is_some() && pane.has_keyboard());
        pane.toggle_writing(&mut session);
        assert!(pane.writing.is_none() && pane.has_keyboard());
        pane.press(Choice::Next, false, &mut session);
        assert!(!pane.has_keyboard());
    }

    #[test]
    fn another_turn_ends_the_writing() {
        let Some(mut session) = session() else {
            return;
        };
        let mut pane = MessagesPane::default();
        pane.settle(&session);
        pane.toggle_writing(&mut session);
        pane.settle(&session);
        assert!(pane.writing.is_some());
        session.game.state.turn += 1;
        pane.settle(&session);
        assert!(pane.writing.is_none() && !pane.has_keyboard());
    }
}
