//! The tutorial: eighty pages that walk a new player through 36 years of a sample game.

use crate::win::Answer;
use crate::world::World;

/// Where the tutorial has got to, if it runs.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Tutorial {
    running: bool,
}

/// Something the player just did, that a page may be waiting for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Deed {
    /// A message was read, by its number.
    MessageRead(usize),
}

impl Tutorial {
    #[must_use]
    pub fn is_running(&self) -> bool {
        self.running
    }

    /// A window tells what the player just did.
    pub fn did(&mut self, _deed: Deed) {}
}

/// Help > Tutorial, and the title screen's Begin Tutorial: starts the tutorial, or shows its window
/// again.
#[must_use]
pub fn open(_world: &mut World) -> Answer {
    Answer::Nothing
}

/// Asked by the main window as time goes by: checks the page's task and says whether the tutor's window
/// has to be shown.
#[must_use]
pub fn tick(_world: &mut World) -> Answer {
    Answer::Nothing
}
