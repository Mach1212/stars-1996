//! The File and Turn menus: new games, opening and saving turns, leaving them, and the next year
//! when the player hosts the game alone.

use crate::dialogs::file::{FileDialog, GAME_FILTERS};
use crate::dialogs::password::PasswordDialog;
use crate::dialogs::save_turn::SaveTurnDialog;
use crate::files::{
    begin_tutorial, is_single_player, next_year, open_base, open_file, save_turn, tutorial_exists,
    Opened, TUTORIAL_AGAIN,
};
use crate::gfx::Point;
use crate::input::{Event, Input, Key};
use crate::multiplayer::play::Play;
use crate::new_game::advanced::AdvancedWizard;
use crate::new_game::NewGameDialog;
use crate::race_wizard::{RaceWizard, Subject};
use crate::title::TitleScreen;
use crate::tutorial;
use crate::win::message::{Buttons, Icon, MessageBox};
use crate::win::{Answer, Reply};
use crate::world::{Origin, World};

pub const NEW: u16 = 3800;
pub const RACE_WIZARD: u16 = 129;
pub const OPEN: u16 = 3801;
pub const CLOSE: u16 = 113;
pub const SAVE: u16 = 3802;
pub const SAVE_AND_SUBMIT: u16 = 3803;
pub const EXIT: u16 = 3810;
pub const VIEW_RACE: u16 = 156;
pub const GAME_PARAMETERS: u16 = 158;
pub const GENERATE: u16 = 105;
pub const WAIT_FOR_NEW: u16 = 106;
/// Help > Tutorial, which leaves the open game for the tutorial's.
pub const TUTORIAL: u16 = 0x9c5;
/// `Unable to open the new turn file \t.`
const CANT_OPEN_NEW_TURN: u16 = 0x01b;

/// What is done once the open turn was left.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Then {
    New,
    Open,
    Close,
    Exit,
    Tutorial,
}

/// What a window above is being waited for.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Asked {
    /// Whether to leave the tutorial that runs.
    LeavingTutorial(Then),
    Leaving(Then),
    /// Whether to destroy the tutorial's game that was played before.
    TutorialAgain,
    File,
    Password(String),
    /// A window that took the game's place: when it closes without one, the title screen comes.
    Instead,
    Other,
}

#[derive(Default)]
pub struct Circle {
    asked: Option<Asked>,
}

impl Circle {
    /// The command a key stands for.
    #[must_use]
    pub fn shortcut(input: &Input) -> Option<u16> {
        match input.event {
            Event::Key(Key::F(8)) => Some(VIEW_RACE),
            Event::Key(Key::F(9)) => Some(GENERATE),
            Event::Key(Key::Char(letter)) if input.mods.ctrl => match letter {
                'n' => Some(NEW),
                'o' => Some(OPEN),
                's' => Some(SAVE),
                'a' => Some(SAVE_AND_SUBMIT),
                _ => None,
            },
            _ => None,
        }
    }

    /// Whether a command of the menu is one of these.
    #[must_use]
    pub fn takes(command: u16) -> bool {
        [
            NEW,
            RACE_WIZARD,
            OPEN,
            CLOSE,
            SAVE,
            SAVE_AND_SUBMIT,
            EXIT,
            VIEW_RACE,
            GAME_PARAMETERS,
            GENERATE,
            WAIT_FOR_NEW,
            TUTORIAL,
        ]
        .contains(&command)
    }

    pub fn choose(&mut self, command: u16, world: &mut World, play: &mut Play) -> Answer {
        let owner = Point::new(0, super::TOP);
        match command {
            NEW => self.leave(Then::New, world),
            OPEN => self.leave(Then::Open, world),
            CLOSE => self.leave(Then::Close, world),
            EXIT => self.leave(Then::Exit, world),
            SAVE => Self::save(world, play, false),
            SAVE_AND_SUBMIT => Self::save(world, play, true),
            RACE_WIZARD => {
                self.asked = Some(Asked::Other);
                let wizard = RaceWizard::new(world, Subject::preset(0), false, owner);
                Answer::Open(Box::new(wizard))
            }
            VIEW_RACE => match RaceWizard::view(world) {
                Some(wizard) => {
                    self.asked = Some(Asked::Other);
                    Answer::Open(Box::new(wizard))
                }
                None => Answer::Nothing,
            },
            GAME_PARAMETERS => match AdvancedWizard::view(world) {
                Some(wizard) => {
                    self.asked = Some(Asked::Other);
                    Answer::Open(Box::new(wizard))
                }
                None => Answer::Nothing,
            },
            GENERATE => Self::generate(world, play),
            TUTORIAL if world.tutorial.is_running() => tutorial::open(world),
            TUTORIAL => self.leave(Then::Tutorial, world),
            _ => Answer::Nothing,
        }
    }

    fn save(world: &mut World, play: &mut Play, submit: bool) -> Answer {
        let server = world
            .session
            .as_ref()
            .is_some_and(|s| matches!(s.origin, Origin::Server { .. }));
        let saved = if server {
            play.save(world, submit)
        } else {
            save_turn(world, submit)
        };
        match saved {
            Ok(()) => Answer::Nothing,
            Err(message) => MessageBox::answer(message, Buttons::Ok),
        }
    }

    /// The next year of a game the player hosts alone: the orders are written, the year generated,
    /// and the new turn opened.
    fn generate(world: &mut World, play: &mut Play) -> Answer {
        if !is_single_player(world) {
            return Answer::Nothing;
        }
        if let Err(text) = world.tutorial.may_generate() {
            return MessageBox::new(world.text(text), Buttons::Ok)
                .with_icon(Icon::Hand)
                .open();
        }
        let (Some(base), Some(session)) = (open_base(world), &world.session) else {
            return Answer::Nothing;
        };
        let (name, players) = (session.name.clone(), session.game.state.players.len());
        if let Answer::Open(window) = Self::save(world, play, true) {
            return Answer::Open(window);
        }
        match tutorial::game::next_year(world) {
            Ok(true) => return Answer::Nothing,
            Ok(false) => {}
            Err(message) => return MessageBox::answer(message, Buttons::Ok),
        }
        if let Err(message) = next_year(world, &base, &vec![None; players]) {
            return MessageBox::answer(message, Buttons::Ok);
        }
        match open_file(world, &name, true) {
            Ok(_) => Answer::Nothing,
            Err(_) => MessageBox::answer(
                world.text(CANT_OPEN_NEW_TURN).replacen("\\t", &name, 1),
                Buttons::Ok,
            ),
        }
    }

    /// Leaves the open turn for something else, after the tutorial's question if it runs, and the one
    /// about saving the turn if it changed.
    fn leave(&mut self, then: Then, world: &mut World) -> Answer {
        let turn = world.session.as_ref().map_or(0, |s| s.game.state.turn);
        if let Some(text) = world.tutorial.asks_before_leaving(turn) {
            self.asked = Some(Asked::LeavingTutorial(then));
            return MessageBox::new(world.text(text), Buttons::YesNo)
                .with_icon(Icon::Question)
                .open();
        }
        self.leave_turn(then, world)
    }

    fn leave_turn(&mut self, then: Then, world: &mut World) -> Answer {
        world.tutorial.end(world.session.as_mut());
        let changed = world.session.as_ref().is_some_and(|s| s.game.changed);
        if changed {
            self.asked = Some(Asked::Leaving(then));
            let with_submit = !is_single_player(world);
            return Answer::Open(Box::new(SaveTurnDialog::new(world, with_submit)));
        }
        self.go_on(then, world)
    }

    /// Begins the tutorial afresh, or goes on with the one played before: opening its game starts
    /// it.
    fn tutorial(world: &mut World, afresh: bool) -> Answer {
        let begun = if afresh {
            begin_tutorial(world)
        } else {
            open_file(world, tutorial::game::NAME, true).map(|_| ())
        };
        match begun {
            Ok(()) => Answer::Nothing,
            Err(message) => MessageBox::answer(message, Buttons::Ok),
        }
    }

    fn go_on(&mut self, then: Then, world: &mut World) -> Answer {
        match then {
            Then::New => {
                self.asked = Some(Asked::Other);
                Answer::Open(Box::new(NewGameDialog::new(world)))
            }
            Then::Open => {
                self.asked = Some(Asked::File);
                FileDialog::open(world, &GAME_FILTERS, Point::new(0, super::TOP))
            }
            Then::Close => {
                world.session = None;
                Answer::Nothing
            }
            Then::Exit => {
                world.session = None;
                Answer::Replace(Box::new(TitleScreen::new()))
            }
            Then::Tutorial if tutorial_exists(world) => {
                self.asked = Some(Asked::TutorialAgain);
                MessageBox::new(world.text(TUTORIAL_AGAIN), Buttons::YesNo)
                    .with_icon(Icon::Question)
                    .open()
            }
            Then::Tutorial => Self::tutorial(world, true),
        }
    }

    fn opened(&mut self, opened: Result<Opened, String>, name: &str, world: &mut World) -> Answer {
        match opened {
            Ok(Opened::Turn) => Answer::Nothing,
            Ok(Opened::Window(window)) => {
                if name.to_ascii_lowercase().ends_with(".hst") {
                    world.session = None;
                    self.asked = Some(Asked::Instead);
                } else {
                    self.asked = Some(Asked::Other);
                }
                Answer::Open(window)
            }
            Ok(Opened::Locked(salt)) => {
                self.asked = Some(Asked::Password(name.to_string()));
                Answer::Open(Box::new(PasswordDialog::new(world, salt)))
            }
            Err(message) => MessageBox::answer(message, Buttons::Ok),
        }
    }

    /// A window the circle opened has closed. Nothing when it was not waiting for one.
    pub fn reply(&mut self, reply: &Reply, world: &mut World, play: &mut Play) -> Option<Answer> {
        let asked = self.asked.take()?;
        Some(match (asked, reply) {
            (Asked::LeavingTutorial(then), Reply::Yes) => self.leave_turn(then, world),
            (Asked::LeavingTutorial(_), _) => Answer::Nothing,
            (Asked::TutorialAgain, reply) => Self::tutorial(world, *reply == Reply::Yes),
            (Asked::Leaving(then), Reply::Yes) => {
                Self::save(world, play, false);
                self.go_on(then, world)
            }
            (Asked::Leaving(then), Reply::Ok) => {
                Self::save(world, play, true);
                self.go_on(then, world)
            }
            (Asked::Leaving(then), _) => self.go_on(then, world),
            (Asked::File, Reply::Text(name)) => {
                let opened = open_file(world, name, false);
                self.opened(opened, name, world)
            }
            (Asked::Password(name), Reply::Ok) => {
                let opened = open_file(world, &name, true);
                self.opened(opened, &name, world)
            }
            (Asked::Instead, _) if world.session.is_none() => {
                Answer::Replace(Box::new(TitleScreen::new()))
            }
            _ => Answer::Nothing,
        })
    }
}
