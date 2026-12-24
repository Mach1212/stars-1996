//! Which race to play with: one of the predefined, one of the race files in the folder, or one made
//! in the wizard now.

use stars_core::presets;
use stars_core::save::race_file;

use crate::files::matches;
use crate::gfx::{Canvas, Point, Size};
use crate::input::Input;
use crate::race_wizard::{RaceWizard, Subject};
use crate::win::form::{CANCEL, OK};
use crate::win::plan::Plan;
use crate::win::{Answer, Form, Reply, What, Window};
use crate::world::World;

const RACES: u16 = 10;
const WIZARD: u16 = 11;

/// A race file of the folder, as the list names it.
struct Kept {
    file: String,
    name: String,
}

/// It replies with the bytes of a race file.
pub struct RaceDialog {
    form: Form,
    kept: Vec<Kept>,
    asked: bool,
}

impl RaceDialog {
    #[must_use]
    pub fn new(world: &World) -> Self {
        let plan = Plan::new(170, 134)
            .label((8, 8, 150, 9), "Which race do you play?")
            .list(RACES, (8, 20, 154, 70))
            .button(WIZARD, (8, 96, 100, 14), "Custom Race &Wizard...")
            .default_button(OK, (38, 114, 44, 14), "OK")
            .button(CANCEL, (88, 114, 44, 14), "Cancel");
        let mut dialog = Self {
            form: plan.form(),
            kept: Vec::new(),
            asked: false,
        };
        dialog.fill(world, None);
        dialog.form.focus(RACES);
        dialog
    }

    /// Lists the predefined races and the race files of the folder, with one of the files chosen.
    fn fill(&mut self, world: &World, chosen: Option<&str>) {
        let mut files: Vec<String> = world
            .files
            .list()
            .into_iter()
            .filter(|name| matches(name, "*.r*"))
            .collect();
        files.sort();
        self.kept = files
            .into_iter()
            .filter_map(|file| {
                let bytes = world.files.read(&file)?;
                let subject = Subject::from_file(&file, &bytes).ok()?;
                let name = format!("The {} ({file})", subject.plural);
                Some(Kept { file, name })
            })
            .collect();
        let mut names: Vec<String> = presets::ALL.iter().map(|r| r.plural.to_string()).collect();
        names.extend(self.kept.iter().map(|k| k.name.clone()));
        let chosen = |kept: &Kept| chosen.is_some_and(|file| kept.file.eq_ignore_ascii_case(file));
        let at = self.kept.iter().position(chosen);
        let selected = at.map_or(0, |at| presets::ALL.len() + at);
        self.form.fill(RACES, names, Some(selected));
    }

    fn chosen(&self, world: &World) -> Option<Vec<u8>> {
        let at = self.form.selected(RACES)?;
        match presets::preset(at) {
            Some(race) => race_file(&race.race, race.name, race.plural, race.emblem).ok(),
            None => world
                .files
                .read(&self.kept.get(at - presets::ALL.len())?.file),
        }
    }
}

impl Window for RaceDialog {
    fn title(&self, _world: &World) -> String {
        "Your Race".to_string()
    }

    fn size(&self) -> Size {
        self.form.size
    }

    fn draw(&mut self, canvas: &mut Canvas, _world: &World) {
        self.form.draw(canvas);
    }

    fn handle(&mut self, input: &Input, world: &mut World) -> Answer {
        match self.form.handle(input).map(|act| (act.id, act.what)) {
            Some((OK, _) | (RACES, What::Double)) => {
                let race = self.chosen(world);
                Answer::Close(race.map_or(Reply::Cancel, Reply::File))
            }
            Some((WIZARD, _)) => {
                self.asked = true;
                let owner = Point::new(input.screen.x - input.at.x, input.screen.y - input.at.y);
                let wizard = RaceWizard::new(world, Subject::preset(0), false, owner);
                Answer::Open(Box::new(wizard))
            }
            Some((CANCEL, _)) => Answer::Close(Reply::Cancel),
            _ => Answer::Nothing,
        }
    }

    fn reply(&mut self, reply: Reply, world: &mut World) -> Answer {
        if let (true, Reply::Text(file)) = (std::mem::take(&mut self.asked), reply) {
            self.fill(world, Some(&file));
        }
        Answer::Nothing
    }
}
