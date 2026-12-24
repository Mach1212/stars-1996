//! The small dialog a new name is written in: for a fleet, or for orders the player keeps.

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
const FLEET_TOPIC: u32 = 1095;
const ZIP_ORDER_TOPIC: u32 = 3103;
/// How many letters the name of a fleet and that of kept orders may have.
const FLEET_LETTERS: usize = 31;
const ZIP_ORDER_LETTERS: usize = 12;
/// How wide the name of a fleet may get in the plain font of the tiles, where it has to fit.
const WIDEST: i32 = 160;
/// Where the dialog was left the last time, as the original keeps it while it runs.
const PLACE: &str = "RenameDlg";

pub struct RenameDialog {
    form: Form,
    title: u16,
    topic: u32,
    /// A limit to how wide the name may be written.
    widest: Option<i32>,
    place: Option<Point>,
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
            title: RENAME_FLEET,
            topic: FLEET_TOPIC,
            widest: Some(WIDEST),
            place: Some(Point::new(0, if toolbar { 74 } else { 38 })),
        })
    }

    /// The dialog for the name of orders the player keeps. It opens where a dialog for a name was
    /// left the last time.
    #[must_use]
    pub fn zip_order(world: &World, name: &str) -> Option<Self> {
        let kept: Option<String> = world.settings.get(PLACE);
        Some(Self {
            form: Self::form(world, name, ZIP_ORDER_LETTERS)?,
            title: RENAME_ZIP_ORDER,
            topic: ZIP_ORDER_TOPIC,
            widest: None,
            place: kept.as_deref().and_then(place_from),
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
        world.text(self.title).to_string()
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
        // Where it closes is where the next dialog for a name opens.
        if let (OK | CANCEL, Some(place)) = (act.id, self.place) {
            world
                .settings
                .set(PLACE, format!("{},{}", place.x, place.y));
        }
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

    fn moved(&mut self, corner: Point, _world: &mut World) {
        self.place = Some(corner);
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
