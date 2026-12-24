//! What all windows share.

use crate::art::Art;
use crate::game::Game;
use crate::view::View;

/// A game that is open, and what the player looks at in it.
pub struct Session {
    /// What the title of the main window calls the file.
    pub name: String,
    pub game: Game,
    pub view: View,
}

pub struct World {
    pub art: Art,
    pub session: Option<Session>,
    /// Milliseconds on a clock that never goes back.
    pub now: f64,
}

impl World {
    #[must_use]
    pub fn new(art: Art) -> Self {
        Self {
            art,
            session: None,
            now: 0.0,
        }
    }

    pub fn start(&mut self, name: String, game: Game) {
        let view = View::new(&game);
        self.session = Some(Session { name, game, view });
    }

    /// A text of the original by its number.
    #[must_use]
    pub fn text(&self, id: u16) -> &str {
        self.art.string(id)
    }
}
