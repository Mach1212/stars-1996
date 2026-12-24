//! The dialogs that ask for a password, and for a new one.

use stars_formats::password::salt;

use crate::gfx::{Canvas, Point, Size};
use crate::guide;
use crate::input::Input;
use crate::main_window::TOP;
use crate::win::form::{owned_corner, CANCEL, HELP, OK};
use crate::win::message::MessageBox;
use crate::win::{Act, Answer, Form, Reply, Window};
use crate::world::World;

const ASK_TEMPLATE: u16 = 140;
const NEW_TEMPLATE: u16 = 141;
const NOTE: u16 = 2018;
const FIELD: u16 = 268;
const AGAIN: u16 = 269;
/// `Enter the password:`
const ENTER_PASSWORD: u16 = 0x34e;
/// `The password you have entered is incorrect, please try again.`
const WRONG_PASSWORD: u16 = 0x0e6;
/// `The passwords you typed in the two fields are not the same, please reenter them.`
const NOT_THE_SAME: u16 = 0x0e7;
/// `Note: Password is effective immediately.` and `Change Host Password`, for the host.
const AT_ONCE: u16 = 0x34c;
const HOST_TITLE: u16 = 0x34d;
/// `Note: New password will NOT take effect UNTIL the NEXT turn.`, for a player.
const NEXT_TURN: u16 = 0x34b;
const ASK_TOPIC: u32 = 1089;
const NEW_TOPIC: u32 = 1084;
/// The most letters the original reads from the field.
const LIMIT: usize = 15;
const NEW_LIMIT: usize = 16;

/// How long the original waits before it says that a password is wrong, in milliseconds, after so
/// many wrong ones since the program started.
fn pause(failures: u32) -> f64 {
    match failures {
        0..=9 => 1000.0,
        10..=99 => 5000.0,
        _ => 10000.0,
    }
}

/// Asks for the password that folds to a salt. It replies [`Reply::Ok`] once it was typed.
pub struct PasswordDialog {
    form: Form,
    salt: u32,
    /// What was typed is wrong, and from when on that is said. Until then nothing is heard.
    wrong_from: Option<f64>,
    owner: Point,
}

/// The corner of the inside of the main window.
pub const IN_MAIN_WINDOW: Point = Point::new(0, TOP);

/// The corner of the inside of the title screen or the main window, whichever a dialog lies over.
/// The original asks for passwords from there.
#[must_use]
pub fn corner_below(world: &World) -> Point {
    if world.session.is_some() {
        IN_MAIN_WINDOW
    } else {
        Point::default()
    }
}

impl PasswordDialog {
    /// Over a window whose inside has its corner at `owner`.
    #[must_use]
    pub fn new(world: &World, salt: u32, owner: Point) -> Self {
        let dialog = world.art.pack().dialog(ASK_TEMPLATE).unwrap_or_default();
        let mut form = Form::new(&dialog);
        form.set_text(NOTE, world.text(ENTER_PASSWORD));
        form.limit(FIELD, LIMIT);
        form.focus(FIELD);
        Self {
            form,
            salt,
            wrong_from: None,
            owner,
        }
    }
}

impl Window for PasswordDialog {
    fn title(&self, world: &World) -> String {
        let dialog = world.art.pack().dialog(ASK_TEMPLATE);
        dialog.map_or_else(|_| String::new(), |d| d.caption)
    }

    fn size(&self) -> Size {
        self.form.size
    }

    fn place(&self, _world: &World) -> Option<Point> {
        Some(owned_corner(self.owner))
    }

    fn draw(&mut self, canvas: &mut Canvas, _world: &World) {
        self.form.draw(canvas);
    }

    fn handle(&mut self, input: &Input, world: &mut World) -> Answer {
        if let Some(from) = self.wrong_from {
            if input.now < from {
                return Answer::Nothing;
            }
            return MessageBox::stop(world.text(WRONG_PASSWORD));
        }
        let Some(Act { id, .. }) = self.form.handle(input) else {
            return Answer::Nothing;
        };
        match id {
            OK => {
                let typed = self.form.text(FIELD);
                if salt(&typed) == self.salt {
                    world.password = typed;
                    return Answer::Close(Reply::Ok);
                }
                world.wrong_passwords += 1;
                self.wrong_from = Some(input.now + pause(world.wrong_passwords));
                Answer::Nothing
            }
            CANCEL => Answer::Close(Reply::Cancel),
            HELP => guide::open(world, Some(ASK_TOPIC)),
            _ => Answer::Nothing,
        }
    }

    fn reply(&mut self, _reply: Reply, _world: &mut World) -> Answer {
        // The box that says so was closed.
        if self.wrong_from.take().is_some() {
            self.form.focus(FIELD);
        }
        Answer::Nothing
    }
}

/// Asks for a new password twice over. It replies with it as [`Reply::Text`].
pub struct NewPasswordDialog {
    form: Form,
    /// The corner of the inside of the host's dialog, when it is the host who asks.
    host: Option<Point>,
    told: bool,
}

impl NewPasswordDialog {
    /// For the host, from a dialog whose inside has its corner at `host`, or else for the player
    /// whose turn is open.
    #[must_use]
    pub fn new(world: &World, host: Option<Point>) -> Self {
        let dialog = world.art.pack().dialog(NEW_TEMPLATE).unwrap_or_default();
        let mut form = Form::new(&dialog);
        let note = if host.is_some() { AT_ONCE } else { NEXT_TURN };
        form.set_text(NOTE, world.text(note));
        form.limit(FIELD, NEW_LIMIT);
        form.limit(AGAIN, NEW_LIMIT);
        form.focus(FIELD);
        Self {
            form,
            host,
            told: false,
        }
    }
}

impl Window for NewPasswordDialog {
    fn title(&self, world: &World) -> String {
        if self.host.is_some() {
            return world.text(HOST_TITLE).to_string();
        }
        let dialog = world.art.pack().dialog(NEW_TEMPLATE);
        dialog.map_or_else(|_| String::new(), |d| d.caption)
    }

    fn size(&self) -> Size {
        self.form.size
    }

    fn place(&self, _world: &World) -> Option<Point> {
        Some(owned_corner(self.host.unwrap_or(IN_MAIN_WINDOW)))
    }

    fn draw(&mut self, canvas: &mut Canvas, _world: &World) {
        self.form.draw(canvas);
    }

    fn handle(&mut self, input: &Input, world: &mut World) -> Answer {
        let Some(Act { id, .. }) = self.form.handle(input) else {
            return Answer::Nothing;
        };
        match id {
            OK => {
                let typed = self.form.text(FIELD);
                if salt(&typed) != salt(&self.form.text(AGAIN)) {
                    self.told = true;
                    return MessageBox::stop(world.text(NOT_THE_SAME));
                }
                Answer::Close(Reply::Text(typed))
            }
            CANCEL => Answer::Close(Reply::Cancel),
            HELP => guide::open(world, Some(NEW_TOPIC)),
            _ => Answer::Nothing,
        }
    }

    fn reply(&mut self, _reply: Reply, _world: &mut World) -> Answer {
        if std::mem::take(&mut self.told) {
            self.form.focus(FIELD);
        }
        Answer::Nothing
    }
}
