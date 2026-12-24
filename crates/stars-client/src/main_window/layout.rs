//! How the main window is divided into panes, and the bars between them.

use crate::gfx::{Canvas, Font, Point, Rect, SCREEN};
use crate::view::{Layout, View};
use crate::win::look::{HILITE, SHADOW};

/// How wide and high the bars between panes are, and the toolbar.
const BAR: i32 = 8;
const TOOLBAR: i32 = 36;
const HEIGHT: i32 = SCREEN.height - super::TOP;

/// The sizes the player gave the panes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Panes {
    /// How wide the panes at the left are.
    left: i32,
    messages: i32,
    summary: i32,
}

/// Where each pane is, below the menu bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Places {
    pub toolbar: Option<Rect>,
    /// The tiles of the commanded planet or fleet.
    pub command: Rect,
    pub messages: Rect,
    pub map: Rect,
    /// The summary of what is selected on the map.
    pub summary: Rect,
}

/// The panes, by what they show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Toolbar,
    Command,
    Messages,
    Map,
    Summary,
}

impl Part {
    pub const ALL: [Self; 5] = [
        Self::Toolbar,
        Self::Command,
        Self::Messages,
        Self::Map,
        Self::Summary,
    ];
}

impl Places {
    pub fn of(&self, part: Part) -> Option<Rect> {
        Some(match part {
            Part::Toolbar => return self.toolbar,
            Part::Command => self.command,
            Part::Messages => self.messages,
            Part::Map => self.map,
            Part::Summary => self.summary,
        })
    }

    pub fn at(&self, place: Point) -> Option<Part> {
        Part::ALL
            .into_iter()
            .find(|part| self.of(*part).is_some_and(|area| area.contains(place)))
    }
}

impl Default for Panes {
    fn default() -> Self {
        Self {
            left: 396,
            messages: 110,
            summary: 192,
        }
    }
}

impl Panes {
    pub fn places(&self, view: &View) -> Places {
        let line = Font::Arial8.height();
        let messages = self.messages.max(13 * line / 2 + 10);
        let summary = self.summary.max(13 * line - 36);
        let (left, right) = (self.left.max(198), SCREEN.width);
        let bar = if view.toolbar { TOOLBAR } else { 0 };
        match view.layout {
            Layout::Large => {
                let upper = HEIGHT - summary - messages - 2 * BAR;
                let lower = upper + messages + BAR;
                Places {
                    toolbar: view.toolbar.then(|| Rect::new(left + BAR, 0, right, bar)),
                    command: Rect::new(0, 0, left, upper),
                    messages: Rect::at(0, upper + BAR, left, messages),
                    summary: Rect::at(0, lower + BAR, left, summary),
                    map: Rect::new(left + BAR, bar, right, HEIGHT),
                }
            }
            Layout::Medium | Layout::Small => {
                let (upper, lower) = (HEIGHT - messages - BAR, HEIGHT - summary - BAR);
                Places {
                    toolbar: view.toolbar.then(|| Rect::new(0, 0, right, bar)),
                    command: Rect::new(0, bar, left, upper),
                    messages: Rect::at(0, upper + BAR, left, messages),
                    map: Rect::new(left + BAR, bar, right, lower),
                    summary: Rect::at(left + BAR, lower + BAR, right - left - BAR, summary),
                }
            }
        }
    }

    pub fn draw_borders(&self, canvas: &mut Canvas, view: &View) {
        let places = self.places(view);
        let (left, upper) = (places.command.right, places.command.bottom);
        let top = places.command.top;
        let mut shade = |area: Rect| canvas.fill(area, SHADOW);
        shade(Rect::at(0, upper + 5, left + 2, 2));
        let lower = match view.layout {
            Layout::Large => {
                let lower = places.messages.bottom;
                shade(Rect::new(left + 5, 0, left + 7, HEIGHT));
                shade(Rect::at(0, lower + 5, left + 2, 2));
                lower
            }
            Layout::Medium | Layout::Small => {
                let lower = places.map.bottom;
                shade(Rect::new(left + 5, top, left + 7, lower + 2));
                shade(Rect::new(left + 5, lower + 5, SCREEN.width, lower + 7));
                shade(Rect::new(left + 5, lower + 6, left + 7, HEIGHT));
                lower
            }
        };
        let mut light = |area: Rect| canvas.fill(area, HILITE);
        light(Rect::new(left + 1, top, left + 2, upper + 2));
        light(Rect::at(0, upper + 1, left + 1, 1));
        if view.layout == Layout::Large {
            light(Rect::new(left + 1, upper + 6, left + 2, lower + 2));
            light(Rect::at(0, lower + 1, left + 1, 1));
            light(Rect::new(left + 1, lower + 6, left + 2, HEIGHT));
        } else {
            light(Rect::new(left + 1, upper + 6, left + 2, HEIGHT));
            light(Rect::new(left + 6, lower + 1, SCREEN.width, lower + 2));
        }
    }
}
