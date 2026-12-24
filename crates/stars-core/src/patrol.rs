//! The look over a player's fleets as their turn file is written, and the Patrol
//! waypoint task.
//!
//! What a fleet is ordered to go after depends on what **its player** can see,
//! so the original settles it while it writes each player's file
//! (`FWriteDataFile`; `14:35d4` in 2.60i): a patrol finds something to
//! intercept, and legs aimed at what is no longer in sight become points in
//! space. This engine does it at the end of a generated year, which is the same
//! moment.
//!
//! Two rules it needs come from elsewhere and are worth having on their own,
//! because combat needs them too: whether a fleet will attack a player at all
//! (`FAttackPlayer`, `10f0:ae06`) and whether a fleet counts as a target of a
//! given class (`FMatchTarget`, `1038:6612`).
//!
//! See `docs/formulas/waypoint-tasks.md`.

use std::collections::BTreeSet;

use stars_formats::task;
use stars_formats::waypoint_flags::NO_AUTO_TRACK;

use crate::battle::TargetClass;
use crate::fleet::{grobj, Fleet, Waypoint};
use crate::message::{fleet_object, id, Message};
use crate::movement::Point;
use crate::turn::{ITH_MINEFIELD, ITH_TRADER, ITH_WORMHOLE};
use crate::visibility::View;
use crate::GameState;

/// How far a patrol looks, in light years, from the stored setting.
///
/// `iDist × 50 + 50`, so `0` is fifty light years and each step adds fifty —
/// except that the tenth step, which would be 550, means **as far as it takes**
/// (`save.c`). Every patrol in the fixtures is set to `0`.
#[must_use]
pub fn patrol_range(setting: u16) -> i32 {
    let range = i32::from(setting) * 50 + 50;
    if range == 550 {
        10_000
    } else {
        range
    }
}

/// Whether a fleet will attack a player at all.
///
/// `FAttackPlayer` (`10f0:ae06`) reads the "attack who" byte of the fleet's
/// battle plan: `0` nobody, `1` enemies, `2` anyone who is not a friend, `3`
/// everyone, and `4 + n` only player `n`. The relations it consults are the
/// fleet owner's own.
#[must_use]
pub fn attacks(state: &GameState, fleet: &Fleet, other: i16) -> bool {
    let Ok(owner) = usize::try_from(fleet.owner) else {
        return false;
    };
    let Some(player) = state.players.get(owner) else {
        return false;
    };
    let attack_who = player
        .battle_plans
        .get(usize::from(fleet.battle_plan))
        .map_or(0, |plan| plan.attack_who);
    let relation = usize::try_from(other)
        .ok()
        .and_then(|i| player.relations.get(i))
        .copied()
        .unwrap_or(0);
    match attack_who {
        0 => false,
        1 => relation == 2,
        2 => relation != 1,
        3 => true,
        race => i16::from(race) - 4 == other,
    }
}

/// Whether a fleet counts as a target of the given class.
///
/// `FMatchTarget` (`1038:6612`), which classifies by the **hull's** category
/// rather than by what is fitted to it: `1` is a freighter, `2..=4` are the
/// armed hulls, `5` a bomber and `7` a fuel transport.
///
/// None, Any and Starbase are no class of ship. Everything matches them, unless
/// the match has to be `exact`.
#[must_use]
pub fn matches_target(state: &GameState, fleet: &Fleet, class: TargetClass, exact: bool) -> bool {
    let designs = usize::try_from(fleet.owner)
        .ok()
        .and_then(|owner| state.designs.get(owner))
        .map_or(&[][..], Vec::as_slice);
    let any = |wanted: &[u8]| {
        let ships = fleet.stacks.iter().filter(|s| s.count > 0);
        let mut hulls = ships.filter_map(|s| designs.get(usize::from(s.design))?.hull());
        hulls.any(|hull| wanted.contains(&hull.category))
    };
    match class {
        TargetClass::ArmedShips => any(&[2, 3, 4]),
        TargetClass::UnarmedShips => !any(&[2, 3, 4]),
        TargetClass::BombersFreighters => any(&[1, 5]),
        TargetClass::FuelTransports => any(&[7]),
        TargetClass::Freighters => any(&[1]),
        TargetClass::None | TargetClass::Any | TargetClass::Starbase => !exact,
    }
}

/// [`look_over_fleets`] for every player in turn.
pub fn patrol(state: &mut GameState) -> Vec<(u16, u16)> {
    state.patrol_marks.clear();
    let mut marked = BTreeSet::new();
    let mut ordered = Vec::new();
    for player in 0..state.players.len() {
        let view = crate::visibility::view(state, player);
        ordered.extend(look_over_fleets(state, player, &view, &mut marked));
    }
    ordered
}

/// What is done to each of a player's fleets as their file is written, from what
/// is in their `view`.
///
/// * One that is at another fleet is at the planet there, or at a point in
///   space.
/// * One without a task whose next waypoint is a patrol takes that up already.
/// * A patrol that is after nothing yet looks for something to intercept
///   ([`find_target`]) and is told so. The new leg comes before the others.
/// * Unless it has yet to load or unload, each of its legs aimed at a fleet or
///   a thing out of sight becomes a point in space where that was last seen, or
///   the planet a fleet has ducked behind, and the player is told why.
///
/// `marked` are the fleets that somebody patrols after already, whoever that is,
/// and those that only follow another: the original keeps both in one bit
/// (`FLEET.fMark`). Returns the interceptions ordered, as `(patrolling fleet,
/// target fleet)`.
pub(crate) fn look_over_fleets(
    state: &mut GameState,
    player: usize,
    view: &View,
    marked: &mut BTreeSet<(i16, u16)>,
) -> Vec<(u16, u16)> {
    let mut ordered = Vec::new();
    let planets: Vec<(u16, Point)> = state
        .planets
        .iter()
        .chain(&state.known_planets)
        .filter_map(|p| Some((u16::try_from(p.id).ok()?, p.position?)))
        .collect();
    let planet_at = |at: Point| planets.iter().find(|(_, p)| *p == at).map(|(id, _)| *id);

    for index in 0..state.fleets.len() {
        let fleet = &mut state.fleets[index];
        if usize::try_from(fleet.owner) != Ok(player) || fleet.is_empty() {
            continue;
        }
        let [here, rest @ ..] = &mut fleet.waypoints[..] else {
            continue;
        };
        if here.target_class == grobj::FLEET {
            let planet = planet_at(here.position);
            aim_at_place(here, planet, 0);
        }
        if here.task == task::NONE && rest.first().is_some_and(|w| w.task == task::PATROL) {
            here.task = task::PATROL;
            let settings = rest[0].task_data.get(..4).unwrap_or(&[0; 4]).to_vec();
            here.task_data.resize(here.task_data.len().max(10), 0);
            here.task_data[..4].copy_from_slice(&settings);
        }
        let chases = rest.first().is_some_and(|w| w.target_class == grobj::FLEET);
        if here.task == task::PATROL && !chases {
            if let Some(target) = find_target(state, index, view, marked) {
                let quarry = &state.fleets[target];
                let (word, at) = (quarry.word(), quarry.position);
                let patrol = &state.fleets[index];
                let number = patrol.word();
                ordered.push((patrol.id, quarry.id));
                intercept(state, index, word, at);
                state.messages.push(Message {
                    player,
                    id: id::PATROL_INTERCEPTS,
                    object: fleet_object(number),
                    params: vec![number as i16, word as i16],
                });
            }
        }
        if state.fleets[index].waypoints[0].task == task::TRANSPORT {
            continue;
        }
        for leg in 1..state.fleets[index].waypoints.len() {
            check_leg(state, (index, leg), player, view, &planet_at);
        }
    }
    ordered
}

/// Aim a waypoint at the planet where it is, or at nothing but the place, which
/// the file numbers by the `leg`.
fn aim_at_place(waypoint: &mut Waypoint, planet: Option<u16>, leg: usize) {
    (waypoint.target_class, waypoint.target) = match planet {
        Some(planet) => (grobj::PLANET, Some(planet)),
        None => (grobj::POSITION, u16::try_from(leg).ok()),
    };
}

/// One of the settings a Patrol task keeps with its waypoint: the warp to
/// intercept at, `0` for the best one, and the range.
fn setting(waypoint: &Waypoint, which: usize) -> u16 {
    let bytes = waypoint.task_data.get(which * 2..which * 2 + 2);
    bytes.map_or(0, |b| u16::from_le_bytes([b[0], b[1]]))
}

/// The fleet a patrol goes after: of those its player sees, that its battle plan
/// has it attack and whose class that names first, the nearest one within the
/// patrol's range. One that nobody else is after goes before a nearer one that
/// is `marked`, and is marked itself, even if it turns out to be too far away.
fn find_target(
    state: &mut GameState,
    patrol: usize,
    view: &View,
    marked: &mut BTreeSet<(i16, u16)>,
) -> Option<usize> {
    let fleet = &state.fleets[patrol];
    // In deep space with its orders repeated it looks from where it is going.
    let from = match fleet.waypoints.get(1) {
        Some(next) if fleet.orbiting.is_none() && fleet.repeat_orders => next.position,
        _ => fleet.position,
    };
    let owner = usize::try_from(fleet.owner).ok()?;
    let plans = &state.players.get(owner)?.battle_plans;
    let plan = plans.get(usize::from(fleet.battle_plan));
    let class = plan.map_or(TargetClass::Any, |p| {
        TargetClass::from_raw(p.primary_target)
    });

    let mut best: Option<(usize, i64)> = None;
    let mut only_unmarked = false;
    for (index, target) in state.fleets.iter().enumerate() {
        if target.owner == fleet.owner || !view.fleets.contains_key(&index) {
            continue;
        }
        let dx = i64::from(target.position.x) - i64::from(from.x);
        let dy = i64::from(target.position.y) - i64::from(from.y);
        let distance = dx * dx + dy * dy;
        let is_marked = marked.contains(&(target.owner, target.id));
        let nearer = best.is_none_or(|(_, least)| distance < least);
        let better = match only_unmarked {
            true => nearer && !is_marked,
            false => nearer || !is_marked,
        };
        if better
            && matches_target(state, target, class, false)
            && attacks(state, fleet, target.owner)
        {
            best = Some((index, distance));
            only_unmarked = !is_marked;
        }
    }
    let range = i64::from(patrol_range(setting(&fleet.waypoints[0], 1)));
    let (target, distance) = best?;
    // 14:38db sets the candidate's flag before the range test. Only this
    // player's partial record carries it, not the host or other observers.
    state
        .patrol_marks
        .insert((owner, state.fleets[target].word()));
    if only_unmarked {
        marked.insert((state.fleets[target].owner, state.fleets[target].id));
    }
    (distance != 0 && distance <= range * range).then_some(target)
}

/// Put a leg to another fleet before the others of a patrol. If it has no others
/// it goes on patrolling there, and with its orders repeated comes back to where
/// it is now.
fn intercept(state: &mut GameState, patrol: usize, word: u16, at: Point) {
    let fleet = &state.fleets[patrol];
    let designs = usize::try_from(fleet.owner)
        .ok()
        .and_then(|owner| state.designs.get(owner))
        .map_or(&[][..], Vec::as_slice);
    let ideal = crate::movement::ideal_warp(&fleet.stacks, designs, false);
    let ideal = u8::try_from(ideal).unwrap_or(0);
    let warp_for = |waypoint: &Waypoint| match setting(waypoint, 0) {
        0 => ideal,
        warp => (warp & 0xf) as u8,
    };
    let here = &fleet.waypoints[0];
    let mut legs = Vec::new();
    if let Some(next) = fleet.waypoints.get(1) {
        legs.push(Waypoint {
            warp: warp_for(next),
            ..next.clone()
        });
    } else {
        let mut task_data = here.task_data.get(..4).unwrap_or(&[0; 4]).to_vec();
        task_data.resize(10, 0);
        legs.push(Waypoint {
            warp: warp_for(here),
            flags: stars_formats::waypoint_flags::VALID_TASK,
            task: task::PATROL,
            transport: None,
            task_data,
            ..here.clone()
        });
        if fleet.repeat_orders {
            legs.push(Waypoint {
                warp: ideal,
                ..here.clone()
            });
        }
    }
    legs[0].position = at;
    legs[0].target = Some(word);
    legs[0].target_class = grobj::FLEET;
    state.fleets[patrol].waypoints.splice(1..1, legs);
}

/// Whether what a leg is aimed at can still be seen, and if not make it a leg to
/// a place.
fn check_leg(
    state: &mut GameState,
    (index, leg): (usize, usize),
    player: usize,
    view: &View,
    planet_at: &dyn Fn(Point) -> Option<u16>,
) {
    let fleet = &state.fleets[index];
    let waypoint = &fleet.waypoints[leg];
    let Some(target) = waypoint.target else {
        return;
    };
    let (number, at) = (fleet.word(), waypoint.position);
    let mut news: Option<(u16, Vec<i16>)> = None;
    let planet = match waypoint.target_class {
        grobj::THING => {
            let (visible, vanished) = match target >> 13 {
                ITH_MINEFIELD => {
                    let bit = 1u16 << (player & 15);
                    let named = |f: &&crate::minefield::Minefield| {
                        crate::orders::split_fleet_id(target) == (f.owner, f.id)
                    };
                    let field = state.minefields.iter().find(named);
                    let visible = field.map(|f| f.visible_to & bit != 0);
                    (visible, id::MINEFIELD_VANISHED)
                }
                ITH_WORMHOLE => {
                    let mut holes = state.wormholes.iter();
                    let hole = holes.position(|w| w.id == target & 0x1ff);
                    let visible = hole.map(|i| view.wormholes.contains(&i));
                    (visible, id::WORMHOLE_VANISHED)
                }
                ITH_TRADER => {
                    let there = state.traders.iter().any(|t| t.id == target & 0x1ff);
                    (there.then_some(true), id::TRADER_VANISHED)
                }
                _ => {
                    let mut packets = state.packets.iter();
                    let there =
                        packets.any(|p| crate::orders::packet_word(p.owner, p.id) == target);
                    (there.then_some(true), 0)
                }
            };
            if visible == Some(true) {
                return;
            }
            if visible.is_some() {
                news = Some((vanished, Vec::new()));
            }
            None
        }
        grobj::FLEET => {
            let gone_through_a_gate = waypoint.flags & NO_AUTO_TRACK != 0;
            state.fleets[index].waypoints[leg].flags &= !NO_AUTO_TRACK;
            let quarry = crate::orders::split_fleet_id(target);
            let mut fleets = state.fleets.iter();
            let quarry = fleets.position(|f| (f.owner, f.id) == quarry && !f.is_empty());
            let behind = |q: usize| state.fleets[q].orbiting.filter(|_| !gone_through_a_gate);
            news = Some(match quarry {
                None => (id::CHASED_FLEET_GONE, vec![target as i16]),
                Some(q) if view.fleets.contains_key(&q) => return,
                Some(q) => match behind(q) {
                    Some(planet) => (id::CHASED_FLEET_DUCKED, vec![planet as i16]),
                    None => (id::CHASED_FLEET_OUTRUN, Vec::new()),
                },
            });
            planet_at(at)
        }
        _ => return,
    };
    aim_at_place(&mut state.fleets[index].waypoints[leg], planet, leg);
    if let Some((id, params)) = news {
        state.messages.push(Message {
            player,
            id,
            object: fleet_object(number),
            params: [vec![number as i16], params].concat(),
        });
    }
}
