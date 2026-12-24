//! Which tiles there are, where they stand and what is around each.

use crate::gfx::{Canvas, Font, Point, Rect};
use crate::win::look::{thin_frame, FACE, HILITE, SHADOW, TEXT};

/// From one column of tiles to the next, and how wide a tile is.
pub const PITCH: i32 = 198;
pub const WIDTH: i32 = 190;
/// The room around the tiles and between them.
pub const GAP: i32 = 4;
/// How high a closed tile is: its title and the line below it.
pub const TITLE: i32 = 17;
/// How far below its top a tile's own things begin.
pub const BODY: i32 = 18;
/// How wide the button is that closes a tile.
const BUTTON: i32 = 17;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Picture,
    Minerals,
    Status,
    /// The other fleets where the planet or the fleet is.
    Orbit,
    Production,
    Starbase,
    Location,
    Waypoints,
    Task,
    Cargo,
    Composition,
}

/// A tile as the original lists it: its number in the settings, how many lines of text and how many
/// pixels more it is high, and how much of that the small layout takes away.
struct Shape(Kind, u8, i32, i32, i32);

const LINE: i32 = Font::Arial8.height();

const PLANET: [Shape; 6] = [
    Shape(Kind::Picture, 0, 1, 85, 10),
    Shape(Kind::Minerals, 1, 6, 5, 0),
    Shape(Kind::Status, 4, 8, 6, 0),
    Shape(Kind::Orbit, 5, 6, 22, 2 * (LINE + 4)),
    Shape(Kind::Production, 6, 10, 20, 2 * (LINE + 2)),
    Shape(Kind::Starbase, 7, 8, 15, 0),
];

const FLEET: [Shape; 7] = [
    Shape(Kind::Picture, 0, 1, 85, 10),
    Shape(Kind::Location, 5, 3, 5, 6),
    Shape(Kind::Waypoints, 3, 11, 19, LINE + 9),
    Shape(Kind::Task, 4, 6, 12, 2),
    Shape(Kind::Cargo, 1, 7, 14, 4 * LINE + 2),
    Shape(Kind::Composition, 9, 12, 16, 3 * LINE + 8),
    Shape(Kind::Orbit, 8, 6, 22, 2 * (LINE + 4)),
];

/// How many of the tiles stand in the left column at first.
const LEFT: [usize; 2] = [3, 4];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tile {
    pub kind: Kind,
    pub column: i32,
    pub open: bool,
}

/// The tiles of a planet or of a fleet, as the player has arranged them: those of the left column
/// first, each column from the top down.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tiles {
    fleet: bool,
    tiles: Vec<Tile>,
}

impl Tiles {
    /// The tiles in the order the settings give, written as [`Self::arrangement`] writes it. Tiles it
    /// does not name follow in their first order.
    #[must_use]
    pub fn new(fleet: bool, arrangement: &str) -> Self {
        let shapes = shapes(fleet);
        let left = LEFT[usize::from(fleet)];
        let first = shapes.iter().enumerate().map(|(i, shape)| Tile {
            kind: shape.0,
            column: i32::from(i >= left),
            open: true,
        });
        let mut tiles: Vec<Tile> = first.collect();
        let (mut placed, mut column) = (0, 0);
        for letter in arrangement.chars() {
            if letter == '*' {
                column = 1;
                continue;
            }
            let number = u32::from(letter.to_ascii_lowercase()).checked_sub(u32::from('a'));
            let named = |tile: &Tile| Some(u32::from(number_of(shapes, tile.kind))) == number;
            let found = tiles[placed..].iter().position(named);
            if let (true, Some(found)) = (letter.is_ascii_alphabetic(), found) {
                tiles.swap(placed, placed + found);
                tiles[placed].column = column;
                tiles[placed].open = letter.is_ascii_uppercase();
                placed += 1;
            }
        }
        for tile in &mut tiles[placed..] {
            tile.column = tile.column.max(column);
        }
        Self { fleet, tiles }
    }

    /// A letter for each tile, a capital one when it is open, and a star before the right column.
    #[must_use]
    pub fn arrangement(&self) -> String {
        let shapes = shapes(self.fleet);
        let mut text = String::new();
        let mut column = 0;
        for tile in &self.tiles {
            if tile.column > column {
                column = tile.column;
                text.push('*');
            }
            let first = if tile.open { b'A' } else { b'a' };
            text.push(char::from(first + number_of(shapes, tile.kind)));
        }
        text
    }

    #[must_use]
    pub fn tiles(&self) -> &[Tile] {
        &self.tiles
    }

    /// Where each tile is, with its title. The lines at its right and below it lie outside.
    #[must_use]
    pub fn places(&self, small: bool) -> Vec<Rect> {
        let mut tops = [GAP; 2];
        let place = |tile: &Tile| {
            let column = usize::from(tile.column > 0);
            let height = self.height(tile, small);
            let place = Rect::at(tile.column * PITCH + GAP, tops[column], WIDTH, height);
            tops[column] = place.bottom + GAP;
            place
        };
        self.tiles.iter().map(place).collect()
    }

    fn height(&self, tile: &Tile, small: bool) -> i32 {
        let shape = shapes(self.fleet).iter().find(|shape| shape.0 == tile.kind);
        match shape {
            Some(Shape(_, _, lines, more, less)) if tile.open => {
                lines * LINE + more - if small { *less } else { 0 }
            }
            _ => TITLE,
        }
    }

    #[must_use]
    pub fn at(&self, place: Point, small: bool) -> Option<usize> {
        let places = self.places(small);
        places.iter().position(|tile| tile.contains(place))
    }

    pub fn toggle(&mut self, index: usize) {
        if let Some(tile) = self.tiles.get_mut(index) {
            tile.open = !tile.open;
        }
    }

    /// Puts a tile where the player let go of it: into the column its middle is over, before the
    /// first tile there whose own middle is below it.
    pub fn move_to(&mut self, index: usize, middle: Point, small: bool) {
        if index >= self.tiles.len() {
            return;
        }
        let column = middle.x.div_euclid(PITCH).clamp(0, 1);
        let places = self.places(small);
        let before = |at: &usize| {
            let (tile, place) = (&self.tiles[*at], places[*at]);
            tile.column < column
                || tile.column == column && middle.y >= place.top + place.height() / 2
        };
        let at = (0..self.tiles.len()).take_while(before).count();
        if at == index || at == index + 1 {
            self.tiles[index].column = column;
            return;
        }
        let mut tile = self.tiles.remove(index);
        tile.column = column;
        self.tiles
            .insert(if at > index { at - 1 } else { at }, tile);
    }
}

fn shapes(fleet: bool) -> &'static [Shape] {
    if fleet {
        &FLEET
    } else {
        &PLANET
    }
}

fn number_of(shapes: &[Shape], kind: Kind) -> u8 {
    let shape = shapes.iter().find(|shape| shape.0 == kind);
    shape.map_or(0, |shape| shape.1)
}

/// The part of a tile's title that closes and opens it.
#[must_use]
pub fn button(tile: Rect) -> Rect {
    Rect::new(
        tile.right - BUTTON,
        tile.top + 1,
        tile.right,
        tile.top + BODY,
    )
}

/// Where a tile's own things go.
#[must_use]
pub fn body(tile: Rect) -> Rect {
    Rect::new(tile.left, tile.top + BODY, tile.right, tile.bottom)
}

/// Draws what every tile has: its frame, its title and the button that closes it.
pub fn draw_frame(canvas: &mut Canvas, tile: Rect, name: &str, open: bool, pressed: bool) {
    let Rect {
        left, top, right, ..
    } = tile;
    thin_frame(canvas, tile, false);
    let bar = Rect::new(left + 1, top + 1, right - 1, top + TITLE);
    canvas.fill(bar, FACE);
    canvas.fill(Rect::at(bar.left, bar.bottom, bar.width() + 1, 1), SHADOW);
    canvas.fill(Rect::at(bar.right, bar.top, 1, bar.height()), SHADOW);
    let font = Font::Arial8Bold;
    let x = bar.left + (bar.width() - font.width(name)) / 2;
    canvas.clipped(bar, |canvas| canvas.text(x, top + 2, name, font, TEXT));
    let button = button(tile);
    let (first, second) = if pressed {
        (SHADOW, FACE)
    } else {
        (HILITE, SHADOW)
    };
    canvas.fill(button.grow(-1, -1), FACE);
    canvas.fill(Rect::at(button.left, button.top, BUTTON - 1, 1), first);
    canvas.fill(Rect::at(button.left, button.top, 1, BUTTON - 1), first);
    canvas.fill(Rect::at(button.left, button.bottom - 1, BUTTON, 1), second);
    canvas.fill(
        Rect::at(button.right - 1, button.top, 1, BUTTON - 1),
        second,
    );
    canvas.fill(Rect::at(button.left - 1, button.top, 1, BUTTON), SHADOW);
    // An arrow with a line at its point: up to close the tile, down to open it.
    let shift = i32::from(pressed);
    let (middle, base) = (right - 9 + shift, top + 6 + shift);
    for row in 0..5 {
        let y = if open { base + 1 + row } else { base + 5 - row };
        canvas.fill(Rect::at(middle - row, y, 2 * row + 1, 1), TEXT);
    }
    let line = if open { base } else { base + 6 };
    canvas.fill(Rect::at(middle - 4, line, 9, 1), TEXT);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(tiles: &Tiles) -> Vec<(Kind, i32)> {
        let pair = |tile: &Tile| (tile.kind, tile.column);
        tiles.tiles().iter().map(pair).collect()
    }

    #[test]
    fn the_arrangement_is_read_as_it_is_written() {
        for (fleet, text) in [(false, "ABE*FGH"), (true, "AFDE*BJI")] {
            let tiles = Tiles::new(fleet, "");
            assert_eq!(tiles.arrangement(), text);
            assert_eq!(Tiles::new(fleet, text), tiles);
        }
        let tiles = Tiles::new(false, "hA*bgEf");
        assert_eq!(tiles.arrangement(), "hA*bgEf");
        assert_eq!(tiles.tiles()[0].kind, Kind::Starbase);
        assert!(!tiles.tiles()[0].open && tiles.tiles()[1].open);
        // A tile that is named changes places with the one that stood there, and what the text
        // leaves out ends up in the column the text ended in.
        assert_eq!(Tiles::new(false, "B*H").arrangement(), "B*HEFGA");
    }

    #[test]
    fn tiles_stand_below_each_other() {
        let mut tiles = Tiles::new(false, "");
        let places = tiles.places(false);
        assert_eq!(places[0], Rect::at(4, 4, 190, 99));
        assert_eq!(places[1].top, 107);
        assert_eq!(places[3], Rect::at(202, 4, 190, 106));
        tiles.toggle(0);
        assert_eq!(tiles.places(false)[1].top, 25);
        assert_eq!(tiles.places(true)[3].height(), 70);
        assert_eq!(tiles.at(Point::new(300, 50), false), Some(3));
        assert_eq!(tiles.at(Point::new(196, 50), false), None);
    }

    #[test]
    fn a_tile_goes_where_it_is_dropped() {
        let mut tiles = Tiles::new(false, "");
        // To the top of the other column.
        tiles.move_to(1, Point::new(300, 10), false);
        assert_eq!(tiles.arrangement(), "AE*BFGH");
        // Below everything in its own: only the place among them changes.
        tiles.move_to(2, Point::new(300, 700), false);
        assert_eq!(tiles.arrangement(), "AE*FGHB");
        // The first of the right column, let go at the foot of the left one.
        tiles.move_to(2, Point::new(50, 700), false);
        assert_eq!(tiles.arrangement(), "AEF*GHB");
        assert_eq!(kinds(&tiles)[2], (Kind::Orbit, 0));
    }
}
