//! Edit > Copy...: the topic's words, to pick from for the clipboard.

use stars_formats::help::{Block, Paragraph, Run, Topic};
use stars_formats::resources::window::{Class, Place};

use super::layout::{Layout, Source};
use super::search::{button, control, label, paper};
use super::{keep_window, kept_corner, kept_size, opens_at};
use crate::gfx::{Canvas, Point, Rect, Size};
use crate::input::{Event, Input, Key};
use crate::win::form::{Act, CANCEL, OK};
use crate::win::{Answer, Form, Frame, Reply, Window};
use crate::world::{Wish, World};

const WORDS: u16 = 102;
/// Where it was left, and how big, as WinHelp keeps it in `WIN.INI`.
const SETTING: &str = "C_WindowPosition";
/// `WS_VSCROLL`, `WS_HSCROLL`, `ES_MULTILINE` and `ES_NOHIDESEL`, with the border, as WinHelp's
/// template has it.
const WORDS_STYLE: u32 = 0x00b3_0104;

/// The topic's words as WinHelp 3.1 copies and prints them: the lines of a text record as they are
/// laid out `width` wide, one to a line, the paragraphs of a table's row run together, an empty
/// line after every record that has any, and the file's copyright last.
#[must_use]
pub fn words(source: &dyn Source, topic: &Topic, width: i32, copyright: &str) -> String {
    let mut out = String::new();
    for block in topic.band.iter().chain(&topic.body) {
        match block {
            Block::Text(paragraphs) if paragraphs.is_empty() => continue,
            Block::Text(_) => {
                let page = Layout::new(source).lay(std::slice::from_ref(block), width);
                for line in page.text_lines() {
                    out.push_str(&line);
                    out.push_str("\r\n");
                }
            }
            Block::Table(table) if table.rows.is_empty() => continue,
            Block::Table(table) => {
                for row in &table.rows {
                    for paragraph in row.iter().flat_map(|cell| &cell.paragraphs) {
                        out.push_str(&plain(paragraph));
                    }
                    out.push_str("\r\n");
                }
            }
        }
        out.push_str("\r\n");
    }
    out.push_str(copyright);
    out
}

fn plain(paragraph: &Paragraph) -> String {
    let mut out = String::new();
    for run in &paragraph.runs {
        match run {
            Run::Text { text, .. } => out.push_str(text),
            Run::Tab => out.push('\t'),
            Run::Break => out.push_str("\r\n"),
            Run::Picture { .. } => {}
        }
    }
    out
}

/// What is inside a sizable frame of this size.
pub(super) fn inside(frame: Size) -> Size {
    let (side, top, bottom) = Frame::Sizable.margins();
    Size::new(frame.width - 2 * side, frame.height - top - bottom)
}

pub struct CopyDialog {
    form: Form,
    place: Place,
    least: Size,
}

impl CopyDialog {
    pub fn new(world: &World, words: &str) -> Self {
        let place = Place {
            x: 10,
            y: 28,
            width: 264,
            height: 122,
        };
        let template = super::search::dialog(
            "Copy",
            (place.width, place.height),
            vec![
                label((6, 4, 230, 8), "&Select text to copy to the Clipboard."),
                control(Class::Edit, WORDS, (6, 18, 214, 100), WORDS_STYLE, ""),
                button(OK, (224, 18, 34, 14), "&Copy", true),
                button(CANCEL, (224, 36, 34, 14), "Cancel", false),
            ],
        );
        let mut form = Form::new(&template);
        form.set_text(WORDS, words);
        form.focus(WORDS);
        let least = form.size;
        let mut dialog = Self { form, place, least };
        if let Some(kept) = kept_size(world, SETTING) {
            dialog.resize(inside(kept));
        }
        dialog
    }

    /// What is selected, or everything when nothing is.
    fn copy(&self, world: &mut World) {
        let memo = self.form.memo(WORDS);
        let text = if memo.has_selection() {
            memo.selected()
        } else {
            memo.text().replace('\n', "\r\n")
        };
        world.wishes.push(Wish::Copy(text));
    }
}

impl Window for CopyDialog {
    fn frame(&self) -> Frame {
        Frame::Sizable
    }

    fn has_size_buttons(&self) -> bool {
        false
    }

    fn title(&self, _world: &World) -> String {
        "Copy".to_string()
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

    /// Enter and Escape press its buttons even from the text, unlike in the Annotate dialog.
    fn handle(&mut self, input: &Input, world: &mut World) -> Answer {
        if input.event == Event::Key(Key::Enter) && self.form.focused() == Some(WORDS) {
            self.copy(world);
            return Answer::Close(Reply::Ok);
        }
        match self.form.handle(input) {
            Some(Act { id: OK, .. }) => {
                self.copy(world);
                Answer::Close(Reply::Ok)
            }
            Some(Act { id: CANCEL, .. }) => Answer::Close(Reply::Cancel),
            _ if input.event == Event::Key(Key::Escape) => Answer::Close(Reply::Cancel),
            _ => Answer::Nothing,
        }
    }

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
        for id in [OK, CANCEL] {
            let area = self.form.get(id).area;
            self.form.get_mut(id).area = area.shift(dx, 0);
        }
        let words = self.form.get(WORDS).area;
        let grown = Rect::new(words.left, words.top, words.right + dx, words.bottom + dy);
        self.form.place_memo(WORDS, grown);
    }
}

#[cfg(test)]
mod tests {
    use stars_formats::help::{self, Cell, Placement, Style, Table};

    use super::*;
    use crate::art::Art;
    use crate::gfx::{Color, Font};
    use crate::guide::layout::Look;
    use crate::input::Mods;
    use stars_formats::resources::pack::Pack;

    struct Plain;

    impl Source for Plain {
        fn look(&self, _font: u16) -> Look {
            Look {
                font: Font::Arial10,
                color: Color::BLACK,
                underline: false,
            }
        }

        fn face(&self, _font: u16) -> &str {
            "Arial"
        }

        fn picture(&self, _number: u16) -> Option<&help::Picture> {
            None
        }
    }

    fn paragraph(texts: &[&str]) -> Paragraph {
        Paragraph {
            style: Style::default(),
            font: 0,
            runs: texts
                .iter()
                .map(|text| Run::Text {
                    font: 0,
                    text: (*text).to_string(),
                    jump: None,
                    marked: false,
                })
                .collect(),
        }
    }

    #[test]
    fn enter_in_the_text_copies_it_and_closes_the_window() {
        let mut world = World::new(Art::new(Pack::default()));
        let mut dialog = CopyDialog::new(&world, "One\nTwo");
        let enter = Input {
            event: Event::Key(Key::Enter),
            at: Point::default(),
            screen: Point::default(),
            mods: Mods::default(),
            now: 0.0,
        };
        let answer = dialog.handle(&enter, &mut world);
        assert!(matches!(answer, Answer::Close(Reply::Ok)));
        assert_eq!(world.wishes, [Wish::Copy("One\r\nTwo".to_string())]);
    }

    #[test]
    fn lines_break_as_laid_out_a_table_row_runs_together_and_a_picture_leaves_an_empty_line() {
        let topic = Topic {
            offset: 0,
            title: String::new(),
            browse_back: None,
            browse_forward: None,
            band: vec![Block::Text(vec![paragraph(&["Title of some length"])])],
            body: vec![
                Block::Text(vec![Paragraph {
                    style: Style::default(),
                    font: 0,
                    runs: vec![Run::Picture {
                        number: 0,
                        placement: Placement::Inline,
                    }],
                }]),
                Block::Text(vec![Paragraph {
                    style: Style::default(),
                    font: 0,
                    runs: vec![
                        Run::Picture {
                            number: 0,
                            placement: Placement::Inline,
                        },
                        Run::Text {
                            font: 0,
                            text: " Popup".to_string(),
                            jump: None,
                            marked: false,
                        },
                    ],
                }]),
                Block::Table(Table {
                    columns: Vec::new(),
                    rows: vec![vec![Cell {
                        column: 0,
                        paragraphs: vec![paragraph(&["The Story"]), paragraph(&["General"])],
                    }]],
                }),
                Block::Text(Vec::new()),
            ],
        };
        let narrow = Font::Arial10.width("Title of ") + 2;
        assert_eq!(
            words(&Plain, &topic, narrow, "Copyright 1998"),
            "Title of \r\nsome \r\nlength\r\n\r\n\r\n\r\n\r\n Popup\r\n\r\nThe StoryGeneral\r\n\r\nCopyright 1998"
        );
    }
}
