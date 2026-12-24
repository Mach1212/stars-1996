//! The boxes that say something or ask a question, as Windows 3.11 lays them out: white, in the
//! system font, with an icon at the left when there is one.

use super::desk::{Answer, Frame, Reply, Window};
use super::look::{mark, push_button_with, State, HILITE, TEXT};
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
/// question, an exclamation mark for a warning.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Hand,
    Question,
    Exclamation,
}

/// The warning's yellow disk: how far from the left its black rim starts in each of its rows,
/// from the top to the middle.
const DISK: [i32; 16] = [12, 9, 7, 6, 5, 4, 3, 2, 2, 1, 1, 1, 0, 0, 0, 0];
const YELLOW: Color = Color(255, 255, 0);
/// The dot of its mark, as the rows it starts in and how far from the middle each reaches.
const DOT: [i32; 8] = [1, 3, 3, 4, 4, 3, 3, 1];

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
const GAP: i32 = 18;
const MARGIN: i32 = 18;
const ICON: i32 = 32;
/// The text is this far from the top, and the buttons this far below it.
const TOP: i32 = 16;
const ABOVE_BUTTONS: i32 = 22;
const BOTTOM: i32 = 9;
/// What a box with an icon leaves at the right of its text and below its buttons, as measured on
/// the original's.
const RIGHT_OF_TEXT: i32 = 17;
const BOTTOM_WITH_ICON: i32 = 10;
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

    /// Says that something cannot be done.
    #[must_use]
    pub fn stop(text: impl Into<String>) -> Answer {
        Self::new(text, Buttons::Ok).with_icon(Icon::Hand).open()
    }

    /// Asks something that Yes or No answers.
    #[must_use]
    pub fn question(text: impl Into<String>) -> Answer {
        let question = Self::new(text, Buttons::YesNo);
        question.with_icon(Icon::Question).open()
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

    /// How much room the text takes. Windows counts the space a line was broken at as part of
    /// the line.
    fn text_size(&self) -> Size {
        let lines = self.lines();
        let last = lines.len().saturating_sub(1);
        let broken = |at: usize| if at < last { FONT.width(" ") } else { 0 };
        let widths = lines.iter().enumerate();
        let width = widths.map(|(at, line)| FONT.width(line) + broken(at)).max();
        let count = i32::try_from(lines.len()).unwrap_or(1);
        Size::new(width.unwrap_or(0), count * FONT.height())
    }

    /// Where the first line of the text begins: at the top, or so that a text lower than the
    /// icon stands beside its middle.
    fn text_top(&self) -> i32 {
        let icon = if self.icon.is_some() { ICON } else { 0 };
        TOP + (icon - self.text_size().height).max(0) / 2
    }

    fn buttons_top(&self) -> i32 {
        let shown = self.text_size().height;
        let icon = if self.icon.is_some() { ICON } else { 0 };
        TOP + shown.max(icon) + ABOVE_BUTTONS
    }

    fn button(&self, i: usize) -> Rect {
        let count = i32::try_from(self.buttons.len()).unwrap_or(1);
        let all = count * BUTTON.width + (count - 1) * GAP;
        // On the grid of two pixels, like the rest of the box.
        let left = ((self.size().width - all) / 2 + 1) / 2 * 2;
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
        let text = self.text_left() + self.text_size().width;
        // Windows lays a box out in units of two pixels.
        let (text, bottom) = match self.icon {
            Some(_) => ((text + RIGHT_OF_TEXT) / 2 * 2, BOTTOM_WITH_ICON),
            None => (text + 20, BOTTOM),
        };
        Size::new(
            text.max(buttons + 2 * MARGIN),
            self.buttons_top() + BUTTON.height + bottom,
        )
    }

    /// Windows lays a box out in units of two pixels: what is inside its frame begins on one, at
    /// the middle of the screen or just after it.
    fn place(&self, _world: &World) -> Option<Point> {
        let size = self.size();
        let (side, top, bottom) = Frame::Dialog.margins();
        let even = |inside: i32| (inside + 1) / 2 * 2;
        let x = (SCREEN.width - size.width - 2 * side) / 2;
        let y = (SCREEN.height - size.height - top - bottom) / 2;
        Some(Point::new(even(x + side) - side, even(y + top) - top))
    }

    fn draw(&mut self, canvas: &mut Canvas, _world: &World) {
        let size = self.size();
        canvas.fill(Rect::at(0, 0, size.width, size.height), HILITE);
        if let Some(icon) = self.icon {
            draw_icon(canvas, icon, Rect::at(MARGIN, TOP, ICON, ICON));
        }
        let (left, top) = (self.text_left(), self.text_top());
        for (i, line) in (0..).zip(self.lines()) {
            canvas.text(left, top + i * FONT.height(), &line, FONT, TEXT);
        }
        for (i, (label, _)) in self.buttons.iter().enumerate() {
            let state = State {
                default: i == self.focus,
                focused: i == self.focus,
                down: self.held == Some((i, true)),
                disabled: false,
            };
            push_button_with(canvas, self.button(i), label, FONT, state, HILITE);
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
            let font = Font::System;
            let x = area.left + (area.width() - font.width("?")) / 2;
            canvas.text(x, area.top + 6, "?", font, HILITE);
        }
        Icon::Exclamation => {
            let rim = |row: i32| DISK[usize::try_from(row.min(ICON - 1 - row)).unwrap_or(0)];
            let across = |row: i32, from: i32| {
                Rect::new(
                    area.left + from,
                    area.top + row,
                    area.right - from,
                    area.top + row + 1,
                )
            };
            for row in 0..ICON {
                canvas.fill(across(row, rim(row)), TEXT);
                // The yellow begins where the rim of the row nearer the edge began.
                let outer = if row < ICON / 2 { row - 1 } else { row + 1 };
                if (0..ICON).contains(&outer) {
                    canvas.fill(across(row, rim(outer).max(rim(row) + 1)), YELLOW);
                }
            }
            let middle = area.left + ICON / 2;
            canvas.fill(
                Rect::new(middle - 4, area.top + 3, middle + 4, area.top + 21),
                TEXT,
            );
            for (row, half) in (22..).zip(DOT) {
                let y = area.top + row;
                canvas.fill(Rect::new(middle - half, y, middle + half, y + 1), TEXT);
            }
        }
    }
}
