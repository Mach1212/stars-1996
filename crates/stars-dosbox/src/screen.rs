//! The screen that DOSBox-X draws on: its picture, and the mouse and the keyboard in front of it.

use std::collections::{HashMap, HashSet};
use std::thread::sleep;
use std::time::{Duration, Instant};

use stars_protocol::play::{Action, Place, HEIGHT, WIDTH};
use x11rb::connection::Connection;
use x11rb::errors::{ConnectError, ConnectionError, ReplyError};
use x11rb::protocol::xproto::{
    ConnectionExt as _, ImageFormat, Window, BUTTON_PRESS_EVENT, BUTTON_RELEASE_EVENT,
    KEY_PRESS_EVENT, KEY_RELEASE_EVENT, MOTION_NOTIFY_EVENT,
};
use x11rb::protocol::xtest::ConnectionExt as _;
use x11rb::rust_connection::RustConnection;

/// How long Windows 3.11 needs to notice each of these.
const MOVED: Duration = Duration::from_millis(120);
const PRESSED: Duration = Duration::from_millis(80);
const TYPED: Duration = Duration::from_millis(30);
/// How often the picture is looked at until it stands still, and how long that may take: a caret that
/// blinks never does.
const AGAIN: Duration = Duration::from_millis(150);
const PATIENCE: Duration = Duration::from_secs(2);

const LEFT: u8 = 1;
const RIGHT: u8 = 3;
const SHIFT: u32 = 0xffe1;
const CTRL: u32 = 0xffe3;
const ALT: u32 = 0xffe9;

#[derive(Debug, thiserror::Error)]
pub enum ScreenError {
    #[error("the screen is not there: {0}")]
    Connect(#[from] ConnectError),
    #[error("the screen is gone: {0}")]
    Gone(#[from] ConnectionError),
    #[error("the screen refused: {0}")]
    Refused(#[from] ReplyError),
    #[error("there is no key for {0:?}")]
    NoKey(String),
    #[error("writing the picture: {0}")]
    Png(#[from] png::EncodingError),
}

type Result<T, E = ScreenError> = std::result::Result<T, E>;

pub struct Screen {
    connection: RustConnection,
    root: Window,
    /// Which key has each sign on it, and whether Shift has to be held for it.
    keys: HashMap<u32, (u8, bool)>,
}

/// Four bytes a pixel: blue, green, red and one that means nothing.
#[derive(PartialEq, Eq)]
pub struct Picture(Vec<u8>);

impl Screen {
    pub fn connect(display: &str) -> Result<Self> {
        let (connection, number) = x11rb::connect(Some(display))?;
        let setup = connection.setup();
        let root = setup.roots[number].root;
        let (first, last) = (setup.min_keycode, setup.max_keycode);
        let mapping = connection.get_keyboard_mapping(first, last - first + 1)?;
        let mapping = mapping.reply()?;
        let each = usize::from(mapping.keysyms_per_keycode).max(1);
        let mut keys = HashMap::new();
        for (code, signs) in (first..=last).zip(mapping.keysyms.chunks(each)) {
            for (sign, shifted) in signs.iter().zip([false, true]) {
                keys.entry(*sign).or_insert((code, shifted));
            }
        }
        Ok(Self {
            connection,
            root,
            keys,
        })
    }

    pub fn picture(&self) -> Result<Picture> {
        let (width, height) = (WIDTH as u16, HEIGHT as u16);
        let image = self.connection.get_image(
            ImageFormat::Z_PIXMAP,
            self.root,
            0,
            0,
            width,
            height,
            u32::MAX,
        )?;
        Ok(Picture(image.reply()?.data))
    }

    /// The picture once it stands still.
    pub fn settled(&self) -> Result<Picture> {
        let begun = Instant::now();
        let mut before = self.picture()?;
        loop {
            sleep(AGAIN);
            let now = self.picture()?;
            if now == before || begun.elapsed() > PATIENCE {
                return Ok(now);
            }
            before = now;
        }
    }

    pub fn carry_out(&self, action: &Action) -> Result<()> {
        match action {
            Action::Look => Ok(()),
            Action::Click { at, right, double } => {
                self.point(*at)?;
                let button = if *right { RIGHT } else { LEFT };
                for _ in 0..=u8::from(*double) {
                    self.button(button, true)?;
                    self.button(button, false)?;
                }
                Ok(())
            }
            Action::Drag { from, to } => {
                self.point(*from)?;
                self.button(LEFT, true)?;
                self.point(Place {
                    x: i32::midpoint(from.x, to.x),
                    y: i32::midpoint(from.y, to.y),
                })?;
                self.point(*to)?;
                self.button(LEFT, false)
            }
            Action::Type(text) => text.chars().try_for_each(|letter| {
                let (code, shifted) = self.find(&letter.to_string())?;
                self.press(code, if shifted { &[SHIFT] } else { &[] })
            }),
            Action::Key {
                key,
                ctrl,
                alt,
                shift,
            } => {
                let (code, shifted) = self.find(key)?;
                let held = [(CTRL, *ctrl), (ALT, *alt), (SHIFT, *shift || shifted)];
                let held = held.iter().filter(|(_, held)| *held);
                self.press(code, &held.map(|(sign, _)| *sign).collect::<Vec<_>>())
            }
            Action::Wait(seconds) => {
                sleep(Duration::from_secs(u64::from(*seconds)));
                Ok(())
            }
        }
    }

    fn find(&self, name: &str) -> Result<(u8, bool)> {
        let key = sign(name).and_then(|sign| self.keys.get(&sign));
        key.copied()
            .ok_or_else(|| ScreenError::NoKey(name.to_string()))
    }

    fn point(&self, at: Place) -> Result<()> {
        let x = at.x.clamp(0, WIDTH - 1) as i16;
        let y = at.y.clamp(0, HEIGHT - 1) as i16;
        self.input(MOTION_NOTIFY_EVENT, 0, (x, y))?;
        sleep(MOVED);
        Ok(())
    }

    fn button(&self, button: u8, down: bool) -> Result<()> {
        let what = if down {
            BUTTON_PRESS_EVENT
        } else {
            BUTTON_RELEASE_EVENT
        };
        self.input(what, button, (0, 0))?;
        sleep(PRESSED);
        Ok(())
    }

    /// Presses a key while others are held, which are given by their signs.
    fn press(&self, code: u8, held: &[u32]) -> Result<()> {
        let held: Vec<u8> = held
            .iter()
            .filter_map(|sign| self.keys.get(sign).map(|(code, _)| *code))
            .collect();
        let down = held.iter().map(|code| (KEY_PRESS_EVENT, *code));
        let up = held.iter().rev().map(|code| (KEY_RELEASE_EVENT, *code));
        let key = [(KEY_PRESS_EVENT, code), (KEY_RELEASE_EVENT, code)];
        for (what, code) in down.chain(key).chain(up) {
            self.input(what, code, (0, 0))?;
            sleep(TYPED);
        }
        Ok(())
    }

    fn input(&self, what: u8, detail: u8, at: (i16, i16)) -> Result<()> {
        self.connection
            .xtest_fake_input(what, detail, 0, self.root, at.0, at.1, 0)?
            .check()?;
        Ok(())
    }
}

/// What X calls the sign on a key.
fn sign(name: &str) -> Option<u32> {
    Some(match name {
        "Enter" => 0xff0d,
        "Escape" => 0xff1b,
        "Tab" => 0xff09,
        "Backspace" => 0xff08,
        "Delete" => 0xffff,
        "Home" => 0xff50,
        "Left" => 0xff51,
        "Up" => 0xff52,
        "Right" => 0xff53,
        "Down" => 0xff54,
        "PageUp" => 0xff55,
        "PageDown" => 0xff56,
        "End" => 0xff57,
        _ => {
            let mut letters = name.chars();
            match (letters.next()?, letters.as_str()) {
                // The signs of ASCII are their own.
                (letter, "") if letter == ' ' || letter.is_ascii_graphic() => u32::from(letter),
                ('F', number) => {
                    let number: u32 = number.parse().ok()?;
                    (1..=12).contains(&number).then_some(0xffbd + number)?
                }
                _ => return None,
            }
        }
    })
}

impl Picture {
    pub fn colors(&self) -> usize {
        let pixels = self.0.as_chunks::<4>().0.iter();
        pixels
            .map(|[blue, green, red, _]| [*blue, *green, *red])
            .collect::<HashSet<_>>()
            .len()
    }

    pub fn png(&self) -> Result<Vec<u8>> {
        let pixels = self.0.as_chunks::<4>().0.iter();
        let colors: Vec<u8> = pixels
            .flat_map(|[blue, green, red, _]| [*red, *green, *blue])
            .collect();
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, WIDTH as u32, HEIGHT as u32);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header()?;
        writer.write_image_data(&colors)?;
        writer.finish()?;
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use stars_protocol::play::KEYS;

    #[test]
    fn every_key_that_has_a_name_has_a_sign() {
        assert!(KEYS.iter().all(|name| sign(name).is_some()));
        assert_eq!(sign("F1"), Some(0xffbe));
        assert_eq!(sign("F12"), Some(0xffc9));
        assert_eq!(sign("n"), Some(0x6e));
        assert_eq!(sign("+"), Some(0x2b));
        for unknown in ["F0", "F13", "Fx", "ab", "", "é"] {
            assert_eq!(sign(unknown), None);
        }
    }
}
