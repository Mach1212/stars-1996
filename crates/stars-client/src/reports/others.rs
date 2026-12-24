//! The Others' Fleets Summary Report: every fleet of somebody else the player knows of.

use stars_core::design::ShipClass;
use stars_core::fleet::Fleet;

use super::columns::{At, Cell, Key, SELECTED};
use super::fleets::{composition_cell, location};
use crate::art::Art;
use crate::game::Game;
use crate::view::{Object, View};
use crate::win::look::TEXT;

/// The most fleets the report lists.
const MOST: usize = 1020;

/// The words of the fleets listed, in the order of the file.
pub fn rows(game: &Game) -> Vec<u32> {
    let me = game.owner();
    game.state
        .fleets
        .iter()
        .filter(|f| f.owner != me)
        .map(|f| u32::from(f.word()))
        .take(MOST)
        .collect()
}

fn fleet(game: &Game, row: u32) -> Option<&Fleet> {
    game.fleet(u16::try_from(row).ok()?)
}

/// The class of a ship design of some player, as far as it has been seen.
pub fn class(game: &Game, owner: usize, slot: u8) -> Option<ShipClass> {
    let hull = stars_core::components::hull(game.hull(owner, slot))?;
    ShipClass::from_category(hull.category)
}

/// The classes a report's Unarmed column counts: everything that is not a scout, warship,
/// bomber or utility ship.
pub fn is_unarmed(class: Option<ShipClass>) -> bool {
    !matches!(
        class,
        Some(ShipClass::Scout | ShipClass::Warship | ShipClass::Bomber | ShipClass::Utility)
    )
}

/// How many of a fleet's ships are of one class, or unarmed when `class` is none.
pub fn ships_of(game: &Game, fleet: &Fleet, class: Option<ShipClass>) -> i64 {
    let owner = usize::try_from(fleet.owner).unwrap_or(0);
    fleet
        .stacks
        .iter()
        .filter(|s| s.count != 0)
        .filter(|s| {
            let of = self::class(game, owner, s.design);
            class.map_or_else(|| is_unarmed(of), |wanted| of == Some(wanted))
        })
        .map(|s| i64::from(s.count))
        .sum()
}

fn warp(fleet: &Fleet) -> Option<u8> {
    fleet.heading.map(|h| h.warp).filter(|w| *w > 0)
}

fn mass(game: &Game, fleet: &Fleet) -> i64 {
    game.masses.get(&fleet.word()).map_or(0, |m| i64::from(*m))
}

/// What a cell of the report shows.
pub fn cell(game: &Game, art: &Art, view: &View, row: u32, column: usize) -> Cell {
    let Some(fleet) = fleet(game, row) else {
        return Cell::default();
    };
    let ships = |class| Cell::count(At::Right(2), ships_of(game, fleet, class), TEXT);
    match column {
        0 => {
            let selected = view.selected == Object::Fleet(fleet.word());
            let ink = if selected { SELECTED } else { TEXT };
            Cell::left(game.fleet_name(fleet.word(), art), ink)
        }
        1 => Cell::right_by(2, (fleet.id + 1).to_string(), TEXT),
        2 => Cell::left(location(game, fleet, art), TEXT),
        3 => Cell::right_by(
            2,
            warp(fleet).map_or_else(|| "--".to_string(), |w| w.to_string()),
            TEXT,
        ),
        4 => Cell::count(At::Right(2), mass(game, fleet), TEXT),
        5 => composition_cell(game, fleet, false),
        6 => Cell::count(At::Right(2), i64::from(fleet.ships()), TEXT),
        7 => ships(None),
        8 => ships(Some(ShipClass::Scout)),
        9 => ships(Some(ShipClass::Warship)),
        10 => ships(Some(ShipClass::Bomber)),
        11 => ships(Some(ShipClass::Utility)),
        _ => Cell::default(),
    }
}

/// What a row sorts by in a column.
pub fn key(game: &Game, art: &Art, row: u32, column: usize) -> Key {
    let Some(fleet) = fleet(game, row) else {
        return Key::None;
    };
    let ships = |class| Key::Number(ships_of(game, fleet, class));
    match column {
        0 => Key::Text(game.fleet_name(fleet.word(), art)),
        1 => Key::Number(i64::from(fleet.id)),
        2 => Key::Text(location(game, fleet, art)),
        3 => Key::Number(fleet.heading.map_or(-1, |h| i64::from(h.warp))),
        4 => Key::Number(mass(game, fleet)),
        5 => super::fleets::key(game, art, row, 8, 0),
        6 => Key::Number(i64::from(fleet.ships())),
        7 => ships(None),
        8 => ships(Some(ShipClass::Scout)),
        9 => ships(Some(ShipClass::Warship)),
        10 => ships(Some(ShipClass::Bomber)),
        11 => ships(Some(ShipClass::Utility)),
        _ => Key::None,
    }
}
