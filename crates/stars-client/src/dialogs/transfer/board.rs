//! What the cargo and the ship transfer share: one template, two framed sides and arrows between them.

use crate::gfx::{Canvas, Font, Point, Rect, Size};
use crate::input::{Event, Input};
use crate::win::look::{game_arrow, thin_frame, Arrow, State, HILITE, TEXT};
use crate::win::Form;
use crate::world::World;

/// The template of both dialogs.
pub const TEMPLATE: u16 = 91;
pub const FONT: Font = Font::Arial8Bold;
/// How far a row is below the one before it.
pub const ROW: i32 = FONT.height() + 6;
/// How wide and high an arrow is.
const ARROW: i32 = FONT.height() + 3;
/// How long an arrow is held before it goes on by itself, and how long between its steps then, in
/// milliseconds.
const FIRST_REPEAT: f64 = 240.0;
const REPEAT: f64 = 80.0;
/// Under which name the place of the dialog is kept.
const PLACE: &str = "TransferDlg";

/// The buttons of the template. The original leaves it to Windows what they stand on.
#[must_use]
pub fn form(world: &World) -> Option<Form> {
    let mut form = Form::new(&world.art.pack().dialog(TEMPLATE).ok()?);
    form.paper = HILITE;
    Some(form)
}

/// How wide the widest quantity is taken to be.
#[must_use]
pub fn widest() -> i32 {
    Font::Arial8.width("888888kT")
}

/// The frame of the left or the right side in a dialog of a size.
#[must_use]
pub fn side(size: Size, right: bool) -> Rect {
    let (middle, margin) = (size.width / 2, FONT.height() + 7);
    if right {
        Rect::new(middle + margin, 4, size.width - 6, size.height - 4)
    } else {
        Rect::new(6, 4, middle - margin, size.height - 4)
    }
}

/// The top of a row of a side.
#[must_use]
pub fn row(side: Rect, row: i32) -> i32 {
    side.top + FONT.height() + 6 + row * ROW
}

/// Draws the frame of a side with its title, and the line between the sides.
pub fn frame(canvas: &mut Canvas, size: Size, area: Rect, title: &str) {
    canvas.fill(Rect::at(size.width / 2, 0, 1, size.height), TEXT);
    thin_frame(canvas, area, false);
    let bar = Rect::new(
        area.left + 1,
        area.top + 1,
        area.right - 1,
        area.top + FONT.height() + 3,
    );
    thin_frame(canvas, bar, false);
    canvas.text_in(bar, title, FONT, TEXT);
}

/// Writes the name of a row so that it ends `to` pixels into the side.
pub fn label(canvas: &mut Canvas, side: Rect, at: i32, to: i32, text: &str) {
    canvas.text_right(side.left + to, row(side, at), text, FONT, TEXT);
}

/// A quantity in a frame from `from` on, `wider` pixels wider than the widest.
pub fn figure(canvas: &mut Canvas, from: Point, wider: i32, text: &str) {
    let width = widest() + wider;
    let around = Rect::at(from.x - 2, from.y - 1, width + 4, FONT.height() + 2);
    thin_frame(canvas, around, false);
    canvas.text_right(from.x + width, from.y, text, FONT, TEXT);
}

/// Puts numbers where a text of the original has `%ld` or `%d`.
#[must_use]
pub fn filled(text: &str, numbers: &[i32]) -> String {
    let mut numbers = numbers.iter();
    let mut parts = text.split("%ld").flat_map(|part| part.split("%d"));
    let mut filled = parts.next().unwrap_or("").to_string();
    for part in parts {
        if let Some(number) = numbers.next() {
            filled.push_str(&number.to_string());
        }
        filled.push_str(part);
    }
    filled
}

/// How much an arrow moves at a time with the keys that are held.
#[must_use]
pub fn amount(input: &Input) -> i32 {
    match (input.mods.ctrl, input.mods.shift) {
        (true, true) => 1000,
        (true, false) => 100,
        (false, true) => 10,
        (false, false) => 1,
    }
}

/// Where the dialog was left, for [`crate::win::Window::place`].
#[must_use]
pub fn place(world: &World) -> Option<Point> {
    let text: String = world.settings.get(PLACE)?;
    let (x, y) = text.split_once(',')?;
    Some(Point::new(x.parse().ok()?, y.parse().ok()?))
}

pub fn keep_place(world: &mut World, corner: Point) {
    world
        .settings
        .set(PLACE, format!("{},{}", corner.x, corner.y));
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Held {
    pair: usize,
    right: bool,
    /// Whether the pointer is on it.
    on: bool,
    again: f64,
    amount: i32,
}

/// What an arrow does while the mouse holds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// It moves `amount` into the left side of a pair's row, or into the right one.
    Move {
        pair: usize,
        right: bool,
        amount: i32,
    },
    /// It was let go.
    Done,
}

/// The pairs of arrows between the sides.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Arrows {
    tops: Vec<Option<i32>>,
    /// Which of each pair have nothing to do, the left one first.
    pub dead: Vec<[bool; 2]>,
    held: Option<Held>,
}

impl Arrows {
    /// Pairs by the tops of their rows, with nothing for a row without one.
    #[must_use]
    pub fn new(tops: Vec<Option<i32>>) -> Self {
        Self {
            dead: vec![[false; 2]; tops.len()],
            tops,
            held: None,
        }
    }

    #[must_use]
    pub fn is_held(&self) -> bool {
        self.held.is_some()
    }

    fn area(top: i32, middle: i32, right: bool) -> Rect {
        let left = if right { middle } else { middle - ARROW + 1 };
        Rect::at(left, top, ARROW, ARROW)
    }

    /// The arrows from the first on, with their places.
    fn all(&self, middle: i32) -> impl Iterator<Item = (usize, bool, Rect)> + '_ {
        let pairs = self.tops.iter().enumerate();
        pairs.flat_map(move |(pair, top)| {
            let sides = top.iter().flat_map(|_| [false, true]);
            sides.filter_map(move |right| Some((pair, right, Self::area((*top)?, middle, right))))
        })
    }

    pub fn draw(&self, canvas: &mut Canvas, middle: i32) {
        for (pair, right, area) in self.all(middle) {
            let held = self.held.filter(|h| (h.pair, h.right) == (pair, right));
            let state = State {
                down: held.is_some_and(|h| h.on),
                disabled: self.dead[pair][usize::from(right)],
                ..State::default()
            };
            let arrow = if right { Arrow::Right } else { Arrow::Left };
            game_arrow(canvas, area, arrow, state);
        }
    }

    /// Follows the mouse and the time: an arrow steps when it is pressed, and again and again while
    /// it is held.
    pub fn handle(&mut self, input: &Input, middle: i32) -> Option<Step> {
        if input.pressed() {
            let pressed = |(pair, right, area): &(usize, bool, Rect)| {
                !self.dead[*pair][usize::from(*right)] && area.contains(input.at)
            };
            let (pair, right, _) = self.all(middle).find(pressed)?;
            let amount = amount(input);
            let again = input.now + FIRST_REPEAT;
            self.held = Some(Held {
                pair,
                right,
                on: true,
                again,
                amount,
            });
            return Some(Step::Move {
                pair,
                right,
                amount,
            });
        }
        let held = self.held.as_mut()?;
        if input.released() {
            self.held = None;
            return Some(Step::Done);
        }
        let top = self.tops[held.pair]?;
        held.on = Self::area(top, middle, held.right).contains(input.at);
        if !matches!(input.event, Event::Tick | Event::Move) || !held.on || input.now < held.again {
            return None;
        }
        held.again = input.now + REPEAT;
        Some(Step::Move {
            pair: held.pair,
            right: held.right,
            amount: held.amount,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::{Button, Mods};

    fn input(event: Event, x: i32, y: i32, now: f64) -> Input {
        Input {
            event,
            at: Point::new(x, y),
            screen: Point::new(x, y),
            mods: Mods {
                shift: true,
                ..Mods::default()
            },
            now,
        }
    }

    #[test]
    fn an_arrow_steps_at_once_and_goes_on_while_it_is_held() {
        let mut arrows = Arrows::new(vec![Some(24), None, Some(64)]);
        arrows.dead[2][0] = true;
        let press = Event::Press(Button::Left);
        let step = |right| {
            Some(Step::Move {
                pair: 0,
                right,
                amount: 10,
            })
        };
        assert_eq!(arrows.handle(&input(press, 240, 70, 0.0), 245), None);
        assert_eq!(arrows.handle(&input(press, 250, 30, 0.0), 245), step(true));
        assert_eq!(
            arrows.handle(&input(Event::Tick, 250, 30, 200.0), 245),
            None
        );
        assert_eq!(
            arrows.handle(&input(Event::Tick, 250, 30, 240.0), 245),
            step(true)
        );
        assert_eq!(
            arrows.handle(&input(Event::Move, 300, 30, 400.0), 245),
            None
        );
        assert_eq!(
            arrows.handle(&input(Event::Move, 250, 30, 410.0), 245),
            step(true)
        );
        let release = Event::Release(Button::Left);
        assert_eq!(
            arrows.handle(&input(release, 250, 30, 420.0), 245),
            Some(Step::Done)
        );
        assert_eq!(
            arrows.handle(&input(press, 245, 30, 500.0), 245),
            step(false)
        );
    }

    #[test]
    fn numbers_go_where_the_original_writes_them() {
        assert_eq!(filled("%ld of %ldkT", &[348, 1100]), "348 of 1100kT");
        assert_eq!(filled("%dkT", &[7]), "7kT");
    }
}
