//! The dialogs that ask for a password, and for a new one.

use stars_formats::password::salt;

use crate::gfx::{Canvas, Point, Size};
use crate::guide;
use crate::input::Input;
use crate::win::form::{owned_corner, CANCEL, HELP, OK};
use crate::win::message::{Buttons, MessageBox};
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

/// Asks for the password that folds to a salt. It replies [`Reply::Ok`] once it was typed.
pub struct PasswordDialog {
    form: Form,
    salt: u32,
    told: bool,
    /// The corner of the inside of the window that asks; the dialog opens there, as in the original.
    owner: Point,
}

impl PasswordDialog {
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
            told: false,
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
        let Some(Act { id, .. }) = self.form.handle(input) else {
            return Answer::Nothing;
        };
        match id {
            OK => {
                if salt(&self.form.text(FIELD)) == self.salt {
                    return Answer::Close(Reply::Ok);
                }
                self.told = true;
                MessageBox::answer(world.text(WRONG_PASSWORD), Buttons::Ok)
            }
            CANCEL => Answer::Close(Reply::Cancel),
            HELP => guide::open(world, Some(ASK_TOPIC)),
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

/// Asks for a new password twice over. It replies with what it folds to as [`Reply::Number`].
pub struct NewPasswordDialog {
    form: Form,
    host: bool,
    told: bool,
}

impl NewPasswordDialog {
    /// For the host when `host`, else for the player whose turn is open.
    #[must_use]
    pub fn new(world: &World, host: bool) -> Self {
        let dialog = world.art.pack().dialog(NEW_TEMPLATE).unwrap_or_default();
        let mut form = Form::new(&dialog);
        let note = if host { AT_ONCE } else { NEXT_TURN };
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
        if self.host {
            return world.text(HOST_TITLE).to_string();
        }
        let dialog = world.art.pack().dialog(NEW_TEMPLATE);
        dialog.map_or_else(|_| String::new(), |d| d.caption)
    }

    fn size(&self) -> Size {
        self.form.size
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
                let first = salt(&self.form.text(FIELD));
                if first != salt(&self.form.text(AGAIN)) {
                    self.told = true;
                    return MessageBox::answer(world.text(NOT_THE_SAME), Buttons::Ok);
                }
                Answer::Close(Reply::Number(i32::from_ne_bytes(first.to_ne_bytes())))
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

/// The salt a [`NewPasswordDialog`] replied with.
#[must_use]
pub fn salt_of(reply: &Reply) -> Option<u32> {
    match reply {
        Reply::Number(number) => Some(u32::from_ne_bytes(number.to_ne_bytes())),
        _ => None,
    }
}
