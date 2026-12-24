//! What the designer's lists hold in each of its views.

use stars_core::components::{hull, slot};
use stars_core::design::{ShipDesign, MAX_SHIP_DESIGNS, MAX_STARBASE_DESIGNS};
use stars_core::parts::{availability, filtered, Builder, Part, SHIP_FILTERS, STARBASE_FILTERS};
use stars_core::startup::FIRST_STARBASE_SLOT;

use crate::game::Game;
use crate::hull::{bare_design, known_design, Whose};
use crate::world::World;

/// The names of the component categories the dropdown offers, in the order of
/// [`SHIP_FILTERS`] and [`STARBASE_FILTERS`].
const SHIP_CATEGORIES: [u16; 13] = [
    0x42e, 0x42f, 0x430, 0x431, 0x432, 0x433, 0x434, 0x435, 0x436, 0x439, 0x43a, 0x43e, 0x43f,
];
const STARBASE_CATEGORIES: [u16; 8] = [0x42e, 0x42f, 0x430, 0x432, 0x437, 0x43a, 0x43e, 0x43f];

/// The design slots of one kind, ships' or starbases'.
#[must_use]
pub fn slots(starbase: bool) -> std::ops::Range<usize> {
    let first = usize::from(FIRST_STARBASE_SLOT);
    if starbase {
        first..first + MAX_STARBASE_DESIGNS
    } else {
        0..MAX_SHIP_DESIGNS
    }
}

/// The player's own designs of one kind, by slot.
#[must_use]
pub fn own_designs(game: &Game, starbase: bool) -> Vec<usize> {
    let designs = game.designs();
    slots(starbase)
        .filter(|slot| designs.get(*slot).is_some_and(|d| d.hull_id >= 0))
        .collect()
}

/// The first free design slot of one kind, if any.
#[must_use]
pub fn free_slot(game: &Game, starbase: bool) -> Option<usize> {
    let designs = game.designs();
    slots(starbase).find(|slot| !designs.get(*slot).is_some_and(|d| d.hull_id >= 0))
}

/// The hulls of one kind the player can build, by id.
#[must_use]
pub fn hulls(game: &Game, starbase: bool) -> Vec<i16> {
    let who = Builder::player(game.player());
    let (category, count, first) = if starbase {
        (slot::SB_HULL, 5, 32)
    } else {
        (slot::HULL, 32, 0)
    };
    (0..count)
        .filter(|item| availability(&who, category, *item).is_available())
        .filter_map(|item| i16::try_from(item).ok().map(|item| item + first))
        .collect()
}

/// The designs of one kind the other players were seen to have: whose, and in which slot.
#[must_use]
pub fn enemy_designs(game: &Game, starbase: bool) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    for owner in 0..game.state.players.len() {
        if owner == game.me {
            continue;
        }
        for slot in slots(starbase) {
            if known_design(game, owner, slot).is_some() {
                out.push((owner, slot));
            }
        }
    }
    out
}

/// What the dropdown lists in a view.
pub enum Listed {
    Designs(Vec<usize>),
    Hulls(Vec<i16>),
    Enemy(Vec<(usize, usize)>),
    Categories,
}

impl Listed {
    /// The names, as the dropdown shows them.
    #[must_use]
    pub fn names(&self, world: &World, game: &Game, starbase: bool) -> Vec<String> {
        match self {
            Self::Designs(slots) => slots
                .iter()
                .filter_map(|slot| Some(game.designs().get(*slot)?.name.clone()))
                .collect(),
            Self::Hulls(ids) => ids
                .iter()
                .filter_map(|id| Some(hull(*id)?.name.to_string()))
                .collect(),
            Self::Enemy(designs) => designs
                .iter()
                .filter_map(|(owner, slot)| {
                    let (design, _) = known_design(game, *owner, *slot)?;
                    Some(format!("{} {}", game.race_name(*owner, false), design.name))
                })
                .collect(),
            Self::Categories => categories(starbase)
                .iter()
                .map(|id| world.text(*id).to_string())
                .collect(),
        }
    }

    /// The design the n-th entry stands for, with whose numbers it is shown.
    #[must_use]
    pub fn design(&self, game: &Game, n: usize) -> Option<(ShipDesign, Whose)> {
        match self {
            Self::Designs(slots) => known_design(game, game.me, *slots.get(n)?),
            Self::Hulls(ids) => Some((bare_design(hull(*ids.get(n)?)?), Whose::Hull)),
            Self::Enemy(designs) => {
                let (owner, slot) = *designs.get(n)?;
                known_design(game, owner, slot)
            }
            Self::Categories => None,
        }
    }
}

/// The names of the component categories, as the dropdown offers them.
#[must_use]
pub fn categories(starbase: bool) -> &'static [u16] {
    if starbase {
        &STARBASE_CATEGORIES
    } else {
        &SHIP_CATEGORIES
    }
}

/// The parts the list shows for the n-th category, or for all of them.
#[must_use]
pub fn parts(game: &Game, starbase: bool, category: Option<usize>) -> Vec<Part> {
    let filters: &[(u16, &str)] = if starbase {
        &STARBASE_FILTERS
    } else {
        &SHIP_FILTERS
    };
    let mask = filters
        .get(category.unwrap_or(0))
        .map_or(0, |(mask, _)| *mask);
    let who = Builder::player(game.player()).designing_starbase(starbase);
    filtered(&who, mask)
}
