//! Scroll bars.

use super::look::{arrow_button, thumb, Arrow, BAR, FACE, TEXT};
use crate::gfx::{Canvas, Point, Rect};
use crate::input::{Event, Input};

/// Which part of a bar the mouse went down on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Held {
    Back,
    Forth,
    PageBack,
    PageForth,
    /// The thumb, this far from its start.
    Thumb(i32),
}

/// How far something is scrolled: `at` of the `total` it has, `shown` of which fit.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Scroll {
    pub at: i32,
    pub shown: i32,
    pub total: i32,
    /// How far an arrow moves it, where that is more than one.
    pub line: i32,
    /// Whether the bar is told how far it is in hundredths, as the lists of Windows tell theirs.
    pub hundredths: bool,
    /// Whether it looks ready, thumb and all, with nothing to scroll, as the bars of a field of
    /// Windows do.
    pub ready: bool,
    held: Option<Held>,
    again: f64,
}

/// How long the mouse is held until the bar goes on by itself, and then from step to step: four
/// ticks of a PC's clock and one.
const FIRST_REPEAT: f64 = 220.0;
const REPEAT: f64 = 55.0;

impl Scroll {
    #[must_use]
    pub fn furthest(&self) -> i32 {
        (self.total - self.shown).max(0)
    }

    pub fn go(&mut self, at: i32) {
        self.at = at.clamp(0, self.furthest());
    }

    #[must_use]
    pub fn is_held(&self) -> bool {
        self.held.is_some()
    }

    fn thumb(&self, area: Rect) -> Rect {
        let (start, room) = (along(area).0, room(area));
        let at = match self.furthest() {
            0 => 0,
            furthest if self.hundredths => rounded(room * rounded(self.at * 100, furthest), 100),
            furthest => rounded(room * self.at, furthest),
        };
        let start = start + BAR - 1 + at;
        if is_upright(area) {
            Rect::new(area.left, start, area.right, start + BAR)
        } else {
            Rect::new(start, area.top, start + BAR, area.bottom)
        }
    }

    pub fn draw(&self, canvas: &mut Canvas, area: Rect) {
        canvas.fill(area, FACE);
        canvas.frame(area, TEXT);
        let idle = self.furthest() == 0 && !self.ready;
        let (back, forth) = ends(area);
        let arrows = if is_upright(area) {
            (Arrow::Up, Arrow::Down)
        } else {
            (Arrow::Left, Arrow::Right)
        };
        arrow_button(canvas, back, arrows.0, self.held == Some(Held::Back), idle);
        arrow_button(
            canvas,
            forth,
            arrows.1,
            self.held == Some(Held::Forth),
            idle,
        );
        // A bar too short for the thumb between its arrows shows none.
        if !idle && along(area).1 >= 3 * BAR - 2 {
            thumb(canvas, self.thumb(area));
        }
    }

    /// Whether it moved. While the mouse is held down on it, everything that happens has to come here.
    pub fn handle(&mut self, input: &Input, area: Rect) -> bool {
        let before = self.at;
        if input.pressed() && area.contains(input.at) {
            self.held = self.part(area, input.at);
            self.again = input.now + FIRST_REPEAT;
            self.step();
        } else if input.released() {
            self.held = None;
        } else if let (Some(Held::Thumb(offset)), Event::Move) = (self.held, input.event) {
            let (start, room) = (along(area).0, room(area).max(1));
            let at = position(area, input.at) - offset - start - BAR + 1;
            self.go(rounded(at * self.furthest(), room));
        } else if input.event == Event::Tick
            && self.held.is_some()
            && self.is_due(input.now)
            && self.part(area, input.at) == self.held
        {
            self.step();
        }
        self.at != before
    }

    /// Whether it is time for the next step. The one after is counted from when this one was due, so
    /// that a tick that comes late does not slow the bar down.
    fn is_due(&mut self, now: f64) -> bool {
        let late = now - self.again;
        if late >= 0.0 {
            self.again = if late < REPEAT { self.again } else { now } + REPEAT;
        }
        late >= 0.0
    }

    /// Moves the lines of a list on while the held mouse is above or below them.
    pub fn roll(&mut self, input: &Input, lines: Rect) {
        let way = match input.at.y {
            y if y <= lines.top => -1,
            y if y >= lines.bottom - 1 => 1,
            _ => 0,
        };
        if way != 0 && !input.released() && self.is_due(input.now) {
            self.go(self.at + way);
        }
    }

    fn part(&self, area: Rect, at: Point) -> Option<Held> {
        let (back, forth) = ends(area);
        let thumb = self.thumb(area);
        let here = position(area, at);
        let start = position(area, Point::new(thumb.left, thumb.top));
        if !area.contains(at) {
            None
        } else if back.contains(at) {
            Some(Held::Back)
        } else if forth.contains(at) {
            Some(Held::Forth)
        } else if thumb.contains(at) {
            Some(Held::Thumb(here - start))
        } else if here < start {
            Some(Held::PageBack)
        } else {
            Some(Held::PageForth)
        }
    }

    fn step(&mut self) {
        let (line, page) = (self.line.max(1), (self.shown - 1).max(1));
        match self.held {
            Some(Held::Back) => self.go(self.at - line),
            Some(Held::Forth) => self.go(self.at + line),
            Some(Held::PageBack) => self.go(self.at - page),
            Some(Held::PageForth) => self.go(self.at + page),
            Some(Held::Thumb(_)) | None => {}
        }
    }
}

/// How far the thumb can go: at each end it lies on the edge of the button there.
fn room(area: Rect) -> i32 {
    (along(area).1 - 3 * BAR + 2).max(0)
}

/// `part` in `whole`s, to the nearest.
fn rounded(part: i32, whole: i32) -> i32 {
    (part + whole / 2).div_euclid(whole)
}

fn is_upright(area: Rect) -> bool {
    area.height() > area.width()
}

fn along(area: Rect) -> (i32, i32) {
    if is_upright(area) {
        (area.top, area.height())
    } else {
        (area.left, area.width())
    }
}

fn position(area: Rect, at: Point) -> i32 {
    if is_upright(area) {
        at.y
    } else {
        at.x
    }
}

fn ends(area: Rect) -> (Rect, Rect) {
    let Rect {
        left,
        top,
        right,
        bottom,
    } = area;
    if is_upright(area) {
        (
            Rect::new(left, top, right, top + BAR),
            Rect::new(left, bottom - BAR, right, bottom),
        )
    } else {
        (
            Rect::new(left, top, left + BAR, bottom),
            Rect::new(right - BAR, top, right, bottom),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::{Button, Mods};

    fn input(event: Event, x: i32, y: i32, now: f64) -> Input {
        Input {
            event,
            at: Point::new(x, y),
            screen: Point::new(x, y),
            mods: Mods::default(),
            now,
        }
    }

    #[test]
    fn it_moves_by_lines_pages_and_the_thumb() {
        let area = Rect::at(0, 0, 17, 200);
        let mut scroll = Scroll {
            shown: 10,
            total: 100,
            ..Scroll::default()
        };
        let press = Event::Press(Button::Left);
        assert!(scroll.handle(&input(press, 5, 190, 0.0), area));
        assert_eq!(scroll.at, 1);
        assert!(!scroll.handle(&input(Event::Tick, 5, 190, 100.0), area));
        assert!(scroll.handle(&input(Event::Tick, 5, 190, 400.0), area));
        assert_eq!(scroll.at, 2);
        scroll.handle(&input(Event::Release(Button::Left), 5, 190, 410.0), area);
        assert!(scroll.handle(&input(press, 5, 170, 500.0), area));
        assert_eq!(scroll.at, 11);
        scroll.handle(&input(Event::Release(Button::Left), 5, 170, 510.0), area);
        let thumb = scroll.thumb(area);
        scroll.handle(&input(press, 5, thumb.top + 3, 600.0), area);
        assert!(scroll.handle(&input(Event::Move, 5, 500, 610.0), area));
        assert_eq!(scroll.at, 90);
    }

    #[test]
    fn a_held_arrow_keeps_its_pace_whenever_the_ticks_come() {
        let area = Rect::at(0, 0, 17, 200);
        for every in [16.0, 50.0] {
            let mut scroll = Scroll {
                shown: 10,
                total: 100,
                ..Scroll::default()
            };
            let mut now = 0.0;
            scroll.handle(&input(Event::Press(Button::Left), 5, 190, now), area);
            while now < 850.0 {
                now += every;
                scroll.handle(&input(Event::Tick, 5, 190, now), area);
            }
            assert_eq!(scroll.at, 13, "with a tick every {every} ms");
        }
    }

    #[test]
    fn a_list_moves_on_only_while_the_mouse_is_beyond_its_lines() {
        let lines = Rect::at(0, 0, 100, 52);
        let mut scroll = Scroll {
            at: 5,
            shown: 4,
            total: 20,
            ..Scroll::default()
        };
        for (y, now, at) in [
            (30, 100.0, 5),
            (60, 200.0, 6),
            (60, 210.0, 6),
            (60, 260.0, 7),
            (-9, 400.0, 6),
        ] {
            scroll.roll(&input(Event::Tick, 5, y, now), lines);
            assert_eq!(scroll.at, at, "at {y} after {now} ms");
        }
    }

    #[test]
    fn a_bar_away_from_the_corner_pages_both_ways() {
        let area = Rect::at(300, 30, 17, 75);
        let mut scroll = Scroll {
            at: 2,
            shown: 4,
            total: 8,
            ..Scroll::default()
        };
        let press = Event::Press(Button::Left);
        assert_eq!(scroll.thumb(area).top, 30 + 16 + 13);
        scroll.handle(&input(press, 305, 80, 0.0), area);
        assert_eq!(scroll.at, 4);
        scroll.handle(&input(Event::Release(Button::Left), 305, 80, 10.0), area);
        assert_eq!(scroll.thumb(area).bottom, area.bottom - 16);
        scroll.handle(&input(press, 305, 50, 20.0), area);
        assert_eq!(scroll.at, 1);
    }
}
