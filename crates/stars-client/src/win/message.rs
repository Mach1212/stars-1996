//! The boxes that say something or ask a question, as Windows 3.11 lays them out: white, in the
//! system font, with an icon at the left.

use super::desk::{Answer, Frame, Reply, Window};
use super::look::{mark, push_button, State, HILITE, TEXT};
use super::text::lines;
use crate::gfx::{Canvas, Color, Font, Path, Point, Rect, Size, SCREEN};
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
/// question, an exclamation mark for a warning, an i for what is good to know.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Hand,
    Question,
    Exclamation,
    Information,
}

/// The question mark above its dot, in the icon.
const HOOK: [(i32, i32); 16] = [
    (9, 12),
    (9, 7),
    (11, 4),
    (13, 3),
    (19, 3),
    (21, 4),
    (23, 7),
    (23, 12),
    (19, 19),
    (19, 21),
    (13, 21),
    (13, 18),
    (17, 12),
    (17, 9),
    (15, 9),
    (15, 12),
];

/// The strokes of the word on the stop sign, letter by letter, in the icon.
const STOP: [Rect; 17] = [
    Rect::at(7, 10, 2, 1),
    Rect::at(6, 11, 1, 4),
    Rect::at(9, 11, 1, 2),
    Rect::at(7, 15, 2, 1),
    Rect::at(9, 16, 1, 5),
    Rect::at(6, 18, 1, 3),
    Rect::at(7, 21, 2, 1),
    Rect::at(11, 10, 5, 1),
    Rect::at(13, 11, 1, 11),
    Rect::at(18, 10, 2, 1),
    Rect::at(17, 11, 1, 10),
    Rect::at(20, 11, 1, 10),
    Rect::at(18, 21, 2, 1),
    Rect::at(23, 10, 3, 1),
    Rect::at(23, 11, 1, 11),
    Rect::at(26, 11, 1, 4),
    Rect::at(24, 15, 2, 1),
];

/// The dot below a question mark and an exclamation mark, in the icon.
const DOT: Rect = Rect::new(12, 22, 20, 30);

pub struct MessageBox {
    title: String,
    text: String,
    icon: Icon,
    buttons: Vec<(&'static str, Reply)>,
    focus: usize,
    held: Option<(usize, bool)>,
}

const FONT: Font = Font::System;
const BUTTON: Size = Size::new(58, 28);
const GAP: i32 = 17;
const MARGIN: i32 = 18;
const ICON: i32 = 32;
/// The text is this far from the top, and the buttons this far below it.
const TOP: i32 = 16;
const ABOVE_BUTTONS: i32 = 22;
/// What a box leaves at the right of its text and below its buttons, as measured on the original's.
const RIGHT_OF_TEXT: i32 = 17;
const BOTTOM: i32 = 10;
const TEXT_LEFT: i32 = MARGIN + ICON + MARGIN;
/// A box is at most five eighths of the screen wide.
const WIDEST: i32 = SCREEN.width * 5 / 8;

impl MessageBox {
    #[must_use]
    pub fn new(icon: Icon, text: impl Into<String>, buttons: Buttons) -> Self {
        let (ok, cancel) = (("OK", Reply::Ok), ("Cancel", Reply::Cancel));
        let (yes, no) = (("&Yes", Reply::Yes), ("&No", Reply::No));
        Self {
            title: "Stars!".to_string(),
            text: text.into(),
            icon,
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

    /// Says that something cannot be done.
    #[must_use]
    pub fn stop(text: impl Into<String>) -> Answer {
        Self::new(Icon::Hand, text, Buttons::Ok).open()
    }

    /// Says that something was done.
    #[must_use]
    pub fn inform(text: impl Into<String>) -> Answer {
        Self::new(Icon::Information, text, Buttons::Ok).open()
    }

    /// Asks something that Yes or No answers.
    #[must_use]
    pub fn question(text: impl Into<String>) -> Answer {
        Self::new(Icon::Question, text, Buttons::YesNo).open()
    }

    #[must_use]
    pub fn titled(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    #[must_use]
    pub fn open(self) -> Answer {
        Answer::Open(Box::new(self))
    }

    fn lines(&self) -> Vec<String> {
        let widest = WIDEST - TEXT_LEFT - 20;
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
        TOP + (ICON - self.text_size().height).max(0) / 2
    }

    fn buttons_top(&self) -> i32 {
        TOP + self.text_size().height.max(ICON) + ABOVE_BUTTONS
    }

    fn button(&self, i: usize) -> Rect {
        let count = i32::try_from(self.buttons.len()).unwrap_or(1);
        let all = count * BUTTON.width + (count - 1) * GAP;
        let i = i32::try_from(i).unwrap_or(0);
        let left = (self.size().width - all) / 2 + i * (BUTTON.width + GAP);
        Rect::at(
            // On the grid of two pixels, like the rest of the box.
            (left + 1) / 2 * 2,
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

    fn closes(&self) -> bool {
        self.buttons
            .iter()
            .any(|(_, reply)| *reply == Reply::Cancel)
    }

    fn size(&self) -> Size {
        let count = i32::try_from(self.buttons.len()).unwrap_or(1);
        let buttons = count * BUTTON.width + (count - 1) * GAP;
        // Windows lays a box out in units of two pixels.
        let text = (TEXT_LEFT + self.text_size().width + RIGHT_OF_TEXT) / 2 * 2;
        Size::new(
            text.max(buttons + 2 * MARGIN),
            self.buttons_top() + BUTTON.height + BOTTOM,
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
        draw_icon(canvas, self.icon, Rect::at(MARGIN, TOP, ICON, ICON));
        let top = self.text_top();
        for (i, line) in (0..).zip(self.lines()) {
            canvas.text(TEXT_LEFT, top + i * FONT.height(), &line, FONT, TEXT);
        }
        for (i, (label, _)) in self.buttons.iter().enumerate() {
            let state = State {
                default: i == self.focus,
                focused: i == self.focus,
                down: self.held == Some((i, true)),
                disabled: false,
            };
            push_button(canvas, self.button(i), label, FONT, state, HILITE);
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
            // Without a Cancel button Escape does nothing, as in Windows 3.1.
            Event::Key(Key::Escape) => {
                let cancel = self.buttons.iter().position(|(_, r)| *r == Reply::Cancel);
                if let Some(i) = cancel {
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

/// The system's icons, drawn: the stop sign, and the marks on their disks.
pub(crate) fn draw_icon(canvas: &mut Canvas, icon: Icon, area: Rect) {
    match icon {
        Icon::Hand => {
            #[allow(clippy::cast_precision_loss)]
            let at = |x: i16, y: i16| {
                (
                    area.left as f32 + f32::from(x),
                    area.top as f32 + f32::from(y),
                )
            };
            let corners = [
                (9, 1),
                (23, 1),
                (31, 9),
                (31, 23),
                (23, 31),
                (9, 31),
                (1, 23),
                (1, 9),
            ];
            let sign = corners.map(|(x, y)| at(x, y)).to_vec();
            canvas.fill_path(&Path::new(vec![sign]), Color(128, 0, 0));
            for stroke in STOP {
                canvas.fill(stroke.shift(area.left, area.top), HILITE);
            }
        }
        Icon::Question => {
            disk(canvas, area, Color(0, 128, 0));
            canvas.fill_ellipse(DOT.shift(area.left, area.top), HILITE);
            let hook = HOOK.map(|(x, y)| Point::new(area.left + x, area.top + y));
            canvas.fill_polygon(&hook, HILITE);
        }
        Icon::Exclamation => {
            disk(canvas, area, Color(255, 255, 0));
            canvas.fill_ellipse(DOT.shift(area.left, area.top), TEXT);
            canvas.fill(Rect::at(area.left + 12, area.top + 3, 8, 18), TEXT);
        }
        Icon::Information => {
            disk(canvas, area, Color::DARK_BLUE);
            canvas.fill_ellipse(Rect::at(area.left + 12, area.top + 2, 8, 7), HILITE);
            for part in [(11, 11, 9, 2), (14, 13, 6, 12), (11, 25, 12, 3)] {
                let part = Rect::at(part.0, part.1, part.2, part.3);
                canvas.fill(part.shift(area.left, area.top), HILITE);
            }
        }
    }
}

/// The disk with a black rim that a mark stands on.
fn disk(canvas: &mut Canvas, area: Rect, color: Color) {
    canvas.fill_ellipse(area, TEXT);
    canvas.fill_ellipse(area.grow(-1, -1), color);
}
