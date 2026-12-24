//! The boxes that say something or ask a question.

use super::desk::{Answer, Reply, Window};
use super::form::Align;
use super::look::{mark, push_button, State};
use super::text::lines;
use crate::gfx::{Canvas, Font, Rect, Size};
use crate::input::{Event, Input, Key};
use crate::world::World;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Buttons {
    Ok,
    OkCancel,
    YesNo,
    YesNoCancel,
}

pub struct MessageBox {
    text: String,
    buttons: Vec<(&'static str, Reply)>,
    focus: usize,
    held: Option<(usize, bool)>,
}

const BUTTON: Size = Size::new(77, 25);
const GAP: i32 = 10;
const MARGIN: i32 = 20;
const WIDEST: i32 = 480;

impl MessageBox {
    #[must_use]
    pub fn new(text: impl Into<String>, buttons: Buttons) -> Self {
        let (ok, cancel) = (("OK", Reply::Ok), ("Cancel", Reply::Cancel));
        let (yes, no) = (("&Yes", Reply::Yes), ("&No", Reply::No));
        Self {
            text: text.into(),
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
        Answer::Open(Box::new(Self::new(text, buttons)))
    }

    fn text_size(&self) -> Size {
        let lines = lines(&self.text, Font::Dialog, WIDEST);
        let width = lines.iter().map(|line| Font::Dialog.width(line)).max();
        let count = i32::try_from(lines.len()).unwrap_or(1);
        Size::new(width.unwrap_or(0), count * Font::Dialog.height())
    }

    fn button(&self, i: usize) -> Rect {
        let count = i32::try_from(self.buttons.len()).unwrap_or(1);
        let all = count * BUTTON.width + (count - 1) * GAP;
        let left = (self.size().width - all) / 2;
        let i = i32::try_from(i).unwrap_or(0);
        let top = MARGIN + self.text_size().height + MARGIN - 4;
        Rect::at(
            left + i * (BUTTON.width + GAP),
            top,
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
        "Stars!".to_string()
    }

    fn size(&self) -> Size {
        let count = i32::try_from(self.buttons.len()).unwrap_or(1);
        let text = self.text_size();
        let buttons = count * BUTTON.width + (count - 1) * GAP;
        Size::new(
            text.width.max(buttons) + 2 * MARGIN,
            text.height + 3 * MARGIN - 10 + BUTTON.height,
        )
    }

    fn draw(&mut self, canvas: &mut Canvas, _world: &World) {
        let size = self.text_size();
        let area = Rect::at(MARGIN, MARGIN, self.size().width - 2 * MARGIN, size.height);
        super::form::wrapped(
            canvas,
            area,
            &escaped(&self.text),
            Align::Left,
            super::look::TEXT,
        );
        for (i, (label, _)) in self.buttons.iter().enumerate() {
            let state = State {
                default: i == self.focus,
                focused: i == self.focus,
                down: self.held == Some((i, true)),
                disabled: false,
                face_behind: false,
            };
            push_button(canvas, self.button(i), label, state);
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

/// `&` stands for itself in a message.
fn escaped(text: &str) -> String {
    text.replace('&', "&&")
}
