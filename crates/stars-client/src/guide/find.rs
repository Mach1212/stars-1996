//! Find+: the search by words over every topic that the file's `hyprfind.dll` promised and never gave.

use std::cell::Cell;
use std::rc::Rc;

use stars_formats::resources::window::Class;

use super::layout::{Ink, Page};
use super::search::{button, control, dialog, edit, label, list, paper};
use super::{dialog_corner, Loaded};
use crate::gfx::{Canvas, Point, Rect, Size};
use crate::input::{Event, Input, Key};
use crate::win::form::{Act, What, CANCEL};
use crate::win::{Answer, Form, Reply, Window};
use crate::world::World;

const WORDS: u16 = 100;
const WHOLE: u16 = 101;
const FIND: u16 = 102;
const TOPICS: u16 = 103;
const GO_TO: u16 = 104;
const PREVIOUS: u16 = 105;
const NEXT: u16 = 106;
const STATUS: u16 = 107;
const CHECK_BOX: u32 = 3 | 0x0001_0000 | 0x0002_0000;
const RIGHT: u32 = 2;

/// A search and what it found, kept while the window marks the matches.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Find {
    /// The words looked for, in lower case.
    pub words: Vec<String>,
    pub whole_words: bool,
    /// The topics with every word in them, and how many times the words occur in each.
    pub found: Vec<(i32, usize)>,
    /// Which topic of those, and which occurrence in it, is the one looked at.
    pub current: Option<(usize, usize)>,
    /// Whether the window still has to scroll to the current occurrence.
    pub go: Cell<bool>,
}

impl Find {
    /// How often the words occur in a text, as the window marks them.
    #[must_use]
    pub fn matches(&self, text: &str) -> Vec<std::ops::Range<usize>> {
        let lower = text.to_lowercase();
        if lower.len() != text.len() {
            return Vec::new();
        }
        let mut found = Vec::new();
        for word in &self.words {
            let mut from = 0;
            while let Some(at) = lower[from..].find(word.as_str()) {
                let (start, end) = (from + at, from + at + word.len());
                if !self.whole_words || is_whole(&lower, start, end) {
                    found.push(start..end);
                }
                from = end;
            }
        }
        found.sort_by_key(|range| range.start);
        found
    }

    fn count(&self, text: &str) -> usize {
        self.matches(text).len()
    }

    fn has_every_word(&self, text: &str) -> bool {
        let lower = text.to_lowercase();
        self.words.iter().all(|word| {
            let mut from = 0;
            while let Some(at) = lower[from..].find(word.as_str()) {
                let (start, end) = (from + at, from + at + word.len());
                if !self.whole_words || is_whole(&lower, start, end) {
                    return true;
                }
                from = end;
            }
            false
        })
    }

    pub fn topic(&self) -> Option<i32> {
        self.found.get(self.current?.0).map(|(topic, _)| *topic)
    }
}

/// Where the words of a search stand on a laid-out page, in reading order.
#[must_use]
pub fn marks(page: &Page, find: &Find) -> Vec<Rect> {
    let mut marks = Vec::new();
    for piece in &page.pieces {
        let Ink::Text { look, text, .. } = &piece.ink else {
            continue;
        };
        for range in find.matches(text) {
            let left = piece.area.left + look.font.width(&text[..range.start]);
            let width = look.font.width(&text[range.clone()]);
            marks.push(Rect::new(
                left,
                piece.area.top,
                left + width,
                piece.area.bottom,
            ));
        }
    }
    marks
}

fn is_whole(text: &str, start: usize, end: usize) -> bool {
    let before = text[..start].chars().next_back();
    let after = text[end..].chars().next();
    !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric)
}

fn template() -> stars_formats::resources::window::Dialog {
    dialog(
        "Find+",
        (222, 160),
        vec![
            label((4, 6, 150, 10), "&Search for the words:"),
            edit(WORDS, (4, 18, 148, 14)),
            control(
                Class::Button,
                WHOLE,
                (4, 36, 120, 12),
                CHECK_BOX,
                "Match &whole words only",
            ),
            button(FIND, (164, 7, 54, 14), "&Find", true),
            button(CANCEL, (164, 24, 54, 14), "Cancel", false),
            label((4, 52, 70, 10), "&Topics found:"),
            control(Class::Static, STATUS, (74, 52, 144, 10), RIGHT, ""),
            list(TOPICS, (4, 64, 214, 70)),
            button(GO_TO, (4, 140, 54, 14), "&Go To", false),
            button(PREVIOUS, (66, 140, 66, 14), "&Previous Match", false),
            button(NEXT, (140, 140, 60, 14), "&Next Match", false),
        ],
    )
}

pub struct FindDialog {
    loaded: Rc<Loaded>,
    form: Form,
}

impl FindDialog {
    pub fn new(loaded: &Rc<Loaded>) -> Self {
        let mut form = Form::new(&template());
        form.fill(TOPICS, Vec::new(), None);
        form.focus(WORDS);
        let mut dialog = Self {
            loaded: Rc::clone(loaded),
            form,
        };
        dialog.allow(None);
        dialog
    }

    fn allow(&mut self, find: Option<&Find>) {
        let some = find.is_some_and(|f| !f.found.is_empty());
        let current = find.and_then(|f| f.current);
        let count = find.map_or(0, |f| f.found.len());
        let last = find.and_then(|f| f.found.last()).map_or(0, |(_, n)| *n);
        self.form
            .enable(GO_TO, some && self.form.selected(TOPICS).is_some());
        self.form
            .enable(PREVIOUS, current.is_some_and(|(t, m)| t > 0 || m > 0));
        self.form.enable(
            NEXT,
            current.is_some_and(|(t, m)| t + 1 < count || m + 1 < last),
        );
    }

    /// Looks the words up in every topic.
    fn search(&mut self, world: &mut World) {
        let typed = self.form.text(WORDS);
        let words: Vec<String> = typed.split_whitespace().map(str::to_lowercase).collect();
        if words.is_empty() {
            return;
        }
        let mut find = Find {
            words,
            whole_words: self.form.is_checked(WHOLE),
            found: Vec::new(),
            current: None,
            go: Cell::new(false),
        };
        for (offset, _) in self.loaded.file.titled_topics() {
            let Ok(topic) = self.loaded.file.topic(*offset) else {
                continue;
            };
            let text = format!("{}\n{}", topic.title, topic.plain_text());
            if find.has_every_word(&text) {
                find.found.push((*offset, find.count(&text)));
            }
        }
        let titles = find
            .found
            .iter()
            .map(|(topic, count)| format!("{} ({count})", self.loaded.title(*topic)))
            .collect();
        let total: usize = find.found.iter().map(|(_, n)| n).sum();
        let status = match find.found.len() {
            0 => "No topics found".to_string(),
            topics => format!("{total} matches in {topics} topics"),
        };
        self.form.set_text(STATUS, &status);
        self.form
            .fill(TOPICS, titles, (!find.found.is_empty()).then_some(0));
        if !find.found.is_empty() {
            find.current = Some((0, 0));
            find.go.set(true);
            world.guide.show(find.found[0].0);
        }
        world.guide.find = Some(find);
    }

    fn go_to(&mut self, world: &mut World) {
        let Some(at) = self.form.selected(TOPICS) else {
            return;
        };
        let Some(find) = &mut world.guide.find else {
            return;
        };
        let Some((topic, _)) = find.found.get(at).copied() else {
            return;
        };
        find.current = Some((at, 0));
        find.go.set(true);
        world.guide.show(topic);
    }

    fn step(&mut self, forward: bool, world: &mut World) {
        let Some(find) = &mut world.guide.find else {
            return;
        };
        let Some((mut at, mut within)) = find.current else {
            return;
        };
        if forward {
            if within + 1 < find.found[at].1 {
                within += 1;
            } else if at + 1 < find.found.len() {
                (at, within) = (at + 1, 0);
            } else {
                return;
            }
        } else if within > 0 {
            within -= 1;
        } else if at > 0 {
            at -= 1;
            within = find.found[at].1.saturating_sub(1);
        } else {
            return;
        }
        find.current = Some((at, within));
        find.go.set(true);
        let topic = find.found[at].0;
        if world.guide.topic() != Some(topic) {
            world.guide.show(topic);
        }
        self.form.list_mut(TOPICS).selected = Some(at);
        self.form.list_mut(TOPICS).reveal();
    }
}

impl Window for FindDialog {
    fn title(&self, _world: &World) -> String {
        "Find+".to_string()
    }

    fn size(&self) -> Size {
        self.form.size
    }

    fn place(&self, world: &World) -> Option<Point> {
        Some(dialog_corner(world))
    }

    fn is_modal(&self) -> bool {
        false
    }

    fn draw(&mut self, canvas: &mut Canvas, _world: &World) {
        paper(canvas, self.form.size);
        self.form.draw(canvas);
    }

    fn handle(&mut self, input: &Input, world: &mut World) -> Answer {
        if input.event == Event::Key(Key::Escape) {
            world.guide.find = None;
            return Answer::Close(Reply::Cancel);
        }
        let Some(Act { id, what }) = self.form.handle(input) else {
            return Answer::Nothing;
        };
        match (id, what) {
            (CANCEL, _) => {
                world.guide.find = None;
                return Answer::Close(Reply::Cancel);
            }
            (FIND, _) => self.search(world),
            (TOPICS, What::Double) | (GO_TO, _) => self.go_to(world),
            (NEXT, _) => self.step(true, world),
            (PREVIOUS, _) => self.step(false, world),
            _ => {}
        }
        self.allow(world.guide.find.as_ref());
        Answer::Nothing
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_found_whole_or_in_part() {
        let mut find = Find {
            words: vec!["mine".to_string()],
            ..Find::default()
        };
        assert_eq!(
            find.matches("Mines and minefields mine."),
            vec![0..4, 10..14, 21..25]
        );
        find.whole_words = true;
        assert_eq!(find.matches("Mines and minefields mine."), vec![21..25]);
        find.words.push("fields".to_string());
        assert!(find.has_every_word("mine fields"));
        assert!(!find.has_every_word("minefields"));
    }
}
