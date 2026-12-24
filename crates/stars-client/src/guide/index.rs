//! An alphabetical index of the guide: its keywords and its topics' titles, in one list.

use std::rc::Rc;

use super::search::{button, dialog, edit, label, list, paper};
use super::{dialog_corner, Loaded};
use crate::gfx::{Canvas, Point, Rect, Size};
use crate::input::Input;
use crate::win::form::{Act, What, CANCEL};
use crate::win::look::TEXT;
use crate::win::{Answer, Form, Reply, Window};
use crate::world::World;

const TYPED: u16 = 100;
const ENTRIES: u16 = 101;
const DISPLAY: u16 = 102;
const TOPICS: u16 = 103;

/// One line of the index: a keyword or a title, and the topics it leads to.
struct Entry {
    text: String,
    topics: Vec<i32>,
}

fn entries(loaded: &Loaded) -> Vec<Entry> {
    let mut entries: Vec<Entry> = Vec::new();
    let keywords = loaded
        .file
        .keywords()
        .iter()
        .map(|k| (k.word.clone(), k.topics.clone()));
    let titles = loaded
        .file
        .titled_topics()
        .iter()
        .map(|(topic, title)| (title.clone(), vec![*topic]));
    for (text, topics) in keywords.chain(titles) {
        let text = text.trim().to_string();
        if text.is_empty() {
            continue;
        }
        match entries
            .iter_mut()
            .find(|e| e.text.eq_ignore_ascii_case(&text))
        {
            Some(entry) => {
                for topic in topics {
                    if !entry.topics.contains(&topic) {
                        entry.topics.push(topic);
                    }
                }
            }
            None => entries.push(Entry { text, topics }),
        }
    }
    entries.sort_by_cached_key(|e| e.text.to_lowercase());
    entries
}

fn template() -> stars_formats::resources::window::Dialog {
    dialog(
        "Index",
        (222, 186),
        vec![
            label(
                (4, 6, 150, 18),
                "Type the first letters of the &word you are looking for, or select one from the list.",
            ),
            edit(TYPED, (4, 28, 148, 14)),
            list(ENTRIES, (4, 42, 214, 49)),
            button(CANCEL, (164, 7, 54, 14), "Cancel", false),
            button(DISPLAY, (164, 24, 54, 14), "&Display", true),
            label((4, 105, 150, 10), "Select a &topic, then choose Display."),
            list(TOPICS, (4, 124, 214, 56)),
        ],
    )
}

pub struct IndexWindow {
    loaded: Rc<Loaded>,
    form: Form,
    entries: Vec<Entry>,
    topics: Vec<i32>,
}

impl IndexWindow {
    pub fn new(loaded: &Rc<Loaded>) -> Self {
        let entries = entries(loaded);
        let mut form = Form::new(&template());
        form.fill(
            ENTRIES,
            entries.iter().map(|e| e.text.clone()).collect(),
            Some(0),
        );
        form.fill(TOPICS, Vec::new(), None);
        form.focus(TYPED);
        let mut window = Self {
            loaded: Rc::clone(loaded),
            form,
            entries,
            topics: Vec::new(),
        };
        window.list_topics();
        window
    }

    fn follow_typing(&mut self) {
        let typed = self.form.text(TYPED).to_lowercase();
        if typed.is_empty() {
            return;
        }
        let found = self
            .entries
            .iter()
            .position(|e| e.text.to_lowercase().starts_with(&typed));
        if let Some(at) = found {
            let list = self.form.list_mut(ENTRIES);
            list.selected = Some(at);
            list.reveal();
            self.list_topics();
        }
    }

    /// Lists where the selected entry leads.
    fn list_topics(&mut self) {
        let selected = self.form.selected(ENTRIES);
        self.topics = selected.map_or_else(Vec::new, |at| self.entries[at].topics.clone());
        let titles = self.topics.iter().map(|t| self.loaded.title(*t)).collect();
        self.form.fill(TOPICS, titles, Some(0));
        self.form.enable(DISPLAY, !self.topics.is_empty());
    }

    fn display(&self) -> Answer {
        let Some(at) = self.form.selected(TOPICS) else {
            return Answer::Nothing;
        };
        Answer::Close(Reply::Number(self.topics[at]))
    }
}

impl Window for IndexWindow {
    fn title(&self, _world: &World) -> String {
        "Index".to_string()
    }

    fn size(&self) -> Size {
        self.form.size
    }

    fn place(&self, world: &World) -> Option<Point> {
        Some(dialog_corner(world))
    }

    fn draw(&mut self, canvas: &mut Canvas, _world: &World) {
        paper(canvas, self.form.size);
        let list = self.form.get(TOPICS).area;
        let edit = self.form.get(TYPED).area;
        canvas.fill(
            Rect::new(edit.left, list.top - 44, list.right, list.top - 42),
            TEXT,
        );
        self.form.draw(canvas);
    }

    fn handle(&mut self, input: &Input, _world: &mut World) -> Answer {
        let Some(Act { id, what }) = self.form.handle(input) else {
            return Answer::Nothing;
        };
        match (id, what) {
            (CANCEL, _) => return Answer::Close(Reply::Cancel),
            (TYPED, What::Changed) => self.follow_typing(),
            (ENTRIES, What::Changed) => self.list_topics(),
            (ENTRIES, What::Double) => {
                self.list_topics();
                if self.topics.len() == 1 {
                    return self.display();
                }
            }
            (TOPICS, What::Double) | (DISPLAY, _) => return self.display(),
            _ => {}
        }
        Answer::Nothing
    }
}
