//! Dialogs that the original does not have, laid out in the units of its own.

use stars_formats::resources::window::{Class, Control, Dialog, Place};

use super::form::Form;

const SHOWN: u32 = 0x1000_0000;
const TAB: u32 = 0x0001_0000;
const GROUP: u32 = 0x0002_0000;
const NOTHING: u16 = u16::MAX;

/// Left, top, width and height.
pub type At = (i16, i16, i16, i16);

pub struct Plan(Dialog);

impl Plan {
    #[must_use]
    pub fn new(width: i16, height: i16) -> Self {
        Self(Dialog {
            style: 0,
            place: place((0, 0, width, height)),
            caption: String::new(),
            controls: Vec::new(),
        })
    }

    #[must_use]
    pub fn form(&self) -> Form {
        Form::new(&self.0)
    }

    fn with(mut self, class: Class, style: u32, id: u16, at: At, text: &str) -> Self {
        self.0.controls.push(Control {
            place: place(at),
            id,
            style: SHOWN | style,
            class,
            text: text.to_string(),
        });
        self
    }

    #[must_use]
    pub fn label(self, at: At, text: &str) -> Self {
        self.with(Class::Static, 0, NOTHING, at, text)
    }

    /// A text that changes.
    #[must_use]
    pub fn text(self, id: u16, at: At) -> Self {
        self.with(Class::Static, 0, id, at, "")
    }

    #[must_use]
    pub fn frame(self, at: At, text: &str) -> Self {
        self.with(Class::Button, 7, NOTHING, at, text)
    }

    #[must_use]
    pub fn button(self, id: u16, at: At, text: &str) -> Self {
        self.with(Class::Button, TAB, id, at, text)
    }

    /// The button that Enter presses.
    #[must_use]
    pub fn default_button(self, id: u16, at: At, text: &str) -> Self {
        self.with(Class::Button, TAB | 1, id, at, text)
    }

    #[must_use]
    pub fn check(self, id: u16, at: At, text: &str) -> Self {
        self.with(Class::Button, TAB | 3, id, at, text)
    }

    /// Choices of which one is chosen, from left to right, each as wide as the first.
    #[must_use]
    pub fn choices(mut self, at: At, choices: &[(u16, &str)]) -> Self {
        let (left, top, width, height) = at;
        let mut left = left;
        for (i, (id, text)) in choices.iter().enumerate() {
            let group = if i == 0 { GROUP } else { 0 };
            let at = (left, top, width, height);
            self = self.with(Class::Button, TAB | group | 9, *id, at, text);
            left += width;
        }
        self
    }

    #[must_use]
    pub fn edit(self, id: u16, at: At) -> Self {
        self.with(Class::Edit, TAB | GROUP, id, at, "")
    }

    #[must_use]
    pub fn list(self, id: u16, at: At) -> Self {
        self.with(Class::ListBox, TAB | GROUP, id, at, "")
    }

    /// A field with a list that drops down. `at` is with the list.
    #[must_use]
    pub fn combo(self, id: u16, at: At) -> Self {
        self.with(Class::ComboBox, TAB | GROUP | 3, id, at, "")
    }
}

fn place((x, y, width, height): At) -> Place {
    Place {
        x,
        y,
        width,
        height,
    }
}
