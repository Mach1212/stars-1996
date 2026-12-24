//! The orders the tiles give, as the records the host reads.

use std::cmp::Ordering;

use stars_core::fleet::{grobj, Fleet, Waypoint};
use stars_core::Planet;
use stars_formats::waypoint_flags::{NO_AUTO_TRACK, VALID_TASK};
use stars_formats::{
    CargoTransfer, FleetName, FleetOrderDelete, FleetPlan, FleetRepeatOrders, FleetSplit,
    LogRecord, PlanetRoutingOrder, ProductionQueueRecord, WaypointOrder,
};

use crate::game::Game;

/// The kinds of cargo in a transfer, as bits: fuel is the fifth.
const FUEL: u16 = 1 << 4;
/// The most fleets a player can have, which is one more than the highest number of one.
const MOST_FLEETS: u16 = 512;

fn waypoint_order(fleet: &Fleet, index: usize, waypoint: &Waypoint) -> WaypointOrder {
    WaypointOrder {
        fleet_id: fleet.word(),
        waypoint_index: u16::try_from(index).unwrap_or(0),
        x: waypoint.position.x,
        y: waypoint.position.y,
        target_id: waypoint.target.map_or(-1, |target| target.cast_signed()),
        task: waypoint.task,
        warp: waypoint.warp,
        grobj: waypoint.target_class,
        valid_task: waypoint.flags & VALID_TASK != 0,
        flags_high: u8::from(waypoint.flags & NO_AUTO_TRACK != 0) | (waypoint.flags >> 5 & 0b110),
        task_data: waypoint.task_data.clone(),
    }
}

/// Changes one waypoint of a fleet. Nothing is ordered when the change leaves it as it was.
pub fn change_waypoint(
    game: &mut Game,
    word: u16,
    index: usize,
    change: impl FnOnce(&mut Waypoint),
) -> bool {
    let Some(fleet) = game.fleet(word) else {
        return false;
    };
    let Some(before) = fleet.waypoints.get(index) else {
        return false;
    };
    let mut after = before.clone();
    change(&mut after);
    if after == *before {
        return false;
    }
    let order = waypoint_order(fleet, index, &after);
    game.give(LogRecord::waypoint(&order, false))
}

/// Gives the one order that turns a fleet's stops into `after`, as the original finds it when a
/// fleet is written back: at the first stop that differs one or two are taken out, one is put in,
/// or that one is changed.
pub fn set_waypoints(game: &mut Game, word: u16, after: &[Waypoint]) -> bool {
    let Some(fleet) = game.fleet(word) else {
        return false;
    };
    let before = &fleet.waypoints;
    let same = before.iter().zip(after).take_while(|(a, b)| a == b);
    let at = same.count();
    let record = match (after.len().cmp(&before.len()), after.get(at)) {
        (Ordering::Less, _) => LogRecord::delete_waypoint(FleetOrderDelete {
            fleet_id: word,
            order_index: u16::try_from(at).unwrap_or(0),
            delete_extra: before.len() - after.len() == 2,
        }),
        (longer, Some(stop)) => {
            let order = waypoint_order(fleet, at, stop);
            LogRecord::waypoint(&order, longer == Ordering::Greater)
        }
        (_, None) => return false,
    };
    game.give(record)
}

/// Takes a stop out of a fleet's orders, and the next one with it when the fleet would then fly
/// to the same place twice in a row.
pub fn delete_waypoint(game: &mut Game, word: u16, index: usize) -> bool {
    let Some(fleet) = game.fleet(word) else {
        return false;
    };
    if index == 0 || index >= fleet.waypoints.len() {
        return false;
    }
    let mut stops = fleet.waypoints.clone();
    stops.remove(index);
    let before = stops[index - 1].position;
    if stops.get(index).is_some_and(|next| next.position == before) {
        stops.remove(index);
    }
    set_waypoints(game, word, &stops)
}

pub fn repeat_orders(game: &mut Game, word: u16, repeat: bool) -> bool {
    game.give(LogRecord::repeat_orders(FleetRepeatOrders {
        fleet_id: word,
        repeat,
    }))
}

pub fn battle_plan(game: &mut Game, word: u16, plan: u8) -> bool {
    game.give(LogRecord::fleet_plan(FleetPlan {
        fleet_id: word,
        plan,
    }))
}

pub fn rename(game: &mut Game, word: u16, name: &str) -> bool {
    game.give(LogRecord::fleet_name(&FleetName {
        id: word,
        grobj: u16::from(grobj::FLEET),
        name: name.to_string(),
    }))
}

/// Changes where a planet sends its ships and its packets, and how fast it throws those.
pub fn route(game: &mut Game, id: i16, change: impl FnOnce(&mut Planet)) -> bool {
    let Some(before) = game.planet(id) else {
        return false;
    };
    let mut planet = before.clone();
    change(&mut planet);
    let unchanged = (planet.route_dest, planet.fling_dest, planet.fling_warp)
        == (before.route_dest, before.fling_dest, before.fling_warp);
    if unchanged {
        return false;
    }
    // A target is kept one over, zero being none.
    let target = |to: Option<i16>| to.and_then(|to| u16::try_from(to + 1).ok()).unwrap_or(0);
    game.give(LogRecord::planet_routing(PlanetRoutingOrder {
        planet_id: u16::try_from(id).unwrap_or(0),
        no_research: planet.no_research,
        fling_target: target(planet.fling_dest),
        fling_warp: planet.fling_warp,
        route_target: target(planet.route_dest),
        reserved: 0,
    }))
}

pub fn clear_queue(game: &mut Game, id: i16) -> bool {
    game.give(LogRecord::production_queue(&ProductionQueueRecord {
        planet_id: u16::try_from(id).ok(),
        items: Vec::new(),
    }))
}

/// Moves fuel from one of the player's fleets to another.
pub fn move_fuel(game: &mut Game, to: u16, from: u16, amount: i32) -> bool {
    if amount == 0 {
        return false;
    }
    game.give(LogRecord::cargo(&CargoTransfer {
        id1: to,
        id2: from,
        grobj1: grobj::FLEET,
        grobj2: grobj::FLEET,
        items_mask: FUEL,
        quantities: vec![amount],
        quantity_bytes: Vec::new(),
    }))
}

/// The lowest number none of the player's fleets has.
fn free_fleet(game: &Game) -> Option<u16> {
    let taken: Vec<u16> = game.own_fleets().map(|fleet| fleet.id).collect();
    (0..MOST_FLEETS).find(|number| !taken.contains(number))
}

/// Makes a fleet of every ship of a fleet but the first.
pub fn split_all(game: &mut Game, word: u16) -> bool {
    let Some(fleet) = game.fleet(word) else {
        return false;
    };
    let stacks = fleet.stacks.clone();
    let mut first = true;
    let mut split = false;
    for stack in stacks {
        for _ in 0..stack.count {
            if std::mem::take(&mut first) {
                continue;
            }
            let Some(number) = free_fleet(game) else {
                return split;
            };
            let new = word & !0x1ff | number;
            game.give(LogRecord::split_fleet(FleetSplit { fleet_id: word }));
            split |= game.give(LogRecord::ships(&CargoTransfer {
                id1: word,
                id2: new,
                grobj1: grobj::FLEET,
                grobj2: grobj::FLEET,
                items_mask: 1 << stack.design,
                quantities: vec![-1],
                quantity_bytes: Vec::new(),
            }));
        }
    }
    split
}
