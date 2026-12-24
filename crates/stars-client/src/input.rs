//! What the player does with the mouse and the keyboard.

use crate::gfx::Point;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Mods {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Left,
    /// It measures on the map, and does nothing anywhere else.
    Middle,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Enter,
    Escape,
    Tab,
    Backspace,
    Delete,
    Insert,
    Home,
    End,
    PageUp,
    PageDown,
    Left,
    Right,
    Up,
    Down,
    /// Alt pressed and let go with nothing else in between.
    Alt,
    F(u8),
    /// A key with a letter, a digit or a sign on it, in lower case.
    Char(char),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    Press(Button),
    /// The second press of a double click, instead of [`Event::Press`].
    Double(Button),
    Release(Button),
    Move,
    /// Notches of the wheel, those away from the player above zero.
    Wheel(i32),
    Key(Key),
    /// What was written, after the [`Event::Key`] that wrote it.
    Text(char),
    /// Some time went by.
    Tick,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Input {
    pub event: Event,
    /// Where the pointer is.
    pub at: Point,
    /// The same on the screen, whatever [`Self::at`] is relative to.
    pub screen: Point,
    pub mods: Mods,
    /// Milliseconds on a clock that never goes back.
    pub now: f64,
}

impl Input {
    /// The same, for something whose corner is at `corner`.
    #[must_use]
    pub fn relative_to(mut self, corner: Point) -> Self {
        self.at = Point::new(self.at.x - corner.x, self.at.y - corner.y);
        self
    }

    #[must_use]
    pub fn pressed(&self) -> bool {
        matches!(
            self.event,
            Event::Press(Button::Left) | Event::Double(Button::Left)
        )
    }

    #[must_use]
    pub fn released(&self) -> bool {
        self.event == Event::Release(Button::Left)
    }

    /// Whether it is about the middle button.
    #[must_use]
    pub fn is_middle(&self) -> bool {
        self.is_about(Button::Middle)
    }

    /// Whether this button went down or up.
    #[must_use]
    pub fn is_about(&self, button: Button) -> bool {
        let events = [Event::Press, Event::Double, Event::Release];
        events.into_iter().any(|event| self.event == event(button))
    }
}
