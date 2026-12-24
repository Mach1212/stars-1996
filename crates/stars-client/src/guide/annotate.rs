//! Edit > Annotate...: a note of the player's own on a topic, kept between runs, which the paper clip
//! before the topic's first line opens again.

use stars_formats::resources::window::{Class, Place};

use super::search::{button, control, label, paper};
use super::{keep_window, kept_corner, kept_size, opens_at};
use crate::gfx::{Canvas, Point, Rect, Size};
use crate::input::{Event, Input, Key};
use crate::win::form::{Act, CANCEL, OK};
use crate::win::{Answer, Form, Frame, Reply, Window};
use crate::world::{Wish, World};

const NOTE: u16 = 102;
/// Where it was left, and how big, as WinHelp keeps it in `WIN.INI`.
const SETTING: &str = "A_WindowPosition";
const DELETE: u16 = 104;
const COPY: u16 = 115;
const PASTE: u16 = 116;
const KEPT: &str = "Annotation";
/// `WS_VSCROLL`, `ES_MULTILINE`, `ES_AUTOVSCROLL` and `ES_NOHIDESEL`, with the border, as WinHelp's
/// template has it.
const NOTE_STYLE: u32 = 0x00a1_0144;

#[must_use]
pub fn annotation(world: &World, topic: i32) -> Option<String> {
    world
        .settings
        .get::<String>(&format!("{KEPT}{topic}"))
        .filter(|note| !note.is_empty())
}

pub struct AnnotateDialog {
    form: Form,
    topic: i32,
    had_one: bool,
    place: Place,
    /// The size the template gives it, which it may grow from but not shrink below.
    least: Size,
}

impl AnnotateDialog {
    pub fn new(world: &World) -> Self {
        let place = Place {
            x: 22,
            y: 17,
            width: 171,
            height: 129,
        };
        let template = super::search::dialog(
            "Annotate",
            (place.width, place.height),
            vec![
                label((4, 3, 64, 10), "&Annotation:"),
                control(Class::Edit, NOTE, (4, 14, 123, 111), NOTE_STYLE, ""),
                button(OK, (133, 14, 34, 14), "&Save", false),
                button(CANCEL, (133, 32, 34, 14), "Cancel", false),
                button(DELETE, (133, 50, 34, 14), "&Delete", false),
                button(COPY, (133, 76, 34, 14), "&Copy", false),
                button(PASTE, (133, 94, 34, 14), "&Paste", false),
            ],
        );
        let topic = world.guide.topic().unwrap_or_default();
        let note = annotation(world, topic);
        let mut form = Form::new(&template);
        form.set_text(NOTE, note.as_deref().unwrap_or(""));
        form.focus(NOTE);
        let least = form.size;
        let mut dialog = Self {
            form,
            topic,
            had_one: note.is_some(),
            place,
            least,
        };
        dialog.allow();
        if let Some(kept) = kept_size(world, SETTING) {
            dialog.resize(super::copy::inside(kept));
        }
        dialog
    }

    /// Save and Copy want words; Delete wants a note kept already; Paste is always worth a try, as
    /// nothing here can see what the clipboard holds.
    fn allow(&mut self) {
        let some = !self.form.memo(NOTE).is_empty();
        self.form.enable(OK, some);
        self.form.enable(COPY, some);
        self.form.enable(DELETE, self.had_one);
        if some {
            self.form.set_default(OK);
        }
    }

    fn copy(&self, world: &mut World) {
        let memo = self.form.memo(NOTE);
        let text = if memo.has_selection() {
            memo.selected()
        } else {
            memo.text().replace('\n', "\r\n")
        };
        world.wishes.push(Wish::Copy(text));
    }
}

impl Window for AnnotateDialog {
    fn frame(&self) -> Frame {
        Frame::Sizable
    }

    fn has_size_buttons(&self) -> bool {
        false
    }

    fn title(&self, _world: &World) -> String {
        "Annotate".to_string()
    }

    fn size(&self) -> Size {
        self.form.size
    }

    fn place(&self, world: &World) -> Option<Point> {
        Some(
            kept_corner(world, SETTING)
                .unwrap_or_else(|| opens_at(world, self.place, Frame::Sizable)),
        )
    }

    fn least(&self) -> Size {
        let (side, top, bottom) = Frame::Sizable.margins();
        Size::new(
            self.least.width + 2 * side,
            self.least.height + top + bottom,
        )
    }

    fn draw(&mut self, canvas: &mut Canvas, _world: &World) {
        paper(canvas, self.form.size);
        self.form.draw(canvas);
    }

    fn handle(&mut self, input: &Input, world: &mut World) -> Answer {
        let Some(Act { id, .. }) = self.form.handle(input) else {
            return Answer::Nothing;
        };
        // WinHelp's note breaks its line twice for one Enter.
        if id == NOTE && input.event == Event::Key(Key::Enter) {
            self.form.memo_mut(NOTE).write('\n');
        }
        let answer = match id {
            OK => {
                let note = self.form.text(NOTE);
                world.settings.set(&format!("{KEPT}{}", self.topic), note);
                Answer::Close(Reply::Ok)
            }
            CANCEL => Answer::Close(Reply::Cancel),
            DELETE => {
                world.settings.set(&format!("{KEPT}{}", self.topic), "");
                Answer::Close(Reply::Ok)
            }
            COPY => {
                self.copy(world);
                Answer::Nothing
            }
            // What is pasted comes as if it was typed.
            PASTE => {
                self.form.focus(NOTE);
                world.wishes.push(Wish::Paste);
                Answer::Nothing
            }
            _ => Answer::Nothing,
        };
        self.allow();
        answer
    }

    /// The note grows with the window; the buttons keep to its right edge.
    fn moved(&mut self, corner: Point, world: &mut World) {
        let (side, top, bottom) = Frame::Sizable.margins();
        let Size { width, height } = self.form.size;
        let frame = Size::new(width + 2 * side, height + top + bottom);
        keep_window(world, SETTING, corner, frame);
    }

    fn resize(&mut self, size: Size) {
        let (dx, dy) = (
            size.width - self.form.size.width,
            size.height - self.form.size.height,
        );
        self.form.size = size;
        for id in [OK, CANCEL, DELETE, COPY, PASTE] {
            let area = self.form.get(id).area;
            self.form.get_mut(id).area = area.shift(dx, 0);
        }
        let note = self.form.get(NOTE).area;
        let grown = Rect::new(note.left, note.top, note.right + dx, note.bottom + dy);
        self.form.place_memo(NOTE, grown);
    }
}
