//! What a program does that plays a Stars! by its screen, be it the rebuild or the original.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::Bytes;

/// The screen of the original, which places are given on.
pub const WIDTH: i32 = 1024;
pub const HEIGHT: i32 = 768;

/// The files in the folder of the games, by their names.
pub type Files = BTreeMap<String, Bytes>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    pub x: i32,
    pub y: i32,
}

/// Something done with the mouse or the keyboard.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    /// Nothing, to see the screen.
    Look,
    Click {
        at: Place,
        right: bool,
        double: bool,
    },
    /// With the left button held down.
    Drag { from: Place, to: Place },
    /// Letters, digits, spaces and signs of ASCII.
    Type(String),
    Key {
        /// One of [`KEYS`], `F1` to `F12`, or the letter, digit or sign that is on it.
        key: String,
        ctrl: bool,
        alt: bool,
        shift: bool,
    },
    /// Lets this many seconds go by.
    Wait(u8),
}

/// The keys that have a name.
pub const KEYS: [&str; 13] = [
    "Enter",
    "Escape",
    "Tab",
    "Backspace",
    "Delete",
    "Up",
    "Down",
    "Left",
    "Right",
    "PageUp",
    "PageDown",
    "Home",
    "End",
];
