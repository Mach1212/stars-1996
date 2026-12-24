//! The year's messages.

use super::pane::Pane;
use crate::gfx::{Canvas, Size};
use crate::input::Input;
use crate::win::Answer;
use crate::world::World;

#[derive(Default)]
pub struct MessagesPane;

impl Pane for MessagesPane {
    fn draw(&mut self, _canvas: &mut Canvas, _size: Size, _world: &World) {}

    fn handle(&mut self, _input: &Input, _size: Size, _world: &mut World) -> Answer {
        Answer::Nothing
    }
}
