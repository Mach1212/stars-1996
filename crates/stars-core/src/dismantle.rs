//! Fleets taken apart: scrapped by order, or used up in founding a colony.
//!
//! The Scrap and Colonize arms of the order pass, `22:5780` to `22:5f60` in
//! 2.60i. What the ships cost in minerals is summed over the whole fleet, and
//! a share of it stays where they were:
//!
//! | where | share | with Ultimate Recycling |
//! |---|---|---|
//! | founding a colony | 3/4 | 3/4 |
//! | a planet with a starbase | 4/5 | 9/10 |
//! | any other planet | 1/3 | 9/20 |
//! | deep space, as salvage | 1/3 | |
//!
//! The recycling trait is the one of the planet's owner, and gives the planet
//! resources to spend this year too. Ships of a design that was a gift count
//! for a quarter. A starbase's owner may learn a technology from the parts.

use std::collections::BTreeMap;

use stars_formats::task;

use crate::components::slot;
use crate::ground::WreckageFind;
use crate::message::{fleet_name_word, fleet_object, id, Message, RESEARCH_OBJECT, THING_OBJECT};
use crate::orders::ColonistDrop;
use crate::parts::Builder;
use crate::planet::MINERALS;
use crate::race::lrt;
use crate::rng::Rng;
use crate::GameState;

/// Resources that scrapped ships give planets to spend this year, by planet.
pub type Recycled = BTreeMap<i16, i32>;

/// The most resources a year's scrapping gives, a 16-bit word.
const MOST_RESOURCES: i32 = 0xffff;

/// A colony module and an orbital construction module, among the mechanical parts.
const COLONY_MODULES: [u8; 2] = [0, 1];

/// What a fleet is worth in parts, before the share that is lost.
#[derive(Default)]
struct Worth {
    minerals: [i32; MINERALS],
    resources: i32,
    technology: [u8; 6],
    trader_parts: [u8; 13],
    can_colonize: bool,
}

/// Why a fleet with orders to colonize does not.
fn refusal(state: &GameState, index: usize, worth: &Worth) -> Option<(u16, Vec<i16>)> {
    let fleet = &state.fleets[index];
    let number = fleet.id as i16;
    let Some(planet) = fleet.orbiting.and_then(|p| i16::try_from(p).ok()) else {
        return Some((id::COLONIZE_IN_DEEP_SPACE, vec![number, 0]));
    };
    let populated = state
        .planets
        .iter()
        .chain(&state.known_planets)
        .any(|p| p.id == planet && p.owner.is_some());
    if populated {
        return Some((id::COLONIZE_POPULATED, vec![number, planet, planet]));
    }
    if fleet.cargo.colonists == 0 {
        return Some((id::COLONIZE_WITHOUT_COLONISTS, vec![number, planet]));
    }
    (!worth.can_colonize).then(|| (id::COLONIZE_WITHOUT_MODULE, vec![number, planet, number]))
}

fn worth(state: &GameState, index: usize) -> Worth {
    let fleet = &state.fleets[index];
    let owner = usize::try_from(fleet.owner).unwrap_or(usize::MAX);
    // With Bleeding Edge Technology a part's cost depends on the levels of
    // the day, so the design is costed again.
    let costed_again = state
        .players
        .get(owner)
        .filter(|p| p.race.has_lrt(lrt::BLEEDING_EDGE_TECH))
        .map(|p| Builder {
            race: &p.race,
            levels: p.research.levels,
            researching: p.research.current_field,
            trader_parts: p.trader_parts,
            starbase: false,
            tutorial: state.tutorial_game,
        });
    let mut worth = Worth::default();
    for stack in fleet.stacks.iter().filter(|s| s.count > 0) {
        let Some(design) = state
            .designs
            .get(owner)
            .and_then(|d| d.get(usize::from(stack.design)))
        else {
            continue;
        };
        design.mark_techs_seen(&mut worth.technology, &mut worth.trader_parts);
        worth.can_colonize |= design
            .slots
            .iter()
            .any(|s| s.is(slot::SPECIAL_M) && COLONY_MODULES.contains(&s.item));
        let cost = match &costed_again {
            Some(who) => design.true_cost(who),
            None => design.cost(),
        }
        .unwrap_or_default();
        let part = if design.gift { 4 } else { 1 };
        for (sum, each) in worth.minerals.iter_mut().zip(cost.minerals) {
            *sum += stack.count * each / part;
        }
        worth.resources += stack.count * cost.resources / part;
    }
    worth
}

/// How a message names a fleet that is about to be gone.
fn name_word(state: &GameState, index: usize) -> i16 {
    let fleet = &state.fleets[index];
    let designs = usize::try_from(fleet.owner)
        .ok()
        .and_then(|o| state.designs.get(o))
        .map_or(&[][..], Vec::as_slice);
    crate::fleet::primary_design(fleet, designs).map_or(
        fleet_name_word(fleet.id, 0, false),
        |main| {
            let design = u8::try_from(main.design).unwrap_or(0);
            fleet_name_word(fleet.id, design, main.distinct > 1)
        },
    )
}

/// Take a fleet apart where it is, for the task it has there: Scrap or
/// Colonize. The fleet is left without ships, for the caller to remove.
///
/// Returns whether it was taken apart, which a fleet that cannot colonize is
/// not, and the colonists it put down.
pub(crate) fn dismantle(
    state: &mut GameState,
    index: usize,
    rng: &mut Rng,
    recycled: &mut Recycled,
) -> (bool, Option<ColonistDrop>) {
    let fleet = &state.fleets[index];
    let (owner, number, at) = (fleet.owner, fleet.id, fleet.position);
    let colonizes = fleet
        .waypoints
        .first()
        .is_some_and(|w| w.task == task::COLONIZE);
    let worth = worth(state, index);
    if colonizes {
        if let Some((why, params)) = refusal(state, index, &worth) {
            tell(state, owner, why, fleet_object(number), params);
            return (false, None);
        }
    }

    let name = name_word(state, index);
    let cargo = state.fleets[index].cargo;
    let place = state.fleets[index]
        .orbiting
        .and_then(|p| i16::try_from(p).ok());
    let place = place.and_then(|p| state.planets.iter().position(|q| q.id == p));
    let landed = place.filter(|_| colonizes).and_then(|p| {
        crate::orders::unload_colonists(state, index, state.planets[p].id, owner, cargo.colonists)
    });
    state.fleets[index].stacks.clear();
    state.fleets[index].cargo = crate::fleet::Cargo::default();

    let Some(place) = place else {
        let left = std::array::from_fn(|i| worth.minerals[i] / 3 + cargo.minerals[i]);
        let salvage = crate::combat::drop_salvage(state, at, left)
            .and_then(|id| state.packets.iter().find(|p| p.id == id))
            .map_or(0, crate::orders::packet_word);
        tell(
            state,
            owner,
            id::SCRAPPED_IN_DEEP_SPACE,
            THING_OBJECT,
            vec![salvage as i16, name],
        );
        return (true, None);
    };
    let planet = &state.planets[place];
    let (planet_id, host, starbase) = (planet.id, planet.owner, planet.starbase);
    let recycles =
        !colonizes && player(state, host).is_some_and(|p| p.race.has_lrt(lrt::ULTIMATE_RECYCLING));
    let (share, of) = match (colonizes, starbase, recycles) {
        (true, _, _) => (3, 4),
        (false, true, true) => (9, 10),
        (false, true, false) => (4, 5),
        (false, false, true) => (9, 20),
        (false, false, false) => (1, 3),
    };
    let left: [i32; MINERALS] =
        std::array::from_fn(|i| worth.minerals[i] * share / of + cargo.minerals[i]);
    for (have, more) in state.planets[place].surface_min.iter_mut().zip(left) {
        *have += more;
    }

    let mut account = Message::long(left.iter().sum()).to_vec();
    account.push(planet_id);
    if recycles {
        let given = worth.resources.min(MOST_RESOURCES);
        *recycled.entry(planet_id).or_default() += given;
        let own = crate::turn::planet_resources(state, place);
        let gained = crate::production::with_recycled(own, given) - own;
        account.extend(Message::long(gained));
    }
    let base = u16::from(starbase);
    let told = if recycles {
        id::RECYCLED
    } else {
        id::FLEET_DISMANTLED
    } + base;
    tell(
        state,
        owner,
        told,
        planet_id,
        [&[name], account.as_slice()].concat(),
    );

    if let Some(host_index) = host.and_then(|o| usize::try_from(o).ok()) {
        let mut told = if recycles {
            id::RECYCLED_HERE
        } else {
            id::DISMANTLED_HERE
        } + base;
        let (mut object, mut learned) = (planet_id, i16::from(base == 1));
        if starbase {
            learned = 0;
            let taught = if recycles {
                id::RECYCLED_TAUGHT
            } else {
                id::DISMANTLED_TAUGHT
            };
            match crate::ground::learn_technology(
                state,
                host_index,
                worth.technology,
                worth.trader_parts,
                rng,
            ) {
                Some(WreckageFind::Part(bit)) => {
                    told = taught;
                    object = crate::wormhole::part_gift(bit).1 as i16;
                    learned = bit.trailing_zeros() as i16;
                }
                Some(WreckageFind::Tech { field, .. }) => {
                    told = taught + 1;
                    object = RESEARCH_OBJECT;
                    learned = field as i16;
                }
                None => {}
            }
        }
        account.push(learned);
        tell(
            state,
            host_index as i16,
            told,
            object,
            [&[number as i16], account.as_slice()].concat(),
        );
    }

    if !colonizes && host == Some(owner) {
        state.planets[place].pop += cargo.colonists;
    }
    (true, landed)
}

fn player(state: &GameState, who: Option<i16>) -> Option<&crate::Player> {
    state.players.get(usize::try_from(who?).ok()?)
}

fn tell(state: &mut GameState, who: i16, id: u16, object: i16, params: Vec<i16>) {
    if let Ok(player) = usize::try_from(who) {
        state.messages.push(Message {
            player,
            id,
            object,
            params,
        });
    }
}
