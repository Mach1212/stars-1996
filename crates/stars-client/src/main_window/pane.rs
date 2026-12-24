//! What the parts of the main window have in common.

use crate::gfx::{Canvas, Point, Size};
use crate::input::{Input, Key};
use crate::win::{Answer, Reply};
use crate::world::World;

/// Something a pane wants of the main window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    /// A line of the menu, by its number in the original.
    Command(u16),
    /// A key, as if the player had pressed it with nothing in the way.
    Key(Key),
    /// The recording of one of the year's battles, by its place among them.
    Recording(usize),
    /// A part in the Technology Browser, by its kind and its number among them.
    Part(u16, usize),
    /// The cross the map shows for a moment where the selection is.
    PointOut,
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

    /// Whether a press that this pane has just heard of gave it the keyboard. The map and the tiles
    /// take it with every press, the other panes only with one on what can have it
    /// (`SetFocus` in the original's window procedures).
    fn took_keyboard(&self) -> bool {
        self.has_keyboard()
    }

    /// Another pane took the keyboard, or another window is in use: what had it here lets go.
    fn blur(&mut self) {}

    /// Whether something here has the keyboard, so that keys go to this pane alone.
    fn has_keyboard(&self) -> bool {
        false
    }

    /// The name of the pointer over a place, or nothing for the arrow.
    fn pointer(&self, _at: Point, _size: Size, _world: &World) -> Option<&'static str> {
        None
    }

    /// What the last thing handled asks of the main window, once.
    fn request(&mut self) -> Option<Request> {
        None
    }
}
