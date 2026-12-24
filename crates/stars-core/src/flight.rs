//! A year's travel: `MoveFleets` (`10b0:3230`; `22:1f18` in 2.60i).
//!
//! Every fleet with somewhere to go flies the square of its warp towards its
//! next waypoint, in the order of the fleets, and pays for it in fuel. Those
//! whose next waypoint is another **fleet** wait for everybody else and then
//! take turns to go after it, a step at a time. At the end the waypoints that
//! were reached are taken off (`KillUsedWaypoints`).
//!
//! A fleet that is destroyed on the way stays in the list without ships until
//! the year is over, so that its number is not given to a new one and those
//! that chase it still find it.

use std::collections::BTreeSet;

use crate::design::ShipDesign;
use crate::fleet::{grobj, Fleet};
use crate::message::{fleet_object, id, Message};
use crate::movement::{advance, distance, Point};
use crate::planet::Planet;
use crate::rng::Rng;
use crate::turn::{names_thing, TurnReport, ITH_WORMHOLE};
use crate::GameState;

/// The five engines rated for warp 10 (`MoveFleets`, `10b0:3fd1`): the
/// Interspace-10, Enigma Pulsar, Trans-Star 10, Trans-Galactic Mizer
/// Scoop and Galaxy Scoop, by index in [`crate::components::ENGINES`].
const SAFE_AT_WARP_TEN: [u8; 5] = [7, 8, 9, 0xe, 0xf];
/// The Radiating Hydro-Ram Scoop's index in [`crate::components::ENGINES`]
/// (`EstFuelUse` sets `gd.fRadiatingEngine` for engine id 10).
const RADIATING_ENGINE: u8 = 10;

/// How often the fleets that chase others take their turns, once everybody
/// else has moved.
const CHASE_PASSES: usize = 10;

/// What the rest of the year wants to know about the fleets, by owner and
/// number.
#[derive(Debug, Default)]
pub(crate) struct Travels {
    /// Those that were not where they are all year (`fHereAllTurn` cleared),
    /// which cannot lay mines or mine.
    pub moved: BTreeSet<(i16, u16)>,
    /// Those that hit a mine or went through a stargate, and mend nothing this
    /// year (`fNoHeal`).
    pub no_heal: BTreeSet<(i16, u16)>,
}

/// How far a fleet has got with its year.
#[derive(Debug, Clone, Copy, Default)]
struct Progress {
    /// Whether it has finished (`fDone`).
    done: bool,
    /// Light years it can still go after another fleet (`dMoveLeft`), and
    /// those it has gone (`dMoveUsed`).
    left: i32,
    used: i32,
    /// The fuel that cost it (`lFuelUsed`).
    burned: i32,
}

/// Move every fleet a year. `following` names the fleets that only go where
/// another one goes.
pub(crate) fn move_fleets(
    state: &mut GameState,
    following: &BTreeSet<(i16, u16)>,
    report: &mut TurnReport,
    rng: &mut Rng,
) -> Travels {
    let mut travels = Travels::default();
    let mut progress = vec![Progress::default(); state.fleets.len()];
    for pass in 0..=CHASE_PASSES {
        for index in 0..state.fleets.len() {
            if state.fleets[index].is_empty() || (pass > 0 && progress[index].done) {
                continue;
            }
            progress[index].done = true;
            fly(
                state,
                (index, pass),
                &mut progress,
                &mut travels,
                report,
                rng,
            );
        }
        if progress.iter().all(|p| p.done) {
            break;
        }
    }
    kill_used_waypoints(state, following);
    travels
}

/// One fleet's turn to move. One that has to go on after another fleet has its
/// `done` taken back.
fn fly(
    state: &mut GameState,
    (index, pass): (usize, usize),
    progress: &mut [Progress],
    travels: &mut Travels,
    report: &mut TurnReport,
    rng: &mut Rng,
) {
    let fleet = &state.fleets[index];
    let (key, from) = ((fleet.owner, fleet.id), fleet.position);
    let Ok(player) = usize::try_from(fleet.owner) else {
        return;
    };
    let [here, leg, ..] = &fleet.waypoints[..] else {
        return;
    };
    // It stays to finish loading, or to lay mines.
    use stars_formats::task::{LAY_MINES, TRANSPORT};
    if here.task == TRANSPORT || here.task == LAY_MINES || leg.warp == 0 {
        return;
    }
    let (warp, class, target) = (leg.warp, leg.target_class, leg.target);
    let tell = |state: &mut GameState, id: u16, more: &[i16]| {
        state.messages.push(Message {
            player,
            id,
            object: fleet_object(key.1),
            params: [&[key.1 as i16], more].concat(),
        });
    };
    let race = &state.players[player].race;
    let cheap_engines = race.has_lrt(crate::race::lrt::CHEAP_ENGINES);
    let ife = race.has_lrt(crate::race::lrt::IFE);
    if pass == 0
        && warp > 6
        && warp != crate::stargate::WARP
        && cheap_engines
        && rng.random(10) == 0
    {
        tell(state, id::BALKY_ENGINES, &[]);
        return;
    }

    let designs = state.designs[player].clone();
    let mut enough_fuel = false;
    if warp >= crate::stargate::WARP {
        let Some(span) = stargate_leg(state, index, travels, rng) else {
            return;
        };
        report.moved.push((key.1, span));
        state.fleets[index].orbiting = target.filter(|_| class == grobj::PLANET);
    } else {
        let quarry = target
            .filter(|_| class == grobj::FLEET)
            .and_then(|word| state.fleets.iter().position(|f| f.word() == word));
        if let (Some(quarry), true) = (quarry, pass > 0) {
            if !state.no_auto_track.contains(&(key.0, key.1, 1)) {
                state.fleets[index].waypoints[1].position = state.fleets[quarry].position;
            }
        }
        let fleet = &state.fleets[index];
        let to = fleet.waypoints[1].position;
        let whole_leg = (distance(fleet.waypoints[0].position, to) + 0.9999) as i32;
        let year = i32::from(warp) * i32::from(warp);
        let mut range = fleet.fuel_range(&designs, warp, ife);
        enough_fuel = fleet.fuel_use(&designs, warp, whole_leg, ife) <= fleet.cargo.fuel;
        if enough_fuel {
            range = range.max(year);
        }
        let mut travel = year;
        if pass == 0 {
            strain(state, index, rng);
            if state.fleets[index].is_empty() {
                return;
            }
            if quarry.is_some() {
                progress[index] = Progress {
                    left: year,
                    ..Progress::default()
                };
                return;
            }
        } else {
            let Progress { left, used, .. } = progress[index];
            travel = if quarry.is_none_or(|q| progress[q].done) {
                left
            } else {
                // Both are on the move: they close on each other in steps.
                left.min((left + used + 4) / 5)
            };
            range = (range - used).max(0);
        }

        let d = distance(from, to);
        travel = travel.min((d + 0.9999) as i32);
        let fleet = &mut state.fleets[index];
        let burned = if travel > range {
            fleet.cargo.fuel = 0;
            travel = range;
            1
        } else {
            // A chase is paid for as one flight, however many steps it took.
            let chase = &mut progress[index];
            fleet.cargo.fuel += chase.burned;
            chase.burned = fleet.fuel_use(&designs, warp, travel + chase.used, ife);
            fleet.cargo.fuel = (fleet.cargo.fuel - chase.burned).max(0);
            chase.burned
        };
        let short = d - 0.99999 >= f64::from(travel) || range == 0;
        let dry = fleet.cargo.fuel == 0 && burned > 0 && short && !enough_fuel;
        if dry {
            // It creeps on at the fastest warp that costs nothing, if any does.
            let costs = |warp: &u8| fleet.fuel_use(&designs, *warp, whole_leg, ife) != 0;
            let costly = (1..10).find(costs).unwrap_or(10);
            if costly > 1 {
                fleet.waypoints[1].warp = costly - 1;
                tell(state, id::OUT_OF_FUEL_SLOWED, &[i16::from(costly - 1)]);
            } else {
                tell(state, id::OUT_OF_FUEL, &[0]);
            }
        }
        if range == 0 {
            return;
        }
        travels.moved.insert(key);

        let almost = (d - 0.99999) as i32;
        if let Some((hit, at)) = cross_minefields(state, index, to, travel.min(almost), rng) {
            report.mine_hits.push((key.1, hit));
            travels.no_heal.insert(key);
            progress[index].left = 0;
            if state.fleets[index].is_empty() {
                return;
            }
            if at < almost {
                travel = at;
            }
        } else if !dry {
            ramscoop_gain(state, index, &designs, warp, travel.min(almost));
        }

        report.moved.push((key.1, travel));
        let fleet = &mut state.fleets[index];
        if almost < travel || almost <= 0 {
            fleet.position = to;
            fleet.orbiting = target.filter(|_| class == grobj::PLANET);
            if let (Some(quarry), true) = (quarry, pass > 0) {
                // Caught: it goes no further either.
                progress[quarry].done = true;
            }
        } else {
            fleet.position = advance(from, to, travel);
            fleet.orbiting = None;
            let chase = &mut progress[index];
            if pass > 0 && chase.left > 0 {
                chase.used += travel;
                chase.left -= travel;
                chase.done = chase.left <= 0 || dry;
            }
        }
        if pass <= 1 {
            radiation_deaths(state, index, &designs);
        }
        if let Some((entered, left)) = traverse_wormhole(state, index) {
            report.wormhole_trips.push((key.1, entered, left));
        }
    }

    // A fleet in deep space exactly where a planet is is in orbit of it.
    let at = state.fleets[index].position;
    let planet_here = state
        .planets
        .iter()
        .find(|p| p.position == Some(at))
        .and_then(|p| u16::try_from(p.id).ok());
    let fleet = &mut state.fleets[index];
    fleet.orbiting = fleet.orbiting.or(planet_here);
    let here = &mut fleet.waypoints[0];
    here.position = at;
    here.target = fleet.orbiting;
    here.target_class = if fleet.orbiting.is_some() {
        grobj::PLANET
    } else {
        grobj::POSITION
    };
    if enough_fuel {
        // Rounding does not leave it short of the fuel it had for the leg.
        let leg = &fleet.waypoints[1];
        let rest = (distance(at, leg.position) + 0.9999) as i32;
        let need = fleet.fuel_use(&designs, leg.warp, rest, ife);
        if need > fleet.cargo.fuel {
            fleet.cargo.fuel = need.min(fleet.fuel_capacity(&designs));
        }
    }
}

/// `KillUsedWaypoints` (`1080:189a`; `16:1060` in 2.60i): legs at fleets point
/// to where those are now, and a waypoint that was reached takes the place of
/// the one the fleet set out from. With **Repeat Orders** on it goes to the end
/// of the route as well, unless it is the only one, the last one is at the same
/// place, or it is a patrol that caught something. A fleet that reached the last
/// of its orders says so, unless there is a task there that will.
fn kill_used_waypoints(state: &mut GameState, following: &BTreeSet<(i16, u16)>) {
    use stars_formats::task::{MERGE, PATROL, ROUTE, TRANSPORT};

    for index in 0..state.fleets.len() {
        let fleet = &mut state.fleets[index];
        if fleet.waypoints.len() < 2 {
            continue;
        }
        let key = (fleet.owner, fleet.id);
        let mut tell = |id: u16| {
            state.messages.push(Message {
                player: usize::try_from(key.0).unwrap_or(0),
                id,
                object: fleet_object(key.1),
                params: vec![key.1 as i16],
            });
        };
        if following.contains(&key) {
            fleet.waypoints.remove(1);
            fleet.warp = None;
            tell(id::FOLLOWED_FLEET);
            continue;
        }
        for leg in 1..state.fleets[index].waypoints.len() {
            let waypoint = &state.fleets[index].waypoints[leg];
            if waypoint.target_class != grobj::FLEET {
                continue;
            }
            let quarry = waypoint
                .target
                .and_then(|word| state.fleets.iter().find(|f| f.word() == word))
                .map(|f| f.position);
            let waypoint = &mut state.fleets[index].waypoints[leg];
            match quarry {
                Some(_) if state.no_auto_track.contains(&(key.0, key.1, leg)) => {}
                Some(at) => waypoint.position = at,
                None => (waypoint.target_class, waypoint.target) = (grobj::POSITION, Some(0)),
            }
        }

        let fleet = &mut state.fleets[index];
        if fleet.position != fleet.waypoints[1].position {
            continue;
        }
        let reached = fleet.waypoints.remove(1);
        let caught = reached.task == PATROL && reached.target_class == grobj::FLEET;
        let last = fleet.waypoints.last().filter(|_| fleet.waypoints.len() > 1);
        let circles = last.is_some_and(|w| w.position != reached.position);
        if fleet.repeat_orders && !caught && circles {
            fleet.waypoints.push(reached.clone());
        }
        // The legs beyond have moved up, and so have their marks.
        for leg in 1..=fleet.waypoints.len() {
            state.no_auto_track.remove(&(key.0, key.1, leg));
            if state.no_auto_track.contains(&(key.0, key.1, leg + 1)) {
                state.no_auto_track.insert((key.0, key.1, leg));
            }
        }
        fleet.warp = fleet.waypoints.get(1).map(|w| w.warp);
        let here = &mut fleet.waypoints[0];
        *here = reached;
        if here.target_class == grobj::FLEET && here.task != TRANSPORT && here.task != MERGE {
            (here.target_class, here.target) = match fleet.orbiting {
                Some(planet) => (grobj::PLANET, Some(planet)),
                None => (grobj::POSITION, Some(0)),
            };
        }
        if fleet.waypoints.len() > 1 {
            continue;
        }
        let task = fleet.waypoints[0].task;
        let routed = || {
            let planets = state.planets.iter();
            let mut own = planets.filter(|p| p.owner == Some(key.0) && p.route_dest.is_some());
            own.any(|p| u16::try_from(p.id).ok() == fleet.orbiting)
        };
        let quiet = match task {
            0 | MERGE => false,
            ROUTE => routed(),
            _ => task <= PATROL,
        };
        if !quiet {
            tell(id::ORDERS_COMPLETE);
        }
    }
}

/// What setting off costs a fleet before it has gone anywhere:
///
/// * an **Alternate Reality** fleet carrying more than ten hundred
///   colonists loses `(colonists × 3 + 33) / 100` hundred of them to the
///   acceleration (`0xc1`);
/// * at **warp 10**, every ship whose engine is not one of the five rated
///   for it blows up one time in ten. One lost is `0xdf`, more are `0xe0`,
///   all of them `0xe1`; the dead ships' share of the cargo goes with them.
fn strain(state: &mut GameState, index: usize, rng: &mut Rng) {
    let fleet = &state.fleets[index];
    let warp = fleet.waypoints[1].warp;
    let Ok(owner) = usize::try_from(fleet.owner) else {
        return;
    };
    let fleet_id = fleet.id;
    let alternate = state.players[owner].race.prt() == Some(crate::race::Prt::Ar);
    let designs = state.designs.get(owner).cloned().unwrap_or_default();
    let tell = |state: &mut GameState, id: u16, params: Vec<i16>| {
        state.messages.push(Message {
            player: owner,
            id,
            object: fleet_object(fleet_id),
            params,
        });
    };
    let fleet_param = fleet_id as i16;

    if alternate && state.fleets[index].cargo.colonists > 10 {
        let colonists = i64::from(state.fleets[index].cargo.colonists);
        let die = (colonists * 3 + 33) / 100;
        if die > 0 {
            #[allow(clippy::cast_possible_truncation)]
            let die = die as i32;
            state.fleets[index].cargo.colonists -= die;
            let [lo, hi] = Message::long(die);
            tell(
                state,
                id::WARP_ACCELERATION_KILLED,
                vec![lo, hi, fleet_param],
            );
        }
    }

    if warp == 10 {
        let before = state.fleets[index].stacks.clone();
        let mut lost_total = 0i32;
        for stack in &mut state.fleets[index].stacks {
            if stack.count <= 0 {
                continue;
            }
            let engine = designs
                .get(usize::from(stack.design))
                .and_then(|d| {
                    d.slots
                        .iter()
                        .find(|s| s.is(crate::components::slot::ENGINE))
                })
                .map(|s| s.item);
            if engine.is_some_and(|e| SAFE_AT_WARP_TEN.contains(&e)) {
                continue;
            }
            let mut lost = 0;
            for _ in 0..stack.count {
                if rng.random(10) == 0 {
                    lost += 1;
                }
            }
            stack.count -= lost;
            lost_total += lost;
        }
        if lost_total == 0 {
            return;
        }
        if state.fleets[index].is_empty() {
            tell(state, id::WARP_TEN_LOST_FLEET, vec![fleet_param]);
            return;
        }
        let mut dead = Fleet {
            stacks: before
                .iter()
                .zip(&state.fleets[index].stacks)
                .map(|(was, now)| crate::fleet::ShipStack {
                    design: was.design,
                    count: was.count - now.count,
                    damaged_pct: 0,
                    damage_pct: 0,
                })
                .collect(),
            cargo: crate::fleet::Cargo::default(),
            ..state.fleets[index].clone()
        };
        crate::fleet::balance_cargo(
            [&mut state.fleets[index], &mut dead],
            [&before, &[]],
            &designs,
        );
        if lost_total == 1 {
            tell(state, id::WARP_TEN_LOST_ONE, vec![fleet_param, 0]);
        } else {
            #[allow(clippy::cast_possible_truncation)]
            tell(
                state,
                id::WARP_TEN_LOST_SHIPS,
                vec![lost_total as i16, fleet_param],
            );
        }
    }
}

/// Move one fleet along its current leg.
///
/// A fleet covers `warp^2` light years a year toward its next waypoint,
/// stopping exactly on it if that would overshoot. On arrival the waypoint is
/// consumed, so the following one becomes the next leg.
///
/// Fuel: `MoveFleets` first asks whether the tank covers the **whole of the
/// rest of the leg** (`EstFuelUse` over the remaining distance). If it does,
/// the year's travel is flown and paid for, and the fuel range is not
/// consulted at all — a fleet with exactly enough arrives on its last drop.
/// If it does not, the fleet goes as far as the tank's range allows this
/// year and the tank is **zeroed**, not debited (`10b0:42c3`). Then, when
/// that leaves it dry and short of the waypoint, the original looks for the
/// fastest warp at which the rest of the leg costs nothing — counting up
/// from 1 until one costs fuel, and taking the one before — and writes that
/// onto the leg, so a stranded freighter creeps on at warp 1 rather than
/// sitting still; if even warp 1 costs fuel it stays where it is. Either way
/// the player is told.
///
/// Returns the distance travelled and what the fuel did, or `None` if the
/// fleet had nowhere to go.
/// Put a fleet through the stargates at both ends of its leg — the
/// stargate branch of `MoveFleets` (`10b0:354f`–`3d0d`).
///
/// The fleet must stand at a planet whose starbase has a gate (unless
/// every ship carries a Jump Gate), the leg must end at a planet with one,
/// and both must be the player's own or a friend's. A race that is not
/// Interstellar Traveler cannot take cargo through: minerals and
/// colonists are put down on the planet first — colonists only on a
/// planet of its own, else the jump is refused. The jump itself is
/// [`crate::stargate::jump`]. Returns the leg's length, or `None` when the
/// fleet stays where it is or is lost on the way.
fn stargate_leg(
    state: &mut GameState,
    index: usize,
    travels: &mut Travels,
    rng: &mut Rng,
) -> Option<i32> {
    use crate::relations::{regard, Relation};

    let fleet = &state.fleets[index];
    let Ok(owner) = usize::try_from(fleet.owner) else {
        return None;
    };
    let fleet_id = fleet.id;
    let from = fleet.position;
    let here = fleet.waypoints.first()?;
    let leg = fleet.waypoints.get(1)?.clone();
    let designs = state.designs.get(owner).cloned().unwrap_or_default();
    let player_designs = |state: &GameState, who: Option<i16>| -> Vec<crate::design::ShipDesign> {
        who.and_then(|w| usize::try_from(w).ok())
            .and_then(|w| state.designs.get(w))
            .cloned()
            .unwrap_or_default()
    };
    let find_planet = |state: &GameState, pred: &dyn Fn(&Planet) -> bool| -> Option<Planet> {
        state
            .planets
            .iter()
            .chain(state.known_planets.iter())
            .find(|p| pred(p))
            .cloned()
    };
    let friendly = |state: &GameState, host: i16| -> bool {
        host == fleet.owner
            || usize::try_from(host).is_ok_and(|h| regard(state, h, owner) == Relation::Friend)
    };
    let tell = |state: &mut GameState, id: u16, params: Vec<i16>| {
        state.messages.push(Message {
            player: owner,
            id,
            object: fleet_object(fleet_id),
            params,
        });
    };
    let fleet_param = fleet_id as i16;

    // The gate the fleet leaves from: the planet it stands at.
    let source = if here.target_class == grobj::PLANET {
        here.target
            .and_then(|t| i16::try_from(t).ok())
            .and_then(|pid| find_planet(state, &|p| p.id == pid))
    } else {
        None
    };
    let source_gate = source
        .as_ref()
        .and_then(|p| crate::stargate::gate_of(p, &player_designs(state, p.owner)));
    let source_only_dst = source_gate.is_none();
    if source_gate.is_none() && !crate::stargate::can_jumpgate(fleet, &designs) {
        let place = source
            .as_ref()
            .map_or(vec![from.x, from.y], |p| vec![-1, p.id]);
        tell(
            state,
            id::STARGATE_NONE_HERE,
            [vec![fleet_param], place].concat(),
        );
        return None;
    }
    if let (Some(src), Some(_)) = (&source, source_gate) {
        if let Some(host) = src.owner {
            if !friendly(state, host) {
                tell(
                    state,
                    id::STARGATE_BLOCKED_HERE,
                    vec![fleet_param, src.id, src.id],
                );
                return None;
            }
        }
    }

    // The gate it arrives at: the planet the leg names, or the planet
    // standing where the leg points.
    let destination = if leg.target_class == grobj::PLANET {
        leg.target
            .and_then(|t| i16::try_from(t).ok())
            .and_then(|pid| find_planet(state, &|p| p.id == pid))
    } else {
        find_planet(state, &|p| p.position == Some(leg.position))
    };
    let src_param = source.as_ref().map_or(-1, |p| p.id);
    let Some(dst) = destination else {
        tell(
            state,
            id::STARGATE_NONE_THERE,
            vec![fleet_param, src_param, leg.position.x, leg.position.y],
        );
        return None;
    };
    let Some(dst_gate) = crate::stargate::gate_of(&dst, &player_designs(state, dst.owner)) else {
        tell(
            state,
            id::STARGATE_NONE_THERE,
            vec![fleet_param, src_param, -1, dst.id],
        );
        return None;
    };
    if let Some(host) = dst.owner {
        if !friendly(state, host) {
            tell(
                state,
                id::STARGATE_BLOCKED_THERE,
                vec![fleet_param, src_param, dst.id, dst.id],
            );
            return None;
        }
    }
    let src_gate = source_gate.unwrap_or(dst_gate);

    // Cargo does not go through, except an Interstellar Traveler's.
    let interstellar = state
        .players
        .get(owner)
        .is_some_and(|p| p.race.prt() == Some(crate::race::Prt::It));
    if !source_only_dst && !interstellar {
        let src = source.as_ref()?;
        let cargo = state.fleets[index].cargo;
        if cargo.colonists > 0 && src.owner != Some(fleet.owner) {
            tell(
                state,
                id::STARGATE_COLONISTS_ABOARD,
                vec![fleet_param, src.id],
            );
            return None;
        }
        let minerals: i32 = cargo.minerals.iter().sum();
        let colonists = cargo.colonists;
        if minerals != 0 || colonists != 0 {
            if let Some(planet) = state.planets.iter_mut().find(|p| p.id == src.id) {
                for (kind, held) in cargo.minerals.iter().enumerate() {
                    planet.surface_min[kind] += held;
                }
                planet.pop += colonists;
            }
            let f = &mut state.fleets[index];
            f.cargo.minerals = [0; 3];
            f.cargo.colonists = 0;
            let [c_lo, c_hi] = Message::long(colonists);
            let [m_lo, m_hi] = Message::long(minerals);
            let (which, params) = if colonists != 0 && minerals != 0 {
                (
                    id::STARGATE_UNLOADED_BOTH,
                    vec![fleet_param, c_lo, c_hi, m_lo, m_hi, src.id],
                )
            } else if colonists != 0 {
                (
                    id::STARGATE_UNLOADED_COLONISTS,
                    vec![fleet_param, c_lo, c_hi, c_lo, src.id],
                )
            } else {
                (
                    id::STARGATE_UNLOADED_MINERALS,
                    vec![fleet_param, m_lo, m_hi, m_lo, src.id],
                )
            };
            tell(state, which, params.clone());
            // The planet's owner hears of it too, when it is somebody else.
            if let Some(host) = src.owner.and_then(|h| usize::try_from(h).ok()) {
                if host != owner {
                    state.messages.push(Message {
                        player: host,
                        id: which,
                        object: src.id,
                        params,
                    });
                }
            }
        }
    }

    // The jump, judged on the straight-line distance as `DGetDistance`
    // reports it, truncated to a whole light year.
    #[allow(clippy::cast_possible_truncation)]
    let span = distance(from, leg.position) as i32;
    let before = state.fleets[index].stacks.clone();
    match crate::stargate::jump(
        &mut state.fleets[index],
        &designs,
        interstellar,
        src_gate,
        dst_gate,
        span,
        rng,
    ) {
        Err(crate::stargate::Refused::TooFar) => {
            tell(
                state,
                id::STARGATE_TOO_FAR,
                vec![fleet_param, src_param, dst.id],
            );
            None
        }
        Err(crate::stargate::Refused::TooMassive(slot)) => {
            tell(
                state,
                id::STARGATE_TOO_MASSIVE,
                vec![fleet_param, src_param, dst.id, i16::from(slot)],
            );
            None
        }
        Err(crate::stargate::Refused::Annihilated) => {
            tell(
                state,
                id::STARGATE_ANNIHILATED,
                vec![fleet_param, src_param, dst.id],
            );
            // Nothing is left to arrive: the fleet is gone with its cargo.
            let f = &mut state.fleets[index];
            f.stacks.clear();
            f.cargo = crate::fleet::Cargo::default();
            None
        }
        Ok(jump) => {
            if jump.lost != 0 {
                if jump.lost > i32::from(i16::MAX) {
                    let [lo, hi] = Message::long(jump.lost);
                    tell(
                        state,
                        id::STARGATE_LOST_UNBELIEVABLE,
                        vec![fleet_param, src_param, dst.id, lo, hi],
                    );
                } else {
                    #[allow(clippy::cast_possible_truncation)]
                    let lost = jump.lost as i16;
                    tell(
                        state,
                        crate::stargate::loss_message(jump.sent, jump.lost),
                        vec![fleet_param, src_param, dst.id, lost],
                    );
                }
                // The dead ships' share of the cargo goes with them.
                let mut dead = Fleet {
                    stacks: jump.dead.clone(),
                    cargo: crate::fleet::Cargo::default(),
                    ..state.fleets[index].clone()
                };
                crate::fleet::balance_cargo(
                    [&mut state.fleets[index], &mut dead],
                    [&before, &[]],
                    &designs,
                );
            }
            // Through: the fleet stands at the far gate, its leg done, and
            // whoever was chasing it stops at the gate it left by.
            no_auto_track_fleet(state, index);
            let f = &mut state.fleets[index];
            travels.moved.insert((f.owner, f.id));
            travels.no_heal.insert((f.owner, f.id));
            f.position = leg.position;
            Some(span)
        }
    }
}

/// Take a fleet that is about to fly past everybody else's minefields. If it
/// hits one it is left where that happens, and what it hit is returned with
/// how far along that is.
///
/// Wraps [`crate::minefield::traverse`]: it needs the fleet's race for its
/// mine expertise, and the relations table to know whose fields are friendly —
/// those whose owner regards the fleet's as a friend.
fn cross_minefields(
    state: &mut GameState,
    index: usize,
    bound_for: Point,
    travelled: i32,
    rng: &mut Rng,
) -> Option<(crate::minefield::MineHit, i32)> {
    let owner = usize::try_from(state.fleets[index].owner).ok()?;
    let player = state.players.get(owner)?;
    let expertise = crate::minefield::mine_expertise(&player.race);
    let friends: Vec<bool> = state
        .players
        .iter()
        .map(|p| p.relations.get(owner) == Some(&crate::relations::Relation::Friend.value()))
        .collect();
    let friendly = |other: i16| usize::try_from(other).is_ok_and(|o| friends.get(o) == Some(&true));
    let from = state.fleets[index].position;
    let (field_index, at) = crate::minefield::traverse(
        &state.minefields,
        &state.fleets[index],
        crate::minefield::Leg {
            from,
            to: bound_for,
            travelled,
        },
        expertise,
        &friendly,
        rng,
    )?;

    state.fleets[index].position = advance(from, bound_for, at);
    let field = state.minefields[field_index].clone();
    let hit = crate::turn::mine_hit(state, index, &field, at, false, rng)?;

    // The field pays for it too, and the player who found it can now see it.
    if let Some(field) = state
        .minefields
        .iter_mut()
        .find(|f| f.id == hit.field && f.owner == hit.field_owner && f.kind == hit.kind)
    {
        let cost = crate::minefield::hit_cost(field.mines);
        field.mines -= cost;
        if let Ok(bit) = u32::try_from(state.fleets[index].owner) {
            field.detected_by |= u16::try_from(1u32 << (bit & 15)).unwrap_or(0);
            field.visible_to |= u16::try_from(1u32 << (bit & 15)).unwrap_or(0);
        }
    }
    state.minefields.retain(|f| f.mines > 0);
    Some((hit, at))
}

/// What a fleet's ramscoops gather over `travelled` light years at `warp`
/// (`LCalcFuelGainFromRamScoops`, `1038:56b8`), into the tank as far as it
/// has room (`ChgCargo`), and the player told the whole figure, capped at
/// 32,500 (`10b0:484b`–`494e`).
///
/// Per ship whose engine burns nothing at this warp: the engine count,
/// plus twice it when the next warp is free too, three times for the one
/// after and four for the one after that — the more headroom the scoop
/// has, the more it gathers. Nothing at warp 10 or above.
fn ramscoop_gain(
    state: &mut GameState,
    index: usize,
    designs: &[ShipDesign],
    warp: u8,
    travelled: i32,
) {
    if warp >= 10 || travelled <= 0 {
        return;
    }
    let fleet = &state.fleets[index];
    let room = fleet.fuel_capacity(designs) - fleet.cargo.fuel;
    if room <= 0 {
        return;
    }
    let mut per_ly: i64 = 0;
    for stack in fleet.stacks.iter().filter(|s| s.count > 0) {
        let Some(design) = designs.get(usize::from(stack.design)) else {
            continue;
        };
        let Some(slot) = design
            .slots
            .iter()
            .find(|s| s.is(crate::components::slot::ENGINE))
        else {
            continue;
        };
        let Some(engine) = crate::components::ENGINES.get(usize::from(slot.item)) else {
            continue;
        };
        let free = |w: u8| {
            engine
                .fuel_used
                .get(usize::from(w))
                .is_some_and(|f| *f == 0)
        };
        let engines = i64::from(slot.count);
        let mut share = 0i64;
        if free(warp) {
            share += engines;
            if free(warp + 1) {
                share += engines * 2;
                if warp < 9 && free(warp + 2) {
                    share += engines * 3;
                    if warp < 8 && free(warp + 3) {
                        share += engines * 4;
                    }
                }
            }
        }
        per_ly += share * i64::from(stack.count);
    }
    let gain = per_ly * i64::from(travelled);
    if gain <= 0 {
        return;
    }
    #[allow(clippy::cast_possible_truncation)]
    let taken = gain.min(i64::from(room)) as i32;
    let fleet = &mut state.fleets[index];
    fleet.cargo.fuel += taken;
    let (owner, fleet_id) = (fleet.owner, fleet.id);
    #[allow(clippy::cast_possible_truncation)]
    let said = gain.min(32_500) as i16;
    if let Ok(player) = usize::try_from(owner) {
        state.messages.push(Message {
            player,
            id: id::RAMSCOOP_FUEL,
            object: fleet_object(fleet_id),
            params: vec![fleet_id as i16, said],
        });
    }
}

/// The radiation of a Radiating Hydro-Ram Scoop, on the colonists aboard
/// a fleet that moved (`MoveFleets`, `10b0:4b2d`–`4ce0`).
///
/// A race whose radiation range reaches 170 in total (`min + max`), or
/// that is immune to it, is untouched. Otherwise `(86 − mid) / 2` percent
/// of the colonists die, `mid` the middle of the range, at least one
/// hundred and never more than are aboard (`0x74`).
fn radiation_deaths(state: &mut GameState, index: usize, designs: &[ShipDesign]) {
    let fleet = &state.fleets[index];
    if fleet.cargo.colonists <= 0 {
        return;
    }
    let radiating = fleet.stacks.iter().filter(|s| s.count > 0).any(|s| {
        designs.get(usize::from(s.design)).is_some_and(|d| {
            d.slots
                .iter()
                .any(|h| h.is(crate::components::slot::ENGINE) && h.item == RADIATING_ENGINE)
        })
    });
    if !radiating {
        return;
    }
    let Ok(owner) = usize::try_from(fleet.owner) else {
        return;
    };
    let Some(player) = state.players.get(owner) else {
        return;
    };
    let (low, high) = (
        i32::from(player.race.env_min[2]),
        i32::from(player.race.env_max[2]),
    );
    if high < 0 || low + high >= 170 {
        return;
    }
    let mid = (low + high) / 2;
    let colonists = fleet.cargo.colonists;
    let dead = (((86 - mid) >> 1) * colonists / 100).max(1).min(colonists);
    let fleet_id = fleet.id;
    #[allow(clippy::cast_possible_truncation)]
    state.messages.push(Message {
        player: owner,
        id: id::ENGINE_RADIATION_KILLED,
        object: fleet_object(fleet_id),
        params: vec![dead as i16, fleet_id as i16],
    });
    state.fleets[index].cargo.colonists -= dead;
}

/// Take a fleet that has just reached a wormhole out of the far end.
///
/// `MoveFleets` (`10b0:4ce4`), immediately after the leg is flown: a fleet
/// whose waypoint named a wormhole and that actually arrived is moved to the
/// partner end, and both ends are marked as travelled by that player — the far
/// one becomes visible to them too, which is how the other end of a wormhole is
/// discovered. The waypoint moves with the fleet.
///
/// Returns the two ends, near then far.
fn traverse_wormhole(state: &mut GameState, index: usize) -> Option<(u16, u16)> {
    let fleet = &state.fleets[index];
    let owner = usize::try_from(fleet.owner).ok()?;
    let waypoint = fleet.waypoints.get(1)?;
    if waypoint.target_class != grobj::THING || waypoint.position != fleet.position {
        return None;
    }
    let target = waypoint.target;
    let near = state
        .wormholes
        .iter()
        .position(|w| names_thing(target, ITH_WORMHOLE, w.id))?;
    let partner = state.wormholes[near].partner & 0x01FF;
    let far = state.wormholes.iter().position(|w| w.id == partner)?;

    let bit = 1u16 << (owner & 0x0F);
    no_auto_track_fleet(state, index);
    state.wormholes[near].traversed_by |= bit;
    state.wormholes[far].traversed_by |= bit;
    state.wormholes[far].detected_by |= bit;
    let out = state.wormholes[far].position;

    let fleet = &mut state.fleets[index];
    fleet.position = out;
    fleet.waypoints[1].position = out;
    Some((state.wormholes[near].id, state.wormholes[far].id))
}

/// `NoAutoTrackFleet` (`1080:1d32`): a fleet is about to vanish through a
/// gate or a wormhole, so every other player's leg aimed at it is marked
/// `fNoAutoTrack` and fixed where the fleet is now — the chase ends there.
fn no_auto_track_fleet(state: &mut GameState, quarry: usize) {
    let target = (state.fleets[quarry].owner, state.fleets[quarry].id);
    let at = state.fleets[quarry].position;
    for index in 0..state.fleets.len() {
        let chaser = &state.fleets[index];
        if chaser.owner == target.0 || chaser.waypoints.len() < 2 {
            continue;
        }
        let key = (chaser.owner, chaser.id);
        for leg in 1..state.fleets[index].waypoints.len() {
            let w = &mut state.fleets[index].waypoints[leg];
            if w.target_class == grobj::FLEET
                && w.target
                    .is_some_and(|t| crate::orders::split_fleet_id(t) == target)
            {
                w.position = at;
                state.no_auto_track.insert((key.0, key.1, leg));
            }
        }
    }
}
