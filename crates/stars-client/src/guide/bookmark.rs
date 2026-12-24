//! WinHelp's bookmarks: a named place in a topic, kept between runs. The Bookmark menu lists them in the
//! order they were made; the dialogs list them by name.

use std::rc::Rc;

use stars_formats::resources::window::Place;

use super::search::{button, edit, label, list, paper};
use super::{opens_at, Loaded};
use crate::gfx::{Canvas, Point, Size};
use crate::input::Input;
use crate::win::form::{Act, What, CANCEL, OK};
use crate::win::message::{Buttons, Icon, MessageBox};
use crate::win::{Answer, Form, Frame, Reply, Window};
use crate::world::World;

const NAME: u16 = 102;
const NAMES: u16 = 103;
const DELETE: u16 = 104;
/// How many stand in the menu before `More...`.
pub const IN_MENU: usize = 9;
const KEPT: &str = "Bookmark";
const EXISTS: &str = "Bookmark with this name already exists.";
const MISSING: &str = "Bookmark does not exist.";
const BOX_TITLE: &str = "Windows Help";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bookmark {
    pub name: String,
    pub topic: i32,
    /// How far down the topic was scrolled.
    pub scrolled: i32,
}

/// The bookmarks as they were made: `Bookmark1` and on, each `topic,scrolled,name`.
#[must_use]
pub fn bookmarks(world: &World) -> Vec<Bookmark> {
    (1..)
        .map_while(|n| {
            let kept: String = world.settings.get(&format!("{KEPT}{n}"))?;
            let (topic, rest) = kept.split_once(',')?;
            let (scrolled, name) = rest.split_once(',')?;
            Some(Bookmark {
                name: name.to_string(),
                topic: topic.parse().ok()?,
                scrolled: scrolled.parse().ok()?,
            })
        })
        .collect()
}

fn keep(world: &mut World, bookmarks: &[Bookmark]) {
    for (n, mark) in (1..).zip(bookmarks) {
        let kept = format!("{},{},{}", mark.topic, mark.scrolled, mark.name);
        world.settings.set(&format!("{KEPT}{n}"), kept);
    }
    let gone = format!("{KEPT}{}", bookmarks.len() + 1);
    if world.settings.get::<String>(&gone).is_some() {
        world.settings.set(&gone, "");
    }
}

/// The bookmarks by name, as WinHelp's lists sort them, each with its place among all.
fn by_name(bookmarks: &[Bookmark]) -> Vec<(usize, &Bookmark)> {
    let mut sorted: Vec<(usize, &Bookmark)> = bookmarks.iter().enumerate().collect();
    sorted.sort_by(|(_, a), (_, b)| a.name.cmp(&b.name));
    sorted
}

/// Bookmark > Define...: names the place on show, or deletes a bookmark.
pub struct DefineDialog {
    form: Form,
    bookmarks: Vec<Bookmark>,
    topic: i32,
    scrolled: i32,
    place: Place,
}

impl DefineDialog {
    pub fn new(world: &World, loaded: &Rc<Loaded>) -> Self {
        let place = Place {
            x: 22,
            y: 17,
            width: 205,
            height: 96,
        };
        let template = super::search::dialog(
            "Bookmark Define",
            (place.width, place.height),
            vec![
                label((4, 5, 88, 10), "&Bookmark Name:"),
                edit(NAME, (4, 17, 150, 14)),
                list(NAMES, (4, 34, 150, 58)),
                button(OK, (160, 17, 40, 14), "OK", true),
                button(CANCEL, (160, 35, 40, 14), "Cancel", false),
                button(DELETE, (160, 53, 40, 14), "&Delete", false),
            ],
        );
        let topic = world.guide.topic().unwrap_or_default();
        let mut dialog = Self {
            form: Form::new(&template),
            bookmarks: bookmarks(world),
            topic,
            scrolled: world.guide.scrolled(),
            place,
        };
        dialog.list_names();
        dialog.form.list_mut(NAMES).below_is_last = true;
        dialog.form.set_text(NAME, &loaded.title(topic));
        dialog.form.focus(NAME);
        dialog
    }

    fn list_names(&mut self) {
        let names = by_name(&self.bookmarks)
            .into_iter()
            .map(|(_, mark)| mark.name.clone())
            .collect();
        self.form.fill(NAMES, names, None);
        self.form.enable(DELETE, !self.bookmarks.is_empty());
    }

    fn take_name(&mut self) {
        if let Some(at) = self.form.selected(NAMES) {
            let name = by_name(&self.bookmarks)[at].1.name.clone();
            self.form.set_text(NAME, &name);
        }
    }

    fn define(&mut self, world: &mut World) -> Answer {
        let name = self.form.text(NAME);
        if name.trim().is_empty() {
            return Answer::Nothing;
        }
        if self.bookmarks.iter().any(|mark| mark.name == name) {
            return warn(EXISTS);
        }
        self.bookmarks.push(Bookmark {
            name,
            topic: self.topic,
            scrolled: self.scrolled,
        });
        keep(world, &self.bookmarks);
        Answer::Close(Reply::Ok)
    }

    fn delete(&mut self, world: &mut World) -> Answer {
        let name = self.form.text(NAME);
        let Some(at) = self.bookmarks.iter().position(|mark| mark.name == name) else {
            return warn(MISSING);
        };
        self.bookmarks.remove(at);
        keep(world, &self.bookmarks);
        self.list_names();
        Answer::Nothing
    }
}

fn warn(text: &str) -> Answer {
    let warning = MessageBox::new(Icon::Information, text, Buttons::Ok);
    warning.titled(BOX_TITLE).open()
}

impl Window for DefineDialog {
    fn title(&self, _world: &World) -> String {
        "Bookmark Define".to_string()
    }

    fn size(&self) -> Size {
        self.form.size
    }

    fn place(&self, world: &World) -> Option<Point> {
        Some(opens_at(world, self.place, Frame::Dialog))
    }

    fn draw(&mut self, canvas: &mut Canvas, _world: &World) {
        paper(canvas, self.form.size);
        self.form.draw(canvas);
    }

    fn handle(&mut self, input: &Input, world: &mut World) -> Answer {
        let Some(Act { id, what }) = self.form.handle(input) else {
            return Answer::Nothing;
        };
        match (id, what) {
            (CANCEL, _) => Answer::Close(Reply::Cancel),
            (NAMES, What::Changed) => {
                self.take_name();
                Answer::Nothing
            }
            (NAMES, What::Double) | (OK, _) => self.define(world),
            (DELETE, _) => self.delete(world),
            _ => Answer::Nothing,
        }
    }
}

/// Bookmark > More...: all the bookmarks, to go to one. It replies with the bookmark's place among all.
pub struct GoToDialog {
    form: Form,
    bookmarks: Vec<Bookmark>,
    place: Place,
}

impl GoToDialog {
    pub fn new(world: &World) -> Self {
        let place = Place {
            x: 19,
            y: 17,
            width: 178,
            height: 106,
        };
        let template = super::search::dialog(
            "Bookmark",
            (place.width, place.height),
            vec![
                label((4, 2, 132, 10), "&Go To Bookmark:"),
                list(NAMES, (4, 14, 126, 90)),
                button(OK, (135, 14, 40, 14), "OK", true),
                button(CANCEL, (135, 31, 40, 14), "Cancel", false),
            ],
        );
        let bookmarks = bookmarks(world);
        let names = by_name(&bookmarks)
            .into_iter()
            .map(|(_, mark)| mark.name.clone())
            .collect();
        let mut form = Form::new(&template);
        form.fill(NAMES, names, Some(0));
        form.focus(NAMES);
        Self {
            form,
            bookmarks,
            place,
        }
    }

    fn go(&self) -> Answer {
        let Some(at) = self.form.selected(NAMES) else {
            return Answer::Nothing;
        };
        let (among_all, _) = by_name(&self.bookmarks)[at];
        let number = i32::try_from(among_all).unwrap_or_default();
        Answer::Close(Reply::Number(number))
    }
}

impl Window for GoToDialog {
    fn title(&self, _world: &World) -> String {
        "Bookmark".to_string()
    }

    fn size(&self) -> Size {
        self.form.size
    }

    fn place(&self, world: &World) -> Option<Point> {
        Some(opens_at(world, self.place, Frame::Dialog))
    }

    fn draw(&mut self, canvas: &mut Canvas, _world: &World) {
        paper(canvas, self.form.size);
        self.form.draw(canvas);
    }

    fn handle(&mut self, input: &Input, _world: &mut World) -> Answer {
        let Some(Act { id, what }) = self.form.handle(input) else {
            return Answer::Nothing;
        };
        match (id, what) {
            (CANCEL, _) => Answer::Close(Reply::Cancel),
            (NAMES, What::Double) | (OK, _) => self.go(),
            _ => Answer::Nothing,
        }
    }
}

#[cfg(test)]
mod tests {
    use stars_formats::resources::pack::Pack;

    use super::*;
    use crate::art::Art;

    #[test]
    fn bookmarks_are_kept_in_order_and_the_last_one_deleted_leaves_no_trace() {
        let mut world = World::new(Art::new(Pack::default()));
        let marks = vec![
            Bookmark {
                name: "Second, by name".to_string(),
                topic: 92,
                scrolled: 3,
            },
            Bookmark {
                name: "First".to_string(),
                topic: 0,
                scrolled: 0,
            },
        ];
        keep(&mut world, &marks);
        assert_eq!(bookmarks(&world), marks);
        let names: Vec<&str> = by_name(&marks)
            .iter()
            .map(|(_, m)| m.name.as_str())
            .collect();
        assert_eq!(names, ["First", "Second, by name"]);
        keep(&mut world, &marks[..1]);
        assert_eq!(bookmarks(&world), marks[..1]);
    }
}
