//! The Battle Summary Report: the year's battles the player saw.

use stars_core::design::ShipClass;
use stars_core::movement::Point;
use stars_formats::{BattleRecord, BattleToken};

use super::columns::{At, Cell, Key, SELECTED};
use super::fleets::space;
use super::others::{class, is_unarmed};
use crate::art::Art;
use crate::game::Game;
use crate::view::View;
use crate::win::look::TEXT;

/// Which tokens of a battle a column counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Units {
    pub ours: bool,
    pub theirs: bool,
    pub starbases: bool,
    /// The ships counted: of one class, every class, or none at all.
    pub ships: Ships,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ships {
    All,
    None,
    /// One class, or the unarmed when there is none.
    Of(Option<ShipClass>),
}

impl Units {
    const ALL: Self = Self {
        ours: true,
        theirs: true,
        starbases: true,
        ships: Ships::All,
    };
    const OURS: Self = Self {
        theirs: false,
        ..Self::ALL
    };
    const THEIRS: Self = Self {
        ours: false,
        ..Self::ALL
    };

    const fn of(class: Option<ShipClass>) -> Self {
        Self {
            starbases: false,
            ships: Ships::Of(class),
            ..Self::ALL
        }
    }

    const fn starbases(ours: bool) -> Self {
        Self {
            ours,
            theirs: !ours,
            ships: Ships::None,
            ..Self::ALL
        }
    }
}

/// The battles, in the order of the file.
pub fn rows(game: &Game) -> Vec<u32> {
    (0..u32::try_from(game.battles.len()).unwrap_or(0)).collect()
}

fn battle(game: &Game, row: u32) -> Option<&BattleRecord> {
    game.battles.get(usize::try_from(row).ok()?)
}

fn is_ours(game: &Game, token: &BattleToken) -> bool {
    usize::from(token.player) == game.me
}

/// How many ships of a battle a column counts.
pub fn units(game: &Game, battle: &BattleRecord, which: Units) -> i64 {
    battle
        .tokens
        .iter()
        .filter(|t| {
            if is_ours(game, t) {
                which.ours
            } else {
                which.theirs
            }
        })
        .filter(|t| {
            if t.is_starbase() {
                return which.starbases;
            }
            match which.ships {
                Ships::All => true,
                Ships::None => false,
                Ships::Of(wanted) => {
                    let of = class(game, usize::from(t.player), t.design);
                    wanted.map_or_else(|| is_unarmed(of), |wanted| of == Some(wanted))
                }
            }
        })
        .map(|t| i64::from(t.ships))
        .sum()
}

/// How many ships of one side died in a battle.
pub fn dead(game: &Game, battle: &BattleRecord, ours: bool) -> i64 {
    battle
        .actions
        .iter()
        .flat_map(|a| a.kills.iter())
        .filter(|k| k.ships_killed > 0)
        .filter(|k| {
            let token = battle.tokens.get(usize::from(k.token));
            token.is_some_and(|t| is_ours(game, t) == ours)
        })
        .map(|k| i64::from(k.ships_killed))
        .sum()
}

/// Where a battle was: at a planet, or a place in space.
pub fn place(battle: &BattleRecord) -> (Option<i16>, Point) {
    let planet = i16::try_from(battle.planet).ok().filter(|id| *id >= 0);
    let (x, y) = battle.position;
    (planet, Point::new(x, y))
}

fn location(game: &Game, battle: &BattleRecord, art: &Art) -> String {
    match place(battle) {
        (Some(id), _) => game.planet_name(id).to_string(),
        (None, _) => space(battle.position.0, battle.position.1, art),
    }
}

/// The figure a column shows of a battle, for every column but the first two.
fn figure(game: &Game, battle: &BattleRecord, column: usize) -> i64 {
    let of = |class| units(game, battle, Units::of(Some(class)));
    match column {
        2 => i64::from(battle.players),
        3 => units(game, battle, Units::ALL),
        4 => units(game, battle, Units::OURS),
        5 => units(game, battle, Units::THEIRS),
        6 => units(game, battle, Units::of(None)),
        7 => of(ShipClass::Scout),
        8 => of(ShipClass::Warship),
        9 => of(ShipClass::Bomber),
        10 => of(ShipClass::Utility),
        11 => dead(game, battle, true),
        12 => dead(game, battle, false),
        13 => units(game, battle, Units::OURS) - dead(game, battle, true),
        14 => units(game, battle, Units::THEIRS) - dead(game, battle, false),
        _ => 0,
    }
}

/// Whose starbase was in the battle: 'O' for ours, 'T' for theirs, a space for none.
fn starbase(game: &Game, battle: &BattleRecord) -> char {
    if units(game, battle, Units::starbases(true)) != 0 {
        'O'
    } else if units(game, battle, Units::starbases(false)) != 0 {
        'T'
    } else {
        ' '
    }
}

/// Whether the map's selection is where a battle was.
pub fn is_selected(game: &Game, view: &View, battle: &BattleRecord) -> bool {
    let at = view.position(game, view.selected);
    at.is_some_and(|at| at == place(battle).1)
}

/// What a cell of the report shows.
pub fn cell(game: &Game, art: &Art, view: &View, row: u32, column: usize) -> Cell {
    let Some(battle) = battle(game, row) else {
        return Cell::default();
    };
    match column {
        0 => {
            let ink = if is_selected(game, view, battle) {
                SELECTED
            } else {
                TEXT
            };
            Cell::left(location(game, battle, art), ink)
        }
        1 => Cell::centered(starbase(game, battle).to_string()),
        _ => Cell::count(At::Right(2), figure(game, battle, column), TEXT),
    }
}

/// What a row sorts by in a column.
pub fn key(game: &Game, art: &Art, row: u32, column: usize) -> Key {
    let Some(battle) = battle(game, row) else {
        return Key::None;
    };
    match column {
        0 => Key::Text(location(game, battle, art)),
        1 => {
            let ours = units(game, battle, Units::starbases(true));
            Key::Number(if ours != 0 {
                ours
            } else {
                units(game, battle, Units::starbases(false)) * 2
            })
        }
        _ => Key::Number(figure(game, battle, column)),
    }
}
