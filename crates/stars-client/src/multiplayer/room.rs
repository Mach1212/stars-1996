//! Where people gather before a game starts: its seats, who sits in them and who is invited.

use stars_protocol::{Ask, Bytes, Computer, Game, Sitter, Stage};

use super::invite::InviteDialog;
use super::race::RaceDialog;
use super::setup::SetupDialog;
use super::text::{self, KINDS, STRENGTHS};
use super::waiting::Waiting;
use crate::gfx::{Canvas, Color, Font, Point, Size};
use crate::input::{Event, Input};
use crate::win::form::{plain_item, Item, CANCEL};
use crate::win::look::SHADOW;
use crate::win::menu;
use crate::win::message::{Buttons, MessageBox};
use crate::win::plan::Plan;
use crate::win::popup::PopupMenu;
use crate::win::{Answer, Form, Reply, Window};
use crate::world::World;

const SEATS: u16 = 10;
const SIT: u16 = 11;
const COMPUTER: u16 = 12;
const FREE: u16 = 13;
const INVITE: u16 = 14;
const SETTINGS: u16 = 15;
const START: u16 = 16;
const STATUS: u16 = 17;
const GUESTS: u16 = 18;
const TAKE_BACK: u16 = 19;
/// In the menu of computer players, after their kinds.
const RANDOM: u16 = 6;

/// What was opened above the room and answers it.
enum Asked {
    Race,
    Computer(usize),
    Start,
}

pub struct RoomDialog {
    form: Form,
    game: Game,
    /// Whether the server has told of the game, which it does a moment after it was made.
    known: bool,
    asked: Option<Asked>,
    waiting: Waiting,
}

impl RoomDialog {
    #[must_use]
    pub fn new(world: &World, game: Game) -> Self {
        let plan = Plan::new(300, 206)
            .label((8, 6, 100, 9), "Players")
            .list(SEATS, (8, 17, 210, 110))
            .default_button(SIT, (226, 17, 66, 14), "Sit &Down...")
            .button(COMPUTER, (226, 34, 66, 14), "&Computer...")
            .button(FREE, (226, 51, 66, 14), "&Free Seat")
            .button(SETTINGS, (226, 74, 66, 14), "Se&ttings...")
            .label((8, 132, 100, 9), "Invited")
            .list(GUESTS, (8, 143, 210, 40))
            .button(INVITE, (226, 143, 66, 14), "&Invite...")
            .button(TAKE_BACK, (226, 160, 66, 14), "Take &Back")
            .text(STATUS, (8, 188, 150, 14))
            .button(START, (160, 186, 58, 14), "&Start")
            .button(CANCEL, (226, 186, 66, 14), "Close");
        let mut dialog = Self {
            form: plan.form(),
            game,
            known: false,
            asked: None,
            waiting: Waiting::default(),
        };
        dialog.show(world);
        dialog
    }

    /// Takes over what the server said last of the game. Whether it is still there and forming.
    fn refresh(&mut self, world: &World) -> bool {
        let Some(lobby) = &world.online.lobby else {
            return true;
        };
        let invited = lobby.invitations.iter().map(|invitation| &invitation.game);
        let mut all = lobby
            .games
            .iter()
            .chain(invited)
            .chain(&lobby.public)
            .chain(&lobby.of_friends);
        let Some(game) = all.find(|game| game.id == self.game.id) else {
            return !self.known;
        };
        self.known = true;
        if *game != self.game {
            self.game = game.clone();
            self.show(world);
        }
        self.game.stage == Stage::Forming
    }

    fn show(&mut self, world: &World) {
        let me = world.online.lobby.as_ref().map_or("", |lobby| &lobby.me.id);
        let sits =
            |seat: &stars_protocol::Seat| matches!(&seat.sitter, Sitter::Person(p) if p.id == me);
        let here = self.game.seats.iter().any(sits);
        let mine = self.game.maker.id == me;
        let seats = (0..self.game.seats.len())
            .map(|i| text::sitter(&self.game, i))
            .collect();
        let seat = self.form.selected(SEATS).unwrap_or(0);
        self.form.fill(
            SEATS,
            seats,
            Some(seat.min(self.game.seats.len().max(1) - 1)),
        );
        let guests: Vec<_> = self
            .game
            .invited
            .iter()
            .map(|(_, name)| name.clone())
            .collect();
        let any = !guests.is_empty();
        self.form.fill(GUESTS, guests, any.then_some(0));
        self.form.set_text(
            SIT,
            if here {
                "Change &Race..."
            } else {
                "Sit &Down..."
            },
        );
        for id in [COMPUTER, FREE, SETTINGS, INVITE, START] {
            self.form.enable(id, mine);
        }
        self.form.enable(TAKE_BACK, mine && any);
        let status = if mine {
            String::new()
        } else {
            format!("{} starts the game.", self.game.maker.name)
        };
        self.form.set_text(STATUS, &status);
    }

    fn close(&self, world: &mut World) -> Answer {
        let id = &self.game.id;
        let lobby = world.online.lobby.as_ref();
        let mine = lobby.is_some_and(|lobby| lobby.games.iter().any(|game| game.id == *id));
        world.online.left_room = mine.then(|| id.clone());
        Answer::Close(Reply::Ok)
    }

    fn seat(&self) -> usize {
        self.form.selected(SEATS).unwrap_or(0)
    }

    fn set_seat(&mut self, world: &mut World, seat: usize, computer: Option<Computer>) {
        let game = self.game.id.clone();
        let ask = Ask::SetSeat {
            game,
            seat,
            computer,
        };
        self.waiting.ask(world, ask);
    }

    /// The menu with the kinds of computer players and their strengths, at a place on the screen.
    fn computers(&mut self, at: Point) -> Answer {
        self.asked = Some(Asked::Computer(self.seat()));
        let strengths = |kind: u16| {
            let line = move |(strength, name): (u16, &&str)| menu::Item::Command {
                id: kind * 4 + strength,
                text: (*name).to_string(),
                enabled: true,
                checked: false,
            };
            (0..).zip(&STRENGTHS).map(line).collect()
        };
        let kinds = (0..).zip(KINDS).chain([(RANDOM, "Random")]);
        let items = kinds.map(|(kind, name)| menu::Item::Menu {
            text: name.to_string(),
            items: strengths(kind),
            checked: false,
        });
        PopupMenu::answer(items.collect(), at)
    }

    fn draw_seat(&self, canvas: &mut Canvas, item: &Item) {
        let Some(seat) = self.game.seats.get(item.index) else {
            return;
        };
        let area = item.area;
        let number = format!("{}.", item.index + 1);
        let color = if seat.sitter == Sitter::Free {
            SHADOW
        } else {
            item.color
        };
        canvas.text(area.left, area.top, &number, Font::Dialog, color);
        canvas.text(area.left + 24, area.top, item.text, Font::Dialog, color);
        if let Sitter::Person(person) = &seat.sitter {
            let text = if person.online { "is here" } else { "is away" };
            canvas.text_right(
                area.right - 4,
                area.top,
                text,
                Font::Arial8,
                Color::DARK_BLUE,
            );
        }
    }
}

impl Window for RoomDialog {
    fn title(&self, _world: &World) -> String {
        self.game.setup.name.clone()
    }

    fn size(&self) -> Size {
        self.form.size
    }

    fn draw(&mut self, canvas: &mut Canvas, _world: &World) {
        self.form
            .draw_items(canvas, &mut |canvas, item| match item.list {
                SEATS => self.draw_seat(canvas, item),
                _ => plain_item(canvas, item),
            });
    }

    fn handle(&mut self, input: &Input, world: &mut World) -> Answer {
        if input.event == Event::Tick {
            if let Some(Err(why)) = self.waiting.check(world) {
                return MessageBox::answer(why, Buttons::Ok);
            }
            if !self.waiting.is_on() && !self.refresh(world) {
                return self.close(world);
            }
        }
        let Some(act) = self.form.handle(input) else {
            return Answer::Nothing;
        };
        if self.waiting.is_on() && act.id != CANCEL {
            return Answer::Nothing;
        }
        match act.id {
            SIT => {
                self.asked = Some(Asked::Race);
                return Answer::Open(Box::new(RaceDialog::new(world)));
            }
            COMPUTER => return self.computers(input.screen),
            FREE => self.set_seat(world, self.seat(), None),
            SETTINGS => {
                let game = Some(self.game.clone());
                return Answer::Open(Box::new(SetupDialog::new(world, game)));
            }
            INVITE => return Answer::Open(Box::new(InviteDialog::new(world, self.game.clone()))),
            TAKE_BACK => {
                let guest = self
                    .form
                    .selected(GUESTS)
                    .and_then(|at| self.game.invited.get(at));
                if let Some((guest, _)) = guest.cloned() {
                    let game = self.game.id.clone();
                    self.waiting
                        .ask(world, Ask::TakeBackInvitation { game, guest });
                }
            }
            START => {
                self.asked = Some(Asked::Start);
                let free = self
                    .game
                    .seats
                    .iter()
                    .filter(|s| s.sitter == Sitter::Free)
                    .count();
                let text = match free {
                    0 => "Start the game?".to_string(),
                    1 => "One seat is still free and will be left out. Start the game?".to_string(),
                    n => format!("{n} seats are still free and will be left out. Start the game?"),
                };
                return MessageBox::answer(text, Buttons::YesNo);
            }
            CANCEL => return self.close(world),
            _ => {}
        }
        Answer::Nothing
    }

    fn reply(&mut self, reply: Reply, world: &mut World) -> Answer {
        let game = self.game.id.clone();
        match (self.asked.take(), reply) {
            (Some(Asked::Race), Reply::File(race)) => {
                let race = Bytes(race);
                self.waiting.ask(world, Ask::Join { game, race });
            }
            (Some(Asked::Computer(seat)), Reply::Number(line)) => {
                let line = u16::try_from(line).unwrap_or(0);
                let small = |n: u16| u8::try_from(n).unwrap_or(0);
                let computer = Computer {
                    kind: (line / 4 != RANDOM).then(|| small(line / 4)),
                    strength: small(line % 4),
                };
                self.set_seat(world, seat, Some(computer));
            }
            (Some(Asked::Start), Reply::Yes) => self.waiting.ask(world, Ask::StartGame { game }),
            _ => {}
        }
        Answer::Nothing
    }
}
