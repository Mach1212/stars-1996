//! The tutor's window (`TutorDlg`) and the Panic! dialog behind its third button.

use super::{game, Tutorial};
use crate::gfx::{Canvas, Font, Point, Rect, Size};
use crate::guide;
use crate::input::{Event, Input};
use crate::win::form::{Act, CANCEL, HELP};
use crate::win::look::{FACE, HILITE, SHADOW, TEXT};
use crate::win::message::{Buttons, MessageBox};
use crate::win::{Answer, Form, Frame, Reply, Window};
use crate::world::World;

const TUTOR: u16 = 2502;
const PANIC: u16 = 2504;
const PANIC_BUTTON: u16 = 2503;
const REDO_TURN: u16 = 2505;
const COMPLETE_TURN: u16 = 2506;
/// "Stars! Tutor - Page %d of 80".
const PAGE_TITLE: u16 = 0x4bd;
/// Where the window stands between runs, as the original's `ptStickyTutorDlg`.
const SETTING: &str = "TutorDlg";
const FIRST_CORNER: Point = Point::new(380, 220);
/// The text's font, and how far the box and the text stand from the edges, in its line height.
const FONT: Font = Font::Arial8;

pub struct TutorWindow {
    form: Form,
    told: bool,
    /// The page it opened on: the title names the page only once it changes, as the original's does.
    opened_on: Option<(usize, Option<usize>)>,
    /// Where its frame stands, for the Panic! dialog to open at.
    corner: Point,
}

impl TutorWindow {
    pub fn new(world: &World) -> Self {
        Self {
            form: Form::new(&template(world, TUTOR)),
            told: false,
            opened_on: world.tutorial.page(),
            corner: kept_corner(world).unwrap_or(FIRST_CORNER),
        }
    }

    /// The sunken box the text is written in, inside the client area.
    fn text_box(&self) -> Rect {
        let line = FONT.height();
        let (side, top, _) = Frame::Dialog.margins();
        let hide = self.form.get(CANCEL).area;
        Rect::new(
            line - side,
            2 * line - top,
            self.form.size.width + side - line,
            hide.top - line,
        )
    }

    fn draw_text(&self, canvas: &mut Canvas, world: &World) {
        let text_box = self.text_box();
        canvas.fill(
            Rect::new(
                text_box.left,
                text_box.top,
                text_box.right,
                text_box.top + 1,
            ),
            SHADOW,
        );
        canvas.fill(
            Rect::new(
                text_box.left,
                text_box.top,
                text_box.left + 1,
                text_box.bottom,
            ),
            SHADOW,
        );
        canvas.fill(
            Rect::new(
                text_box.left,
                text_box.bottom - 1,
                text_box.right,
                text_box.bottom,
            ),
            HILITE,
        );
        canvas.fill(
            Rect::new(
                text_box.right - 1,
                text_box.top,
                text_box.right,
                text_box.bottom,
            ),
            HILITE,
        );
        let Some((page, bold)) = world.tutorial.page() else {
            return;
        };
        let inside = text_box.grow(-(FONT.height() / 2), -(FONT.height() / 2));
        let paragraphs = world.art.pack().tutorial_page(page - 1);
        let mut at = Point::new(inside.left, inside.top);
        canvas.clipped(inside, |canvas| {
            for (i, text) in paragraphs.iter().enumerate() {
                if text.len() <= 1 {
                    break;
                }
                let starts = text.chars().next().is_some_and(char::is_uppercase);
                if starts && i != 0 {
                    at = Point::new(inside.left, at.y + FONT.height() + FONT.height() / 2);
                }
                let inverted = bold == Some(i);
                at = wrapped(canvas, at, inside, text, inverted);
            }
        });
    }

    fn panic_done(&mut self, chosen: u16, world: &mut World) -> Answer {
        let Some(session) = &world.session else {
            return Answer::Nothing;
        };
        let turn = u16::try_from(session.game.state.turn).unwrap_or(0);
        let Some(run) = &world.tutorial.run else {
            return Answer::Nothing;
        };
        let Some(year) = run.years.iter().find(|y| y.turn == turn).cloned() else {
            return Answer::Nothing;
        };
        if let Err(why) = game::restart(world, &year) {
            return MessageBox::answer(why, Buttons::Ok);
        }
        if chosen == COMPLETE_TURN {
            if let Some(session) = &mut world.session {
                for record in year.orders {
                    session.game.give(record);
                }
            }
            super::complete_for_player(world, i16::try_from(turn).unwrap_or(0));
        }
        let Some(run) = &mut world.tutorial.run else {
            return Answer::Nothing;
        };
        run.auto = chosen == COMPLETE_TURN;
        run.waiting = false;
        run.idt = super::pages::first_page_of(i16::try_from(turn).unwrap_or(0)).unwrap_or(run.idt);
        run.seen = false;
        super::skip_done_pages(world);
        Answer::Nothing
    }
}

/// A dialog of the pack, or an empty one when the pack has none.
fn template(world: &World, id: u16) -> stars_formats::resources::window::Dialog {
    world
        .art
        .pack()
        .dialog(id)
        .unwrap_or_else(|_| crate::guide::search::dialog("", (145, 184), Vec::new()))
}

/// Writes a text from `at`, wrapping it in `inside`, and says where the next text goes on.
fn wrapped(canvas: &mut Canvas, at: Point, inside: Rect, text: &str, inverted: bool) -> Point {
    let (ink, paper) = if inverted {
        (FACE, Some(TEXT))
    } else {
        (TEXT, None)
    };
    let mut at = at;
    for word in text.split_inclusive(' ') {
        let shown = word.trim_end();
        let width = FONT.width(shown);
        if at.x > inside.left && at.x + width > inside.right {
            at = Point::new(inside.left, at.y + FONT.height());
        }
        let full = FONT.width(word);
        if let Some(paper) = paper {
            canvas.fill(Rect::at(at.x, at.y, full, FONT.height()), paper);
        }
        canvas.text(at.x, at.y, word, FONT, ink);
        at.x += full;
    }
    at
}

impl Window for TutorWindow {
    /// The template's title until the page or its emphasis changes, which names the page; the
    /// tutorial's start names it at once unless it starts on the first page.
    fn title(&self, world: &World) -> String {
        match world.tutorial.page() {
            Some(shown) if Some(shown) != self.opened_on || shown.0 != 1 => {
                world.text(PAGE_TITLE).replace("%d", &shown.0.to_string())
            }
            _ => template(world, TUTOR).caption,
        }
    }

    fn size(&self) -> Size {
        self.form.size
    }

    fn place(&self, _world: &World) -> Option<Point> {
        Some(self.corner)
    }

    fn is_modal(&self) -> bool {
        false
    }

    /// Topmost in the original.
    fn stays_on_top(&self) -> bool {
        true
    }

    /// What is typed into it goes to the game, as its dialog passes the keys on to the frame.
    fn passes_keys(&self) -> bool {
        true
    }

    /// Shown afresh for a new year, it takes the place of the one before.
    fn only_one(&self) -> Option<&'static str> {
        Some("tutor")
    }

    fn draw(&mut self, canvas: &mut Canvas, world: &World) {
        self.draw_text(canvas, world);
        self.form.draw(canvas);
    }

    fn set_active(&mut self, active: bool) {
        self.form.set_active(active);
    }

    fn handle(&mut self, input: &Input, world: &mut World) -> Answer {
        if !world.tutorial.is_running() {
            return Answer::Close(Reply::Cancel);
        }
        if input.event == Event::Tick {
            return super::tick(world);
        }
        let Some(Act { id, .. }) = self.form.handle(input) else {
            return Answer::Nothing;
        };
        match id {
            CANCEL => {
                let Some(run) = &mut world.tutorial.run else {
                    return Answer::Close(Reply::Cancel);
                };
                run.hidden = true;
                if !run.told_how_to_return && !self.told {
                    run.told_how_to_return = true;
                    self.told = true;
                    return Answer::Replace(Box::new(MessageBox::new(
                        world.text(super::HOW_TO_RETURN),
                        Buttons::Ok,
                    )));
                }
                Answer::Close(Reply::Cancel)
            }
            HELP => guide::open(world, world.tutorial.help_topic()),
            PANIC_BUTTON => Answer::Open(Box::new(PanicWindow::new(world, self.corner))),
            _ => Answer::Nothing,
        }
    }

    fn reply(&mut self, reply: Reply, world: &mut World) -> Answer {
        match reply {
            Reply::Number(chosen) => self.panic_done(u16::try_from(chosen).unwrap_or(0), world),
            _ => Answer::Nothing,
        }
    }

    fn moved(&mut self, corner: Point, world: &mut World) {
        self.corner = corner;
        world
            .settings
            .set(SETTING, format!("{},{}", corner.x, corner.y));
    }
}

/// Where the tutor's window was left, as the settings keep it.
fn kept_corner(world: &World) -> Option<Point> {
    let kept = world.settings.get::<String>(SETTING)?;
    let mut parts = kept.split(',').filter_map(|n| n.trim().parse::<i32>().ok());
    Some(Point::new(parts.next()?, parts.next()?))
}

/// "Something's Really Gone Wrong!": a way out of a page the player cannot get past. It opens at the
/// tutor's corner, as a dialog of the original's opens at its owner's.
pub struct PanicWindow {
    form: Form,
    corner: Point,
}

impl PanicWindow {
    pub fn new(world: &World, corner: Point) -> Self {
        Self {
            form: Form::new(&template(world, PANIC)),
            corner,
        }
    }
}

impl Window for PanicWindow {
    fn title(&self, world: &World) -> String {
        world
            .art
            .pack()
            .dialog(PANIC)
            .map_or_else(|_| String::new(), |d| d.caption)
    }

    fn size(&self) -> Size {
        self.form.size
    }

    fn place(&self, _world: &World) -> Option<Point> {
        Some(self.corner)
    }

    fn draw(&mut self, canvas: &mut Canvas, _world: &World) {
        self.form.draw(canvas);
    }

    fn handle(&mut self, input: &Input, world: &mut World) -> Answer {
        let Some(Act { id, .. }) = self.form.handle(input) else {
            return Answer::Nothing;
        };
        match id {
            CANCEL => Answer::Close(Reply::Cancel),
            HELP => guide::open(world, world.tutorial.help_topic()),
            REDO_TURN | COMPLETE_TURN => Answer::Close(Reply::Number(i32::from(id))),
            _ => Answer::Nothing,
        }
    }
}

impl Tutorial {
    /// Whether the tutor's window is hidden by its Hide button.
    #[must_use]
    pub fn is_hidden(&self) -> bool {
        self.run.as_ref().is_some_and(|run| run.hidden)
    }
}
