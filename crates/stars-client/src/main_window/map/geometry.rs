//! Where the places of the universe are in the pane: zoom and scrolling.

use stars_core::movement::Point as Place;

use crate::gfx::{Point, Size};
use crate::view::ZOOMS;

/// The first place of the universe along both axes.
pub const EDGE: i32 = 1000;
/// Scrolling goes in steps of this many light years.
const STEP: i32 = 4;

/// A length of the universe in pixels. The original shifts and adds instead of multiplying, and
/// everything lands where that puts it: 38% is three eighths, and what is cut off is cut downwards.
#[must_use]
pub const fn to_pixels(zoom: usize, length: i32) -> i32 {
    match ZOOMS[zoom] {
        25 => length >> 2,
        38 => (length * 3) >> 3,
        50 => length >> 1,
        75 => (length * 3) >> 2,
        125 => (length * 5) >> 2,
        150 => (length * 3) >> 1,
        200 => length * 2,
        400 => length * 4,
        _ => length,
    }
}

/// A length in pixels as light years, cut off towards zero.
#[must_use]
pub const fn to_light_years(zoom: usize, length: i32) -> i32 {
    match ZOOMS[zoom] {
        25 => length * 4,
        38 => length * 8 / 3,
        50 => length * 2,
        75 => length * 4 / 3,
        125 => length * 4 / 5,
        150 => length * 2 / 3,
        200 => length >> 1,
        400 => length >> 2,
        _ => length,
    }
}

/// How far the map is scrolled, at which zoom, and how large the universe is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Frame {
    pub zoom: usize,
    /// The place in the pane's upper left corner, counted down from the universe's upper edge.
    pub corner: Point,
    /// How many light years the universe is wide and high.
    pub universe: i32,
}

impl Frame {
    /// The universe's height and its margins: places are turned upside down against it.
    const fn turn(&self) -> i32 {
        self.universe + 2 * EDGE
    }

    #[must_use]
    pub fn in_pane(&self, at: Place) -> Point {
        Point::new(
            to_pixels(self.zoom, i32::from(at.x) - self.corner.x),
            to_pixels(self.zoom, self.turn() - i32::from(at.y) - self.corner.y),
        )
    }

    /// The place under a pixel of the pane, never beyond the universe's right and lower edges.
    #[must_use]
    pub fn in_universe(&self, at: Point) -> Place {
        let x = to_light_years(self.zoom, at.x) + self.corner.x;
        let y = self.turn() - (to_light_years(self.zoom, at.y) + self.corner.y);
        let short = |length: i32| i16::try_from(length).unwrap_or(i16::MAX);
        Place::new(short(x.min(self.universe + EDGE)), short(y.max(EDGE)))
    }

    /// How far the bars can scroll a pane of some size.
    #[must_use]
    pub fn furthest(&self, pane: Size) -> Point {
        let far = |shown: i32| {
            let rest = self.universe + EDGE - to_light_years(self.zoom, shown);
            (rest.max(EDGE) + STEP - 1) & !(STEP - 1)
        };
        Point::new(far(pane.width), far(pane.height))
    }

    /// How far an arrow of a bar and a press beside its thumb scroll.
    #[must_use]
    pub fn steps(&self, pane: Size) -> (i32, i32) {
        let shown = pane.width.min(pane.height);
        let page = (to_light_years(self.zoom, shown) / 3) & !(STEP - 1);
        ((page / 8 + 2) & !(STEP - 1), page)
    }

    /// Scrolls so that a place is in the middle of the pane, as far as the universe's edges allow.
    pub fn center(&mut self, at: Place, pane: Size) {
        let shown = (
            to_light_years(self.zoom, pane.width),
            to_light_years(self.zoom, pane.height),
        );
        let far = self.universe + EDGE;
        let x = (i32::from(at.x) - (shown.0 >> 1))
            .min(far - shown.0)
            .max(EDGE);
        let y = (i32::from(at.y) + (shown.1 >> 1))
            .min(far)
            .max(shown.1 + EDGE);
        let y = (self.turn() - y).max(EDGE);
        self.corner = Point::new((x + 2) & !(STEP - 1), (y + 2) & !(STEP - 1));
    }

    /// Scrolls no further than it takes to have a place in the pane, away from its edges.
    pub fn reveal(&mut self, at: Place, pane: Size) {
        let shown = (
            to_light_years(self.zoom, pane.width),
            to_light_years(self.zoom, pane.height),
        );
        let (x, y) = (i32::from(at.x), i32::from(at.y));
        let (left, right) = (self.corner.x + 10, self.corner.x + shown.0 - 20);
        let bottom = self.turn() - self.corner.y - 10;
        let top = bottom - shown.1 + 20;
        if x >= left && x < right && y >= top && y < bottom {
            return;
        }
        let middle = (
            self.corner.x + (shown.0 >> 1) + (x - right).max(0) - (left - x).max(0),
            self.turn() - self.corner.y - (shown.1 >> 1) + (y - bottom).max(0) - (top - y).max(0),
        );
        let short = |length: i32| i16::try_from(length).unwrap_or(i16::MAX);
        self.center(Place::new(short(middle.0), short(middle.1)), pane);
    }

    /// The place in the middle of the pane.
    #[must_use]
    pub fn middle(&self, pane: Size) -> Place {
        let x = self.corner.x + (to_light_years(self.zoom, pane.width) >> 1);
        let y = self.turn() - self.corner.y - (to_light_years(self.zoom, pane.height) >> 1);
        let short = |length: i32| i16::try_from(length).unwrap_or(i16::MAX);
        Place::new(short(x), short(y))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(zoom: usize) -> Frame {
        Frame {
            zoom,
            corner: Point::new(EDGE, EDGE),
            universe: 800,
        }
    }

    #[test]
    fn zooms_shift_as_the_original_does() {
        let pixels: Vec<i32> = (0..ZOOMS.len()).map(|zoom| to_pixels(zoom, 101)).collect();
        assert_eq!(pixels, [25, 37, 50, 75, 101, 126, 151, 202, 404]);
        let back: Vec<i32> = (0..ZOOMS.len())
            .map(|zoom| to_light_years(zoom, 101))
            .collect();
        assert_eq!(back, [404, 269, 202, 134, 101, 80, 67, 50, 25]);
        assert_eq!(to_pixels(3, -5), -4, "what is cut off is cut downwards");
    }

    #[test]
    fn the_map_is_upside_down() {
        let frame = frame(4);
        assert_eq!(frame.in_pane(Place::new(1276, 1564)), Point::new(276, 236));
        assert_eq!(
            frame.in_universe(Point::new(276, 236)),
            Place::new(1276, 1564)
        );
        assert_eq!(
            frame.in_universe(Point::new(5000, 5000)),
            Place::new(1800, 1000)
        );
    }

    #[test]
    fn scrolling_stops_at_the_edges() {
        let pane = Size::new(603, 425);
        let mut full = frame(4);
        assert_eq!(full.furthest(pane), Point::new(1200, 1376));
        assert_eq!(full.steps(pane), (16, 140));
        full.center(Place::new(1276, 1564), pane);
        assert_eq!(full.corner, Point::new(1000, 1024));
        full.center(Place::new(1790, 1010), pane);
        assert_eq!(full.corner, Point::new(1196, 1376));
        let small = frame(3).furthest(Size::new(620, 442));
        assert_eq!(small, Point::new(1000, 1212));
    }

    #[test]
    fn a_place_in_sight_does_not_scroll() {
        let pane = Size::new(603, 425);
        let mut full = frame(4);
        full.reveal(Place::new(1300, 1700), pane);
        assert_eq!(full.corner, Point::new(EDGE, EDGE));
        full.reveal(Place::new(1700, 1700), pane);
        assert_eq!(full.corner, Point::new(1116, 1000));
    }
}
