//! A pop-up topic: a box under the hotspot, gone at the next click or key.

use std::rc::Rc;

use super::layout::{Layout, Page, MARGIN};
use super::window::draw_page;
use super::Loaded;
use crate::gfx::{Canvas, Pattern, Point, Rect, Size, SCREEN};
use crate::input::{Event, Input};
use crate::win::look::{HILITE, TEXT};
use crate::win::{Answer, Frame, Reply, Window};
use crate::world::World;

/// The box has a border two pixels thick and keeps the text one more inside it.
const BORDER: i32 = 2;
const INSET: i32 = 1;
/// How far the shadow falls to the right and down, and how near the box comes to the screen's edge.
const SHADOW: i32 = 12;
const EDGE: i32 = 2;
/// The room WinHelp leaves under the text.
const FOOT: i32 = 4;

pub struct PopupWindow {
    loaded: Rc<Loaded>,
    page: Page,
    box_size: Size,
    corner: Point,
}

impl PopupWindow {
    /// Lays the topic out under a hotspot whose bottom is at `below` (on the screen of the window that
    /// shows it, `at` the pointer), no wider than the window.
    pub fn answer(
        loaded: &Rc<Loaded>,
        topic: i32,
        at: Point,
        below: i32,
        window_width: i32,
    ) -> Answer {
        let Ok(read) = loaded.file.topic(topic) else {
            return Answer::Nothing;
        };
        let edge = 2 * (BORDER + INSET + MARGIN);
        let widest = (window_width - edge - 16).max(100);
        let blocks: Vec<_> = read.band.iter().chain(&read.body).cloned().collect();
        let trial = Layout::new(&**loaded).lay(&blocks, widest);
        let width = trial.widest.min(widest).max(1);
        let page = if width < widest {
            Layout::new(&**loaded).lay(&blocks, width)
        } else {
            trial
        };
        let box_size = Size::new(width + edge, page.height + 2 * (BORDER + INSET) + FOOT);
        let screen_x = at.x;
        let furthest = (SCREEN.width - box_size.width - SHADOW).max(EDGE);
        let left = (screen_x - box_size.width / 2).clamp(EDGE, furthest);
        let top = if below + box_size.height + SHADOW <= SCREEN.height {
            below
        } else {
            (below - 16 - box_size.height).max(0)
        };
        Answer::Open(Box::new(Self {
            loaded: Rc::clone(loaded),
            page,
            box_size,
            corner: Point::new(left, top),
        }))
    }
}

impl Window for PopupWindow {
    fn frame(&self) -> Frame {
        Frame::Bare
    }

    fn title(&self, _world: &World) -> String {
        String::new()
    }

    fn size(&self) -> Size {
        Size::new(self.box_size.width + SHADOW, self.box_size.height + SHADOW)
    }

    fn place(&self, _world: &World) -> Option<Point> {
        Some(self.corner)
    }

    fn draw(&mut self, canvas: &mut Canvas, _world: &World) {
        let area = Rect::at(0, 0, self.box_size.width, self.box_size.height);
        let shadow = Pattern {
            rows: [0xAA, 0x55, 0xAA, 0x55, 0xAA, 0x55, 0xAA, 0x55],
            on: TEXT,
            off: None,
        };
        let fallen = area.shift(SHADOW, SHADOW);
        canvas.fill(
            Rect::new(area.right, fallen.top, fallen.right, fallen.bottom),
            shadow,
        );
        canvas.fill(
            Rect::new(fallen.left, area.bottom, area.right, fallen.bottom),
            shadow,
        );
        canvas.fill(area, HILITE);
        canvas.frame(area, TEXT);
        canvas.frame(area.grow(-1, -1), TEXT);
        let inside = area.grow(-(BORDER + INSET), -(BORDER + INSET));
        canvas.within(inside, |canvas| {
            canvas.within(
                Rect::new(MARGIN, 0, inside.width(), inside.height()),
                |canvas| {
                    draw_page(canvas, &self.page, &self.loaded);
                },
            );
        });
    }

    fn handle(&mut self, input: &Input, _world: &mut World) -> Answer {
        match input.event {
            Event::Press(_) | Event::Double(_) | Event::Key(_) => Answer::Close(Reply::Cancel),
            _ => Answer::Nothing,
        }
    }
}
