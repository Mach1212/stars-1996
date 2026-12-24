//! The tiles of the planet or fleet the player commands.

use crate::gfx::{Canvas, Size};
use crate::input::Input;
use crate::main_window::pane::Pane;
use crate::win::Answer;
use crate::world::World;

#[derive(Default)]
pub struct CommandPane;

impl Pane for CommandPane {
    fn draw(&mut self, _canvas: &mut Canvas, _size: Size, _world: &World) {}

    fn handle(&mut self, _input: &Input, _size: Size, _world: &mut World) -> Answer {
        Answer::Nothing
    }
}
