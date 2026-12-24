//! What all windows share.

use std::collections::BTreeMap;

use stars_formats::ProductionTemplate;

use crate::art::Art;
use crate::files::{Files, MemoryFiles};
use crate::game::Game;
use crate::gfx::Point;
use crate::guide::Guide;
use crate::online::Online;
use crate::tutorial::Tutorial;
use crate::view::View;

/// A game that is open, and what the player looks at in it.
pub struct Session {
    /// What the title of the main window calls the file.
    pub name: String,
    pub game: Game,
    pub view: View,
    pub origin: Origin,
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

    /// Where a window was left, kept as `x,y`.
    #[must_use]
    pub fn place(&self, name: &str) -> Option<Point> {
        let (x, y) = self.values.get(name)?.split_once(',')?;
        Some(Point::new(x.parse().ok()?, y.parse().ok()?))
    }

    pub fn set_place(&mut self, name: &str, at: Point) {
        self.set(name, format!("{},{}", at.x, at.y));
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
            tutorial: Tutorial::default(),
            now: 0.0,
            chance: 0,
        }
    }

    pub fn start(&mut self, name: String, mut game: Game) {
        // The first of the player's templates for queues is what new planets build, in every game.
        let kept: Option<String> = self.settings.get(&ProductionTemplate::ini_key(0));
        let kept = kept.and_then(|text| ProductionTemplate::decode_ini(&text));
        game.default_queue = Some(kept.and_then(|t| t.queue).unwrap_or_default());
        let mut view = View::new(&game);
        view.recall(&self.settings);
        self.session = Some(Session {
            name,
            game,
            view,
            origin: Origin::default(),
        });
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
    fn a_place_is_read_as_it_is_kept() {
        let mut settings = Settings::default();
        settings.set_place("RenameDlg", Point::new(70, 144));
        assert_eq!(
            settings.get::<String>("RenameDlg").as_deref(),
            Some("70,144")
        );
        assert_eq!(settings.place("RenameDlg"), Some(Point::new(70, 144)));
        settings.set("RenameDlg", "here");
        assert_eq!(settings.place("RenameDlg"), None);
    }
}
