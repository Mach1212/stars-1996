//! The settings of a game with others.

use stars_core::newgame::{Density, Size as Span, StartDistance};
use stars_protocol::{Access, Answer as Told, Ask, Game, Pace, Setup, Universe};

use super::room::RoomDialog;
use super::text::PACES;
use super::waiting::Waiting;
use crate::gfx::{Canvas, Size};
use crate::input::Input;
use crate::new_game::advanced::AdvancedWizard;
use crate::win::form::{CANCEL, OK};
use crate::win::message::{Buttons, MessageBox};
use crate::win::plan::Plan;
use crate::win::{Answer, Form, Reply, Window};
use crate::world::World;

const NAME: u16 = 10;
const NOTE: u16 = 11;
const ACCESS: u16 = 12;
const PACE: u16 = 13;
const SEATS: u16 = 14;
const SIZE: u16 = 15;
const DENSITY: u16 = 16;
const DISTANCE: u16 = 17;
const VICTORY: u16 = 18;
const MARKS: u16 = 20;

const ACCESSES: [(Access, &str); 3] = [
    (Access::Public, "Anyone may join"),
    (Access::Friends, "Friends may join"),
    (Access::Invited, "Only by invitation"),
];

type Mark = (&'static str, fn(&mut Universe) -> &mut bool);

/// The check boxes of the original's advanced new game.
const CHOICES: [Mark; 7] = [
    ("&Beginner: Unlimited Minerals", |u| &mut u.max_minerals),
    ("Slower &Tech Advances", |u| &mut u.slow_tech),
    ("Accelerated BBS &Play", |u| &mut u.accelerated),
    ("No Random &Events", |u| &mut u.no_random_events),
    ("Computer Players Form &Alliances", |u| {
        &mut u.computers_allied
    }),
    ("Public Player &Scores", |u| &mut u.public_scores),
    ("&Galaxy Clumping", |u| &mut u.clumping),
];

pub struct SetupDialog {
    form: Form,
    /// The game that is changed, or nothing for a new one.
    game: Option<Game>,
    setup: Setup,
    waiting: Waiting,
}

impl SetupDialog {
    #[must_use]
    pub fn new(world: &World, game: Option<Game>) -> Self {
        let mut plan = Plan::new(268, 208)
            .label((8, 9, 44, 9), "&Name:")
            .edit(NAME, (54, 7, 206, 12))
            .label((8, 25, 44, 9), "&Description:")
            .edit(NOTE, (54, 23, 206, 12))
            .label((8, 42, 44, 9), "&Who:")
            .combo(ACCESS, (54, 40, 88, 50))
            .label((150, 42, 28, 9), "Sea&ts:")
            .combo(SEATS, (180, 40, 80, 110))
            .label((8, 59, 44, 9), "New &year:")
            .combo(PACE, (54, 57, 88, 86))
            .frame((8, 76, 252, 106), "Universe")
            .label((16, 90, 60, 9), "&Size:")
            .combo(SIZE, (16, 100, 72, 58))
            .label((16, 118, 60, 9), "D&ensity:")
            .combo(DENSITY, (16, 128, 72, 50))
            .label((16, 146, 60, 9), "&Positions:")
            .combo(DISTANCE, (16, 156, 72, 50))
            .button(VICTORY, (8, 188, 70, 14), "&Victory Conditions...")
            .default_button(OK, (86, 188, 44, 14), "OK")
            .button(CANCEL, (138, 188, 44, 14), "Cancel");
        for ((id, top), (text, _)) in (MARKS..).zip((89..).step_by(13)).zip(CHOICES) {
            plan = plan.check(id, (100, top, 156, 11), text);
        }
        let setup = game
            .as_ref()
            .map_or_else(|| new_setup(world), |game| game.setup.clone());
        let mut dialog = Self {
            form: plan.form(),
            game,
            setup,
            waiting: Waiting::default(),
        };
        dialog.show();
        dialog
    }

    fn show(&mut self) {
        let (form, setup) = (&mut self.form, &mut self.setup);
        form.limit(NAME, 31);
        form.limit(NOTE, 200);
        form.set_text(NOTE, &setup.note);
        form.set_text(NAME, &setup.name);
        let mut choose = |id, names: Vec<&str>, at: usize| {
            form.fill(
                id,
                names.into_iter().map(str::to_string).collect(),
                Some(at),
            );
        };
        let access = ACCESSES
            .iter()
            .position(|(access, _)| *access == setup.access);
        choose(
            ACCESS,
            ACCESSES.map(|(_, text)| text).to_vec(),
            access.unwrap_or(0),
        );
        let pace = PACES
            .iter()
            .position(|(minutes, _)| *minutes == setup.pace.minutes);
        choose(
            PACE,
            PACES.map(|(_, text)| text).to_vec(),
            pace.unwrap_or(0),
        );
        let seats: Vec<String> = (2..=16).map(|n| n.to_string()).collect();
        choose(
            SEATS,
            seats.iter().map(String::as_str).collect(),
            setup.seats.max(2) - 2,
        );
        let of = &setup.universe;
        choose(SIZE, Span::ALL.map(Span::name).to_vec(), of.size.into());
        choose(
            DENSITY,
            Density::ALL.map(Density::name).to_vec(),
            of.density.into(),
        );
        choose(
            DISTANCE,
            StartDistance::ALL.map(StartDistance::name).to_vec(),
            of.distance.into(),
        );
        for (id, (_, mark)) in (MARKS..).zip(CHOICES) {
            form.check(id, *mark(&mut setup.universe));
        }
        form.focus(NAME);
    }

    fn read(&mut self) -> Setup {
        let mut setup = self.setup.clone();
        let form = &self.form;
        let at = |id| form.selected(id).unwrap_or(0);
        let small = |id| u8::try_from(at(id)).unwrap_or(0);
        setup.name = form.text(NAME);
        setup.note = form.text(NOTE);
        setup.access = ACCESSES[at(ACCESS)].0;
        setup.pace = Pace {
            minutes: PACES[at(PACE)].0,
        };
        setup.seats = at(SEATS) + 2;
        setup.universe.size = small(SIZE);
        setup.universe.density = small(DENSITY);
        setup.universe.distance = small(DISTANCE);
        for (id, (_, mark)) in (MARKS..).zip(CHOICES) {
            *mark(&mut setup.universe) = form.is_checked(id);
        }
        setup
    }
}

fn new_setup(world: &World) -> Setup {
    let name = world
        .online
        .lobby
        .as_ref()
        .map_or("", |lobby| &lobby.me.name);
    let plain: String = name.chars().filter(char::is_ascii).collect();
    Setup {
        name: format!("{plain}'s game"),
        note: String::new(),
        access: Access::Public,
        pace: Pace {
            minutes: Some(24 * 60),
        },
        seats: 4,
        universe: Universe::default(),
    }
}

impl Window for SetupDialog {
    fn title(&self, _world: &World) -> String {
        let title = if self.game.is_some() {
            "Change the Game"
        } else {
            "New Multiplayer Game"
        };
        title.to_string()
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
                return Answer::Replace(Box::new(RoomDialog::new(world, *game)))
            }
            Some(Ok(_)) => return Answer::Close(Reply::Ok),
            Some(Err(why)) => return MessageBox::answer(why, Buttons::Ok),
            None => {}
        }
        match self.form.handle(input).map(|act| act.id) {
            Some(VICTORY) => {
                let size = Span::ALL[self.form.selected(SIZE).unwrap_or(1).min(4)];
                let victory = self.setup.universe.victory.as_deref();
                let page = AdvancedWizard::victory_only(world, size, victory);
                Answer::Open(Box::new(page))
            }
            Some(OK) if !self.waiting.is_on() => {
                let setup = self.read();
                let ask = match &self.game {
                    None => Ask::CreateGame(setup),
                    Some(game) => Ask::ChangeGame {
                        game: game.id.clone(),
                        setup,
                    },
                };
                self.waiting.ask(world, ask);
                Answer::Nothing
            }
            Some(CANCEL) => Answer::Close(Reply::Cancel),
            _ => Answer::Nothing,
        }
    }

    fn reply(&mut self, reply: Reply, _world: &mut World) -> Answer {
        if let Reply::File(bytes) = reply {
            self.setup.universe.victory = Some(bytes);
        }
        Answer::Nothing
    }
}
