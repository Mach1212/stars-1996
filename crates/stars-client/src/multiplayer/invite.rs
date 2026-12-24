//! Finding people: friends by their name, guests of a game, and games by their code.

use stars_protocol::{Answer as Told, Ask, Bond, Friend, Game, Guest, Person};

use super::waiting::Waiting;
use crate::gfx::{Canvas, Size};
use crate::input::Input;
use crate::win::form::{CANCEL, OK};
use crate::win::message::{Buttons, MessageBox};
use crate::win::plan::Plan;
use crate::win::{Answer, Form, Reply, What, Window};
use crate::world::{Wish, World};

const NAME: u16 = 10;
const FIND: u16 = 11;
const FOUND: u16 = 12;
const EMAIL: u16 = 13;
const SEND: u16 = 14;
const COPY: u16 = 15;

/// Finds people to ask to be friends.
pub struct FriendDialog {
    form: Form,
    found: Vec<Person>,
    waiting: Waiting,
}

impl FriendDialog {
    #[must_use]
    pub fn new() -> Self {
        let plan = Plan::new(200, 140)
            .label((8, 10, 80, 9), "&Name begins with:")
            .edit(NAME, (8, 22, 134, 12))
            .default_button(FIND, (148, 21, 44, 14), "&Find")
            .list(FOUND, (8, 40, 184, 74))
            .button(OK, (54, 120, 46, 14), "&Ask")
            .button(CANCEL, (104, 120, 46, 14), "Close");
        let mut form = plan.form();
        form.enable(OK, false);
        form.focus(NAME);
        Self {
            form,
            found: Vec::new(),
            waiting: Waiting::default(),
        }
    }
}

impl Window for FriendDialog {
    fn title(&self, _world: &World) -> String {
        "Add a Friend".to_string()
    }

    fn size(&self) -> Size {
        self.form.size
    }

    fn draw(&mut self, canvas: &mut Canvas, _world: &World) {
        self.form.draw(canvas);
    }

    fn handle(&mut self, input: &Input, world: &mut World) -> Answer {
        match self.waiting.check(world) {
            Some(Ok(Told::People(people))) => {
                let names = people.iter().map(|person| person.name.clone()).collect();
                let first = (!people.is_empty()).then_some(0);
                self.found = people;
                self.form.fill(FOUND, names, first);
                self.form.enable(OK, first.is_some());
                if first.is_none() {
                    return MessageBox::answer("Nobody has a name like that.", Buttons::Ok);
                }
            }
            Some(Ok(_)) => {
                let text = "They are asked. You are friends once they say yes.";
                return MessageBox::answer(text, Buttons::Ok);
            }
            Some(Err(why)) => return MessageBox::answer(why, Buttons::Ok),
            None => {}
        }
        let Some(act) = self.form.handle(input) else {
            return Answer::Nothing;
        };
        match (act.id, act.what) {
            (FIND, _) => {
                let name = self.form.text(NAME);
                self.waiting.ask(world, Ask::FindPeople { name });
            }
            (OK, _) | (FOUND, What::Double) => {
                let person = self.form.selected(FOUND).and_then(|at| self.found.get(at));
                if let Some(person) = person.map(|person| person.id.clone()) {
                    self.waiting.ask(world, Ask::AddFriend { person });
                }
            }
            (CANCEL, _) => return Answer::Close(Reply::Ok),
            _ => {}
        }
        Answer::Nothing
    }
}

/// Invites friends to a game, or anyone by email or with a link.
pub struct InviteDialog {
    form: Form,
    game: Game,
    friends: Vec<Friend>,
    waiting: Waiting,
}

impl InviteDialog {
    #[must_use]
    pub fn new(world: &World, game: Game) -> Self {
        let plan = Plan::new(220, 172)
            .label((8, 8, 100, 9), "A &friend:")
            .list(FOUND, (8, 19, 150, 66))
            .default_button(OK, (164, 19, 48, 14), "&Invite")
            .label((8, 92, 180, 9), "Someone else, by &email:")
            .edit(EMAIL, (8, 103, 150, 12))
            .button(SEND, (164, 102, 48, 14), "&Send")
            .label(
                (8, 122, 150, 18),
                "Or send them a link, which lets anyone in who has it:",
            )
            .button(COPY, (164, 123, 48, 14), "Copy &Link")
            .button(CANCEL, (86, 152, 48, 14), "Close");
        let mut form = plan.form();
        let lobby = world.online.lobby.as_ref();
        let inside = |friend: &&Friend| {
            let id = &friend.person.id;
            let person = Guest::Person(id.clone());
            let sits = |seat: &stars_protocol::Seat| matches!(&seat.sitter, stars_protocol::Sitter::Person(p) if p.id == *id);
            game.seats.iter().any(sits) || game.invited.iter().any(|(guest, _)| *guest == person)
        };
        let friends = lobby.map_or(&[][..], |lobby| &lobby.friends);
        let friends = friends
            .iter()
            .filter(|f| f.bond == Bond::Friends && !inside(f));
        let friends: Vec<Friend> = friends.cloned().collect();
        let names = friends
            .iter()
            .map(|friend| friend.person.name.clone())
            .collect();
        let first = (!friends.is_empty()).then_some(0);
        form.fill(FOUND, names, first);
        form.enable(OK, first.is_some());
        Self {
            form,
            game,
            friends,
            waiting: Waiting::default(),
        }
    }

    fn invite(&mut self, world: &mut World, guest: Guest) {
        let game = self.game.id.clone();
        self.waiting.ask(world, Ask::Invite { game, guest });
    }
}

impl Window for InviteDialog {
    fn title(&self, _world: &World) -> String {
        format!("Invite to {}", self.game.setup.name)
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
        let Some(act) = self.form.handle(input) else {
            return Answer::Nothing;
        };
        match (act.id, act.what) {
            (OK, _) | (FOUND, What::Double) if !self.waiting.is_on() => {
                let friend = self
                    .form
                    .selected(FOUND)
                    .and_then(|at| self.friends.get(at));
                if let Some(id) = friend.map(|friend| friend.person.id.clone()) {
                    self.invite(world, Guest::Person(id));
                }
            }
            (SEND, _) if !self.waiting.is_on() => {
                let address = self.form.text(EMAIL);
                self.invite(world, Guest::Email(address));
            }
            (COPY, _) => {
                let code = self.game.code.clone().unwrap_or_default();
                world.wishes.push(Wish::CopyLink(format!("/join/{code}")));
                return MessageBox::answer("The link is on the clipboard.", Buttons::Ok);
            }
            (CANCEL, _) => return Answer::Close(Reply::Cancel),
            _ => {}
        }
        Answer::Nothing
    }
}

/// Finds a game by the code in a link somebody sent.
pub struct CodeDialog {
    form: Form,
    waiting: Waiting,
}

impl CodeDialog {
    #[must_use]
    pub fn new() -> Self {
        let plan = Plan::new(200, 72)
            .label(
                (8, 8, 184, 18),
                "The code or the link of a game that someone sent you:",
            )
            .edit(NAME, (8, 30, 184, 12))
            .default_button(OK, (54, 52, 44, 14), "OK")
            .button(CANCEL, (102, 52, 44, 14), "Cancel");
        let mut form = plan.form();
        form.focus(NAME);
        Self {
            form,
            waiting: Waiting::default(),
        }
    }

    /// With a code that is looked up at once.
    #[must_use]
    pub fn for_code(world: &mut World, code: String) -> Self {
        let mut dialog = Self::new();
        dialog.form.set_text(NAME, &code);
        dialog.waiting.ask(world, Ask::LookUp { code });
        dialog
    }
}

impl Window for CodeDialog {
    fn title(&self, _world: &World) -> String {
        "Find a Game".to_string()
    }

    fn size(&self) -> Size {
        self.form.size
    }

    fn draw(&mut self, canvas: &mut Canvas, _world: &World) {
        self.form.draw(canvas);
    }

    fn handle(&mut self, input: &Input, world: &mut World) -> Answer {
        match self.waiting.check(world) {
            Some(Ok(Told::Game(game))) => {
                return Answer::Replace(Box::new(super::room::RoomDialog::new(world, *game)))
            }
            Some(Ok(_)) => return Answer::Close(Reply::Ok),
            Some(Err(why)) => return MessageBox::answer(why, Buttons::Ok),
            None => {}
        }
        match self.form.handle(input).map(|act| act.id) {
            Some(OK) if !self.waiting.is_on() => {
                let text = self.form.text(NAME);
                let code = text
                    .trim()
                    .rsplit('/')
                    .next()
                    .unwrap_or_default()
                    .to_string();
                self.waiting.ask(world, Ask::LookUp { code });
                Answer::Nothing
            }
            Some(CANCEL) => Answer::Close(Reply::Cancel),
            _ => Answer::Nothing,
        }
    }
}
