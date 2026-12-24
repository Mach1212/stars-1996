//! The small dialog that asks for a new name.

use super::{place, stick};
use crate::gfx::{Canvas, Point, Size};
use crate::guide;
use crate::input::Input;
use crate::win::form::{CANCEL, HELP, OK};
use crate::win::{Answer, Form, Reply, Window};
use crate::world::World;

const TEMPLATE: u16 = 2019;
const NAME: u16 = 268;

/// Where it opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    At(Point),
    /// Where the settings say one with this name was left, or the middle of the screen.
    Kept(&'static str),
}

/// It replies with [`Reply::Text`] when the name is accepted.
pub struct RenameDialog {
    form: Form,
    title: String,
    topic: u32,
    place: Place,
}

impl RenameDialog {
    /// One that shows `name` and takes at most `limit` letters. Without a title it has the one of its
    /// template, which asks for the name of a battle plan.
    #[must_use]
    pub fn new(
        world: &World,
        title: Option<&str>,
        name: &str,
        limit: usize,
        topic: u32,
        place: Place,
    ) -> Option<Self> {
        let template = world.art.pack().dialog(TEMPLATE).ok()?;
        let mut form = Form::new(&template);
        form.limit(NAME, limit);
        form.set_text(NAME, name);
        form.focus(NAME);
        Some(Self {
            form,
            title: title.map_or(template.caption, str::to_string),
            topic,
            place,
        })
    }
}

impl Window for RenameDialog {
    fn title(&self, _world: &World) -> String {
        self.title.clone()
    }

    fn size(&self) -> Size {
        self.form.size
    }

    fn place(&self, world: &World) -> Option<Point> {
        match self.place {
            Place::At(corner) => Some(corner),
            Place::Kept(name) => place(world, name),
        }
    }

    fn moved(&mut self, corner: Point, world: &mut World) {
        if let Place::Kept(name) = self.place {
            stick(world, name, corner);
        }
    }

    fn draw(&mut self, canvas: &mut Canvas, _world: &World) {
        self.form.draw(canvas);
    }

    fn handle(&mut self, input: &Input, world: &mut World) -> Answer {
        match self.form.handle(input).map(|act| act.id) {
            Some(OK) => Answer::Close(Reply::Text(self.form.text(NAME))),
            Some(CANCEL) => Answer::Close(Reply::Cancel),
            Some(HELP) => guide::open(world, Some(self.topic)),
            _ => Answer::Nothing,
        }
    }
}
