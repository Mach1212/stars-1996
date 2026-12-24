//! The bare desktop of Windows, which the original shows under the host dialog: it hides its own
//! window while hosting.

use crate::gfx::{Canvas, Rect, Size, SCREEN};
use crate::input::Input;
use crate::title::TitleScreen;
use crate::win::look::FACE;
use crate::win::{Answer, Frame, Reply, Window};
use crate::world::World;

pub struct Desktop {
    /// The window to open over it, once it shows.
    opening: Option<Box<dyn Window>>,
}

impl Desktop {
    /// Shows a window over the bare desktop; when that closes, the title screen comes.
    #[must_use]
    pub fn under(window: impl Window + 'static) -> Self {
        Self {
            opening: Some(Box::new(window)),
        }
    }
}

impl Window for Desktop {
    fn frame(&self) -> Frame {
        Frame::Bare
    }

    fn title(&self, _world: &World) -> String {
        String::new()
    }

    fn size(&self) -> Size {
        SCREEN
    }

    fn is_modal(&self) -> bool {
        false
    }

    fn draw(&mut self, canvas: &mut Canvas, _world: &World) {
        canvas.fill(Rect::at(0, 0, SCREEN.width, SCREEN.height), FACE);
    }

    fn handle(&mut self, _input: &Input, _world: &mut World) -> Answer {
        match self.opening.take() {
            Some(window) => Answer::Open(window),
            None => Answer::Nothing,
        }
    }

    fn reply(&mut self, _reply: Reply, _world: &mut World) -> Answer {
        Answer::Replace(Box::new(TitleScreen::after_game(None)))
    }
}
