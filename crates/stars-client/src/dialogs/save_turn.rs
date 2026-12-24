//! The question before a changed turn is left: `Do you want to save your turn before exiting?`
//!
//! The original asks it where the open game is destroyed: after the file to open is chosen,
//! after a new game is named, and on Close.

use crate::files::{is_single_player, save_turn};
use crate::gfx::{Canvas, Point, Size};
use crate::guide;
use crate::input::Input;
use crate::main_window::TOP;
use crate::multiplayer::play::orders_to_send;
use crate::win::form::{owned_corner, HELP};
use crate::win::{Act, Answer, Form, Reply, Window};
use crate::world::{Origin, World};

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
    pub fn new(world: &World) -> Self {
        let template = if is_single_player(world) {
            ALONE
        } else {
            WITH_SUBMIT
        };
        let dialog = world.art.pack().dialog(template).unwrap_or_default();
        Self {
            form: Form::new(&dialog),
            template,
        }
    }

    /// The question, when the open turn changed; nothing when there is nothing to ask.
    #[must_use]
    pub fn ask(world: &World) -> Option<Self> {
        let changed = world.session.as_ref().is_some_and(|s| s.game.changed);
        changed.then(|| Self::new(world))
    }
}

/// Saves the open turn as the question was answered: [`Reply::Yes`] saves, [`Reply::Ok`] saves and
/// submits, anything else leaves it as it is. A turn from the server goes back there, one from
/// files to the game's folder.
///
/// # Errors
/// When the orders cannot be written.
pub fn save_as_answered(world: &mut World, reply: &Reply) -> Result<(), String> {
    let submit = match reply {
        Reply::Yes => false,
        Reply::Ok => true,
        _ => return Ok(()),
    };
    let origin = world.session.as_ref().map(|s| &s.origin);
    if matches!(origin, Some(Origin::Server { .. })) {
        if let Some(ask) = orders_to_send(world, submit)? {
            world.online.tell(ask);
        }
        return Ok(());
    }
    save_turn(world, submit)
}

impl Window for SaveTurnDialog {
    fn title(&self, world: &World) -> String {
        let dialog = world.art.pack().dialog(self.template);
        dialog.map_or_else(|_| String::new(), |d| d.caption)
    }

    fn size(&self) -> Size {
        self.form.size
    }

    /// At the main window's corner, as the original has it.
    fn place(&self, _world: &World) -> Option<Point> {
        Some(owned_corner(Point::new(0, TOP)))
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
