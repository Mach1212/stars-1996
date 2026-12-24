//! What all windows share.

use std::collections::BTreeMap;

use stars_formats::ProductionTemplate;

use crate::art::Art;
use crate::game::Game;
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
pub struct Settings(pub BTreeMap<String, String>);

impl Settings {
    #[must_use]
    pub fn get<T: std::str::FromStr>(&self, name: &str) -> Option<T> {
        self.0.get(name)?.parse().ok()
    }

    pub fn set(&mut self, name: &str, value: impl ToString) {
        self.0.insert(name.to_string(), value.to_string());
    }
}

pub struct World {
    pub art: Art,
    pub session: Option<Session>,
    pub settings: Settings,
    pub wishes: Vec<Wish>,
    pub online: Online,
    /// The Player's Guide: what its window shows, so that a Help button finds the window that is open.
    pub guide: Guide,
    pub tutorial: Tutorial,
    /// Milliseconds on a clock that never goes back.
    pub now: f64,
}

impl World {
    #[must_use]
    pub fn new(art: Art) -> Self {
        Self {
            art,
            session: None,
            settings: Settings::default(),
            wishes: Vec::new(),
            online: Online::default(),
            guide: Guide::default(),
            tutorial: Tutorial::default(),
            now: 0.0,
        }
    }

    pub fn start(&mut self, name: String, mut game: Game) {
        // The first of the player's templates for queues is what new planets build, in every game.
        let kept: Option<String> = self.settings.get(&ProductionTemplate::ini_key(0));
        let kept = kept.and_then(|text| ProductionTemplate::decode_ini(&text));
        game.default_queue = Some(kept.and_then(|t| t.queue).unwrap_or_default());
        let view = View::new(&game);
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
