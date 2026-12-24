//! The Player's Guide.

use crate::win::message::{Buttons, MessageBox};
use crate::win::Answer;
use crate::world::World;

/// Opens the guide at the topic of a dialog or a part of the main window, by the number the original's
/// Help button gives, or at its contents.
#[must_use]
pub fn open(_world: &World, _context: Option<u32>) -> Answer {
    MessageBox::answer("The Player's Guide is not here yet.", Buttons::Ok)
}
