//! WinHelp's Search dialog: a word of the file's keyword list, and the topics filed under it.

use std::rc::Rc;

use stars_formats::resources::window::{Class, Control, Dialog, Place};

use super::{dialog_corner, Loaded};
use crate::gfx::{Canvas, Point, Rect, Size};
use crate::input::Input;
use crate::win::form::{Act, What, CANCEL};
use crate::win::look::{HILITE, TEXT};
use crate::win::{Answer, Form, Reply, Window};
use crate::world::World;

const WORD: u16 = 100;
const WORDS: u16 = 101;
const SHOW_TOPICS: u16 = 102;
const GO_TO: u16 = 103;
const TOPICS: u16 = 104;

const VISIBLE: u32 = 0x5000_0000;
const TAB_STOP: u32 = 0x0001_0000;
const GROUP: u32 = 0x0002_0000;
const DEFAULT: u32 = 1;
const AUTO_SCROLL: u32 = 0x80;
const NOTIFY: u32 = 1;
const NO_INTEGRAL_HEIGHT: u32 = 0x100;

/// WinHelp's dialogs stand on white.
pub(super) fn paper(canvas: &mut Canvas, size: Size) {
    canvas.fill(Rect::at(0, 0, size.width, size.height), HILITE);
}

pub(super) fn control(
    class: Class,
    id: u16,
    place: (i16, i16, i16, i16),
    style: u32,
    text: &str,
) -> Control {
    let (x, y, width, height) = place;
    Control {
        place: Place {
            x,
            y,
            width,
            height,
        },
        id,
        style: VISIBLE | style,
        class,
        text: text.to_string(),
    }
}

pub(crate) fn dialog(caption: &str, size: (i16, i16), controls: Vec<Control>) -> Dialog {
    Dialog {
        style: 0,
        place: Place {
            x: 0,
            y: 0,
            width: size.0,
            height: size.1,
        },
        caption: caption.to_string(),
        controls,
    }
}

pub(super) fn label(place: (i16, i16, i16, i16), text: &str) -> Control {
    control(Class::Static, 0xffff, place, GROUP, text)
}

pub(super) fn button(id: u16, place: (i16, i16, i16, i16), text: &str, default: bool) -> Control {
    let style = TAB_STOP | GROUP | if default { DEFAULT } else { 0 };
    control(Class::Button, id, place, style, text)
}

pub(super) fn edit(id: u16, place: (i16, i16, i16, i16)) -> Control {
    control(Class::Edit, id, place, TAB_STOP | GROUP | AUTO_SCROLL, "")
}

pub(super) fn list(id: u16, place: (i16, i16, i16, i16)) -> Control {
    let style = TAB_STOP | GROUP | NOTIFY | NO_INTEGRAL_HEIGHT;
    control(Class::ListBox, id, place, style, "")
}

/// The dialog as WinHelp 3.1 lays it out, measured on its screen.
fn template() -> Dialog {
    dialog(
        "Search",
        (222, 186),
        vec![
            label(
                (4, 6, 150, 18),
                "Type a &word, or select one from the list. Then choose Show Topics.",
            ),
            edit(WORD, (4, 28, 148, 14)),
            list(WORDS, (15, 42, 203, 49)),
            button(CANCEL, (164, 7, 54, 14), "Cancel", false),
            button(SHOW_TOPICS, (164, 24, 54, 14), "&Show Topics", true),
            label((4, 105, 150, 10), "Select a &topic, then choose Go To."),
            button(GO_TO, (164, 103, 54, 14), "&Go To", false),
            list(TOPICS, (4, 124, 214, 56)),
        ],
    )
}

pub struct SearchDialog {
    loaded: Rc<Loaded>,
    form: Form,
    /// The topics listed below, as topic offsets.
    topics: Vec<i32>,
}

impl SearchDialog {
    pub fn new(loaded: &Rc<Loaded>) -> Self {
        let mut form = Form::new(&template());
        let words = loaded
            .file
            .keywords()
            .iter()
            .map(|k| k.word.clone())
            .collect();
        form.fill(WORDS, words, Some(0));
        form.fill(TOPICS, Vec::new(), None);
        form.focus(WORD);
        let mut dialog = Self {
            loaded: Rc::clone(loaded),
            form,
            topics: Vec::new(),
        };
        dialog.allow();
        dialog
    }

    /// The keyword the field names, when it names one exactly.
    fn word(&self) -> Option<usize> {
        let typed = self.form.text(WORD);
        let keywords = self.loaded.file.keywords();
        keywords
            .iter()
            .position(|k| k.word.eq_ignore_ascii_case(&typed))
    }

    fn allow(&mut self) {
        self.form.enable(SHOW_TOPICS, self.word().is_some());
        self.form
            .enable(GO_TO, self.form.selected(TOPICS).is_some());
    }

    /// Selects the first keyword that starts with what was typed.
    fn follow_typing(&mut self) {
        let typed = self.form.text(WORD).to_ascii_lowercase();
        if typed.is_empty() {
            return;
        }
        let keywords = self.loaded.file.keywords();
        let found = keywords
            .iter()
            .position(|k| k.word.to_ascii_lowercase().starts_with(&typed));
        if let Some(at) = found {
            let list = self.form.list_mut(WORDS);
            list.selected = Some(at);
            list.reveal();
        }
    }

    fn take_word(&mut self) {
        if let Some(at) = self.form.selected(WORDS) {
            let word = self.loaded.file.keywords()[at].word.clone();
            self.form.set_text(WORD, &word);
        }
    }

    fn show_topics(&mut self) {
        let Some(at) = self.word() else {
            return;
        };
        self.topics = self.loaded.file.keywords()[at].topics.clone();
        let titles = self.topics.iter().map(|t| self.loaded.title(*t)).collect();
        self.form.fill(TOPICS, titles, Some(0));
    }

    fn go_to(&self) -> Answer {
        let Some(at) = self.form.selected(TOPICS) else {
            return Answer::Nothing;
        };
        Answer::Close(Reply::Number(self.topics[at]))
    }
}

impl Window for SearchDialog {
    fn title(&self, _world: &World) -> String {
        "Search".to_string()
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
        let edit = self.form.get(WORD).area;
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
            (WORD, What::Changed) => self.follow_typing(),
            (WORDS, What::Changed) => self.take_word(),
            (WORDS, What::Double) | (SHOW_TOPICS, _) => {
                self.take_word();
                self.show_topics();
            }
            (TOPICS, What::Double) | (GO_TO, _) => return self.go_to(),
            _ => {}
        }
        self.allow();
        Answer::Nothing
    }
}
