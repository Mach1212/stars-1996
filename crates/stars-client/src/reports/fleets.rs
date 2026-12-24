//! The Fleet Summary Report: the player's own fleets.

use stars_core::fleet::{Eta, Fleet, Waypoint};
use stars_core::race::lrt;
use stars_core::stargate::{gate_leg, GateEnd, GateLeg};
use stars_formats::{task, XferAction};

use super::columns::{Align, At, Cell, Key, MINERAL_INK, NOTHING, OVER, POOR, SELECTED, WAITING};
use crate::art::Art;
use crate::game::Game;
use crate::gfx::{Color, Font};
use crate::view::{Command, View};
use crate::win::look::TEXT;

const DELAYED: u16 = 0x48c;
/// The names of the tasks, from "(no task here)" on, and of the transport actions, from
/// "(no action)" on.
const TASKS: u16 = 0x63;
const ACTIONS: u16 = 0x6d;
const TRANSPORT: u16 = 0x64;
const LOAD_OPTIMAL: u16 = 0x77;
const YEARS: u16 = 0x48d;
const NEVER: u16 = 0x321;
const DANGER: u16 = 0x324;
const UNLOAD: u16 = 0x325;
const UNCERTAIN: u16 = 0x326;
/// The three sets of transport orders the game knows by name.
const QUICK_ORDERS: [&str; 3] = ["QuikLoad", "QuikDrop", "WaitLoad"];

/// The words of the fleets listed, in the order of the file.
pub fn rows(game: &Game) -> Vec<u32> {
    game.own_fleets().map(|f| u32::from(f.word())).collect()
}

fn fleet(game: &Game, row: u32) -> Option<&Fleet> {
    game.fleet(u16::try_from(row).ok()?)
}

/// The name of where a fleet is: its planet, or the place in space.
pub fn location(game: &Game, fleet: &Fleet, art: &Art) -> String {
    match fleet.orbiting.and_then(|id| i16::try_from(id).ok()) {
        Some(id) => game.planet_name(id).to_string(),
        None => space(fleet.position.x, fleet.position.y, art),
    }
}

/// `Space (x, y)`.
pub fn space(x: i16, y: i16, art: &Art) -> String {
    const SPACE: u16 = 0x352;
    art.string(SPACE)
        .replacen("%d", &x.to_string(), 1)
        .replacen("%d", &y.to_string(), 1)
}

fn transport_waits(waypoint: &Waypoint) -> bool {
    waypoint.transport.as_ref().is_some_and(|t| {
        t.items
            .iter()
            .any(|item| item.action == XferAction::WaitPercent)
    })
}

/// Whether the fleet's first waypoint keeps it where it is, so that it has no destination.
pub fn stays(fleet: &Fleet) -> bool {
    let Some(first) = fleet.waypoints.first() else {
        return true;
    };
    if fleet.waypoints.len() <= 1 {
        return true;
    }
    if first.flags & stars_formats::waypoint_flags::VALID_TASK == 0 {
        return false;
    }
    match first.task {
        task::TRANSPORT => transport_waits(first),
        task::COLONIZE => first.target_class == stars_core::fleet::grobj::PLANET,
        task::MERGE | task::SCRAP | task::LAY_MINES => true,
        _ => false,
    }
}

/// Where the fleet is bound, and whether it is held up first.
pub fn destination(game: &Game, fleet: &Fleet, art: &Art) -> (String, bool) {
    let Some(first) = fleet.waypoints.first() else {
        return (NOTHING.to_string(), false);
    };
    if fleet.waypoints.len() <= 1 {
        return (NOTHING.to_string(), false);
    }
    if first.flags & stars_formats::waypoint_flags::VALID_TASK != 0 {
        let delayed = match first.task {
            task::TRANSPORT => transport_waits(first),
            task::LAY_MINES => true,
            task::COLONIZE if first.target_class == stars_core::fleet::grobj::PLANET => {
                return (NOTHING.to_string(), false)
            }
            task::MERGE | task::SCRAP => return (NOTHING.to_string(), false),
            _ => false,
        };
        if delayed {
            return (art.string(DELAYED).to_string(), true);
        }
    }
    let next = &fleet.waypoints[1];
    (place_name(game, next, art), false)
}

fn place_name(game: &Game, waypoint: &Waypoint, art: &Art) -> String {
    use crate::view::Object;
    use stars_core::fleet::grobj;
    let object = match (waypoint.target, waypoint.target_class) {
        (Some(id), grobj::PLANET) => Object::Planet(i16::try_from(id).unwrap_or(-1)),
        (Some(id), grobj::FLEET) => Object::Fleet(id),
        (Some(id), grobj::THING) => Object::Thing(id),
        _ => Object::Space(waypoint.position),
    };
    game.place_name(object, art)
}

/// What a leg through the gates comes to, from what the player knows of its ends.
fn gate(game: &Game, fleet: &Fleet, from: &Waypoint, to: &Waypoint) -> GateLeg {
    let end = |waypoint: &Waypoint| {
        let planet = game
            .planets()
            .find(|p| p.position == Some(waypoint.position))?;
        let current = game.seen.get(&planet.id) == Some(&game.state.turn.unsigned_abs());
        Some((planet, current))
    };
    let (src, dst) = (end(from), end(to));
    let owner = usize::try_from(fleet.owner).unwrap_or(0);
    let traveler = game
        .state
        .players
        .get(owner)
        .is_some_and(|p| p.race.prt() == Some(stars_core::race::Prt::It));
    let end = |planet, current| GateEnd { planet, current };
    gate_leg(
        fleet,
        game.designs(),
        traveler,
        src.map(|(p, c)| end(p, c)),
        dst.map(|(p, c)| end(p, c)),
    )
}

/// When the fleet reaches its next waypoint, as the report writes it, and in what ink.
pub fn eta(game: &Game, fleet: &Fleet, art: &Art) -> (String, Color) {
    if stays(fleet) {
        return (NOTHING.to_string(), TEXT);
    }
    let (text, ink) = match fleet.eta(1, |from, to| gate(game, fleet, from, to)) {
        Eta::Years(years) => (
            art.string(YEARS).replacen("%d", &years.to_string(), 1),
            TEXT,
        ),
        Eta::Never => (art.string(NEVER).to_string(), OVER),
        Eta::Danger => (art.string(DANGER).to_string(), POOR),
        Eta::Unload => (art.string(UNLOAD).to_string(), POOR),
        Eta::Uncertain => (art.string(UNCERTAIN).to_string(), POOR),
    };
    let ink = if fuel_short(game, fleet) { OVER } else { ink };
    (text, ink)
}

/// The fuel the next leg burns, as the pane estimates it.
fn fuel_needed(game: &Game, fleet: &Fleet) -> i32 {
    let (Some(from), Some(to)) = (fleet.waypoints.first(), fleet.waypoints.get(1)) else {
        return 0;
    };
    let far = stars_core::movement::distance(from.position, to.position);
    #[allow(clippy::cast_possible_truncation)]
    let far = (far + 0.9999) as i32;
    let efficient = game.player().race.has_lrt(lrt::IFE);
    fleet.fuel_use(game.designs(), to.warp, far, efficient)
}

fn fuel_short(game: &Game, fleet: &Fleet) -> bool {
    fleet.waypoints.len() > 1 && fuel_needed(game, fleet) > fleet.cargo.fuel
}

/// The task the fleet is on, and the cargo kind it is about when a transport action names one.
pub fn task_name(fleet: &Fleet, art: &Art) -> (String, Option<usize>) {
    let valid = |w: &Waypoint| w.flags & stars_formats::waypoint_flags::VALID_TASK != 0;
    let Some(first) = fleet.waypoints.first() else {
        return (NOTHING.to_string(), None);
    };
    let shown_here = valid(first)
        && match first.task {
            task::TRANSPORT => transport_waits(first),
            task::COLONIZE | task::MERGE | task::SCRAP | task::LAY_MINES | task::ROUTE => true,
            _ => false,
        };
    let order = match (shown_here, fleet.waypoints.get(1)) {
        (false, Some(next)) => next,
        _ => first,
    };
    if !valid(order) {
        return (NOTHING.to_string(), None);
    }
    let name = art.string(TASKS + u16::from(order.task));
    match order.task {
        task::TRANSPORT => transport_name(order, art),
        task::LAY_MINES => {
            let years = order.task_data.first().copied().unwrap_or(0);
            if years < 5 {
                (format!("{name}  {}y", years + 1), None)
            } else {
                (name.to_string(), None)
            }
        }
        task::PATROL => {
            let reach = order.task_data.first().copied().unwrap_or(0);
            if reach < 11 {
                (format!("{name}  {}ly", (i32::from(reach) + 1) * 50), None)
            } else {
                (name.to_string(), None)
            }
        }
        _ => (name.to_string(), None),
    }
}

fn transport_name(order: &Waypoint, art: &Art) -> (String, Option<usize>) {
    let Some(transport) = &order.transport else {
        return (art.string(TRANSPORT).to_string(), None);
    };
    let actions: Vec<XferAction> = transport.items.iter().map(|i| i.action).collect();
    let quick = actions[4] == XferAction::LoadDunnage
        && (actions[3] == XferAction::None
            || (actions[3] == XferAction::UnloadAll && actions[0] == XferAction::UnloadAll));
    if quick && actions[..3].iter().all(|a| *a == actions[0]) {
        let known = match actions[0] {
            XferAction::LoadAll => Some(0),
            XferAction::UnloadAll => Some(1),
            XferAction::WaitPercent => Some(2),
            _ => None,
        };
        if let Some(known) = known {
            return (QUICK_ORDERS[known].to_string(), None);
        }
    }
    let code = |action: XferAction| XferAction::ALL.iter().position(|a| *a == action);
    let last = (0..5)
        .filter_map(|i| Some((i, code(actions[i])?)))
        .max_by_key(|(i, code)| (*code, *i));
    let Some((kind, code)) = last.filter(|(_, code)| *code > 0) else {
        return (art.string(TRANSPORT).to_string(), None);
    };
    let name = art.string(ACTIONS + u16::try_from(code).unwrap_or(0));
    let quantity = transport.items[kind].quantity;
    let text = match actions[kind] {
        XferAction::LoadDunnage if kind == 4 => art.string(LOAD_OPTIMAL).to_string(),
        XferAction::LoadDunnage | XferAction::LoadAll | XferAction::UnloadAll => name.to_string(),
        XferAction::FillPercent | XferAction::WaitPercent => {
            format!("{} {quantity}%", name.trim_end_matches("..."))
        }
        XferAction::UnloadExact | XferAction::SetAmount | XferAction::SetWaypoint => {
            let unit = if kind == 4 { "mg" } else { "kT" };
            format!("{} {quantity}{unit}", name.trim_end_matches("..."))
        }
        _ => return (NOTHING.to_string(), None),
    };
    (text, Some(kind))
}

/// The design most of the fleet is, its count, whether there are others, and whether it is damaged.
fn composition(game: &Game, fleet: &Fleet) -> (String, i32, bool, bool) {
    let owner = usize::try_from(fleet.owner).unwrap_or(0);
    let (main, kinds) = game.main_design(fleet);
    let Some(main) = main else {
        return (String::new(), 0, false, false);
    };
    let stack = fleet.stacks.iter().find(|s| s.design == main);
    let count = stack.map_or(0, |s| s.count);
    let damaged = stack.is_some_and(|s| s.damage_pct != 0 || s.damaged_pct != 0);
    let name = game.design_name(owner, main).unwrap_or("").to_string();
    (name, count, kinds > 1, damaged)
}

/// The Composition cell, which the report of others' fleets shares.
pub fn composition_cell(game: &Game, fleet: &Fleet, ink_damage: bool) -> Cell {
    let (name, count, more, damaged) = composition(game, fleet);
    let digit = Font::Arial8Bold.width("8");
    let plus = Font::Arial8Bold.width("+");
    let ink = if damaged && ink_damage { OVER } else { TEXT };
    let mut cell = Cell::left(name, ink);
    cell.texts[0].cut = 6 * digit;
    cell = cell.and(At::Right(plus), Align::Right, count.to_string(), ink);
    if more {
        cell = cell.and(At::Right(plus), Align::Left, "+", ink);
    }
    cell
}

/// What a cell of the report shows.
pub fn cell(game: &Game, art: &Art, view: &View, row: u32, column: usize) -> Cell {
    let Some(fleet) = fleet(game, row) else {
        return Cell::default();
    };
    let digit = Font::Arial8Bold.width("8");
    match column {
        0 => {
            let selected = view.command == Command::Fleet(fleet.word());
            let ink = if selected { SELECTED } else { TEXT };
            Cell::left(game.fleet_name(fleet.word(), art), ink)
        }
        1 => Cell::right_by(2, (fleet.id + 1).to_string(), TEXT),
        2 => Cell::left(location(game, fleet, art), TEXT),
        3 => {
            let (name, delayed) = destination(game, fleet, art);
            Cell::left(name, if delayed { WAITING } else { TEXT })
        }
        4 => {
            let (text, ink) = eta(game, fleet, art);
            Cell::right(text, ink)
        }
        5 => {
            let (name, kind) = task_name(fleet, art);
            Cell::left(name, kind.map_or(TEXT, |k| MINERAL_INK[k]))
        }
        6 => {
            let short = fuel_short(game, fleet);
            let ink = if short { MINERAL_INK[0] } else { TEXT };
            Cell::count(At::Left(digit * 4), i64::from(fleet.cargo.fuel), ink)
        }
        7 => {
            let held = [
                (i64::from(fleet.cargo.minerals[0]), MINERAL_INK[0]),
                (i64::from(fleet.cargo.minerals[1]), MINERAL_INK[1]),
                (i64::from(fleet.cargo.minerals[2]), MINERAL_INK[2]),
                (i64::from(fleet.cargo.colonists), MINERAL_INK[3]),
            ];
            Cell::counts(digit * 4, digit * 5, &held)
        }
        8 => composition_cell(game, fleet, true),
        9 => {
            let cloak = fleet.cloak_pct(game.designs(), &game.player().race);
            let text = if cloak == 0 {
                NOTHING.to_string()
            } else {
                format!("{cloak}%")
            };
            Cell::right_by(5, text, TEXT)
        }
        10 => {
            let plan = game
                .player()
                .battle_plans
                .get(usize::from(fleet.battle_plan));
            Cell::left(plan.map_or("", |p| p.name.as_str()), TEXT)
        }
        11 => Cell::count(At::Right(2), i64::from(fleet.mass(game.designs())), TEXT),
        _ => Cell::default(),
    }
}

/// The sum over the cargo a sort by `mineral` looks at: one kind, or all four.
fn over_cargo(fleet: &Fleet, mineral: usize) -> i64 {
    let held = [
        fleet.cargo.minerals[0],
        fleet.cargo.minerals[1],
        fleet.cargo.minerals[2],
        fleet.cargo.colonists,
    ];
    if mineral >= 4 {
        held.iter().map(|h| i64::from(*h)).sum()
    } else {
        i64::from(held[mineral])
    }
}

/// What a row sorts by in a column.
pub fn key(game: &Game, art: &Art, row: u32, column: usize, mineral: usize) -> Key {
    let Some(fleet) = fleet(game, row) else {
        return Key::None;
    };
    match column {
        0 => Key::Text(game.fleet_name(fleet.word(), art)),
        1 => Key::Number(i64::from(fleet.id)),
        2 => Key::Text(location(game, fleet, art)),
        3 => Key::Text(destination(game, fleet, art).0),
        4 => Key::Number(eta_years(game, fleet, art)),
        5 => {
            let (name, kind) = task_name(fleet, art);
            Key::Text(format!("{name}\u{0}{}", kind.map_or(-1, |k| k as i64)))
        }
        6 => Key::Number(i64::from(fleet.cargo.fuel)),
        7 => Key::Number(over_cargo(fleet, mineral)),
        8 => {
            let (name, count, more, _) = composition(game, fleet);
            Key::Text(format!("{name}\u{0}{count:010}{}", u8::from(more)))
        }
        9 => Key::Number(i64::from(
            fleet.cloak_pct(game.designs(), &game.player().race),
        )),
        10 => Key::Number(i64::from(fleet.battle_plan)),
        11 => Key::Number(i64::from(fleet.mass(game.designs()))),
        _ => Key::None,
    }
}

/// The years of the ETA as the sort reads them: none for a fleet that stays, and a great many for
/// one that never arrives.
fn eta_years(game: &Game, fleet: &Fleet, art: &Art) -> i64 {
    if stays(fleet) {
        return 0;
    }
    let (text, _) = eta(game, fleet, art);
    let digits: String = text.chars().take_while(char::is_ascii_digit).collect();
    match digits.parse::<i64>() {
        Ok(years) if years > 0 => years,
        _ => 32000,
    }
}
