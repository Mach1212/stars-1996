//! The boxes that say something or ask a question, as Windows 3.11 lays them out: white, in the
//! system font, with an icon at the left when there is one.

use super::desk::{Answer, Reply, Window};
use super::look::{mark, push_button_in, State, HILITE, TEXT};
use super::text::lines;
use crate::gfx::{Canvas, Color, Font, Point, Rect, Size, SCREEN};
use crate::input::{Event, Input, Key};
use crate::world::World;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Buttons {
    Ok,
    OkCancel,
    YesNo,
    YesNoCancel,
}

/// The picture at the left of a box: a stop sign for what cannot be, a question mark for a
/// question.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Hand,
    Question,
}

pub struct MessageBox {
    title: String,
    text: String,
    icon: Option<Icon>,
    buttons: Vec<(&'static str, Reply)>,
    focus: usize,
    held: Option<(usize, bool)>,
}

const FONT: Font = Font::System;
const BUTTON: Size = Size::new(58, 28);
const GAP: i32 = 16;
const MARGIN: i32 = 18;
const ICON: i32 = 32;
/// The text is this far from the top, and the buttons this far below it.
const TOP: i32 = 16;
const ABOVE_BUTTONS: i32 = 22;
const BOTTOM: i32 = 9;
/// A box is at most five eighths of the screen wide.
const WIDEST: i32 = SCREEN.width * 5 / 8;

impl MessageBox {
    #[must_use]
    pub fn new(text: impl Into<String>, buttons: Buttons) -> Self {
        let (ok, cancel) = (("OK", Reply::Ok), ("Cancel", Reply::Cancel));
        let (yes, no) = (("&Yes", Reply::Yes), ("&No", Reply::No));
        Self {
            title: "Stars!".to_string(),
            text: text.into(),
            icon: None,
            buttons: match buttons {
                Buttons::Ok => vec![ok],
                Buttons::OkCancel => vec![ok, cancel],
                Buttons::YesNo => vec![yes, no],
                Buttons::YesNoCancel => vec![yes, no, cancel],
            },
            focus: 0,
            held: None,
        }
    }

    /// An [`Answer`] that opens it.
    #[must_use]
    pub fn answer(text: impl Into<String>, buttons: Buttons) -> Answer {
        Self::new(text, buttons).open()
    }

    #[must_use]
    pub fn titled(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    #[must_use]
    pub fn with_icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    #[must_use]
    pub fn open(self) -> Answer {
        Answer::Open(Box::new(self))
    }

    fn text_left(&self) -> i32 {
        match self.icon {
            Some(_) => MARGIN + ICON + MARGIN,
            None => MARGIN,
        }
    }

    fn lines(&self) -> Vec<String> {
        let widest = WIDEST - 2 * 5 - self.text_left() - 20;
        lines(&self.text, FONT, widest)
    }

    fn text_size(&self) -> Size {
        let lines = self.lines();
        let width = lines.iter().map(|line| FONT.width(line)).max();
        let count = i32::try_from(lines.len()).unwrap_or(1);
        Size::new(width.unwrap_or(0), count * FONT.height())
    }

    fn buttons_top(&self) -> i32 {
        let shown = self.text_size().height;
        let icon = if self.icon.is_some() { ICON } else { 0 };
        TOP + shown.max(icon) + ABOVE_BUTTONS
    }

    fn button(&self, i: usize) -> Rect {
        let count = i32::try_from(self.buttons.len()).unwrap_or(1);
        let all = count * BUTTON.width + (count - 1) * GAP;
        let left = (self.size().width - all) / 2;
        let i = i32::try_from(i).unwrap_or(0);
        Rect::at(
            left + i * (BUTTON.width + GAP),
            self.buttons_top(),
            BUTTON.width,
            BUTTON.height,
        )
    }

    fn close(&self, i: usize) -> Answer {
        Answer::Close(self.buttons[i].1.clone())
    }
}

impl Window for MessageBox {
    fn title(&self, _world: &World) -> String {
        self.title.clone()
    }

    fn size(&self) -> Size {
        let count = i32::try_from(self.buttons.len()).unwrap_or(1);
        let buttons = count * BUTTON.width + (count - 1) * GAP;
        let text = self.text_left() + self.text_size().width + 20;
        Size::new(
            text.max(buttons + 2 * MARGIN),
            self.buttons_top() + BUTTON.height + BOTTOM,
        )
    }

    fn draw(&mut self, canvas: &mut Canvas, _world: &World) {
        let size = self.size();
        canvas.fill(Rect::at(0, 0, size.width, size.height), HILITE);
        if let Some(icon) = self.icon {
            draw_icon(canvas, icon, Rect::at(MARGIN, TOP, ICON, ICON));
        }
        let left = self.text_left();
        for (i, line) in (0..).zip(self.lines()) {
            canvas.text(left, TOP + i * FONT.height(), &line, FONT, TEXT);
        }
        for (i, (label, _)) in self.buttons.iter().enumerate() {
            let state = State {
                default: i == self.focus,
                focused: i == self.focus,
                down: self.held == Some((i, true)),
                disabled: false,
            };
            push_button_in(canvas, self.button(i), label, FONT, state);
        }
    }

    fn handle(&mut self, input: &Input, _world: &mut World) -> Answer {
        let over = (0..self.buttons.len()).find(|i| self.button(*i).contains(input.at));
        let count = self.buttons.len();
        match input.event {
            _ if input.pressed() => {
                if let Some(i) = over {
                    self.focus = i;
                    self.held = Some((i, true));
                }
            }
            Event::Move => {
                if let Some((i, on)) = &mut self.held {
                    *on = over == Some(*i);
                }
            }
            Event::Release(_) => {
                if let Some((i, _)) = self.held.take() {
                    if over == Some(i) {
                        return self.close(i);
                    }
                }
            }
            Event::Key(Key::Enter | Key::Char(' ')) => return self.close(self.focus),
            Event::Key(Key::Tab | Key::Right | Key::Down) => self.focus = (self.focus + 1) % count,
            Event::Key(Key::Left | Key::Up) => self.focus = (self.focus + count - 1) % count,
            Event::Key(Key::Escape) => {
                let cancel = self.buttons.iter().position(|(_, r)| *r == Reply::Cancel);
                if let Some(i) = cancel.or((count == 1).then_some(0)) {
                    return self.close(i);
                }
            }
            Event::Key(Key::Char(letter)) => {
                let marked = |(label, _): &(&str, Reply)| mark(label) == Some(letter);
                if let Some(i) = self.buttons.iter().position(marked) {
                    return self.close(i);
                }
            }
            _ => {}
        }
        Answer::Nothing
    }
}

/// The system's icons, drawn: the stop sign and the question mark in its green ring.
fn draw_icon(canvas: &mut Canvas, icon: Icon, area: Rect) {
    match icon {
        Icon::Hand => {
            let Rect {
                left,
                top,
                right,
                bottom,
            } = area;
            let corner = 9;
            let points = [
                Point::new(left + corner, top),
                Point::new(right - 1 - corner, top),
                Point::new(right - 1, top + corner),
                Point::new(right - 1, bottom - 1 - corner),
                Point::new(right - 1 - corner, bottom - 1),
                Point::new(left + corner, bottom - 1),
                Point::new(left, bottom - 1 - corner),
                Point::new(left, top + corner),
            ];
            canvas.fill_polygon(&points, Color(128, 0, 0));
            let label = "STOP";
            let font = Font::Arial8Bold;
            let x = area.left + (area.width() - font.width(label)) / 2;
            canvas.text(x, area.top + 9, label, font, HILITE);
        }
        Icon::Question => {
            canvas.fill_ellipse(area, TEXT);
            canvas.fill_ellipse(area.grow(-1, -1), Color(0, 128, 0));
            let font = Font::Arial10Bold;
            let x = area.left + (area.width() - font.width("?")) / 2;
            canvas.text(x, area.top + 6, "?", font, HILITE);
        }
    }
}
