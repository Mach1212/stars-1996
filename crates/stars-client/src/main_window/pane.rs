//! What the parts of the main window have in common.

use crate::gfx::{Canvas, Point, Size};
use crate::input::{Input, Key};
use crate::win::{Answer, Reply};
use crate::world::World;

/// Something a pane wants of the main window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    /// Nothing, but what was handled is not for anybody else.
    Taken,
    /// A line of the menu, by its number in the original.
    Command(u16),
    /// A key, as if the player had pressed it with nothing in the way.
    Key(Key),
    /// The recording of one of the year's battles, by its number.
    Recording(usize),
    /// A part in the Technology Browser, by its kind and its number among them.
    Part(u16, usize),
}

/// A part of the main window. All places are relative to its corner.
pub trait Pane {
    fn draw(&mut self, canvas: &mut Canvas, size: Size, world: &World);

    /// The mouse, from a press in this pane until the button is let go, and otherwise while it is over it.
    /// Keys come here too when the main window has no use for them; [`Answer::Nothing`] passes them on.
    fn handle(&mut self, input: &Input, size: Size, world: &mut World) -> Answer;

    /// A window that this pane opened has closed.
    fn reply(&mut self, _reply: Reply, _world: &mut World) -> Answer {
        Answer::Nothing
    }

    /// The name of the pointer over a place, or nothing for the arrow.
    fn pointer(&self, _at: Point, _size: Size, _world: &World) -> Option<&'static str> {
        None
    }

    /// What the last thing handled asks of the main window, once.
    fn request(&mut self) -> Option<Request> {
        None
    }

    /// Whether the player is writing in this pane, so that keys are for it alone.
    fn has_keyboard(&self) -> bool {
        false
    }

    /// The player went on to something else.
    fn lose_keyboard(&mut self) {}
}
