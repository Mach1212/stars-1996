//! What the planets build in a year.
//!
//! `Produce` (`23:0000` in 2.60i) goes through every planet that belongs to
//! somebody once the year's minerals are mined: what its people and factories
//! come to pays the share set aside for research, its queue is built from the
//! rest and from the minerals on its surface, and what is left goes to research
//! too. What building one item takes is in [`crate::production`]; this is the
//! queue, and what happens when something in it is finished (`FBuildObject`).

use crate::design::ShipDesign;
use crate::fleet::{Cargo, Fleet, ShipStack, Waypoint};
use crate::message::{design_word, fleet_object, id, Message};
use crate::parts::Builder;
use crate::production::{
    auto_build_cap, build_item, design_cost_at, item, item_cost, mass_driver,
    planet_budget_with_starbase, planetary_item_cost, BuildStatus, QueueItem, COST_PARTS,
};
use crate::resources as limits;
use crate::rng::Rng;
use crate::startup::FIRST_STARBASE_SLOT;
use crate::turn::{next_fleet_id, starbase_hull_of, TurnReport};
use crate::GameState;

/// How much auto alchemy at the end of the queue makes, if it can be paid for.
const ALCHEMY_FLAT_OUT: i32 = 1000;

/// How many fleets a player can have.
const MOST_FLEETS: usize = 512;

/// Work through one planet's queue. `extra` is what it got for ships taken
/// apart there this year.
pub(crate) fn produce(
    state: &mut GameState,
    index: usize,
    extra: i32,
    rng: &mut Rng,
    report: &mut TurnReport,
) {
    let planet = &state.planets[index];
    let owner = planet.owner.and_then(|o| usize::try_from(o).ok());
    let Some(owner) = owner.filter(|o| *o < state.players.len()) else {
        return;
    };
    let player = &state.players[owner];
    let budget = planet_budget_with_starbase(
        planet,
        &player.race,
        player.research_pct,
        extra,
        planet.no_research,
        i16::from(player.research.levels[0]),
        starbase_hull_of(state, index),
    )
    .unwrap_or_default();
    if planet.queue.is_empty() {
        let planet = planet.id;
        tell(state, owner, id::QUEUE_STILL_EMPTY, planet, vec![planet]);
        report.research_spending[owner] += budget.total;
        return;
    }
    if budget.total == 0 {
        return;
    }
    let [ironium, boranium, germanium] = planet.surface_min;
    let mut available = [ironium, boranium, germanium, budget.production];
    run_queue(state, index, owner, &mut available, rng, report);
    let [minerals @ .., unspent] = available;
    state.planets[index].surface_min = minerals;
    report.research_spending[owner] += budget.research + unspent;
}

/// Build what the queue asks for, item after item, each from what the ones
/// before it left.
///
/// * The queue **stops** at the first item that is not finished; everything
///   behind it waits (the manual's p. 7-1). An auto-build item that ran out of
///   minerals, or that has all it may have, does not stop it.
/// * An auto-build item's "up to N" is a **target, not a countdown**: it is
///   built up to the year's cap and stays as it is. What was part-paid of one
///   becomes an item of its own at the head of the queue.
/// * **Auto alchemy** in front of another item stands aside and makes minerals
///   for that one; when that one is finished, both are gone. Only as the last
///   item does it run by itself, and then flat out.
fn run_queue(
    state: &mut GameState,
    index: usize,
    owner: usize,
    available: &mut [i32; COST_PARTS],
    rng: &mut Rng,
    report: &mut TurnReport,
) {
    let planet_id = state.planets[index].id;
    let mut done: Vec<(u16, i32)> = Vec::new();
    let mut at = 0;
    let mut after_alchemy = false;
    // Whether every auto-build item got all it wanted.
    let mut content = true;
    while let Some(&entry) = state.planets[index].queue.get(at) {
        let Some(count) = still_wanted(state, index, owner, entry) else {
            finish(&mut state.planets[index].queue, &mut at, &mut after_alchemy);
            continue;
        };
        let last = at + 1 == state.planets[index].queue.len();
        if !entry.ship && entry.item == item::AUTO_ALCHEMY && !last {
            after_alchemy = true;
            at += 1;
            continue;
        }

        let planet = &state.planets[index];
        let designs = &state.designs[owner];
        let race = &state.players[owner].race;
        let who = Builder::player(&state.players[owner]).in_tutorial(state.tutorial);
        // Designs were priced as the year began; what turned up since then only
        // counts for the rest. Plans that are gone cost nothing, and come to
        // nothing.
        let priced = Builder {
            levels: state.levels_at_load[owner],
            ..who
        };
        let cost = if entry.ship {
            design_cost_at(planet, designs, usize::from(entry.item), &priced, &who)
        } else {
            item_cost(entry.item, &who)
        };
        let auto = entry.is_auto();
        let wanted = match entry.item {
            _ if !auto => count,
            item::AUTO_ALCHEMY => ALCHEMY_FLAT_OUT,
            item => count.min(auto_build_cap(planet, race, who.levels, designs, item)),
        };
        let alchemy = planetary_item_cost(item::ALCHEMY, race, state.tutorial)
            .filter(|_| after_alchemy)
            .map(|cost| cost.resources);
        let outcome = build_item(
            cost.unwrap_or_default(),
            wanted,
            entry.completion,
            available,
            auto,
            alchemy,
        );
        let mut transmuted = outcome.alchemised;
        if !entry.ship && matches!(entry.item, item::ALCHEMY | item::AUTO_ALCHEMY) {
            transmuted += outcome.built;
            for mineral in &mut available[..3] {
                *mineral += outcome.built;
            }
        }
        if transmuted > 0 {
            let params = vec![planet_id, n_i16(transmuted)];
            tell(state, owner, id::ALCHEMY_DONE, planet_id, params);
        }
        if outcome.alchemised > 0 {
            done.push((item::ALCHEMY, outcome.alchemised));
        }
        if matches!(
            outcome.status,
            BuildStatus::SomeAuto | BuildStatus::NoneAuto
        ) {
            content = false;
        }
        let mut left = outcome.remaining;
        if outcome.built > 0 {
            let up = build(state, index, owner, entry, outcome.built, rng, report);
            if !up && !auto {
                left = 0;
            }
            if !entry.ship {
                done.push((entry.item, outcome.built));
            }
        }
        let queue = &mut state.planets[index].queue;
        if !auto {
            queue[at].count = left;
            queue[at].completion = outcome.completion_pct;
        }
        if outcome.status == BuildStatus::Complete {
            finish(queue, &mut at, &mut after_alchemy);
        } else if outcome.status.stops_the_queue() {
            let part_built = match item::auto_builds(entry.item) {
                _ if outcome.alchemy_pct > 0 => Some((item::ALCHEMY, outcome.alchemy_pct)),
                Some(one) if auto && outcome.completion_pct > 0 => {
                    Some((one, outcome.completion_pct))
                }
                _ => None,
            };
            if let Some((item, completion)) = part_built {
                let one = QueueItem {
                    count: 1,
                    item,
                    ship: false,
                    completion,
                };
                queue.insert(0, one);
            }
            break;
        } else {
            at += 1;
            after_alchemy = false;
        }
    }
    let left = state.planets[index].queue.len();
    if left == 0 || (at >= left && content) {
        tell(state, owner, id::QUEUE_EMPTY, planet_id, vec![planet_id]);
    }
    if !done.is_empty() {
        report.built.push((planet_id, done));
    }
}

/// Take the item at `at` out of the queue, and the auto alchemy before it if
/// that was helping. The next item is then where they were.
fn finish(queue: &mut Vec<QueueItem>, at: &mut usize, after_alchemy: &mut bool) {
    let first = *at - usize::from(std::mem::take(after_alchemy));
    queue.drain(first..=*at);
    *at = first;
}

/// How many of an item its owner still wants, or none if the order is
/// pointless: another scanner, packets without a mass driver or anywhere to
/// throw them, or more of something than the planet can have. An order for too
/// many is cut down to what it can.
fn still_wanted(
    state: &mut GameState,
    index: usize,
    owner: usize,
    entry: QueueItem,
) -> Option<i32> {
    let planet = &state.planets[index];
    let planet_id = planet.id;
    if entry.count <= 0 || entry.ship {
        return Some(entry.count).filter(|count| *count > 0);
    }
    let player = &state.players[owner];
    let race = &player.race;
    let (most, too_many) = match entry.item {
        item::PLANETARY_SCANNER_FIRST..=item::PLANETARY_SCANNER if planet.scanner.is_some() => {
            (0, id::SCANNER_NOT_NEEDED)
        }
        item::PACKET_IRONIUM..=item::PACKET_MIXED => {
            let ready = mass_driver(planet, &state.designs[owner]).warp > 0;
            if ready && planet.fling_dest.is_some() {
                return Some(entry.count);
            }
            (0, id::PACKET_CANNOT_BE_BUILT)
        }
        item::FACTORY => {
            let most = limits::max_factories(planet, race);
            let most = most.max(limits::max_operable_factories(planet, race, true));
            (i32::from(most - planet.factories), id::INSTALLATIONS_CUT)
        }
        item::MINE => {
            let most = limits::max_mines(planet, race);
            let most = most.max(limits::max_operable_mines(planet, race, true));
            (i32::from(most - planet.mines), id::INSTALLATIONS_CUT)
        }
        item::DEFENSE => {
            let most = limits::max_defenses(planet, race);
            let most = most.max(limits::max_operable_defenses(planet, race));
            (i32::from(most - planet.defenses), id::INSTALLATIONS_CUT)
        }
        item::TERRAFORM => {
            let steps = crate::terraform::terraform_steps(planet, race, player.research.levels);
            (steps, id::TERRAFORMING_CUT)
        }
        _ => return Some(entry.count),
    };
    if most >= entry.count {
        return Some(entry.count);
    }
    tell(state, owner, too_many, planet_id, vec![planet_id]);
    Some(most).filter(|most| *most > 0)
}

/// `FBuildObject`: `count` of an item are finished. Returns whether anything
/// came of it.
fn build(
    state: &mut GameState,
    index: usize,
    owner: usize,
    entry: QueueItem,
    count: i32,
    rng: &mut Rng,
    report: &mut TurnReport,
) -> bool {
    let planet_id = state.planets[index].id;
    if entry.ship {
        let slot = u8::try_from(entry.item).unwrap_or(u8::MAX);
        if slot < FIRST_STARBASE_SLOT {
            return build_ships(state, index, owner, slot, count, report);
        }
        let up = install_starbase(state, index, owner, slot - FIRST_STARBASE_SLOT);
        if up {
            report.starbases_built.push((planet_id, slot));
        }
        return up;
    }
    match item::auto_builds(entry.item).unwrap_or(entry.item) {
        kind @ (item::MINE | item::FACTORY | item::DEFENSE) => {
            install(state, index, owner, kind, count)
        }
        item::ALCHEMY => true,
        item::TERRAFORM => {
            for _ in 0..count {
                terraform(state, index, owner);
            }
            true
        }
        item::PACKET_IRONIUM..=item::PACKET_MIXED => {
            let flung = crate::packet::fling(state, index, entry.item, count);
            report.packets_flung.extend(flung);
            true
        }
        item::PLANETARY_SCANNER_FIRST..=item::PLANETARY_SCANNER => {
            install_planetary_scanner(state, index, owner, entry.item);
            true
        }
        item::GENESIS => {
            genesis_device(state, index, owner, rng);
            true
        }
        _ => false,
    }
}

/// Mines, factories or defences, no more than the planet can have. The planet
/// says so once a year: a message of the same kind from earlier in the queue is
/// taken back and its count folded in (`FRemovePlayerMessage`).
fn install(state: &mut GameState, index: usize, owner: usize, kind: u16, count: i32) -> bool {
    let race = &state.players[owner].race;
    let planet = &mut state.planets[index];
    let (one, most) = match kind {
        item::FACTORY => (id::BUILT_FACTORY, limits::max_factories(planet, race)),
        item::MINE => (id::BUILT_MINE, limits::max_mines(planet, race)),
        _ => (id::BUILT_DEFENSE, limits::max_defenses(planet, race)),
    };
    let have = match kind {
        item::FACTORY => &mut planet.factories,
        item::MINE => &mut planet.mines,
        _ => &mut planet.defenses,
    };
    let count = n_i16(count).min(most - *have);
    if count <= 0 {
        return false;
    }
    *have += count;
    let planet_id = planet.id;
    let same = |m: &Message| {
        m.player == owner && m.object == planet_id && (m.id == one || m.id == one + 1)
    };
    let mut total = count;
    if let Some(at) = state.messages.iter().position(same) {
        let earlier = state.messages.remove(at);
        total += if earlier.id == one {
            1
        } else {
            earlier.params[0]
        };
    }
    if total > 1 {
        tell(state, owner, one + 1, planet_id, vec![total, planet_id]);
    } else {
        tell(state, owner, one, planet_id, vec![planet_id]);
    }
    true
}

/// One step of terraforming, where it does the most good.
fn terraform(state: &mut GameState, index: usize, owner: usize) {
    let player = &state.players[owner];
    let planet = &mut state.planets[index];
    let before = planet.env;
    crate::terraform::terraform_one_step(planet, &player.race, player.research.levels);
    let (planet_id, after) = (planet.id, planet.env);
    let Some(variable) = (0..3).find(|v| before[*v] != after[*v]) else {
        return;
    };
    let up = i16::from(after[variable] > before[variable]);
    let now = (variable as i16) << 8 | i16::from(after[variable]);
    let params = vec![planet_id, up, variable as i16, now];
    tell(state, owner, id::TERRAFORMED, planet_id, params);
}

/// Ships finished at a starbase: a new fleet of their own, fuelled, and with
/// the orders the planet gives. A player who has as many fleets as there can be
/// gets them added to one that is there, and without one there loses them.
fn build_ships(
    state: &mut GameState,
    index: usize,
    owner: usize,
    slot: u8,
    count: i32,
    report: &mut TurnReport,
) -> bool {
    let planet = &state.planets[index];
    if !planet.starbase {
        return false;
    }
    let (planet_id, position, route) = (planet.id, planet.position, planet.route_dest);
    let who = Builder::player(&state.players[owner]).in_tutorial(state.tutorial);
    let design = state.designs[owner].get(usize::from(slot));
    let Some(design) = design.filter(|d| d.can_be_built(&who)) else {
        let params = vec![planet_id, i16::from(slot) + 1];
        tell(state, owner, id::PLANS_LOST, planet_id, params);
        return false;
    };
    let armor = design.armor(false).unwrap_or(0);
    let fuel = design.fuel_capacity().unwrap_or(0) * count;
    let word = design_word(owner as i16, slot);
    let owned = |f: &Fleet| usize::try_from(f.owner) == Ok(owner);
    if state.fleets.iter().filter(|f| owned(f)).count() >= MOST_FLEETS {
        let of_design = |f: &Fleet| {
            let mut stacks = f.stacks.iter();
            stacks.find(|s| s.design == slot).map_or(0, |s| s.count)
        };
        let there = state.fleets.iter_mut().find(|f| {
            owned(f)
                && f.waypoints.first().map(|w| w.position) == position
                && of_design(f) < 32_766 - count
        });
        let Some(fleet) = there else {
            let params = vec![planet_id, n_i16(count), word];
            tell(state, owner, id::SHIPS_BUILT_AND_LOST, planet_id, params);
            return false;
        };
        add_ships(fleet, slot, count, armor);
        let number = fleet.id;
        let params = vec![planet_id, n_i16(count), word, number as i16];
        let object = fleet_object(number);
        tell(state, owner, id::SHIPS_BUILT_AND_MERGED, object, params);
    } else if let Some(position) = position {
        let orbiting = u16::try_from(planet_id).ok();
        let number = next_fleet_id(state, owner as i16);
        let at = state.add_fleet(Fleet {
            name: None,
            repeat_orders: false,
            marks: Default::default(),
            direction: None,
            id: number,
            owner: owner as i16,
            position,
            orbiting,
            stacks: vec![ShipStack {
                design: slot,
                count,
                damaged_pct: 0,
                damage_pct: 0,
            }],
            cargo: Cargo {
                fuel,
                ..Cargo::default()
            },
            battle_plan: 0,
            warp: None,
            waypoints: vec![Waypoint {
                position,
                target: orbiting,
                target_class: 1,
                flags: stars_formats::waypoint_flags::VALID_TASK,
                warp: 0,
                task: 0,
                transport: None,
                task_data: Vec::new(),
            }],
        });
        let mut params = vec![planet_id];
        params.extend((count > 1).then_some(n_i16(count)));
        params.push(word);
        let one = if let Some(to) = route {
            crate::turn::auto_route_fleet(state, at, planet_id);
            params.push(to);
            match state.fleets[at].waypoints.get(1) {
                Some(leg) if leg.warp > 0 => id::SHIP_BUILT_AND_ROUTED,
                _ => id::SHIP_BUILT_NOT_ROUTED,
            }
        } else {
            crate::orders::auto_fleet_order(state, at);
            id::SHIP_BUILT
        };
        let message = one + u16::from(count > 1);
        tell(state, owner, message, fleet_object(number), params);
    }
    state.designs[owner][usize::from(slot)].built += u32::try_from(count).unwrap_or(0);
    report.ships_built.push((planet_id, slot, count));
    true
}

/// New ships among those of their design in a fleet, whose damage is then spread
/// over more of them.
fn add_ships(fleet: &mut Fleet, slot: u8, count: i32, armor: i32) {
    let Some(stack) = fleet.stacks.iter_mut().find(|s| s.design == slot) else {
        fleet.stacks.push(ShipStack {
            design: slot,
            count,
            damaged_pct: 0,
            damage_pct: 0,
        });
        return;
    };
    let total = stack.count + count;
    if stack.damage_pct != 0 && stack.count != 0 && armor != 0 {
        let damaged = (stack.damaged_pct * stack.count / 100).max(1);
        let damage = armor * stack.damage_pct / 10 * damaged / 50;
        stack.damaged_pct = (damaged * 100 / total).max(1);
        let damaged = (stack.damaged_pct * total / 100).max(1);
        stack.damage_pct = damage * 5 / damaged * 100 / armor;
    } else {
        stack.damaged_pct = 0;
        stack.damage_pct = 0;
    }
    stack.count = total;
}

/// A starbase finished — `FBuildObject` (`10b8:19b2`), the `cBuilt > 0xf`
/// arm: the planet's base becomes the design in `slot` (0 to 9, the
/// player's starbase designs). A base replacing one with a smaller hull
/// number drops the ships from the planet's queue (`KillQueuedShips`,
/// `10c8:6c3a`: the ship items go, the starbase items lose their
/// progress), and it keeps the damage of the old one. Without a mass driver on
/// the new one the packets come off the queue too (`KillQueuedMassPackets`,
/// `10c8:6a52`) and the fling setting is cleared; with one, packets are to be
/// flung at its warp, a pair counting one faster, whatever was set before. The
/// owner is told (`0xcd`, or `0xce` for a base with a dock and `0xcf`
/// for one that builds any size) with the design word and the dock's size.
///
/// Returns whether a base went up — not for a design the player can no longer
/// build.
fn install_starbase(state: &mut GameState, index: usize, owner: usize, slot: u8) -> bool {
    let first = usize::from(FIRST_STARBASE_SLOT);
    let at = first + usize::from(slot);
    let who = Builder::player(&state.players[owner]).in_tutorial(state.tutorial);
    let Some(hull) = state.designs[owner]
        .get(at)
        .filter(|d| d.can_be_built(&who))
        .and_then(ShipDesign::hull)
    else {
        return false;
    };
    let planet_id = state.planets[index].id;
    let word = design_word(owner as i16, FIRST_STARBASE_SLOT + slot);
    let (message, dock) = match hull.cargo_max {
        0 => (id::STARBASE_BUILT, None),
        u16::MAX => (id::STARBASE_BUILT_ANY_SIZE, None),
        dock => (id::STARBASE_BUILT_WITH_DOCK, i16::try_from(dock).ok()),
    };
    let params = [planet_id, word].into_iter().chain(dock).collect();
    tell(state, owner, message, planet_id, params);

    let designs = &state.designs[owner];
    let planet = &mut state.planets[index];
    let old = planet.starbase_design.filter(|_| planet.starbase);
    let old = old.and_then(|old| designs.get(first + usize::from(old)));
    // A smaller base cannot finish the ships the old one was building.
    if old.is_some_and(|old| designs[at].hull_id < old.hull_id) {
        planet.drop_queued_ships();
    }
    planet.starbase = true;
    planet.starbase_design = Some(slot);
    let driver = mass_driver(planet, designs);
    if driver.warp > 0 {
        let warp = driver.warp + i32::from(driver.paired) - 4;
        planet.fling_warp = u8::try_from(warp).unwrap_or(0);
    } else {
        planet.fling_warp = 0;
        planet.fling_dest = None;
        planet.drop_queued_packets();
    }
    state.designs[owner][at].built += 1;
    true
}

/// A planetary scanner finished on a planet (`FBuildObject`, `10b8:1a5c`,
/// its `0x12..=0x1b` arm): the generic item (`0x1b`) is resolved to the
/// owner's best planetary scanner (`LookupBestPlanetaryScanner`), the
/// specific ones name theirs, and the planet's `iScanner` becomes that
/// scanner's index — Viewer 50 is 0, as the corpus's home worlds store.
/// The owner is told (`idmHasBuiltNewPlanetaryScanner`, parameters
/// `[planet, -0x8000, index]`).
fn install_planetary_scanner(state: &mut GameState, index: usize, owner: usize, item: u16) {
    let scanner = if item == item::PLANETARY_SCANNER {
        let player = &state.players[owner];
        crate::components::best_planetary_scanner(&player.race, &player.research.levels)
            .map_or(0, |p| u8::try_from(p.id - 1).unwrap_or(0))
    } else {
        u8::try_from(item - item::PLANETARY_SCANNER_FIRST).unwrap_or(0)
    };
    state.planets[index].scanner = Some(scanner);
    let planet = state.planets[index].id;
    let params = vec![planet, -0x8000, i16::from(scanner)];
    tell(state, owner, id::BUILT_PLANETARY_SCANNER, planet, params);
}

/// A Genesis Device finished (`FBuildObject`'s `0xd` arm): every player is
/// told (`idmStrongFundamentalForcesHaveRebirthed`); unless the owner is
/// Alternate Reality the mines, factories and defences are levelled and
/// the scanner lost (`iScanner` set to 31); and for each of the three
/// axes the climate — original and current alike — becomes
/// `Random(50) + Random(50) + 1` and the concentration
/// `Random(40) + Random(40) + 25`. The people stay, and so do the minerals on
/// the surface: the original empties them, and then puts back what the queue
/// left.
fn genesis_device(state: &mut GameState, index: usize, owner: usize, rng: &mut Rng) {
    let planet = state.planets[index].id;
    for player in 0..state.players.len() {
        tell(state, player, id::GENESIS_DEVICE, planet, vec![planet]);
    }
    let alternate = state.players[owner].race.is_ar();
    let planet = &mut state.planets[index];
    if !alternate {
        planet.mines = 0;
        planet.factories = 0;
        planet.defenses = 0;
        planet.scanner = None;
    }
    for axis in 0..3 {
        planet.env[axis] = i8::try_from(rng.random(50) + rng.random(50) + 1).unwrap_or(i8::MAX);
        planet.min_conc[axis] = u8::try_from(rng.random(40) + rng.random(40) + 25).unwrap_or(0);
    }
    planet.env_orig = Some(planet.env);
}

/// A message about a planet or a fleet, for its owner.
fn tell(state: &mut GameState, player: usize, id: u16, object: i16, params: Vec<i16>) {
    state.messages.push(Message {
        player,
        id,
        object,
        params,
    });
}

/// A count as a message parameter word.
fn n_i16(n: i32) -> i16 {
    i16::try_from(n).unwrap_or(i16::MAX)
}
