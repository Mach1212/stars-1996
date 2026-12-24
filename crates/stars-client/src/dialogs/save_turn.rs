//! The question before a changed turn is left: `Do you want to save your turn before exiting?`

use crate::gfx::{Canvas, Size};
use crate::guide;
use crate::input::Input;
use crate::win::form::HELP;
use crate::win::{Act, Answer, Form, Reply, Window};
use crate::world::World;

/// With Save and Submit, for a game with others in it, and without, for one played alone.
const WITH_SUBMIT: u16 = 1068;
const ALONE: u16 = 2025;
const SAVE: u16 = 1065;
const SAVE_AND_SUBMIT: u16 = 1066;
const DONT_SAVE: u16 = 1067;
const TOPIC: u32 = 1090;

/// It replies [`Reply::Yes`] for Save, [`Reply::Ok`] for Save and Submit and [`Reply::No`] for
/// leaving the turn as it is. There is no way out of it, as the original has none.
pub struct SaveTurnDialog {
    form: Form,
    template: u16,
}

impl SaveTurnDialog {
    #[must_use]
    pub fn new(world: &World, with_submit: bool) -> Self {
        let template = if with_submit { WITH_SUBMIT } else { ALONE };
        let dialog = world.art.pack().dialog(template).unwrap_or_default();
        Self {
            form: Form::new(&dialog),
            template,
        }
    }
}

impl Window for SaveTurnDialog {
    fn title(&self, world: &World) -> String {
        let dialog = world.art.pack().dialog(self.template);
        dialog.map_or_else(|_| String::new(), |d| d.caption)
    }

    fn size(&self) -> Size {
        self.form.size
    }

    fn draw(&mut self, canvas: &mut Canvas, _world: &World) {
        self.form.draw(canvas);
    }

    fn handle(&mut self, input: &Input, world: &mut World) -> Answer {
        let Some(Act { id, .. }) = self.form.handle(input) else {
            return Answer::Nothing;
        };
        match id {
            SAVE => Answer::Close(Reply::Yes),
            SAVE_AND_SUBMIT => Answer::Close(Reply::Ok),
            DONT_SAVE => Answer::Close(Reply::No),
            HELP => guide::open(world, Some(TOPIC)),
            _ => Answer::Nothing,
        }
    }
}
