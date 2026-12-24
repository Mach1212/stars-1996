//! Which race to play with.

use stars_core::presets;
use stars_core::save::race_file;

use crate::gfx::{Canvas, Size};
use crate::input::Input;
use crate::win::form::{CANCEL, OK};
use crate::win::plan::Plan;
use crate::win::{Answer, Form, Reply, What, Window};
use crate::world::World;

const RACES: u16 = 10;

/// It replies with the bytes of a race file.
pub struct RaceDialog(Form);

impl RaceDialog {
    #[must_use]
    pub fn new() -> Self {
        let plan = Plan::new(170, 116)
            .label((8, 8, 150, 9), "Which race do you play?")
            .list(RACES, (8, 20, 154, 70))
            .default_button(OK, (38, 96, 44, 14), "OK")
            .button(CANCEL, (88, 96, 44, 14), "Cancel");
        let mut form = plan.form();
        let names = presets::ALL.iter().map(|race| race.plural.to_string());
        form.fill(RACES, names.collect(), Some(0));
        form.focus(RACES);
        Self(form)
    }

    fn chosen(&self) -> Option<Vec<u8>> {
        let race = presets::preset(self.0.selected(RACES)?)?;
        race_file(&race.race, race.name, race.plural, race.emblem).ok()
    }
}

impl Window for RaceDialog {
    fn title(&self, _world: &World) -> String {
        "Your Race".to_string()
    }

    fn size(&self) -> Size {
        self.0.size
    }

    fn draw(&mut self, canvas: &mut Canvas, _world: &World) {
        self.0.draw(canvas);
    }

    fn handle(&mut self, input: &Input, _world: &mut World) -> Answer {
        match self.0.handle(input).map(|act| (act.id, act.what)) {
            Some((OK, _) | (RACES, What::Double)) => {
                let race = self.chosen();
                Answer::Close(race.map_or(Reply::Cancel, Reply::File))
            }
            Some((CANCEL, _)) => Answer::Close(Reply::Cancel),
            _ => Answer::Nothing,
        }
    }
}
