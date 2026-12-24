//! The File and Turn menus: new games, opening and saving turns, leaving them, and the next year
//! when the player hosts the game alone. The password the player's turns are under, too.

use stars_formats::{password, LogRecord, PasswordChange};

use crate::dialogs::file::{FileDialog, GAME_FILTERS};
use crate::dialogs::password::{NewPasswordDialog, PasswordDialog};
use crate::dialogs::save_turn::{save_as_answered, SaveTurnDialog};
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
use crate::win::message::MessageBox;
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
pub const CHANGE_PASSWORD: u16 = 270;
/// Help > Tutorial, which leaves the open game for the tutorial's.
pub const TUTORIAL: u16 = 0x9c5;
/// `Unable to open the new turn file \t.`
const CANT_OPEN_NEW_TURN: u16 = 0x01b;

/// What is done once the question about saving the open turn is answered.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Then {
    /// The file chosen in Open.
    Open(String),
    Close,
    Tutorial,
}

/// What a window above is being waited for.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Asked {
    /// Whether to leave the tutorial that runs, for a command of the menu.
    LeavingTutorial(u16),
    /// Whether to destroy the tutorial's game that was played before.
    TutorialAgain,
    Saving(Then),
    /// The first turn of a new game.
    New,
    File,
    /// The password of a file, which opens then.
    Password(String),
    /// The password the open turn is under, before it is changed.
    OldPassword,
    NewPassword,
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
            CHANGE_PASSWORD,
            TUTORIAL,
        ]
        .contains(&command)
    }

    pub fn choose(&mut self, command: u16, world: &mut World, play: &mut Play) -> Answer {
        if command == TUTORIAL && world.tutorial.is_running() {
            return tutorial::open(world);
        }
        if [NEW, OPEN, CLOSE, EXIT].contains(&command) {
            let turn = world.session.as_ref().map_or(0, |s| s.game.state.turn);
            if let Some(text) = world.tutorial.asks_before_leaving(turn) {
                self.asked = Some(Asked::LeavingTutorial(command));
                return MessageBox::question(world.text(text));
            }
            Self::end_tutorial(world);
        }
        let owner = Point::new(0, super::TOP);
        match command {
            NEW => {
                self.asked = Some(Asked::New);
                Answer::Open(Box::new(NewGameDialog::new(world)))
            }
            OPEN => {
                self.asked = Some(Asked::File);
                FileDialog::open(world, &GAME_FILTERS, owner)
            }
            // The original's Exit asks the same question as it closes its window and quits; here
            // there is nothing to quit to but the title screen.
            CLOSE | EXIT => self.ask_saving(Then::Close, world),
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
            GENERATE => self.generate(world, play),
            CHANGE_PASSWORD => self.change_password(world),
            TUTORIAL => self.ask_saving(Then::Tutorial, world),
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
            Err(message) => MessageBox::stop(message),
        }
    }

    /// The next year of a game the player hosts alone: the orders are written, the year generated,
    /// and the new turn opened.
    fn generate(&mut self, world: &mut World, play: &mut Play) -> Answer {
        if !is_single_player(world) {
            return Answer::Nothing;
        }
        if let Err(text) = world.tutorial.may_generate() {
            return MessageBox::stop(world.text(text));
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
            Err(message) => return MessageBox::stop(message),
        }
        if let Err(message) = next_year(world, &base, &vec![None; players]) {
            return MessageBox::stop(message);
        }
        // The new turn may be under a new password.
        let cant_open = world.text(CANT_OPEN_NEW_TURN).replacen("\\t", &name, 1);
        let opened = open_file(world, &name).map_err(|_| cant_open);
        self.opened(opened, &name, world)
    }

    fn end_tutorial(world: &mut World) {
        world.tutorial.end(world.session.as_mut());
    }

    /// Begins the tutorial afresh, or goes on with the one played before: opening its game starts
    /// it.
    fn tutorial(world: &mut World, afresh: bool) -> Answer {
        let begun = if afresh {
            begin_tutorial(world)
        } else {
            open_file(world, tutorial::game::NAME).map(|_| ())
        };
        match begun {
            Ok(()) => Answer::Nothing,
            Err(message) => MessageBox::stop(message),
        }
    }

    /// Asks whether to save the open turn when it changed, as the original does once the game is
    /// about to go, then goes on.
    fn ask_saving(&mut self, then: Then, world: &mut World) -> Answer {
        match SaveTurnDialog::ask(world) {
            Some(question) => {
                self.asked = Some(Asked::Saving(then));
                Answer::Open(Box::new(question))
            }
            None => self.go_on(then, world),
        }
    }

    fn go_on(&mut self, then: Then, world: &mut World) -> Answer {
        match then {
            Then::Open(name) => {
                let opened = open_file(world, &name);
                self.opened(opened, &name, world)
            }
            Then::Close => {
                world.session = None;
                Answer::Replace(Box::new(TitleScreen::new()))
            }
            Then::Tutorial if tutorial_exists(world) => {
                self.asked = Some(Asked::TutorialAgain);
                MessageBox::question(world.text(TUTORIAL_AGAIN))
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
                }
                self.asked = Some(Asked::Other);
                Answer::Open(window)
            }
            Ok(Opened::Locked(salt)) => {
                self.asked = Some(Asked::Password(name.to_string()));
                Answer::Open(Box::new(PasswordDialog::new(world, salt)))
            }
            Err(message) => {
                self.asked = Some(Asked::Other);
                MessageBox::stop(message)
            }
        }
    }

    /// Asks for a new password, after the one the turn is under when that was not typed yet.
    fn change_password(&mut self, world: &World) -> Answer {
        let turn = world.session.as_ref();
        let salt = turn.map_or(0, |s| s.game.player().password);
        if world.is_locked(salt) {
            self.asked = Some(Asked::OldPassword);
            return Answer::Open(Box::new(PasswordDialog::new(world, salt)));
        }
        self.asked = Some(Asked::NewPassword);
        Answer::Open(Box::new(NewPasswordDialog::new(world, None)))
    }

    /// A window the circle opened has closed. Nothing when it was not waiting for one.
    pub fn reply(&mut self, reply: &Reply, world: &mut World, play: &mut Play) -> Option<Answer> {
        let asked = self.asked.take()?;
        Some(match (asked, reply) {
            (Asked::LeavingTutorial(command), Reply::Yes) => {
                Self::end_tutorial(world);
                self.choose(command, world, play)
            }
            (Asked::LeavingTutorial(_), _) => Answer::Nothing,
            (Asked::TutorialAgain, reply) => Self::tutorial(world, *reply == Reply::Yes),
            (Asked::Saving(then), reply) => match save_as_answered(world, reply) {
                Ok(()) => self.go_on(then, world),
                Err(message) => MessageBox::stop(message),
            },
            (Asked::File, Reply::Text(name)) => self.ask_saving(Then::Open(name.clone()), world),
            (Asked::New, Reply::Text(name)) => self.go_on(Then::Open(name.clone()), world),
            (Asked::Password(name), Reply::Ok) => self.go_on(Then::Open(name), world),
            (Asked::OldPassword, Reply::Ok) => self.change_password(world),
            (Asked::NewPassword, Reply::Text(typed)) => {
                let salt = password::salt(typed);
                let order = LogRecord::change_password(PasswordChange { salt });
                if let Some(session) = &mut world.session {
                    session.game.give(order);
                }
                Answer::Nothing
            }
            // With no game left to show, the title screen comes.
            _ if world.session.is_none() => Answer::Replace(Box::new(TitleScreen::new())),
            _ => Answer::Nothing,
        })
    }
}
