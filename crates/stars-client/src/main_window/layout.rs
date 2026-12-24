//! How the main window is divided into panes, and the bars between them that the mouse moves.

use crate::gfx::{Canvas, Color, Font, Mix, Pattern, Point, Rect, SCREEN};
use crate::input::{Event, Input};
use crate::view::{Layout, View};
use crate::win::look::{HILITE, SHADOW};
use crate::world::Settings;

/// How wide and high the bars between panes are, and the toolbar.
const BAR: i32 = 8;
const TOOLBAR: i32 = 36;
const WIDTH: i32 = SCREEN.width;
const HEIGHT: i32 = SCREEN.height - super::TOP;
/// The panes at the left are never narrower or wider than this.
const NARROWEST: i32 = 198;
const WIDEST: i32 = 396;
/// The least the messages and the summary are high.
const LEAST_MESSAGES: i32 = 13 * Font::Arial8.height() / 2 + 10;
const LEAST_SUMMARY: i32 = 13 * Font::Arial8.height() - 36;
/// Which bars the mouse has: the one beside the panes at the left, the one above the messages and
/// the one above the summary.
const UPRIGHT: u8 = 1;
const MESSAGES: u8 = 2;
const SUMMARY: u8 = 4;
/// The pointers over the bars, by their numbers in the original.
const SIDEWAYS: &str = "258";
const UP_AND_DOWN: &str = "260";
const EVERY_WAY: &str = "263";
/// What shows where a bar would go: every other pixel turned over.
const SHADE: Pattern = Pattern {
    rows: [0xAA, 0x55, 0xAA, 0x55, 0xAA, 0x55, 0xAA, 0x55],
    on: Color::WHITE,
    off: None,
};

/// The sizes the player wants the panes to have in one arrangement, under the names `STARS.INI`
/// keeps them by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Wanted {
    left: i32,
    messages: i32,
    summary: i32,
}

const NAMES: [[&str; 3]; 2] = [
    ["Style1Width", "Style1Height", "Style1Height2"],
    ["Style2Width", "Style2Height", "Style2Height2"],
];

impl Default for Wanted {
    fn default() -> Self {
        Self {
            left: 396,
            messages: 110,
            summary: 192,
        }
    }
}

/// Bars that the mouse holds, and how far it has taken them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Drag {
    bars: u8,
    from: Point,
    by: Point,
}

/// The sizes the player gave the panes: with the map on all of the right, and with the summary
/// below it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Panes {
    wanted: [Wanted; 2],
    drag: Option<Drag>,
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

/// Where the bars are: the left edge of the upright one, and the upper edges of the two others.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Bars {
    left: i32,
    messages: i32,
    summary: i32,
}

impl Panes {
    /// Takes up the sizes the player left the panes at.
    pub fn recall(&mut self, settings: &Settings) {
        for (wanted, names) in self.wanted.iter_mut().zip(NAMES) {
            let kept = |name: &str, otherwise: i32| {
                let size: i32 = settings.get(name).unwrap_or(otherwise);
                size.clamp(10, 2000)
            };
            *wanted = Wanted {
                left: kept(names[0], wanted.left),
                messages: kept(names[1], wanted.messages),
                summary: kept(names[2], wanted.summary),
            };
        }
    }

    fn remember(&self, settings: &mut Settings) {
        for (wanted, names) in self.wanted.iter().zip(NAMES) {
            settings.set(names[0], wanted.left);
            settings.set(names[1], wanted.messages);
            settings.set(names[2], wanted.summary);
        }
    }

    fn wanted(&self, layout: Layout) -> Wanted {
        self.wanted[usize::from(layout != Layout::Large)]
    }

    /// The bars as the wanted sizes put them, as far as the window has room.
    fn bars(&self, layout: Layout) -> Bars {
        let wanted = self.wanted(layout);
        let room = if layout == Layout::Large { 100 } else { 200 };
        let left = wanted.left.min(WIDTH - room).max(NARROWEST);
        let mut messages = wanted.messages.max(LEAST_MESSAGES);
        let mut summary = wanted.summary.max(LEAST_SUMMARY);
        if layout != Layout::Large {
            messages = messages.min(HEIGHT - 108);
            summary = summary.min(HEIGHT - 108);
            return Bars {
                left,
                messages: HEIGHT - messages - BAR,
                summary: HEIGHT - summary - BAR,
            };
        }
        // Where both do not fit below the tiles they share what there is.
        if HEIGHT - (messages + summary + 2 * BAR) < 50 {
            let (all, both) = (HEIGHT - 66, messages + summary);
            let share = |part: i32| (2 * all * part + both) / (2 * both);
            (messages, summary) = (share(messages), share(summary));
            if messages < LEAST_MESSAGES {
                summary -= LEAST_MESSAGES - messages;
                messages = LEAST_MESSAGES;
            } else if summary < LEAST_SUMMARY {
                messages -= LEAST_SUMMARY - summary;
                summary = LEAST_SUMMARY;
            }
        }
        let upper = HEIGHT - summary - messages - 2 * BAR;
        Bars {
            left,
            messages: upper,
            summary: upper + messages + BAR,
        }
    }

    pub fn places(&self, view: &View) -> Places {
        self.places_in(view.layout, view.toolbar)
    }

    fn places_in(&self, layout: Layout, toolbar: bool) -> Places {
        let Bars {
            left,
            messages,
            summary,
        } = self.bars(layout);
        let bar = if toolbar { TOOLBAR } else { 0 };
        let right = left + BAR;
        if layout == Layout::Large {
            return Places {
                toolbar: toolbar.then(|| Rect::new(right, 0, WIDTH, bar)),
                command: Rect::new(0, 0, left, messages),
                messages: Rect::new(0, messages + BAR, left, summary),
                summary: Rect::new(0, summary + BAR, left, HEIGHT),
                map: Rect::new(right, bar, WIDTH, HEIGHT),
            };
        }
        Places {
            toolbar: toolbar.then(|| Rect::new(0, 0, WIDTH, bar)),
            command: Rect::new(0, bar, left, messages),
            messages: Rect::new(0, messages + BAR, left, HEIGHT),
            map: Rect::new(right, bar, WIDTH, summary),
            summary: Rect::new(right, summary + BAR, WIDTH, HEIGHT),
        }
    }

    /// The bars at a place that no pane covers.
    fn bars_at(&self, at: Point, layout: Layout, toolbar: bool) -> u8 {
        if self.places_in(layout, toolbar).at(at).is_some() || at.y < 0 {
            return 0;
        }
        let bars = self.bars(layout);
        let within = |top: i32| at.y >= top && at.y < top + BAR;
        let upright = at.x >= bars.left && at.x < bars.left + BAR;
        let beside = at.x < bars.left + BAR;
        let messages = beside && within(bars.messages);
        let summary = within(bars.summary)
            && match layout {
                Layout::Large => beside,
                Layout::Medium | Layout::Small => at.x >= bars.left,
            };
        u8::from(upright) * UPRIGHT + u8::from(messages) * MESSAGES + u8::from(summary) * SUMMARY
    }

    /// The pointer over the bars, or nothing where there is none.
    pub fn pointer(&self, at: Point, view: &View) -> Option<&'static str> {
        let held = self.drag.map(|drag| drag.bars);
        let bars = held.unwrap_or_else(|| self.bars_at(at, view.layout, view.toolbar));
        match (bars & UPRIGHT != 0, bars & (MESSAGES | SUMMARY) != 0) {
            (true, true) => Some(EVERY_WAY),
            (true, false) => Some(SIDEWAYS),
            (false, true) => Some(UP_AND_DOWN),
            (false, false) => None,
        }
    }

    /// How far bars can be taken from where they are, of what the mouse asks for.
    fn limited(&self, bars: u8, by: Point, layout: Layout) -> Point {
        let now = self.bars(layout);
        let large = layout == Layout::Large;
        let (map, tiles) = if large { (100, 50) } else { (200, 100) };
        let mut x = by.x.max(NARROWEST - now.left);
        x = x.min(WIDTH - now.left - map).min(WIDEST - now.left);
        let mut y = by.y;
        if bars & MESSAGES != 0 {
            let height = if large {
                now.summary - now.messages - BAR
            } else {
                HEIGHT - now.messages - BAR
            };
            y = if now.messages + y < tiles {
                tiles - now.messages
            } else {
                y.min(height - LEAST_MESSAGES)
            };
        }
        if bars & SUMMARY != 0 {
            // What is above it keeps a least height: the messages, or the map. The original turns
            // the way round for the map, and the bar jumps as far down as it was taken too far up.
            let (above, least, way) = if large {
                (now.summary - now.messages - BAR, LEAST_MESSAGES, 1)
            } else {
                (now.summary, 100, -1)
            };
            y = if above + y < least {
                (least - above) * way
            } else {
                y.min(HEIGHT - now.summary - BAR - LEAST_SUMMARY)
            };
        }
        Point::new(
            if bars & UPRIGHT != 0 { x } else { 0 },
            if bars & (MESSAGES | SUMMARY) != 0 {
                y
            } else {
                0
            },
        )
    }

    /// Takes the sizes of the panes from where the bars were let go.
    fn settle(&mut self, drag: Drag, layout: Layout) {
        let now = self.bars(layout);
        let large = layout == Layout::Large;
        let wanted = &mut self.wanted[usize::from(!large)];
        if drag.bars & UPRIGHT != 0 {
            wanted.left = now.left + drag.by.x;
        }
        let below = if large { now.summary } else { HEIGHT };
        if drag.bars & MESSAGES != 0 {
            wanted.messages = below - now.messages - BAR - drag.by.y;
        }
        if drag.bars & SUMMARY != 0 {
            if large {
                wanted.messages = now.summary - now.messages - BAR + drag.by.y;
            }
            wanted.summary = HEIGHT - now.summary - BAR - drag.by.y;
        }
    }

    /// Moves the bars with the mouse. Whether the mouse was meant for them. Places are those below
    /// the menu bar.
    pub fn handle(&mut self, input: &Input, view: &View, settings: &mut Settings) -> bool {
        let moved = self.drag(input, view.layout, view.toolbar);
        if moved == Some(true) {
            self.remember(settings);
        }
        moved.is_some()
    }

    /// `None` when the mouse was not meant for the bars, and else whether they were moved for good.
    fn drag(&mut self, input: &Input, layout: Layout, toolbar: bool) -> Option<bool> {
        match (input.event, self.drag) {
            (_, None) if input.pressed() => {
                let bars = self.bars_at(input.at, layout, toolbar);
                self.drag = (bars != 0).then_some(Drag {
                    bars,
                    from: input.at,
                    by: Point::default(),
                });
                self.drag.map(|_| false)
            }
            (Event::Move, Some(mut drag)) => {
                let by = Point::new(input.at.x - drag.from.x, input.at.y - drag.from.y);
                drag.by = self.limited(drag.bars, by, layout);
                self.drag = Some(drag);
                Some(false)
            }
            (_, Some(drag)) if input.released() => {
                self.drag = None;
                let moved = drag.by != Point::default();
                if moved {
                    self.settle(drag, layout);
                }
                Some(moved)
            }
            (_, drag) => drag.map(|_| false),
        }
    }

    pub fn draw_borders(&self, canvas: &mut Canvas, layout: Layout, toolbar: bool) {
        let places = self.places_in(layout, toolbar);
        let (left, upper) = (places.command.right, places.command.bottom);
        let top = places.command.top;
        let mut shade = |area: Rect| canvas.fill(area, SHADOW);
        shade(Rect::at(0, upper + 5, left + 2, 2));
        let lower = match layout {
            Layout::Large => {
                let lower = places.messages.bottom;
                shade(Rect::new(left + 5, 0, left + 7, HEIGHT));
                shade(Rect::at(0, lower + 5, left + 2, 2));
                lower
            }
            Layout::Medium | Layout::Small => {
                let lower = places.map.bottom;
                shade(Rect::new(left + 5, top, left + 7, lower + 2));
                shade(Rect::new(left + 5, lower + 5, WIDTH, lower + 7));
                shade(Rect::new(left + 5, lower + 6, left + 7, HEIGHT));
                lower
            }
        };
        let mut light = |area: Rect| canvas.fill(area, HILITE);
        light(Rect::new(left + 1, top, left + 2, upper + 2));
        light(Rect::at(0, upper + 1, left + 1, 1));
        if layout == Layout::Large {
            light(Rect::new(left + 1, upper + 6, left + 2, lower + 2));
            light(Rect::at(0, lower + 1, left + 1, 1));
            light(Rect::new(left + 1, lower + 6, left + 2, HEIGHT));
        } else {
            light(Rect::new(left + 1, upper + 6, left + 2, HEIGHT));
            light(Rect::new(left + 6, lower + 1, WIDTH, lower + 2));
        }
    }

    /// Shows over the panes where the bars that the mouse holds would go.
    pub fn draw_drag(&self, canvas: &mut Canvas, view: &View) {
        let Some(drag) = self.drag else { return };
        let now = self.bars(view.layout);
        let large = view.layout == Layout::Large;
        let (left, by) = (now.left + drag.by.x, drag.by);
        let mut shades = Vec::new();
        if drag.bars & UPRIGHT != 0 {
            shades.push(Rect::at(left + 1, 0, 6, HEIGHT));
        }
        if drag.bars & MESSAGES != 0 {
            shades.push(Rect::at(0, now.messages + by.y + 1, left + 1, 6));
        }
        if drag.bars & SUMMARY != 0 {
            let top = now.summary + by.y + 1;
            shades.push(if large {
                Rect::at(0, top, left + 1, 6)
            } else {
                Rect::new(left + 7, top, WIDTH, top + 6)
            });
        }
        canvas.mixing(Mix::Xor, |canvas| {
            for shade in shades {
                canvas.fill(shade, SHADE);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::{Button, Mods};

    fn input(event: Event, x: i32, y: i32) -> Input {
        Input {
            event,
            at: Point::new(x, y),
            screen: Point::new(x, y),
            mods: Mods::default(),
            now: 0.0,
        }
    }

    #[test]
    fn the_panes_start_where_the_original_puts_them() {
        let places = Panes::default().places_in(Layout::Medium, true);
        assert_eq!(places.map, Rect::new(404, 36, 1024, HEIGHT - 200));
        assert_eq!(places.messages, Rect::new(0, HEIGHT - 110, 396, HEIGHT));
        let places = Panes::default().places_in(Layout::Large, true);
        assert_eq!(places.toolbar, Some(Rect::new(404, 0, 1024, 36)));
        assert_eq!(places.summary, Rect::new(0, HEIGHT - 192, 396, HEIGHT));
    }

    #[test]
    fn a_bar_goes_no_further_than_the_panes_allow() {
        let mut panes = Panes::default();
        let (layout, upper) = (Layout::Medium, HEIGHT - 118);
        let press = input(Event::Press(Button::Left), 400, upper + 2);
        assert_eq!(panes.drag(&press, layout, true), Some(false));
        assert_eq!(panes.drag.map(|drag| drag.bars), Some(UPRIGHT | MESSAGES));
        panes.drag(&input(Event::Move, 100, upper - 40), layout, true);
        assert_eq!(panes.drag.map(|drag| drag.by), Some(Point::new(-198, -42)));
        let release = input(Event::Release(Button::Left), 100, upper - 40);
        assert_eq!(panes.drag(&release, layout, true), Some(true));
        let places = panes.places_in(layout, true);
        assert_eq!(places.messages, Rect::new(0, HEIGHT - 152, 198, HEIGHT));
        assert_eq!(panes.wanted(Layout::Large), Wanted::default());
        let mut settings = Settings::default();
        panes.remember(&mut settings);
        assert_eq!(settings.get::<i32>("Style2Width"), Some(198));
        assert_eq!(settings.get::<i32>("Style2Height"), Some(152));
    }
}
