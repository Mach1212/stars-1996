//! WinHelp's History window: every topic shown so far, the latest first; a click goes back to one.

use std::rc::Rc;

use super::search::{dialog, list, paper};
use super::Loaded;
use crate::gfx::{Canvas, Point, Size};
use crate::input::{Event, Input, Key};
use crate::win::form::{Act, What};
use crate::win::{Answer, Form, Reply, Window};
use crate::world::World;

const TOPICS: u16 = 1;
/// Where WinHelp first puts it on a 1024 by 768 screen, and the name it keeps the place under.
const FIRST_CORNER: Point = Point::new(343, 258);
const SETTING: &str = "H_WindowPosition";

pub struct HistoryWindow {
    loaded: Rc<Loaded>,
    form: Form,
    listed: Vec<i32>,
}

impl HistoryWindow {
    pub fn new(loaded: &Rc<Loaded>) -> Self {
        let template = dialog(
            "Windows Help History",
            (188, 139),
            vec![list(TOPICS, (-1, -1, 190, 141))],
        );
        Self {
            loaded: Rc::clone(loaded),
            form: Form::new(&template),
            listed: Vec::new(),
        }
    }

    fn refresh(&mut self, history: &[i32]) {
        if self.listed == history {
            return;
        }
        self.listed = history.to_vec();
        let titles = history.iter().map(|t| self.loaded.title(*t)).collect();
        self.form.fill(TOPICS, titles, Some(0));
    }
}

impl Window for HistoryWindow {
    fn title(&self, _world: &World) -> String {
        "Windows Help History".to_string()
    }

    fn size(&self) -> Size {
        self.form.size
    }

    fn place(&self, world: &World) -> Option<Point> {
        let kept = world.settings.get::<String>(SETTING)?;
        let mut parts = kept.split(',').filter_map(|n| n.trim().parse::<i32>().ok());
        Some(Point::new(parts.next()?, parts.next()?)).or(Some(FIRST_CORNER))
    }

    fn is_modal(&self) -> bool {
        false
    }

    fn draw(&mut self, canvas: &mut Canvas, world: &World) {
        self.refresh(world.guide.history());
        paper(canvas, self.form.size);
        self.form.draw(canvas);
    }

    fn handle(&mut self, input: &Input, world: &mut World) -> Answer {
        if input.event == Event::Key(Key::Escape) {
            return Answer::Close(Reply::Cancel);
        }
        let Some(Act { id: TOPICS, what }) = self.form.handle(input) else {
            return Answer::Nothing;
        };
        let chosen = self
            .form
            .selected(TOPICS)
            .and_then(|at| self.listed.get(at).copied());
        if let (What::Changed | What::Double, Some(topic)) = (what, chosen) {
            if input.pressed()
                || what == What::Double
                || matches!(input.event, Event::Key(Key::Enter))
            {
                world.guide.show(topic);
            }
        }
        Answer::Nothing
    }

    fn moved(&mut self, corner: Point, world: &mut World) {
        world
            .settings
            .set(SETTING, format!("{},{}", corner.x, corner.y));
    }
}
