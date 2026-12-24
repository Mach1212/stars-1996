//! The player's name, emails and key.

use stars_protocol::{Answer as Told, Ask, MailChoices};

use super::waiting::Waiting;
use crate::gfx::{Canvas, Size};
use crate::input::Input;
use crate::win::form::{CANCEL, OK};
use crate::win::message::{Buttons, MessageBox};
use crate::win::plan::Plan;
use crate::win::{Answer, Form, Reply, What, Window};
use crate::world::{Wish, World};

const NAME: u16 = 10;
const INVITATIONS: u16 = 11;
const TURNS: u16 = 12;
const GAMES: u16 = 13;
const SIGN_OUT: u16 = 14;
const MANAGE: u16 = 15;
const KEY: u16 = 16;
const EMAIL: u16 = 17;

const LONGEST_NAME: usize = 20;

/// Asks someone who signed in for the first time what others shall call them.
pub struct NameDialog {
    form: Form,
    waiting: Waiting,
}

impl NameDialog {
    #[must_use]
    pub fn new() -> Self {
        let plan = Plan::new(190, 66)
            .label((8, 8, 174, 18), "Welcome! What shall the others call you?")
            .edit(NAME, (8, 26, 174, 12))
            .default_button(OK, (52, 46, 40, 14), "OK")
            .button(CANCEL, (98, 46, 40, 14), "Cancel");
        let mut form = plan.form();
        form.limit(NAME, LONGEST_NAME);
        form.focus(NAME);
        Self {
            form,
            waiting: Waiting::default(),
        }
    }
}

impl Window for NameDialog {
    fn title(&self, _world: &World) -> String {
        "Your Name".to_string()
    }

    fn size(&self) -> Size {
        self.form.size
    }

    fn draw(&mut self, canvas: &mut Canvas, _world: &World) {
        self.form.draw(canvas);
    }

    fn handle(&mut self, input: &Input, world: &mut World) -> Answer {
        match self.waiting.check(world) {
            Some(Ok(_)) => return Answer::Close(Reply::Ok),
            Some(Err(why)) => return MessageBox::answer(why, Buttons::Ok),
            None => {}
        }
        self.form.enable(
            OK,
            !self.waiting.is_on() && !self.form.text(NAME).is_empty(),
        );
        match self.form.handle(input).map(|act| act.id) {
            Some(OK) => {
                let name = self.form.text(NAME);
                self.waiting.ask(world, Ask::SetName { name });
                Answer::Nothing
            }
            Some(CANCEL) => Answer::Close(Reply::Cancel),
            _ => Answer::Nothing,
        }
    }
}

pub struct AccountDialog {
    form: Form,
    waiting: Waiting,
}

impl AccountDialog {
    #[must_use]
    pub fn new(world: &World) -> Self {
        let me = world.online.lobby.as_ref().map(|lobby| lobby.me.clone());
        let me = me.unwrap_or_default();
        let plan = Plan::new(240, 152)
            .label((8, 10, 40, 9), "&Name:")
            .edit(NAME, (50, 8, 180, 12))
            .frame((8, 28, 224, 62), "Send me an email when")
            .check(
                INVITATIONS,
                (16, 40, 210, 11),
                "someone &invites me to a game",
            )
            .check(TURNS, (16, 53, 210, 11), "a new &turn waits for me")
            .check(GAMES, (16, 66, 210, 11), "a &game of mine starts or ends")
            .text(EMAIL, (16, 79, 210, 9))
            .button(MANAGE, (8, 98, 72, 14), "&Account...")
            .button(KEY, (84, 98, 72, 14), "New &Key...")
            .button(SIGN_OUT, (160, 98, 72, 14), "&Sign Out")
            .default_button(OK, (76, 130, 42, 14), "OK")
            .button(CANCEL, (122, 130, 42, 14), "Cancel");
        let mut form = plan.form();
        form.limit(NAME, LONGEST_NAME);
        form.set_text(NAME, &me.name);
        form.check(INVITATIONS, me.mail.invitations);
        form.check(TURNS, me.mail.turns);
        form.check(GAMES, me.mail.games);
        let to = match me.email {
            Some(email) => format!("It goes to {email}."),
            None => "Your account has no email address that is known to be yours.".into(),
        };
        form.set_text(EMAIL, &to);
        Self {
            form,
            waiting: Waiting::default(),
        }
    }

    fn choices(&self) -> MailChoices {
        MailChoices {
            invitations: self.form.is_checked(INVITATIONS),
            turns: self.form.is_checked(TURNS),
            games: self.form.is_checked(GAMES),
        }
    }
}

impl Window for AccountDialog {
    fn title(&self, _world: &World) -> String {
        "Account".to_string()
    }

    fn size(&self) -> Size {
        self.form.size
    }

    fn draw(&mut self, canvas: &mut Canvas, _world: &World) {
        self.form.draw(canvas);
    }

    fn handle(&mut self, input: &Input, world: &mut World) -> Answer {
        match self.waiting.check(world) {
            Some(Ok(Told::Key(key))) => {
                world.wishes.push(Wish::Copy(key));
                return MessageBox::answer(
                    "Your new key is on the clipboard. Programs that play for you sign in with it. \
                     It is not shown again, and the one before does not work any more.",
                    Buttons::Ok,
                );
            }
            Some(Ok(_)) => return Answer::Close(Reply::Ok),
            Some(Err(why)) => return MessageBox::answer(why, Buttons::Ok),
            None => {}
        }
        let Some(act) = self.form.handle(input) else {
            return Answer::Nothing;
        };
        match (act.id, act.what) {
            (OK, What::Clicked) if !self.waiting.is_on() => {
                world.online.tell(Ask::SetMail(self.choices()));
                let name = self.form.text(NAME);
                self.waiting.ask(world, Ask::SetName { name });
            }
            (CANCEL, _) => return Answer::Close(Reply::Cancel),
            (KEY, _) => {
                return MessageBox::answer(
                    "Make a new key for programs that play for you? The one you have now stops working.",
                    Buttons::YesNo,
                )
            }
            (MANAGE, _) => world.wishes.push(Wish::ManageAccount),
            (SIGN_OUT, _) => {
                world.wishes.push(Wish::SignOut);
                return Answer::Close(Reply::Ok);
            }
            _ => {}
        }
        Answer::Nothing
    }

    fn reply(&mut self, reply: Reply, world: &mut World) -> Answer {
        if reply == Reply::Yes {
            self.waiting.ask(world, Ask::MakeKey);
        }
        Answer::Nothing
    }
}
