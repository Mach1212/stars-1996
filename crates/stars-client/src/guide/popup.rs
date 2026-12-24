//! A pop-up topic: a box under the hotspot, gone at the next click or key.

use std::rc::Rc;

use stars_formats::help::Jump;

use super::layout::{Layout, Page, Spot, MARGIN};
use super::window::draw_page;
use super::Loaded;
use crate::art::pointer;
use crate::gfx::{Canvas, Pattern, Point, Rect, Size, SCREEN};
use crate::input::{Event, Input};
use crate::win::look::{HILITE, TEXT};
use crate::win::{Answer, Frame, Reply, Window};
use crate::world::World;

/// The box has a border two pixels thick and keeps the text one more inside it.
const BORDER: i32 = 2;
const INSET: i32 = 1;
/// How much wider the box is than its longest line.
const AROUND: i32 = 18;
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
    window_width: i32,
}

impl PopupWindow {
    /// Lays the topic out as wide as the guide's window and hangs it under a line of the hotspot, whose
    /// place on the screen is `line`.
    pub fn new(loaded: &Rc<Loaded>, topic: i32, line: Rect, window_width: i32) -> Option<Self> {
        let read = loaded.file.topic(topic).ok()?;
        let blocks: Vec<_> = read.band.iter().chain(&read.body).cloned().collect();
        let page = Layout::new(&**loaded).lay(&blocks, window_width - MARGIN - 1);
        let least = window_width / 3 + 2 * BORDER;
        let width = (page.widest + AROUND).clamp(least, window_width + 2 * BORDER);
        let box_size = Size::new(width, page.height + 2 * (BORDER + INSET) + FOOT);
        let furthest = (SCREEN.width - box_size.width - SHADOW).max(EDGE);
        let left = (line.left + line.right - box_size.width - SHADOW) / 2;
        let top = if line.bottom + box_size.height + SHADOW <= SCREEN.height {
            line.bottom
        } else {
            (line.top - SHADOW - box_size.height).max(0)
        };
        Some(Self {
            loaded: Rc::clone(loaded),
            page,
            box_size,
            corner: Point::new(left.clamp(EDGE, furthest), top),
            window_width,
        })
    }

    /// The box without its border.
    fn inside(&self) -> Rect {
        let area = Rect::at(0, 0, self.box_size.width, self.box_size.height);
        area.grow(-(BORDER + INSET), -(BORDER + INSET))
    }

    fn spot_at(&self, at: Point) -> Option<(Spot, Rect)> {
        let inside = self.inside();
        let corner = Point::new(inside.left + MARGIN, inside.top);
        let mut spots = self.page.spots(corner, inside).into_iter();
        spots.find_map(|spot| spot.piece_at(at).map(|piece| (spot, piece)))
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

    /// A press beside it closes it and does nothing else.
    fn captures(&self) -> bool {
        true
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
        let inside = self.inside();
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
            Event::Press(_) | Event::Double(_) => match self.spot_at(input.at) {
                Some((Spot { jump, .. }, piece)) => match jump {
                    Jump::Topic(topic) => Answer::Close(Reply::Number(topic)),
                    Jump::Popup(topic) => {
                        let (x, y) = (input.screen.x - input.at.x, input.screen.y - input.at.y);
                        let line = piece.shift(x, y);
                        let next = Self::new(&self.loaded, topic, line, self.window_width);
                        next.map_or(Answer::Nothing, |next| Answer::Replace(Box::new(next)))
                    }
                    Jump::Macro(_) | Jump::Missing => Answer::Nothing,
                },
                None => Answer::Close(Reply::Cancel),
            },
            Event::Key(_) => Answer::Close(Reply::Cancel),
            _ => Answer::Nothing,
        }
    }

    fn pointer(&self, at: Point, _world: &World) -> Option<&'static str> {
        self.spot_at(at).map(|_| pointer::HAND)
    }
}
