//! The Open and Save As dialogs of Windows 3.1, over the game's folder.

use stars_formats::resources::window::{Class, Control, Dialog, Place};

use crate::files::{matches, split};
use crate::gfx::{Canvas, Color, Font, Point, Rect, Size};
use crate::input::Input;
use crate::win::form::{owned_corner, Item, CANCEL, OK};
use crate::win::look::{FACE, HILITE, SHADOW, TEXT};
use crate::win::message::{Buttons, Icon, MessageBox};
use crate::win::{Act, Answer, Form, Reply, What, Window};
use crate::world::World;

/// `Stars! Game Files|*.M*;*.HST;*.R*|Stars! Host Files|*.HST|All Files|*.*|`.
pub const GAME_FILTERS: u16 = 0x307;
/// `Stars! Game Files|*.XY|`.
pub const UNIVERSE_FILTERS: u16 = 0x305;
/// `Stars! Game Files|*.R*|All Files|*.*|`.
pub const RACE_FILTERS: u16 = 0x306;
/// What the race wizard saves as, which the string table does not have.
pub const SAVE_RACE_FILTERS: &str = "Stars! Race Files|*.R*|";
/// `Game.xy`.
pub const UNIVERSE_NAME: u16 = 0x304;

const NAME_LABEL: u16 = 1090;
const NAME: u16 = 1152;
const LIST: u16 = 1120;
const FOLDER: u16 = 1088;
const FOLDERS: u16 = 1121;
const TYPE_LABEL: u16 = 1089;
const TYPES: u16 = 1136;
const DRIVES: u16 = 1137;
/// Where the dialog opens: its client area at (36, 24) dialog units of the screen.
const CLIENT: Place = Place {
    x: 36,
    y: 24,
    width: 264,
    height: 134,
};
/// The one folder the browser has.
const ROOT: &str = "s:\\";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Open,
    Save,
}

/// What the game can be asked to open or to save.
pub struct FileDialog {
    form: Form,
    mode: Mode,
    title: String,
    /// The corner of the client area of the window that asked, which the dialog is placed from.
    owner: Point,
    /// Labels and patterns, as `Stars! Game Files|*.XY|` lists them.
    filters: Vec<(String, String)>,
    /// What is in the list.
    pattern: String,
    /// The extension a saved name gets when it has none.
    extension: &'static str,
    /// The name whose overwriting is being asked about.
    asked: Option<String>,
}

fn control(class: Class, id: u16, style: u32, place: [i16; 4], text: &str) -> Control {
    const VISIBLE: u32 = 0x1000_0000;
    const CHILD: u32 = 0x4000_0000;
    Control {
        place: Place {
            x: place[0],
            y: place[1],
            width: place[2],
            height: place[3],
        },
        id,
        style: style | VISIBLE | CHILD,
        class,
        text: text.to_string(),
    }
}

/// The common dialog's template, `FILEOPENORD`, with the controls Stars! shows.
fn template(mode: Mode, caption: &str) -> Dialog {
    const TAB: u32 = 0x0001_0000;
    const GROUP: u32 = 0x0002_0000;
    const BORDER: u32 = 0x0080_0000;
    const SCROLL: u32 = 0x0020_0000;
    const NO_HIDDEN_BAR: u32 = 0x1000;
    const WHOLE_HEIGHT: u32 = 0x100;
    const DROP_LIST: u32 = 3;
    let types = match mode {
        Mode::Open => "List Files of &Type:",
        Mode::Save => "Save File as &Type:",
    };
    Dialog {
        style: 0,
        place: CLIENT,
        caption: caption.to_string(),
        controls: vec![
            control(Class::Static, NAME_LABEL, 0, [6, 6, 76, 9], "File &Name:"),
            control(Class::Edit, NAME, 0x80 | BORDER | TAB, [6, 16, 90, 12], ""),
            control(
                Class::ListBox,
                LIST,
                NO_HIDDEN_BAR | SCROLL | BORDER | TAB,
                [6, 32, 90, 68],
                "",
            ),
            control(Class::Static, 0xffff, 0, [110, 6, 92, 9], "&Directories:"),
            control(Class::Static, FOLDER, 0, [110, 18, 92, 9], ROOT),
            control(
                Class::ListBox,
                FOLDERS,
                WHOLE_HEIGHT | NO_HIDDEN_BAR | SCROLL | BORDER | TAB,
                [110, 32, 92, 68],
                "",
            ),
            control(Class::Static, TYPE_LABEL, 0, [6, 104, 90, 9], types),
            control(
                Class::ComboBox,
                TYPES,
                DROP_LIST | SCROLL | BORDER | TAB,
                [6, 114, 90, 36],
                "",
            ),
            control(Class::Static, 0xffff, 0, [110, 104, 92, 9], "Dri&ves:"),
            control(
                Class::ComboBox,
                DRIVES,
                DROP_LIST | SCROLL | BORDER | TAB,
                [110, 114, 92, 68],
                "",
            ),
            control(Class::Button, OK, 1 | TAB | GROUP, [208, 6, 50, 14], "OK"),
            control(
                Class::Button,
                CANCEL,
                TAB | GROUP,
                [208, 24, 50, 14],
                "Cancel",
            ),
        ],
    }
}

/// Labels and patterns out of a `label|pattern|...|` string.
fn filters(text: &str) -> Vec<(String, String)> {
    let mut parts = text.split('|').filter(|part| !part.is_empty());
    let mut filters = Vec::new();
    while let (Some(label), Some(pattern)) = (parts.next(), parts.next()) {
        filters.push((label.to_string(), pattern.to_ascii_lowercase()));
    }
    filters
}

impl FileDialog {
    /// Opens the Open dialog with the filters of a string of the original, for a window whose
    /// client area has its corner at `owner`.
    #[must_use]
    pub fn open(world: &World, filters: &u16, owner: Point) -> Answer {
        let filters = world.text(*filters);
        let dialog = Self::new(world, Mode::Open, "Open", filters, "", "", owner);
        Answer::Open(Box::new(dialog))
    }

    /// Opens the Save As dialog, titled, with a name to start from.
    #[must_use]
    pub fn save(
        world: &World,
        title: &str,
        filters: &str,
        suggestion: &str,
        extension: &'static str,
        owner: Point,
    ) -> Answer {
        let dialog = Self::new(
            world,
            Mode::Save,
            title,
            filters,
            suggestion,
            extension,
            owner,
        );
        Answer::Open(Box::new(dialog))
    }

    fn new(
        world: &World,
        mode: Mode,
        title: &str,
        filter_text: &str,
        suggestion: &str,
        extension: &'static str,
        owner: Point,
    ) -> Self {
        let filters = filters(filter_text);
        let pattern = filters.first().map(|(_, p)| p.clone()).unwrap_or_default();
        let mut form = Form::new(&template(mode, title));
        let labels = filters.iter().map(|(label, _)| label.clone()).collect();
        form.fill(TYPES, labels, Some(0));
        form.fill(FOLDERS, vec![ROOT.to_string()], None);
        form.fill(DRIVES, vec![ROOT[..2].to_string()], Some(0));
        let mut dialog = Self {
            form,
            mode,
            title: title.to_string(),
            owner,
            filters,
            pattern,
            extension,
            asked: None,
        };
        dialog.refill(world);
        let shown = if suggestion.is_empty() {
            dialog.pattern.clone()
        } else {
            suggestion.to_string()
        };
        dialog.form.set_text(NAME, &shown);
        dialog.form.focus(NAME);
        dialog
    }

    fn refill(&mut self, world: &World) {
        let mut names: Vec<String> = world
            .files
            .list()
            .into_iter()
            .filter(|name| matches(name, &self.pattern))
            .collect();
        names.sort();
        self.form.fill(LIST, names, None);
    }

    /// What OK does with the name written: a pattern lists anew, a name is answered.
    fn take(&mut self, world: &World) -> Answer {
        let written = self.form.text(NAME).trim().to_ascii_lowercase();
        if written.is_empty() {
            return Answer::Nothing;
        }
        if written.contains(['*', '?']) {
            self.pattern = written;
            self.refill(world);
            self.form.set_text(NAME, &self.pattern.clone());
            return Answer::Nothing;
        }
        let name = match (self.mode, split(&written).1.is_empty()) {
            (Mode::Save, true) => format!("{written}.{}", self.extension),
            _ => written,
        };
        let exists = world.files.read(&name).is_some();
        match (self.mode, exists) {
            (Mode::Open, false) => self.warn(
                &format!("{name}\nCannot find this file.\n\nPlease verify that the correct path and filename are given."),
                Buttons::Ok,
            ),
            (Mode::Save, true) => {
                self.asked = Some(name.clone());
                self.warn(
                    &format!("{name}\nThis file already exists.\n\nReplace existing file?"),
                    Buttons::YesNo,
                )
            }
            _ => Self::answer(&name),
        }
    }

    /// Windows 3.1 hands names over in capitals.
    fn answer(name: &str) -> Answer {
        Answer::Close(Reply::Text(name.to_ascii_uppercase()))
    }

    fn warn(&self, text: &str, buttons: Buttons) -> Answer {
        let warning = MessageBox::new(text, buttons).titled(&self.title);
        warning.with_icon(Icon::Exclamation).open()
    }

    fn item(&self, canvas: &mut Canvas, item: &Item) {
        let y = item.area.top + (item.area.height() - Font::Dialog.height()) / 2;
        let mut x = item.area.left;
        match item.list {
            FOLDERS => {
                folder(canvas, Point::new(x + 2, item.area.top + 2));
                x += 20;
            }
            DRIVES => {
                drive(canvas, Point::new(x + 2, item.area.top + 3));
                x += 24;
            }
            _ => {}
        }
        // Save As lists the files that are there in gray.
        let gray = self.mode == Mode::Save && item.list == LIST;
        let color = if gray { FACE } else { item.color };
        canvas.clipped(item.area, |canvas| {
            canvas.text(x, y, item.text, Font::Dialog, color);
        });
    }
}

/// The open folder of the directory list.
fn folder(canvas: &mut Canvas, at: Point) {
    let (x, y) = (at.x, at.y);
    canvas.fill(Rect::at(x, y + 1, 7, 2), TEXT);
    canvas.fill(Rect::at(x, y + 2, 16, 8), TEXT);
    canvas.fill(Rect::at(x + 1, y + 3, 14, 6), Color::YELLOW);
    canvas.fill(Rect::at(x + 3, y + 4, 13, 6), TEXT);
    canvas.fill(Rect::at(x + 4, y + 5, 11, 4), HILITE);
}

/// The disk of the drive list.
fn drive(canvas: &mut Canvas, at: Point) {
    let area = Rect::at(at.x, at.y, 18, 8);
    canvas.fill(area, HILITE);
    canvas.frame(area, TEXT);
    canvas.fill(Rect::at(at.x + 2, at.y + 2, 14, 1), SHADOW);
    canvas.fill(Rect::at(at.x + 2, at.y + 5, 14, 1), SHADOW);
    canvas.fill(Rect::at(at.x + 14, at.y + 3, 2, 2), TEXT);
}

impl Window for FileDialog {
    fn title(&self, _world: &World) -> String {
        self.title.clone()
    }

    fn size(&self) -> Size {
        self.form.size
    }

    fn place(&self, _world: &World) -> Option<Point> {
        let client = crate::win::form::from_units(CLIENT);
        Some(owned_corner(Point::new(
            self.owner.x + client.left,
            self.owner.y + client.top,
        )))
    }

    fn draw(&mut self, canvas: &mut Canvas, _world: &World) {
        let size = self.size();
        canvas.fill(Rect::at(0, 0, size.width, size.height), HILITE);
        let mut item = |canvas: &mut Canvas, item: &Item| self.item(canvas, item);
        self.form.draw_items(canvas, &mut item);
    }

    fn handle(&mut self, input: &Input, world: &mut World) -> Answer {
        let Some(Act { id, what }) = self.form.handle(input) else {
            return Answer::Nothing;
        };
        match (id, what) {
            (OK, _) | (NAME, What::Double) => self.take(world),
            (CANCEL, _) => Answer::Close(Reply::Cancel),
            (LIST, What::Double) => {
                if let Some(at) = self.form.selected(LIST) {
                    let name = self.form.list(LIST).items[at].clone();
                    self.form.set_text(NAME, &name);
                    return self.take(world);
                }
                Answer::Nothing
            }
            (LIST, What::Changed) => {
                if let Some(at) = self.form.selected(LIST) {
                    let name = self.form.list(LIST).items[at].clone();
                    self.form.set_text(NAME, &name);
                }
                Answer::Nothing
            }
            (TYPES, What::Changed) => {
                if let Some(at) = self.form.selected(TYPES) {
                    self.pattern.clone_from(&self.filters[at].1);
                    self.refill(world);
                    self.form.set_text(NAME, &self.pattern.clone());
                }
                Answer::Nothing
            }
            _ => Answer::Nothing,
        }
    }

    fn reply(&mut self, reply: Reply, _world: &mut World) -> Answer {
        match (self.asked.take(), reply) {
            (Some(name), Reply::Yes) => Self::answer(&name),
            _ => {
                self.form.focus(NAME);
                Answer::Nothing
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_are_read_in_pairs() {
        let read =
            filters("Stars! Game Files|*.M*;*.HST;*.R*|Stars! Host Files|*.HST|All Files|*.*|");
        assert_eq!(read.len(), 3);
        assert_eq!(read[0].0, "Stars! Game Files");
        assert_eq!(read[0].1, "*.m*;*.hst;*.r*");
        assert_eq!(read[2], ("All Files".to_string(), "*.*".to_string()));
    }
}
