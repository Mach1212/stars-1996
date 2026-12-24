//! WinHelp's History window: the topics shown so far, the latest first. A double click goes back to one.

use std::rc::Rc;

use super::search::{dialog, list, paper};
use super::{kept_corner, window, Loaded};
use crate::gfx::{Canvas, Point, Size};
use crate::input::{Event, Input, Key};
use crate::win::form::{Act, What};
use crate::win::{Answer, Form, Window};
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
        // The one before the topic on show, to go back to.
        self.form
            .fill(TOPICS, titles, Some(1.min(history.len().saturating_sub(1))));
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
        kept_corner(world, SETTING).or(Some(FIRST_CORNER))
    }

    fn is_modal(&self) -> bool {
        false
    }

    fn only_one(&self) -> Option<&'static str> {
        Some("history")
    }

    fn draw(&mut self, canvas: &mut Canvas, world: &World) {
        self.refresh(world.guide.history());
        paper(canvas, self.form.size);
        self.form.draw(canvas);
    }

    fn handle(&mut self, input: &Input, world: &mut World) -> Answer {
        let chosen = match (input.event, self.form.handle(input)) {
            (Event::Key(Key::Enter), _)
            | (
                _,
                Some(Act {
                    what: What::Double, ..
                }),
            ) => self.form.selected(TOPICS),
            _ => None,
        };
        let Some(topic) = chosen.and_then(|at| self.listed.get(at)) else {
            return Answer::Nothing;
        };
        world.guide.show(*topic);
        Answer::Front(window::NAME)
    }

    fn moved(&mut self, corner: Point, world: &mut World) {
        world
            .settings
            .set(SETTING, format!("{},{}", corner.x, corner.y));
    }
}
