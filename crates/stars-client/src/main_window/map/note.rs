//! What the name in the status line tells more of while the mouse is held on it: the place of a
//! planet, or the ships of a fleet.

use stars_core::fleet::Fleet;
use stars_core::movement::Point as Place;

use super::find::{self, FLEET, PLANET};
use crate::game::Game;
use crate::gfx::{Canvas, Font, Point, Size};
use crate::win::look::{HILITE, TEXT};
use crate::win::popup::Popup;
use crate::win::Answer;
use crate::world::World;

const PLANET_LABEL: u16 = 0x256;
const ID: u16 = 0x25b;
const X: u16 = 0x25a;
const Y: u16 = 0x259;
const SHIP_NAME: u16 = 0x255;
const NONE: u16 = 0x25d;
const LINE: i32 = Font::Arial8.height();
const MARGIN: i32 = 4;
/// A number of a place is given this much room at least.
const WIDEST_NUMBER: &str = "9999";

/// Opens the note of what is selected, with its lower right corner at the pointer.
pub fn open(world: &World, pointer: Point) -> Answer {
    let Some(session) = &world.session else {
        return Answer::Nothing;
    };
    let (game, view) = (&session.game, &session.view);
    let scan = find::selected(game, view).filter(|scan| scan.all & (PLANET | FLEET) != 0);
    let Some(scan) = scan else {
        return Answer::Nothing;
    };
    let fleet = scan.fleet.and_then(|at| game.state.fleets.get(at));
    match fleet.filter(|_| scan.class == FLEET) {
        Some(fleet) => ships(world, game, fleet, pointer),
        None => place(world, game, scan.planet, scan.at, pointer),
    }
}

/// The name, the number and the place of a planet.
fn place(world: &World, game: &Game, planet: Option<i16>, at: Place, pointer: Point) -> Answer {
    let name = planet.map_or("", |id| game.planet_name(id)).to_string();
    let number = planet.map_or(0, |id| i32::from(id) + 1);
    let rows = [
        (PLANET_LABEL, name),
        (ID, number.to_string()),
        (X, at.x.to_string()),
        (Y, at.y.to_string()),
    ];
    let rows = rows.map(|(label, value)| (world.text(label).to_string(), value));
    let labels = Font::Arial8Bold.width(&rows[0].0);
    let values = Font::Arial8.width(&rows[0].1);
    let values = values.max(Font::Arial8.width(WIDEST_NUMBER));
    let size = Size::new(labels + 2 * MARGIN + values, 4 * LINE + 2 * MARGIN);
    Popup::answer(pointer, size, HILITE, move |canvas: &mut Canvas, _| {
        let middle = labels + MARGIN;
        for (row, (label, value)) in (0..).zip(&rows) {
            let top = MARGIN + row * LINE;
            canvas.text_right(middle, top, label, Font::Arial8Bold, TEXT);
            canvas.text(middle, top, value, Font::Arial8, TEXT);
        }
    })
}

/// The designs of a fleet's ships, and how many there are of each.
fn ships(world: &World, game: &Game, fleet: &Fleet, pointer: Point) -> Answer {
    let owner = usize::try_from(fleet.owner).unwrap_or(0);
    let stacks = fleet.stacks.iter().filter(|stack| stack.count > 0);
    let rows: Vec<(String, String)> = stacks
        .map(|s| (game.design_label(owner, s.design), s.count.to_string()))
        .collect();
    let title = world.text(SHIP_NAME).to_string();
    let none = world.text(NONE).to_string();
    let names = rows.iter().map(|(name, _)| Font::Arial8.width(name));
    let names = names.fold(Font::Arial8Bold.width(&title), i32::max);
    let counts = rows.iter().map(|(_, count)| Font::Arial8.width(count));
    let width = names + counts.max().unwrap_or(0) + 4 * MARGIN;
    let lines = i32::try_from(rows.len()).unwrap_or(0) + 1;
    let size = Size::new(width, lines * LINE + 2 * MARGIN);
    // The original measures a column for damage here when the note before left word to tell of
    // it, and leaves the width of that column behind.
    let hurt = fleet.stacks.iter().any(|stack| stack.damage_pct != 0);
    let left = [None, Some(world.note_left[0] && hurt)];
    Popup::leaving(
        left,
        pointer,
        size,
        HILITE,
        move |canvas: &mut Canvas, _| {
            if rows.is_empty() {
                canvas.text(MARGIN, MARGIN, &none, Font::Arial8Bold, TEXT);
                return;
            }
            let right = width - 2 - MARGIN;
            canvas.text(MARGIN, MARGIN, &title, Font::Arial8Bold, TEXT);
            canvas.text_right(right, MARGIN, "#", Font::Arial8Bold, TEXT);
            for (row, (name, count)) in (1..).zip(&rows) {
                let top = MARGIN + row * LINE;
                canvas.text(MARGIN, top, name, Font::Arial8, TEXT);
                canvas.text_right(right, top, count, Font::Arial8, TEXT);
            }
        },
    )
}
