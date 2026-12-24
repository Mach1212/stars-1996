//! What all windows share.

use std::collections::BTreeMap;

use stars_formats::{password, DefaultQueue, ProductionTemplate};

use crate::art::Art;
use crate::files::{Files, MemoryFiles};
use crate::game::Game;
use crate::gfx::{Point, Size};
use crate::guide::Guide;
use crate::online::Online;
use crate::tutorial::Tutorial;
use crate::view::{Command, Object, View};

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
    /// The sheet the score window showed last, which it opens on again.
    pub score_sheet: crate::dialogs::score::Sheet,
    /// The password typed last. What is under the same one opens without asking again.
    pub password: String,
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
            score_sheet: crate::dialogs::score::Sheet::default(),
            password: String::new(),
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

    pub fn start(&mut self, name: String, mut game: Game) {
        game.default_queue = self.default_queue();
        game.state.tutorial = self.tutorial.is_running();
        let mut view = View::new(&game);
        view.recall(&self.settings);
        self.session = Some(Session {
            name,
            game,
            view,
            origin: Origin::default(),
        });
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
    use super::*;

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
