//! What all windows share.

use std::collections::BTreeMap;

use stars_formats::{password, DefaultQueue, ProductionTemplate};

use crate::art::Art;
use crate::files::{Files, MemoryFiles};
use crate::game::Game;
use crate::gfx::{Point, Size};
use crate::guide::Guide;
use crate::main_window::message_after;
use crate::online::Online;
use crate::tutorial::Tutorial;
use crate::view::{Command, Object, View};

/// The settings that keep where a player was in a game, by their names in the original's string
/// table: `Selection` is a letter for the kind, one for the player and the id, as `SB12` for the
/// second player's fleet 12; `Message` is how many messages come before the one shown; `GameID`
/// says which game, in hex, and `Turn` which year of it.
const SELECTION: u16 = 0x098;
const MESSAGE: u16 = 0x0cb;
const GAME_ID: u16 = 0x0ac;
const TURN: u16 = 0x09c;

/// A game that is open, and what the player looks at in it.
pub struct Session {
    /// What the title of the main window calls the file.
    pub name: String,
    pub game: Game,
    pub view: View,
    pub origin: Origin,
}

impl Session {
    /// Selects a planet as a click on the map does, takes command of one of the player's, and brings it
    /// to the middle of the map.
    pub fn show_planet(&mut self, id: i16) {
        let (game, view) = (&self.game, &mut self.view);
        if game.planet(id).is_some_and(|planet| game.is_mine(planet)) {
            view.take_command(Command::Planet(id));
        } else {
            view.selected = Object::Planet(id);
        }
        if let Some(at) = game.planet_position(id) {
            view.center = at;
        }
    }

    /// The same for a fleet. On the map the planet it is at is selected instead, and somebody else's
    /// stands for its place: the planet, else a fleet of the player's, else the first fleet there.
    pub fn show_fleet(&mut self, word: u16) {
        let (game, view) = (&self.game, &mut self.view);
        let Some(fleet) = game.fleet(word) else {
            return;
        };
        let at = fleet.position;
        let mut shown = word;
        if fleet.owner == game.owner() {
            view.take_command(Command::Fleet(word));
        } else {
            let here = || {
                game.state
                    .fleets
                    .iter()
                    .filter(|other| other.position == at)
            };
            let ours = here().find(|other| other.owner == game.owner());
            shown = ours
                .or_else(|| here().next())
                .map_or(word, |fleet| fleet.word());
        }
        view.selected = game
            .planet_at(at)
            .map_or(Object::Fleet(shown), Object::Planet);
        view.center = at;
    }
}

/// Where a turn came from, and where its orders go.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Origin {
    /// The player's own files.
    #[default]
    Files,
    /// A game on the server, in this year since 2400.
    Server { game: String, year: u16 },
}

/// Something only the browser can do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Wish {
    /// Gives the player a file to keep.
    Download {
        name: String,
        kind: &'static str,
        bytes: Vec<u8>,
    },
    SignIn,
    SignOut,
    ManageAccount,
    /// Opens an address in a new tab.
    Visit(String),
    /// Puts a text on the clipboard.
    Copy(String),
    /// Asks for the clipboard's text, to be written into the window in use as if typed.
    Paste,
    /// Windows' beep, which the original gives where something cannot be done, and when a new turn
    /// is there for the host to see.
    Beep,
    /// The same with an address of this server, by its path.
    CopyLink(String),
}

/// What the player chose and wants to find again, as `STARS.INI` keeps it: texts by their names.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Settings {
    pub values: BTreeMap<String, String>,
    changed: bool,
    /// Where dialogs were left. The original forgets that when it ends, so it is no setting to keep.
    places: BTreeMap<&'static str, Point>,
}

impl Settings {
    #[must_use]
    pub fn get<T: std::str::FromStr>(&self, name: &str) -> Option<T> {
        self.values.get(name)?.parse().ok()
    }

    pub fn set(&mut self, name: &str, value: impl ToString) {
        let value = value.to_string();
        if self.values.get(name) != Some(&value) {
            self.values.insert(name.to_string(), value);
            self.changed = true;
        }
    }

    /// Whether anything was set since this was last asked, for whoever keeps the settings.
    pub fn changed(&mut self) -> bool {
        std::mem::take(&mut self.changed)
    }

    /// Where a dialog was left since the program started.
    #[must_use]
    pub fn place(&self, name: &str) -> Option<Point> {
        self.places.get(name).copied()
    }

    pub fn set_place(&mut self, name: &'static str, at: Point) {
        self.places.insert(name, at);
    }

    /// Where a window was left, and how big, as `STARS.INI` writes a window: a letter and the four
    /// corners in four characters each.
    #[must_use]
    pub fn window(&self, name: &str) -> Option<(Point, Size)> {
        let text = self.values.get(name)?;
        if text.len() != 17 {
            return None;
        }
        let field = |at: usize| -> Option<i32> {
            let digits = text.get(1 + at * 4..5 + at * 4)?;
            let value: i32 = digits.replace('-', "").parse().ok()?;
            Some(if digits.contains('-') { -value } else { value })
        };
        let (left, top, right, bottom) = (field(0)?, field(1)?, field(2)?, field(3)?);
        Some((Point::new(left, top), Size::new(right - left, bottom - top)))
    }

    pub fn keep_window(&mut self, name: &str, place: Point, size: Size) {
        let (right, bottom) = (place.x + size.width, place.y + size.height);
        let text = format!("M{:04}{:04}{:04}{:04}", place.x, place.y, right, bottom);
        self.set(name, text);
    }
}

pub struct World {
    pub art: Art,
    pub session: Option<Session>,
    pub settings: Settings,
    /// The folder the game's files are in.
    pub files: Box<dyn Files>,
    pub wishes: Vec<Wish>,
    pub online: Online,
    /// The Player's Guide: what its window shows, so that a Help button finds the window that is open.
    pub guide: Guide,
    /// The report that is open, so that F3 goes on to the next one from anywhere.
    pub report: Option<crate::reports::Kind>,
    /// Whether a dialog is open that keeps the player from the main window. The original's
    /// dialogs read the keys in a loop of their own, where those of the game do nothing.
    pub in_dialog: bool,
    /// Whether the production dialog is open, and whether one that moves cargo or ships is. The
    /// original's reports only beep at a click on a planet's row during the first, and on a fleet's
    /// during the other.
    pub producing: bool,
    pub transferring: bool,
    /// Whether the notes shown so far left each of two numbers other than nought that all the
    /// original's notes share. Its report marks a homeworld by them in its note about a mineral,
    /// which is the one note of the kind that never writes them.
    pub note_left: [bool; 2],
    /// The sheet the score window showed last, which it opens on again.
    pub score_sheet: crate::dialogs::score::Sheet,
    /// The password typed last. What is under the same one opens without asking again.
    pub password: String,
    /// How many wrong ones were typed since the program started.
    pub wrong_passwords: u32,
    /// The row chosen last in the report of others' fleets, from which `[` and `]` go on.
    pub others_row: Option<usize>,
    pub tutorial: Tutorial,
    /// Milliseconds on a clock that never goes back.
    pub now: f64,
    /// Tells the dice of one visit from those of the next, as the clock may start anew.
    pub chance: u32,
}

impl World {
    #[must_use]
    pub fn new(art: Art) -> Self {
        Self {
            art,
            session: None,
            settings: Settings::default(),
            files: Box::new(MemoryFiles::new()),
            wishes: Vec::new(),
            online: Online::default(),
            guide: Guide::default(),
            report: None,
            in_dialog: false,
            producing: false,
            transferring: false,
            note_left: [false; 2],
            score_sheet: crate::dialogs::score::Sheet::default(),
            password: String::new(),
            wrong_passwords: 0,
            others_row: None,
            tutorial: Tutorial::default(),
            now: 0.0,
            chance: 0,
        }
    }

    /// What new planets build, in every game: the first of the templates for queues that are kept.
    #[must_use]
    pub fn default_queue(&self) -> Option<DefaultQueue> {
        let slot = self.tutorial.default_template();
        let kept: Option<String> = self.settings.get(&ProductionTemplate::ini_key(slot));
        let kept = kept.and_then(|text| ProductionTemplate::decode_ini(&text));
        Some(kept.and_then(|t| t.queue).unwrap_or_default())
    }

    /// Opens a game, closing the one that was open: the map looks as the player left it, and
    /// commands what was commanded when this game was last open.
    pub fn start(&mut self, name: String, mut game: Game) {
        let before = self.session.as_ref().map(|session| session.view.clone());
        self.close();
        game.default_queue = self.default_queue();
        game.state.tutorial = self.tutorial.is_running();
        let mut view = View::new(&game);
        // From one turn to the next the map goes on showing what it did.
        match before {
            Some(before) => view.look_like(&before),
            None => view.recall(&self.settings),
        }
        self.session = Some(Session {
            name,
            game,
            view,
            origin: Origin::default(),
        });
        self.restore_selection();
    }

    /// Closes the game that is open.
    pub fn close(&mut self) {
        self.keep_place();
        self.session = None;
    }

    /// Keeps where the player is in the open game, for the next time it is opened
    /// (`WriteIniSettings`).
    pub fn keep_place(&mut self) {
        let Some(session) = &self.session else {
            return;
        };
        let (kind, id) = match session.view.command {
            Command::Planet(id) => ('P', i32::from(id)),
            Command::Fleet(word) => ('S', i32::from(word)),
        };
        let player = char::from(b'B' + u8::try_from(session.game.me).unwrap_or(0));
        let message = session.view.message.unwrap_or(0);
        let kept = [
            (SELECTION, format!("{kind}{player}{id}")),
            (MESSAGE, message.to_string()),
            (GAME_ID, format!("{:x}", session.game.info.id)),
            (TURN, session.game.state.turn.to_string()),
        ];
        for (name, value) in kept {
            self.settings.set(self.art.string(name), value);
        }
    }

    /// Commands again what was commanded when this game was last open, if it is still the
    /// player's, else the home planet, and brings it to the middle of the map. The same year goes on
    /// at the message it was left at. The original's `RestoreSelection`, which runs whenever a turn is
    /// opened.
    fn restore_selection(&mut self) {
        let kept: String = self.settings.get(self.text(SELECTION)).unwrap_or_default();
        let game_id: Option<String> = self.settings.get(self.text(GAME_ID));
        let turn: Option<i16> = self.settings.get(self.text(TURN));
        let message: Option<usize> = self.settings.get(self.text(MESSAGE));
        let Some(session) = &mut self.session else {
            return;
        };
        let game = &session.game;
        let mut letters = kept.chars();
        let kind = letters.next();
        let player = letters
            .next()
            .map(|c| u32::from(c).wrapping_sub(u32::from('B')));
        let id: Option<i32> = letters.as_str().parse().ok();
        let same_game = game_id == Some(format!("{:x}", game.info.id));
        let mine = same_game && player == u32::try_from(game.me).ok();
        let fleet = id.and_then(|id| u16::try_from(id).ok());
        let planet = id.and_then(|id| i16::try_from(id).ok());
        let kept = match kind {
            Some('S') if mine => fleet
                .filter(|word| game.fleet(*word).is_some())
                .map(Object::Fleet),
            Some('P') if mine => planet
                .filter(|id| game.planet(*id).is_some_and(|p| game.is_mine(p)))
                .map(Object::Planet),
            _ => None,
        };
        let before = message.and_then(|at| at.checked_sub(1));
        if let Some(before) = before.filter(|_| mine && turn == Some(game.state.turn)) {
            let next = message_after(game, before);
            session.view.message = next.or(session.view.message);
        }
        match kept {
            Some(Object::Fleet(word)) => session.show_fleet(word),
            Some(Object::Planet(id)) => session.show_planet(id),
            _ => {
                if let Some(home) = game.player().home {
                    session.show_planet(home);
                }
            }
        }
    }

    /// Whether a password still has to be typed for what is under one that folds to `salt`, which
    /// is 0 for none.
    #[must_use]
    pub fn is_locked(&self, salt: u32) -> bool {
        salt != 0 && salt != password::salt(&self.password)
    }

    /// A text of the original by its number.
    #[must_use]
    pub fn text(&self, id: u16) -> &str {
        self.art.string(id)
    }
}

#[cfg(test)]
mod tests {
    use stars_formats::resources::pack::Pack;

    use super::*;

    /// A player who comes back finds the message they were at, but only in the year it belongs to.
    #[test]
    fn a_turn_opened_again_goes_on_at_the_message_it_was_left_at() {
        let Some(original) = std::env::var_os("STARS_REFERENCE") else {
            return;
        };
        let part = |name| std::fs::read(std::path::Path::new(&original).join(name)).unwrap();
        let pack = Pack::from_original(&part("STARS.exe"), part("STARS!.HLP")).expect("2.60i");
        let folder = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../fixtures/games/no-random-events/2415"
        );
        let read = |name: &str| std::fs::read(format!("{folder}/{name}")).ok();
        let (Some(universe), Some(turn)) = (read("Game.xy"), read("Game.m1")) else {
            return;
        };
        let open = || {
            Game::open(&crate::game::TurnFiles {
                universe: &universe,
                turn: &turn,
                history: None,
                orders: None,
            })
            .unwrap()
        };
        let mut world = World::new(Art::new(pack.clone()));
        let shown = |world: &World| world.session.as_ref().unwrap().view.message;
        world.start("game.m1".to_string(), open());
        let first = shown(&world).expect("a message");
        let last = open().state.messages.len() - 1;
        assert!(first < last);
        world.session.as_mut().unwrap().view.message = Some(last);
        world.keep_place();
        let mut again = World::new(Art::new(pack));
        again.settings = world.settings.clone();
        again.start("game.m1".to_string(), open());
        assert_eq!(shown(&again), Some(last));
        let mut later = open();
        later.state.turn += 1;
        world.start("game.m1".to_string(), later);
        assert_eq!(shown(&world), Some(first));
    }

    #[test]
    fn a_window_is_kept_as_the_settings_file_writes_one() {
        let mut settings = Settings::default();
        settings.set("ReportPlanWin", "M-001-00105990399");
        let (place, size) = settings.window("ReportPlanWin").unwrap();
        assert_eq!((place, size), (Point::new(-1, -1), Size::new(600, 400)));
        settings.keep_window("ReportPlanWin", Point::new(212, 184), size);
        assert_eq!(
            settings.get::<String>("ReportPlanWin").unwrap(),
            "M0212018408120584"
        );
        settings.set("ReportPlanWin", "M0212");
        assert!(settings.window("ReportPlanWin").is_none());
    }

    #[test]
    fn the_place_of_a_dialog_is_not_a_setting_to_keep() {
        let mut settings = Settings::default();
        settings.set_place("RenameDlg", Point::new(70, 144));
        assert_eq!(settings.place("RenameDlg"), Some(Point::new(70, 144)));
        assert!(!settings.changed());
        assert!(settings.values.is_empty());
    }
}
