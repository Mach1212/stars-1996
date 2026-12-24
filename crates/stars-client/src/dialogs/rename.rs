//! The small dialog a new name is written in: for a fleet, a battle plan, or orders or a queue the
//! player keeps.

use crate::gfx::{Canvas, Font, Point, Size};
use crate::guide;
use crate::input::Input;
use crate::win::form::{What, CANCEL, HELP, OK};
use crate::win::{Answer, Form, Reply, Window};
use crate::world::World;

const TEMPLATE: u16 = 2019;
const NAME: u16 = 268;
const RENAME_FLEET: u16 = 0x2cc;
const RENAME_ZIP_ORDER: u16 = 0x4b1;
const RENAME_TEMPLATE: u16 = 0x4b2;
const FLEET_TOPIC: u32 = 1095;
const ZIP_ORDER_TOPIC: u32 = 3103;
const TEMPLATE_TOPIC: u32 = 1106;
const BATTLE_PLAN_TOPIC: u32 = 1081;
/// How many letters the name of a fleet and that of kept orders may have.
const FLEET_LETTERS: usize = 31;
const ZIP_ORDER_LETTERS: usize = 12;
/// How wide the name of a fleet may get in the plain font of the tiles, where it has to fit.
const WIDEST: i32 = 160;
/// Where the dialog was left the last time, as the original keeps it while it runs.
const PLACE: &str = "RenameDlg";

pub struct RenameDialog {
    form: Form,
    /// The text of the title, or nothing for the template's own, which asks for a battle plan's name.
    title: Option<u16>,
    topic: u32,
    /// A limit to how wide the name may be written.
    widest: Option<i32>,
    place: Option<Point>,
    /// Whether the place it is left at is where the next one opens.
    sticks: bool,
}

/// A place on the screen as the settings keep it.
fn place_from(text: &str) -> Option<Point> {
    let (x, y) = text.split_once(',')?;
    Some(Point::new(x.parse().ok()?, y.parse().ok()?))
}

impl RenameDialog {
    fn form(world: &World, name: &str, letters: usize) -> Option<Form> {
        let mut form = Form::new(&world.art.pack().dialog(TEMPLATE).ok()?);
        form.limit(NAME, letters);
        form.set_text(NAME, name);
        form.focus(NAME);
        Some(form)
    }

    /// The dialog for the name of a fleet. It opens at the corner of the pane the fleet is
    /// commanded in, which is at the left below the toolbar.
    #[must_use]
    pub fn fleet(world: &World, name: &str) -> Option<Self> {
        let toolbar = world.session.as_ref().is_some_and(|s| s.view.toolbar);
        Some(Self {
            form: Self::form(world, name, FLEET_LETTERS)?,
            title: Some(RENAME_FLEET),
            topic: FLEET_TOPIC,
            widest: Some(WIDEST),
            place: Some(Point::new(0, if toolbar { 74 } else { 38 })),
            sticks: true,
        })
    }

    /// The dialog for the name of orders the player keeps. It opens where a dialog for a name was
    /// left the last time.
    #[must_use]
    pub fn zip_order(world: &World, name: &str) -> Option<Self> {
        Self::kept(world, name, RENAME_ZIP_ORDER, ZIP_ORDER_TOPIC)
    }

    /// The dialog for the name of a queue the player keeps as a template. It opens where the one for
    /// orders does, and takes as many letters.
    #[must_use]
    pub fn production_template(world: &World, name: &str) -> Option<Self> {
        Self::kept(world, name, RENAME_TEMPLATE, TEMPLATE_TOPIC)
    }

    fn kept(world: &World, name: &str, title: u16, topic: u32) -> Option<Self> {
        let kept: Option<String> = world.settings.get(PLACE);
        Some(Self {
            form: Self::form(world, name, ZIP_ORDER_LETTERS)?,
            title: Some(title),
            topic,
            widest: None,
            place: kept.as_deref().and_then(place_from),
            sticks: true,
        })
    }

    /// The dialog for the name of a battle plan, with its corner at `corner`.
    #[must_use]
    pub fn battle_plan(world: &World, name: &str, corner: Point) -> Option<Self> {
        Some(Self {
            form: Self::form(world, name, FLEET_LETTERS)?,
            title: None,
            topic: BATTLE_PLAN_TOPIC,
            widest: None,
            place: Some(corner),
            sticks: false,
        })
    }

    /// Cuts the name at its end until it is no wider than it may be.
    fn fit(&mut self) {
        let Some(widest) = self.widest else { return };
        let mut name = self.form.text(NAME);
        if Font::Arial8.width(&name) <= widest {
            return;
        }
        while Font::Arial8.width(&name) > widest {
            name.pop();
        }
        self.form.set_text(NAME, &name);
    }
}

impl Window for RenameDialog {
    fn title(&self, world: &World) -> String {
        match self.title {
            Some(title) => world.text(title).to_string(),
            None => {
                let dialog = world.art.pack().dialog(TEMPLATE);
                dialog.map_or_else(|_| String::new(), |d| d.caption)
            }
        }
    }

    fn size(&self) -> Size {
        self.form.size
    }

    fn place(&self, _world: &World) -> Option<Point> {
        self.place
    }

    fn draw(&mut self, canvas: &mut Canvas, _world: &World) {
        self.form.draw(canvas);
    }

    fn handle(&mut self, input: &Input, world: &mut World) -> Answer {
        let Some(act) = self.form.handle(input) else {
            return Answer::Nothing;
        };
        match (act.id, act.what) {
            (OK, _) => Answer::Close(Reply::Text(self.form.text(NAME))),
            (CANCEL, _) => Answer::Close(Reply::Cancel),
            (HELP, _) => guide::open(world, Some(self.topic)),
            (NAME, What::Changed) => {
                self.fit();
                Answer::Nothing
            }
            _ => Answer::Nothing,
        }
    }

    fn moved(&mut self, corner: Point, world: &mut World) {
        if self.sticks {
            world
                .settings
                .set(PLACE, format!("{},{}", corner.x, corner.y));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_is_read_as_it_is_kept() {
        assert_eq!(place_from("70,144"), Some(Point::new(70, 144)));
        assert_eq!(place_from("here"), None);
    }
}
