//! The Multiplayer window: games with others, and friends.

mod account;
mod invite;
pub mod play;
mod race;
mod room;
mod setup;
mod text;
mod waiting;

use stars_protocol::{Answer as Told, Ask, Bond, Friend, Game, Lobby, Sitter, Stage};

use self::account::{AccountDialog, NameDialog};
use self::invite::{CodeDialog, FriendDialog};
use self::room::RoomDialog;
use self::setup::SetupDialog;
use self::waiting::Waiting;
use crate::gfx::{Canvas, Color, Font, Point, Rect, Size};
use crate::input::{Event, Input};
use crate::online::{Line, Link};
use crate::win::form::{Item, CANCEL};
use crate::win::look::{HILITE, SHADOW, TEXT};
use crate::win::message::{Buttons, MessageBox};
use crate::win::plan::Plan;
use crate::win::{Answer, Form, Reply, What, Window};
use crate::world::{Wish, World};

const SHELVES: [(u16, Shelf, &str); 4] = [
    (10, Shelf::Mine, "&My games"),
    (11, Shelf::Invitations, "&Invitations"),
    (12, Shelf::Public, "&Public games"),
    (13, Shelf::Friends, "&Friends' games"),
];
const GAMES: u16 = 14;
const DETAILS: u16 = 15;
const GO: u16 = 16;
const LEAVE: u16 = 17;
const NEW: u16 = 18;
const CODE: u16 = 19;
const FRIENDS: u16 = 20;
const ADD: u16 = 21;
const ACCEPT: u16 = 22;
const REMOVE: u16 = 23;
const ACCOUNT: u16 = 24;
const DISCORD: u16 = 25;
const SIGN_IN: u16 = 26;
const STATUS: u16 = 27;

/// Which games are listed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shelf {
    Mine,
    Invitations,
    Public,
    Friends,
}

/// What a message box that is open asks about.
enum Question {
    Leave(String),
    Decline(String),
    Unfriend(String),
}

pub struct MultiplayerWindow {
    form: Form,
    shelf: Shelf,
    /// The games listed, and the one selected by its id.
    games: Vec<Game>,
    game: Option<String>,
    friends: Vec<Friend>,
    line: Line,
    question: Option<Question>,
    waiting: Waiting,
    /// Whether the player was asked for a name already.
    named: bool,
}

impl MultiplayerWindow {
    #[must_use]
    pub fn new(world: &World) -> Self {
        let mut plan = Plan::new(404, 262).list(GAMES, (6, 20, 266, 106));
        for (left, width, (id, _, text)) in [(6, 60), (68, 62), (132, 68), (202, 72)]
            .into_iter()
            .zip(SHELVES)
            .map(|((left, width), shelf)| (left, width, shelf))
        {
            plan = plan.choices((left, 5, width, 11), &[(id, text)]);
        }
        let plan = plan
            .text(DETAILS, (6, 122, 266, 112))
            .default_button(GO, (6, 242, 62, 14), "&Play")
            .button(LEAVE, (72, 242, 62, 14), "&Leave")
            .button(NEW, (138, 242, 66, 14), "&New Game...")
            .button(CODE, (208, 242, 64, 14), "&Code...")
            .label((284, 7, 100, 9), "Friends")
            .list(FRIENDS, (282, 20, 116, 122))
            .button(ADD, (282, 146, 36, 14), "&Add...")
            .button(ACCEPT, (321, 146, 36, 14), "A&ccept")
            .button(REMOVE, (360, 146, 38, 14), "&Remove")
            .text(STATUS, (284, 170, 114, 40))
            .button(ACCOUNT, (282, 222, 56, 14), "Acc&ount...")
            .button(DISCORD, (342, 222, 56, 14), "&Discord...")
            .button(SIGN_IN, (282, 202, 116, 14), "&Sign In")
            .button(CANCEL, (342, 242, 56, 14), "Close");
        let mut window = Self {
            form: plan.form(),
            shelf: Shelf::Mine,
            games: Vec::new(),
            game: None,
            friends: Vec::new(),
            line: world.online.line,
            question: None,
            waiting: Waiting::default(),
            named: false,
        };
        window.form.check(SHELVES[0].0, true);
        window.refresh(world);
        window
    }

    fn selected(&self) -> Option<&Game> {
        let at = self.form.selected(GAMES)?;
        self.games.get(at)
    }

    fn friend(&self) -> Option<&Friend> {
        self.friends.get(self.form.selected(FRIENDS)?)
    }

    /// Shows what the server said last.
    fn refresh(&mut self, world: &World) {
        let nothing = Lobby::default();
        let lobby = world.online.lobby.as_ref().unwrap_or(&nothing);
        let games = match self.shelf {
            Shelf::Mine => lobby.games.clone(),
            Shelf::Invitations => {
                let games = lobby.invitations.iter().map(|invitation| &invitation.game);
                games.cloned().collect()
            }
            Shelf::Public => lobby.public.clone(),
            Shelf::Friends => lobby.of_friends.clone(),
        };
        if games != self.games || self.game.is_none() {
            let same = games
                .iter()
                .position(|game| Some(&game.id) == self.game.as_ref());
            let selected = same.or((!games.is_empty()).then_some(0));
            self.game = selected.map(|at| games[at].id.clone());
            let names = games.iter().map(|game| game.setup.name.clone()).collect();
            self.games = games;
            self.form.fill(GAMES, names, selected);
        }
        if lobby.friends != self.friends {
            let at = self.friend().map(|friend| friend.person.id.clone());
            let same = lobby
                .friends
                .iter()
                .position(|f| Some(&f.person.id) == at.as_ref());
            self.friends.clone_from(&lobby.friends);
            let names = self.friends.iter().map(|f| f.person.name.clone()).collect();
            let first = (!self.friends.is_empty()).then_some(0);
            self.form.fill(FRIENDS, names, same.or(first));
        }
        self.line = world.online.line;
        self.show_buttons(lobby);
        if let (Line::SignedOut, Some(link)) = (self.line, &world.online.link) {
            let status = match link {
                Link::Join(_) => "Sign in to join the game you were invited to.",
                Link::Play(_) => "Sign in to play your turn.",
            };
            self.form.set_text(STATUS, status);
        }
    }

    /// Lists other games, with one of them or the first selected.
    fn turn_to(&mut self, shelf: Shelf, game: Option<String>, world: &World) {
        for (id, other, _) in SHELVES {
            self.form.check(id, other == shelf);
        }
        self.games.clear();
        (self.shelf, self.game) = (shelf, game);
        self.refresh(world);
    }

    fn show_buttons(&mut self, lobby: &Lobby) {
        let open = self.line == Line::Open;
        let mine = self.shelf == Shelf::Mine;
        let stage = self.selected().map(|game| &game.stage);
        let makes = self
            .selected()
            .is_some_and(|game| game.maker.id == lobby.me.id);
        let (go, can_go) = match stage {
            Some(Stage::Forming) if mine => ("&Open...", true),
            Some(Stage::Forming) => ("&Join...", true),
            Some(_) if mine => ("&Play", true),
            _ => ("&Play", false),
        };
        let leave = match (self.shelf, stage) {
            (Shelf::Mine, Some(Stage::Playing { .. })) => Some("&Leave"),
            (Shelf::Mine, Some(_)) if makes => Some("D&elete"),
            (Shelf::Mine, Some(Stage::Forming)) => Some("&Leave"),
            (Shelf::Invitations, Some(_)) => Some("&Decline"),
            _ => None,
        };
        self.form.set_text(GO, go);
        self.form.enable(GO, open && can_go);
        self.form.set_text(LEAVE, leave.unwrap_or("&Leave"));
        self.form.enable(LEAVE, open && leave.is_some());
        for id in [NEW, CODE, ADD] {
            self.form.enable(id, open);
        }
        let bond = self.friend().map(|friend| friend.bond);
        self.form.enable(ACCEPT, open && bond == Some(Bond::Asks));
        self.form.enable(REMOVE, open && bond.is_some());
        self.form.show(SIGN_IN, self.line == Line::SignedOut);
        self.form.enable(ACCOUNT, open);
        let status = match self.line {
            Line::None => {
                "This server has no accounts, so there is nobody to play with.".to_string()
            }
            Line::SignedOut => "Sign in to play with others.".to_string(),
            Line::Connecting => "Connecting to the server...".to_string(),
            Line::Open if lobby.me.name.is_empty() => {
                "Choose a name first, under Account.".to_string()
            }
            Line::Open => format!("You are {}.", lobby.me.name),
        };
        self.form.set_text(STATUS, &status);
    }

    fn go(&mut self, world: &mut World) -> Answer {
        let Some(game) = self.selected().cloned() else {
            return Answer::Nothing;
        };
        if game.stage == Stage::Forming {
            return Answer::Open(Box::new(RoomDialog::new(world, game)));
        }
        self.waiting.ask(world, Ask::OpenTurn { game: game.id });
        Answer::Nothing
    }

    /// Goes where the link leads that the player came by.
    fn follow(&mut self, link: Link, world: &mut World) -> Answer {
        match link {
            Link::Join(code) => Answer::Open(Box::new(CodeDialog::for_code(world, code))),
            Link::Play(game) => {
                self.waiting.ask(world, Ask::OpenTurn { game });
                Answer::Nothing
            }
        }
    }

    fn leave(&mut self) -> Answer {
        let Some(game) = self.selected() else {
            return Answer::Nothing;
        };
        let (id, name) = (game.id.clone(), &game.setup.name);
        let text = match (self.shelf, &game.stage) {
            (Shelf::Mine, Stage::Playing { .. }) => {
                format!("Leave \"{name}\" for good? A computer player goes on in your place.")
            }
            (Shelf::Mine, _) if self.deletes() => format!("Delete \"{name}\"?"),
            (Shelf::Mine, _) => format!("Leave \"{name}\"?"),
            _ => format!("Decline the invitation to \"{name}\"?"),
        };
        self.question = Some(if self.shelf == Shelf::Mine {
            Question::Leave(id)
        } else {
            Question::Decline(id)
        });
        MessageBox::answer(text, Buttons::YesNo)
    }

    /// Whether the button to leave says that it deletes.
    fn deletes(&self) -> bool {
        self.form.text(LEAVE) == "D&elete"
    }

    fn unfriend(&mut self) -> Answer {
        let Some(friend) = self.friend() else {
            return Answer::Nothing;
        };
        let (id, name) = (friend.person.id.clone(), &friend.person.name);
        let text = match friend.bond {
            Bond::Friends => format!("Remove {name} from your friends?"),
            Bond::Asks => format!("Say no to {name}?"),
            Bond::Asked => format!("Take back what you asked {name}?"),
        };
        self.question = Some(Question::Unfriend(id));
        MessageBox::answer(text, Buttons::YesNo)
    }

    fn draw_game(&self, canvas: &mut Canvas, item: &Item) {
        let Some(game) = self.games.get(item.index) else {
            return;
        };
        let area = item.area;
        let columns = [
            game.setup.name.clone(),
            text::year(game),
            text::seats(game),
            text::state(game, self.shelf == Shelf::Mine),
        ];
        for (left, (text, right)) in [0, 206, 262, 306]
            .into_iter()
            .zip(columns.iter().zip([200, 258, 302, 460]))
        {
            let place = Rect::new(
                area.left + left,
                area.top,
                (area.left + right).min(area.right),
                area.bottom + 2,
            );
            canvas.clipped(place, |canvas| {
                canvas.text(place.left, place.top, text, Font::Dialog, item.color);
            });
        }
    }

    fn draw_friend(&self, canvas: &mut Canvas, item: &Item) {
        let Some(friend) = self.friends.get(item.index) else {
            return;
        };
        let area = item.area;
        lamp(
            canvas,
            Point::new(area.left + 1, area.top + 3),
            friend.person.online,
        );
        let text = match friend.bond {
            Bond::Friends => friend.person.name.clone(),
            Bond::Asks => format!("{} asks you", friend.person.name),
            Bond::Asked => format!("{} (asked)", friend.person.name),
        };
        canvas.clipped(area, |canvas| {
            canvas.text(area.left + 13, area.top, &text, Font::Dialog, item.color);
        });
    }
}

/// A green light for someone who is there, and a gray one for someone who is not.
fn lamp(canvas: &mut Canvas, at: Point, on: bool) {
    let area = Rect::at(at.x, at.y, 8, 8);
    canvas.fill_ellipse(area, if on { Color::GREEN } else { HILITE });
    canvas.ellipse(area, if on { TEXT } else { SHADOW });
}

/// What is known of a game, for those who think about joining it.
fn draw_details(canvas: &mut Canvas, area: Rect, game: &Game) {
    canvas.fill(area, HILITE);
    canvas.frame(area, TEXT);
    let inside = area.grow(-6, -4);
    let line = Font::Arial8.height();
    canvas.clipped(area.grow(-1, -1), |canvas| {
        canvas.text(
            inside.left,
            inside.top,
            &game.setup.name,
            Font::Arial8Bold,
            Color::DARK_BLUE,
        );
        let made = format!("made by {}", game.maker.name);
        canvas.text_right(inside.right, inside.top, &made, Font::Arial8, TEXT);
        let mut y = inside.top + line;
        for text in text::details(game) {
            for text in crate::win::text::lines(&text, Font::Arial8, inside.width()) {
                canvas.text(inside.left, y, &text, Font::Arial8, TEXT);
                y += line;
            }
        }
        y += line / 2;
        let rows = game.seats.len().div_ceil(2).max(1);
        for (i, seat) in game.seats.iter().enumerate() {
            let (column, row) = (i / rows, i % rows);
            let at = |n: usize| i32::try_from(n).unwrap_or(0);
            let left = inside.left + at(column) * inside.width() / 2;
            let top = y + at(row) * line;
            if let Sitter::Person(person) = &seat.sitter {
                lamp(canvas, Point::new(left, top + 3), person.online);
            }
            let label = text::seat(game, i);
            canvas.text(left + 12, top, &label, Font::Arial8, TEXT);
        }
    });
}

impl Window for MultiplayerWindow {
    fn title(&self, _world: &World) -> String {
        "Multiplayer".to_string()
    }

    fn size(&self) -> Size {
        self.form.size
    }

    fn draw(&mut self, canvas: &mut Canvas, _world: &World) {
        self.form
            .draw_items(canvas, &mut |canvas, item| match item.list {
                GAMES => self.draw_game(canvas, item),
                _ => self.draw_friend(canvas, item),
            });
        let area = self.form.get(DETAILS).area;
        match self.selected() {
            Some(game) => draw_details(canvas, area, game),
            None => {
                canvas.fill(area, HILITE);
                canvas.frame(area, TEXT);
                let text = text::nothing(SHELVES.iter().position(|(_, s, _)| *s == self.shelf));
                canvas.text(area.left + 6, area.top + 4, text, Font::Arial8, SHADOW);
            }
        }
    }

    fn handle(&mut self, input: &Input, world: &mut World) -> Answer {
        if input.event == Event::Tick {
            if let Some(game) = world.online.left_room.take() {
                self.turn_to(Shelf::Mine, Some(game), world);
            }
            self.refresh(world);
            match self.waiting.check(world) {
                Some(Ok(Told::Turn(turn))) => {
                    return match play::open(world, &turn) {
                        Ok(()) => Answer::Close(Reply::Ok),
                        Err(why) => MessageBox::answer(why, Buttons::Ok),
                    }
                }
                Some(Err(why)) => return MessageBox::answer(why, Buttons::Ok),
                _ => {}
            }
            let lobby = world.online.lobby.as_ref();
            let ready = lobby.is_some_and(|lobby| !lobby.me.name.is_empty());
            if ready && self.line == Line::Open {
                if let Some(link) = world.online.link.take() {
                    return self.follow(link, world);
                }
            }
            let lobby = world.online.lobby.as_ref();
            if !self.named && lobby.is_some_and(|lobby| lobby.me.name.is_empty()) {
                self.named = true;
                return Answer::Open(Box::new(NameDialog::new()));
            }
        }
        let Some(act) = self.form.handle(input) else {
            return Answer::Nothing;
        };
        match (act.id, act.what) {
            (GO, _) | (GAMES, What::Double) if self.form.get(GO).enabled => self.go(world),
            (GAMES, _) => {
                self.game = self.selected().map(|game| game.id.clone());
                self.refresh(world);
                Answer::Nothing
            }
            (LEAVE, _) => self.leave(),
            (NEW, _) => Answer::Open(Box::new(SetupDialog::new(world, None))),
            (CODE, _) => Answer::Open(Box::new(CodeDialog::new())),
            (FRIENDS, _) => {
                self.refresh(world);
                Answer::Nothing
            }
            (ADD, _) => Answer::Open(Box::new(FriendDialog::new())),
            (ACCEPT, _) => {
                if let Some(friend) = self.friend() {
                    let person = friend.person.id.clone();
                    self.waiting.ask(world, Ask::AddFriend { person });
                }
                Answer::Nothing
            }
            (REMOVE, _) => self.unfriend(),
            (ACCOUNT, _) => Answer::Open(Box::new(AccountDialog::new(world))),
            (DISCORD, _) => match &world.online.discord {
                Some(url) => {
                    world.wishes.push(Wish::Visit(url.clone()));
                    Answer::Nothing
                }
                None => MessageBox::answer(
                    "There is no Discord server yet. It will be here once there is one.",
                    Buttons::Ok,
                ),
            },
            (SIGN_IN, _) => {
                world.wishes.push(Wish::SignIn);
                Answer::Nothing
            }
            (CANCEL, _) => Answer::Close(Reply::Ok),
            (id, _) => {
                if let Some((_, shelf, _)) = SHELVES.iter().find(|(shelf, ..)| *shelf == id) {
                    self.turn_to(*shelf, None, world);
                }
                Answer::Nothing
            }
        }
    }

    fn reply(&mut self, reply: Reply, world: &mut World) -> Answer {
        if let (Some(question), Reply::Yes) = (self.question.take(), reply) {
            let ask = match question {
                Question::Leave(game) if self.deletes() => Ask::DeleteGame { game },
                Question::Leave(game) => Ask::Leave { game },
                Question::Decline(game) => Ask::DeclineInvitation { game },
                Question::Unfriend(person) => Ask::RemoveFriend { person },
            };
            self.waiting.ask(world, ask);
        }
        self.refresh(world);
        Answer::Nothing
    }
}
