//! Applying the orders a player's `.x` file records.
//!
//! The order log is not a list of intentions — it is a replay of what the
//! player's client already did, and the host re-applies it verbatim to keep the
//! two in step. This module covers the cargo transfers, which are the part that
//! moves simulation state rather than settings.
//!
//! Source: the `rtLogCargoXfer8/16/32` arm of the order-log replay and
//! `ChgCargo` (`ship.c` in the reconstructed NB09 sources). See
//! `docs/formats/cargo.md`.

use stars_formats::{CargoTransferRecord, GrobjClass};

use crate::design::{DesignSlot, ShipDesign};
use crate::ground::Landing;
use crate::message::id as message_id;
use crate::planet::MINERALS;
use crate::turn::TurnOrders;
use crate::GameState;

/// Cargo kinds, in the order the transfer mask indexes them.
pub const CARGO_KINDS: usize = 5;
/// Index of colonists among the cargo kinds.
pub const COLONISTS: usize = 3;
/// Index of fuel among the cargo kinds.
pub const FUEL: usize = 4;
/// How much fuel and how much cargo a fleet is taken to have room for by a
/// player who does not know its ships (`LGetFleetStat`).
pub const UNKNOWN_ROOM: i32 = 32000;

/// Split a raw fleet id word into its owner and per-player fleet number.
///
/// The low 9 bits are the fleet number and bits 9..=12 the owner, the same
/// packing `stars_formats::FleetRecord` unpacks.
#[must_use]
pub fn split_fleet_id(word: u16) -> (i16, u16) {
    #[allow(clippy::cast_possible_wrap)] // the mask keeps this in 0..=15
    let owner = ((word >> 9) & 0x0f) as i16;
    (owner, word & 0x1ff)
}

/// One end of a transfer, resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum End {
    Planet(usize),
    /// A planet the player has only seen, by index into
    /// [`GameState::known_planets`].
    Seen(usize),
    Fleet(usize),
    /// A mineral packet or salvage, by index into [`GameState::packets`].
    Packet(usize),
    /// Jettisoned: the cargo left the source and went nowhere.
    Nowhere,
}

/// The word a transfer record names a mineral packet or salvage by: its
/// `idFull` — the kind (`ithMineralPacket`, 1) in the top three bits, the
/// owner in the four under those and the number in the low nine
/// (`FLookupOrbitingXfer`, `1038:24fa`, copies it into the `XFER`).
#[must_use]
pub fn packet_word(owner: i16, id: u16) -> u16 {
    let owner = u16::try_from(owner.max(0)).unwrap_or(0) & 0x0f;
    (1 << 13) | (owner << 9) | (id & 0x1ff)
}

/// How much a packet can hold: `ChgCargo` (`1050:6034`) caps a thing's
/// minerals at its size, so that it takes back what was taken out of it.
#[must_use]
pub fn packet_capacity(packet: &crate::packet::Packet) -> i32 {
    i32::from(packet.size) * 10
}

/// `ChgCargo` (10:3bc5) uses signed room even for an overfull packet.
/// Trying to unload to one takes the excess out instead.
pub(crate) fn change_packet(packet: &mut crate::packet::Packet, kind: usize, delta: i32) -> i32 {
    let room = packet_capacity(packet) - packet.mass();
    let Some(held) = packet.minerals.get_mut(kind) else {
        return 0;
    };
    let moved = delta.max(-i32::from(*held)).min(room);
    *held = held.wrapping_add(moved as i16);
    moved
}

fn resolve(state: &GameState, class: Option<GrobjClass>, id: u16) -> Option<End> {
    match class? {
        GrobjClass::Planet => {
            let target = i16::try_from(id).ok()?;
            let held = state.planets.iter().position(|p| p.id == target);
            let seen = || state.known_planets.iter().position(|p| p.id == target);
            held.map(End::Planet).or_else(|| seen().map(End::Seen))
        }
        GrobjClass::Fleet => {
            let (owner, number) = split_fleet_id(id);
            state
                .fleets
                .iter()
                .position(|f| f.owner == owner && f.id == number)
                .map(End::Fleet)
        }
        // A mineral packet or salvage, named by its `idFull`; any other
        // kind of thing is not a cargo end.
        GrobjClass::Thing => {
            if id >> 13 != 1 {
                return None;
            }
            state
                .packets
                .iter()
                .position(|p| packet_word(p.owner, p.id) == id)
                .map(End::Packet)
        }
        // A jettison has no destination: the cargo left the source and went
        // nowhere.
        GrobjClass::None => Some(End::Nowhere),
    }
}

/// Change one cargo kind on one object, returning how much actually moved.
///
/// This is `ChgCargo`. It clamps twice: an object can never give more than it
/// holds, and a fleet can never take more than it has room for. A planet has no
/// capacity limit and no fuel — `ChgCargo` returns 0 outright for fuel on a
/// planet, which is why a fuel transfer to a planet silently does nothing. A
/// packet carries minerals only, and takes no more than
/// [`packet_capacity`] allows.
fn chg_cargo(state: &mut GameState, end: End, kind: usize, mut delta: i32) -> i32 {
    if delta == 0 {
        return 0;
    }
    match end {
        End::Nowhere => 0,
        End::Packet(index) => change_packet(&mut state.packets[index], kind, delta),
        End::Planet(index) | End::Seen(index) => {
            let planet = match end {
                End::Seen(_) => &mut state.known_planets[index],
                _ => &mut state.planets[index],
            };
            if kind == FUEL {
                return 0;
            }
            let current = if kind == COLONISTS {
                planet.pop
            } else if kind < MINERALS {
                planet.surface_min[kind]
            } else {
                return 0;
            };
            if current + delta < 0 {
                delta = -current;
            }
            if kind == COLONISTS {
                planet.pop += delta;
            } else {
                planet.surface_min[kind] += delta;
            }
            delta
        }
        End::Fleet(index) => {
            let designs = state
                .designs
                .get(usize::try_from(state.fleets[index].owner).unwrap_or(usize::MAX))
                .cloned()
                .unwrap_or_default();
            let fleet = &mut state.fleets[index];
            let current = match kind {
                FUEL => fleet.cargo.fuel,
                COLONISTS => fleet.cargo.colonists,
                k if k < MINERALS => fleet.cargo.minerals[k],
                _ => return 0,
            };
            if current + delta < 0 {
                delta = -current;
            }
            // A player knows the ships of their own fleets only
            // (`FLEET.det`): `LGetFleetStat` takes any other to hold
            // 32,000 of each, and `ChgCargo` moves nobody on or off it.
            let unknown = state
                .viewer
                .is_some_and(|me| usize::try_from(fleet.owner) != Ok(me));
            if unknown && kind == COLONISTS {
                delta = 0;
            }
            let (tank, hold) = if unknown {
                (UNKNOWN_ROOM, UNKNOWN_ROOM)
            } else {
                (
                    fleet.fuel_capacity(&designs),
                    fleet.cargo_capacity(&designs),
                )
            };
            let free = if kind == FUEL {
                tank - fleet.cargo.fuel
            } else {
                hold - fleet.cargo.mass()
            };
            if free < delta {
                delta = free;
            }
            if delta == 0 {
                return 0;
            }
            match kind {
                FUEL => fleet.cargo.fuel += delta,
                COLONISTS => fleet.cargo.colonists += delta,
                k => fleet.cargo.minerals[k] += delta,
            }
            delta
        }
    }
}

/// Apply one recorded cargo transfer, returning how much of each kind moved.
///
/// A **positive** quantity means the source gains and the destination loses —
/// a fleet listed as the source with `+25` colonists has loaded 25 from the
/// planet. See [`stars_formats::CargoTransferRecord`].
///
/// The replay makes two passes over the five kinds, applying every negative
/// before every positive, so that room freed by unloading is available to
/// whatever loads afterwards. Each side is applied on the *opposite* pass from
/// the other, and if one side moves less than asked — a full hold, a packet
/// somebody else emptied — the other is held to that smaller amount and the
/// player told (`FRunLogRecord`; `9:6694` in 2.60i). What the destination of an
/// unload has no room for is lost.
///
/// Colonists put down on a planet of somebody else's do not reach it: they join
/// the landings of `orders`, and are taken back out of those.
pub fn apply_cargo_transfer(
    state: &mut GameState,
    record: &CargoTransferRecord,
    orders: &mut TurnOrders,
) -> [i32; CARGO_KINDS] {
    let Some(source) = resolve(state, record.source_class, record.source) else {
        return [0; CARGO_KINDS];
    };
    let destination =
        resolve(state, record.destination_class, record.destination).unwrap_or(End::Nowhere);
    let landing = match (source, destination) {
        (End::Fleet(fleet), End::Planet(planet)) => {
            let (fleet, planet) = (&state.fleets[fleet], &state.planets[planet]);
            (planet.owner != Some(fleet.owner)).then_some(ColonistDrop {
                planet: planet.id,
                player: fleet.owner,
                fleet: fleet.id,
                colonists: 0,
                can_colonize: planet.owner.is_some(),
            })
        }
        _ => None,
    };
    let owner = match source {
        End::Fleet(index) => Some(state.fleets[index].owner),
        End::Planet(index) => state.planets[index].owner,
        End::Seen(index) => state.known_planets[index].owner,
        End::Packet(_) | End::Nowhere => None,
    };
    let player = owner.and_then(|owner| usize::try_from(owner).ok());
    let news = &mut orders.news;
    let mut tell = |state: &GameState, id: u16, params: &[i32]| {
        let Some(player) = player else { return };
        let (object, name) = match source {
            End::Fleet(index) => {
                let word = state.fleets[index].word();
                (crate::message::fleet_object(word), word as i16)
            }
            _ => (record.source as i16, record.source as i16),
        };
        let about = if id == message_id::UNABLE_TO_TRANSFER {
            object
        } else {
            name
        };
        news.push(crate::message::Message {
            player,
            id,
            object,
            params: std::iter::once(about)
                .chain(params.iter().map(|p| *p as i16))
                .collect(),
        });
    };

    let mut wanted = record.quantities;
    let mut moved = [0i32; CARGO_KINDS];
    // A packet is written back only at the second end of the log
    // (9:6b52–6bba). The first end works on one copy for both passes.
    let mut packet = match source {
        End::Packet(i) => Some(state.packets[i].clone()),
        _ => None,
    };

    for pass in 0..2 {
        for kind in 0..CARGO_KINDS {
            let quantity = wanted[kind];
            if quantity == 0 {
                continue;
            }
            if (pass == 0) == (quantity < 0) {
                let applied = match &mut packet {
                    Some(copy) => change_packet(copy, kind, quantity),
                    None => chg_cargo(state, source, kind, quantity),
                };
                if applied != quantity {
                    wanted[kind] = applied;
                    let missing = [quantity - applied, kind as i32, quantity];
                    tell(state, message_id::UNABLE_TO_TRANSFER, &missing);
                }
                moved[kind] = applied;
                continue;
            }
            if let (COLONISTS, Some(landing)) = (kind, landing) {
                let same = |d: &&mut ColonistDrop| {
                    (d.planet, d.player) == (landing.planet, landing.player)
                };
                let mut theirs = orders.landings.iter_mut().filter(same);
                if quantity < 0 {
                    match theirs.find(|d| d.fleet == landing.fleet) {
                        Some(drop) => drop.colonists -= quantity,
                        None => orders.landings.push(ColonistDrop {
                            colonists: -quantity,
                            ..landing
                        }),
                    }
                } else {
                    let mut back = quantity;
                    for drop in theirs {
                        let taken = back.min(drop.colonists);
                        drop.colonists -= taken;
                        back -= taken;
                    }
                }
                continue;
            }
            if destination == End::Nowhere {
                continue;
            }
            let given = -chg_cargo(state, destination, kind, -quantity);
            if given == quantity {
                continue;
            }
            wanted[kind] = given;
            if matches!(destination, End::Packet(_)) {
                if given == 0 {
                    tell(state, message_id::PACKET_EMPTY, &[kind as i32]);
                } else {
                    let got = [kind as i32, given, kind as i32];
                    tell(state, message_id::PACKET_SHORT, &got);
                }
            } else {
                let missing = [given - quantity, kind as i32, -quantity];
                tell(state, message_id::UNABLE_TO_TRANSFER, &missing);
            }
        }
    }
    moved
}

/// Colonists a fleet has put down on a planet it does not own.
///
/// The order replay does not settle these as it goes. It accumulates them into
/// a `COLDROP` array and `DropColonists` resolves the lot afterwards, so that
/// several fleets landing on the same planet in one turn are weighed against
/// each other and against the defenders together rather than one at a time.
///
/// The replay's condition for recording one, from the `rtLogCargoXfer` arm:
///
/// ```c
/// if ((i == 3) && (cXfer != 0) && gd.fGeneratingTurn &&
///     (dstClass == grobjPlanet) && ((srcdst & 0x0F) == grobjFleet) &&
///     (rgxf[0].fl.iPlayer != rgxf[1].fl.iPlayer))
/// ```
///
/// — colonists only, from a fleet, onto a planet, and only when the fleet's
/// owner is not the planet's. Moving colonists onto your own planet is just
/// cargo. Only an **unload** counts (`cXfer <= 0`, the source losing).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ColonistDrop {
    /// The planet landed on.
    pub planet: i16,
    /// Whose colonists.
    pub player: i16,
    /// The fleet that put them down, by its number.
    pub fleet: u16,
    /// How many, in units of 100 as the planet stores them.
    pub colonists: i32,
    /// Whether they may settle an empty planet (`COLDROP.fCanColonize`):
    /// a waypoint task's drop may; a cargo transfer's may only where
    /// somebody already lives.
    pub can_colonize: bool,
}

/// Settle every colonist landing, the way `DropColonists` does.
///
/// Landings are grouped by planet so that rival claims on one planet are
/// resolved together — see [`crate::ground::resolve_landings`], which holds the
/// weights and the winner rule. Returns the planets whose ownership or
/// population changed.
pub fn resolve_colonist_drops(state: &mut GameState, drops: &[ColonistDrop]) -> Vec<i16> {
    resolve_colonist_drops_with(state, drops, None)
}

/// [`resolve_colonist_drops`], with a generator for the wreckage a taken
/// planet yields (`ITechLearnATech`, called by `DropColonists` with the
/// loser's six levels as what was seen). Without one nothing is learned.
pub fn resolve_colonist_drops_with(
    state: &mut GameState,
    drops: &[ColonistDrop],
    mut rng: Option<&mut crate::rng::Rng>,
) -> Vec<i16> {
    use crate::ground::{Ground, Outcome};

    // In the order the landings were made, all of a planet's with its first.
    let mut planets: Vec<i16> = Vec::new();
    for drop in drops.iter().filter(|d| d.colonists != 0) {
        if !planets.contains(&drop.planet) {
            planets.push(drop.planet);
        }
    }

    let mut changed = Vec::new();
    for id in planets {
        let Some(index) = state.planets.iter().position(|p| p.id == id) else {
            continue;
        };
        let landings: Vec<Landing> = drops
            .iter()
            .filter(|d| d.planet == id && d.colonists != 0)
            .map(|d| Landing {
                player: d.player,
                colonists: d.colonists,
                prt: usize::try_from(d.player)
                    .ok()
                    .and_then(|i| state.players.get(i))
                    .and_then(|p| p.race.prt()),
                can_colonize: d.can_colonize,
            })
            .collect();
        if landings.is_empty() {
            continue;
        }
        let held = state.planets[index].pop;
        let owner = state.planets[index].owner;
        let owner_player = owner
            .and_then(|o| usize::try_from(o).ok())
            .and_then(|o| state.players.get(o));
        let defender = owner.and_then(|owner| {
            let prt = owner_player.and_then(|p| p.race.prt());
            (held > 0).then_some((owner, held, prt))
        });
        let pct_survive = owner_player.map_or(1.0, |p| {
            crate::bombing::pct_survive(&state.planets[index], &p.race, p.research.levels).0
        });
        let ground = Ground {
            id,
            defender,
            starbase: state.planets[index].starbase,
            pct_survive,
        };

        let resolution = crate::ground::resolve_landings(ground, &landings);
        state.messages.extend(resolution.messages);
        let winner = match resolution.outcome {
            Outcome::Nothing => {
                // The landings that died on the way down are off the count.
                let planet = &mut state.planets[index];
                planet.pop = held.max(0);
                continue;
            }
            Outcome::Annihilated { loser } => {
                if loser.is_some() {
                    let claim_adjuster =
                        owner_player.is_some_and(|p| p.race.prt() == Some(crate::race::Prt::Ca));
                    crate::bombing::uninhabit(&mut state.planets[index], claim_adjuster);
                    changed.push(id);
                } else {
                    state.planets[index].pop = held.max(0);
                }
                continue;
            }
            Outcome::Held { colonists } => {
                state.planets[index].pop = colonists;
                changed.push(id);
                continue;
            }
            Outcome::Settled { player, colonists } => {
                let planet = &mut state.planets[index];
                planet.owner = Some(player);
                planet.pop = colonists;
                player
            }
            Outcome::Taken {
                player,
                colonists,
                loser,
            } => {
                let loser_tech = usize::try_from(loser)
                    .ok()
                    .and_then(|o| state.players.get(o))
                    .map(|p| p.research.levels);
                let claim_adjuster =
                    owner_player.is_some_and(|p| p.race.prt() == Some(crate::race::Prt::Ca));
                crate::bombing::uninhabit(&mut state.planets[index], claim_adjuster);
                let planet = &mut state.planets[index];
                planet.owner = Some(player);
                planet.pop = colonists;
                // The loser's technology is the wreckage.
                if let (Some(rng), Some(loser_tech), Ok(who)) =
                    (rng.as_deref_mut(), loser_tech, usize::try_from(player))
                {
                    crate::ground::learn_from_battle(
                        state,
                        who,
                        [-1, id],
                        crate::message::id::WRECKAGE_BOOSTED_RESEARCH,
                        loser_tech,
                        [0; 13],
                        rng,
                    );
                }
                player
            }
        };
        changed.push(id);
        // A planet that changes hands starts on its new owner's default
        // queue, not an empty one.
        apply_default_queue(state, index);
        let Ok(who) = usize::try_from(winner) else {
            continue;
        };
        // An Alternate Reality race lives on its starbase: a Starter
        // Colony appears with the landing, whole and counted as built.
        let alternate = state
            .players
            .get(who)
            .is_some_and(|p| p.race.prt() == Some(crate::race::Prt::Ar));
        if alternate {
            let planet = &mut state.planets[index];
            planet.starbase = true;
            planet.starbase_design = Some(0);
            state.count_built(who, usize::from(crate::startup::FIRST_STARBASE_SLOT), 1);
        }
        // 2.60i clears the artifact before testing the game option (23:2829).
        if std::mem::take(&mut state.planets[index].artifact) && state.random_events {
            if let Some(rng) = rng.as_deref_mut() {
                let colonists = state.planets[index].pop;
                let find = crate::ground::artifact_bonus(colonists, rng);
                if let Some(player) = state.players.get_mut(who) {
                    player.research.points[find.field] =
                        player.research.points[find.field].saturating_add(find.resources);
                }
                #[allow(clippy::cast_possible_truncation)]
                state.messages.push(crate::message::Message {
                    player: who,
                    id: crate::message::id::ARTIFACT_FOUND,
                    object: crate::message::RESEARCH_OBJECT,
                    params: vec![id, find.field as i16, find.resources as i16],
                });
            }
        }
    }
    changed
}

/// Give a planet the queue its new owner starts colonies with.
///
/// A player keeps a **default production queue** (`PLAYER.zpq1`), and the game
/// hands it to a planet the moment the planet becomes theirs — settled or taken
/// — along with its "no research" flag. The two racial filters are the ones
/// `template_allows` already applies to the build list: an Alternate Reality
/// race gets no planetary installation, and a Claim Adjuster no terraforming,
/// so those entries are dropped rather than queued and skipped.
///
/// A queue that filters down to nothing leaves the planet with none at all,
/// which is what the original does when its count reaches zero.
///
/// Source: the block after the ground-combat resolution in `turn2.c`, which
/// reads `zpq1.cpq` entries as `mdIdle:6, cQuan:10`.
pub fn apply_default_queue(state: &mut GameState, planet: usize) {
    let Some(owner) = state.planets.get(planet).and_then(|p| p.owner) else {
        return;
    };
    let Some(player) = usize::try_from(owner)
        .ok()
        .and_then(|i| state.players.get(i))
    else {
        return;
    };
    let prt = player.race.prt();
    let queue: Vec<crate::production::QueueItem> = player
        .default_queue
        .items
        .iter()
        .filter(|entry| crate::ground::template_allows(prt, u16::from(entry.item)))
        .map(|entry| crate::production::QueueItem {
            count: i32::from(entry.count),
            item: u16::from(entry.item),
            ship: false,
            completion: 0,
        })
        .collect();
    let no_research = player.default_queue.no_research;

    let Some(planet) = state.planets.get_mut(planet) else {
        return;
    };
    planet.no_research = no_research;
    planet.queue = queue;
}

/// Performs the tasks on the waypoints the fleets stand at: a whole year of
/// [`execute_tasks_pass`], nothing having moved.
///
/// Returns the tasks performed and the colonist landings they caused.
pub fn execute_arrival_tasks(state: &mut GameState) -> (Vec<(u16, u8)>, Vec<ColonistDrop>) {
    let mut report = crate::turn::TurnReport::default();
    let mut all_drops = Vec::new();
    let mut rng = crate::rng::Rng::randomize(state.seed);
    let mut recycled = crate::dismantle::Recycled::new();
    for fleet in &mut state.fleets {
        fleet.marks.here_all_turn = true;
    }
    for pass in 1..=4 {
        let drops = execute_tasks_pass(state, pass, &mut rng, &mut recycled, &mut report);
        all_drops.extend(drops);
    }
    (report.tasks_done, all_drops)
}

/// One of `SatisfyOrders`' four passes over every fleet's current
/// waypoint (`10b0:6798`; `22:3ec2` in 2.60i, `iPass` 1 to 4: two before the
/// fleets move, two after). Which task acts on which pass:
///
/// | task | passes |
/// |---|---|
/// | Transport | every one — the odd passes unload, the even ones load |
/// | Colonize | the first it is seen on |
/// | Scrap | 1 only |
/// | Merge | 2 and 4 |
/// | Remote Mining, Lay Mines | 3 |
/// | Route, Give | 4 |
///
/// Patrol runs at the year's end. Returns the colonist landings the tasks
/// caused, which the caller settles (`DropColonists`) before the next pass.
pub fn execute_tasks_pass(
    state: &mut GameState,
    pass: u8,
    rng: &mut crate::rng::Rng,
    recycled: &mut crate::dismantle::Recycled,
    report: &mut crate::turn::TurnReport,
) -> Vec<ColonistDrop> {
    use stars_formats::task;

    let mut drops: Vec<ColonistDrop> = Vec::new();

    let mut next = 0;
    while next < state.fleets.len() {
        let index = next;
        next += 1;
        let fleet = &state.fleets[index];
        let Some(waypoint) = fleet.waypoints.first() else {
            continue;
        };
        if fleet.is_empty() || fleet.marks.skipped {
            continue;
        }
        let (number, job) = (fleet.id, waypoint.task);
        match job {
            task::MERGE => {
                if pass & 1 == 0 {
                    if merge_into_target(state, index) {
                        report.tasks_done.push((number, job));
                    }
                    cancel_task(state, index);
                }
            }
            task::SCRAP | task::COLONIZE => {
                if job == task::SCRAP && pass != 1 {
                    continue;
                }
                let (gone, landed) = crate::dismantle::dismantle(state, index, rng, recycled);
                drops.extend(landed);
                if gone {
                    report.tasks_done.push((number, job));
                }
                cancel_task(state, index);
            }
            task::ROUTE if fleet.waypoints.len() == 1 && fleet.orbiting.is_some() => {
                // A fleet with nothing beyond this waypoint, at a planet
                // of its own with a route, is sent on (any pass); one
                // with nowhere to go is given work on the last pass.
                if route_fleet(state, index) {
                    report.tasks_done.push((number, job));
                    continue;
                }
                if pass != 4 {
                    continue;
                }
                if let Some(given) = auto_fleet_order(state, index) {
                    report.tasks_done.push((number, job));
                    if given == task::MERGE {
                        merge_into_target(state, index);
                        cancel_task(state, index);
                    }
                }
            }
            task::TRANSFER => {
                if pass != 4 {
                    continue;
                }
                if let Some(theirs) = give_fleet(state, index) {
                    // Reported under the number it had while it was still
                    // the giver's.
                    report.tasks_done.push((number, job));
                    // It has come in before this one, and moved it up.
                    next += usize::from(theirs <= index);
                } else {
                    cancel_task(state, index);
                }
            }
            task::TRANSPORT => {
                let Some(outcome) =
                    crate::transport::run(state, index, crate::transport::Pass(pass))
                else {
                    continue;
                };
                drops.extend(outcome.drops);
                if outcome.acted {
                    report.tasks_done.push((number, job));
                }
                if !outcome.keep {
                    cancel_task(state, index);
                }
            }
            task::REMOTE_MINING if pass == 3 => {
                crate::turn::mine_remotely(state, index, rng, report);
            }
            // Space Demolition also lays on the way to where it is to lay.
            task::LAY_MINES | task::NONE if pass == 3 => {
                crate::turn::lay_mines(state, index, report);
            }
            _ => {}
        }
    }

    drops
}

/// The end of a task, done or not (`CancelOrder` in `SatisfyOrders`,
/// `22:5f8a` in 2.60i): a fleet with nowhere further to go has completed its
/// orders, and says so once.
pub(crate) fn cancel_task(state: &mut GameState, index: usize) {
    use crate::message::{fleet_object, id, Message};
    let fleet = &mut state.fleets[index];
    let word = fleet.word();
    let was = std::mem::replace(&mut fleet.waypoints[0].task, stars_formats::task::NONE);
    if fleet.waypoints.len() > 1 || fleet.is_empty() || was == stars_formats::task::NONE {
        return;
    }
    let done = Message {
        player: usize::try_from(fleet.owner).unwrap_or(0),
        id: id::ORDERS_COMPLETE,
        object: fleet_object(word),
        params: vec![word as i16],
    };
    state.messages.retain(|m| *m != done);
    state.messages.push(done);
}

/// Move a fleet's ships and cargo into the fleet its waypoint names.
///
/// `Merge2Fleets(dest, this, 1)` in `SatisfyOrders` (`22:4f92` in 2.60i): the
/// destination must be a **fleet** the same player owns, and must not be this
/// fleet. The one carrying the order is the one that goes.
///
/// Returns whether the merge happened; the source is left with no ships for the
/// caller to sweep up.
fn merge_into_target(state: &mut GameState, index: usize) -> bool {
    use crate::message::{fleet_object, id, Message};

    let fleet = &state.fleets[index];
    let word = fleet.word();
    let player = usize::try_from(fleet.owner).unwrap_or(0);
    let waypoint = &fleet.waypoints[0];
    let target = waypoint
        .target
        .filter(|_| waypoint.target_class == crate::fleet::grobj::FLEET);
    let mut fleets = state.fleets.iter();
    let destination = fleets.position(|f| Some(f.word()) == target && !f.is_empty());
    let refused = match destination {
        None => id::MERGE_NOT_A_FLEET,
        Some(destination) if destination == index => return false,
        Some(destination) if state.fleets[destination].owner != fleet.owner => id::MERGE_NOT_YOURS,
        Some(_) => id::MERGED,
    };
    let Some(destination) = destination.filter(|_| refused == id::MERGED) else {
        state.messages.push(Message {
            player,
            id: refused,
            object: fleet_object(word),
            params: vec![word as i16],
        });
        return false;
    };
    let into = state.fleets[destination].word();
    state.messages.push(Message {
        player,
        id: id::MERGED,
        object: fleet_object(into),
        params: vec![state.fleet_name_word(index), into as i16],
    });
    // It cannot have completed orders any more.
    state
        .messages
        .retain(|m| (m.id, m.object) != (id::ORDERS_COMPLETE, fleet_object(word)));

    let taken = state.fleets[index].clone();
    let before_into = state.fleets[destination].stacks.clone();
    let into = &mut state.fleets[destination];
    for stack in &taken.stacks {
        into.stack_mut(stack.design).count += stack.count;
    }
    for (kind, amount) in taken.cargo.minerals.iter().enumerate() {
        into.cargo.minerals[kind] += amount;
    }
    into.cargo.colonists += taken.cargo.colonists;
    into.cargo.fuel += taken.cargo.fuel;
    state.fleets[index].stacks.clear();
    // The damage follows the ships (`FleetTransferCargoBalance`).
    let (low, high) = (index.min(destination), index.max(destination));
    let (head, tail) = state.fleets.split_at_mut(high);
    let (a, b) = if index < destination {
        (&mut head[low], &mut tail[0])
    } else {
        (&mut tail[0], &mut head[low])
    };
    crate::fleet::balance_damage([a, b], [&taken.stacks, &before_into]);
    true
}

/// The slot of a design somebody gave the player before that is built like
/// `design` (`IshFindSimilarDesign`): one of their own does not count.
pub(crate) fn given_before(theirs: &[ShipDesign], design: &ShipDesign) -> Option<usize> {
    let alike = |a: &DesignSlot, b: &DesignSlot| a == b || (a.count == 0 && b.count == 0);
    let limit = usize::from(crate::startup::FIRST_STARBASE_SLOT);
    theirs.iter().take(limit).position(|d| {
        let fitted = d.slots.iter().zip(&design.slots);
        d.gift
            && d.hull_id == design.hull_id
            && d.slots.len() == design.slots.len()
            && fitted.into_iter().all(|(a, b)| alike(a, b))
    })
}

/// Give a fleet to another player.
///
/// The arm is at `10b0:932b`, on pass 4. The original checks, in this
/// order, and says why when it refuses:
///
/// * **Who gets it** is the first word of `TASKSELL`, counted among the *other*
///   players: an index at or above the giver's own is shifted up by one, so
///   the number is a position in the list of everybody else. It must land
///   on a player who is in the game and alive (`0x148`).
/// * **A computer player refuses every gift, and so does anyone who counts
///   the giver an enemy** (`0x14c`).
/// * **The fleet must not be carrying colonists** (`FLEET.rgwtMin[3]`,
///   `10b0:9436`; `0x149`). You cannot hand people over.
/// * **The receiving player must have room for the designs**, and for one
///   more fleet (512 at most). Every design the fleet uses is looked for
///   among those the recipient was given before, and only one that is not
///   there needs a free slot. If any design has nowhere to go, the
///   whole gift is refused and both are told (`0x14a`, `0x14b`).
/// * The fleet then changes hands: its stacks are renumbered to the
///   recipient's design slots, the designs they gain start with nothing
///   built, it takes the lowest fleet number they are not using, and it
///   stops where it is. Both are told (`0x14d`, `0x14e`).
///
/// The fleet they get is a new one, and the giver's is gone. Returns
/// where the new one is in the list, if there is one.
fn give_fleet(state: &mut GameState, index: usize) -> Option<usize> {
    use crate::message::{fleet_object, id, Message};
    let fleet = &state.fleets[index];
    let owner = fleet.owner;
    let word = fleet.word();
    let Ok(from) = usize::try_from(owner) else {
        return None;
    };
    let tell = |state: &mut GameState, player: usize, which: u16, params: Vec<i16>| {
        state.messages.push(Message {
            player,
            id: which,
            object: if player == from {
                fleet_object(word)
            } else {
                -1
            },
            params,
        });
    };
    let fleet_param = word as i16;
    let player_word = |p: usize| i16::try_from(p).unwrap_or(0) | 0x30;

    // 22:507f reads iPlrX from the task, not the waypoint's planet.
    // A new task's settings are zero-filled when written.
    let named = fleet
        .waypoints
        .first()?
        .task_data
        .get(..2)
        .map_or(0, |b| u16::from_le_bytes([b[0], b[1]]));
    let mut recipient = i16::try_from(named).unwrap_or(-1);
    if recipient >= owner {
        recipient += 1;
    }
    let to = usize::try_from(recipient).unwrap_or(usize::MAX);
    if to >= state.players.len() || recipient == owner || state.players[to].dead {
        tell(state, from, id::GIFT_PLAYER_DEAD, vec![fleet_param]);
        return None;
    }
    // A computer player takes nothing, nor does an enemy.
    let snubs = state.players[to].control.is_computer()
        || state.players[to].relations.get(from).copied() == Some(2);
    if snubs {
        tell(state, from, id::GIFT_SNUBBED, vec![player_word(to)]);
        return None;
    }
    // People are not a gift, and the player is told so.
    if state.fleets[index].cargo.colonists > 0 {
        tell(state, from, id::GIFT_HAS_COLONISTS, vec![fleet_param]);
        return None;
    }
    let refuse_for_room = |state: &mut GameState| {
        tell(
            state,
            from,
            id::GIFT_NO_ROOM,
            vec![fleet_param, player_word(to)],
        );
        tell(state, to, id::GIFT_NO_ROOM_THEIRS, vec![player_word(from)]);
        None
    };
    // Five hundred and twelve fleets is all a player's books hold.
    if state.fleets.iter().filter(|f| f.owner == recipient).count() >= 512 {
        return refuse_for_room(state);
    }
    let mine = state.designs.get(from).cloned().unwrap_or_default();
    if state.designs.len() <= to {
        state.designs.resize_with(to + 1, Vec::new);
    }

    // Work out where each of the fleet's designs would live, without changing
    // anything: one the recipient was given before is reused, and the rest need
    // free slots. Ship designs live below the starbase slots.
    let limit = usize::from(crate::startup::FIRST_STARBASE_SLOT);
    let theirs = &state.designs[to];
    let is_free = |slot: &usize| theirs.get(*slot).is_none_or(|d| d.hull_id < 0);
    let mut free = (0..limit).filter(is_free);
    let mut moved: Vec<(crate::fleet::ShipStack, usize)> = Vec::new();
    for stack in state.fleets[index].stacks.iter().filter(|s| s.count > 0) {
        let design = mine.get(usize::from(stack.design))?;
        let Some(slot) = given_before(theirs, design).or_else(|| free.next()) else {
            // No room for one of the designs: the whole gift is refused.
            return refuse_for_room(state);
        };
        moved.push((*stack, slot));
    }

    // Nothing has been changed until here.
    for (stack, slot) in &moved {
        let theirs = &mut state.designs[to];
        if theirs.len() <= *slot {
            theirs.resize_with(slot + 1, || ShipDesign {
                name: String::new(),
                picture: 0,
                stored_armor: 0,
                obsolete: false,
                designed: 0,
                built: 0,
                gift: false,
                hull_id: -1,
                slots: Vec::new(),
            });
        }
        if theirs[*slot].hull_id < 0 {
            theirs[*slot] = ShipDesign {
                built: 0,
                gift: true,
                ..mine[usize::from(stack.design)].clone()
            };
            if let Some(counted) = state.ships_counted.get_mut(to) {
                counted.resize(counted.len().max(slot + 1), 0);
                counted[*slot] = 0;
            }
        }
        state.count_built(to, *slot, u32::try_from(stack.count).unwrap_or(0));
    }

    let id = crate::turn::next_fleet_id(state, recipient);
    let old_name = state.fleet_name_word(index);
    let mut fleet = state.fleets[index].clone();
    state.fleets[index].marks.gone = true;
    fleet.stacks.clear();
    for (stack, slot) in &moved {
        let given = fleet.stack_mut(u8::try_from(*slot).unwrap_or(0));
        given.count += stack.count;
        given.damaged_pct = stack.damaged_pct;
        given.damage_pct = stack.damage_pct;
    }
    fleet.owner = recipient;
    fleet.id = id;
    fleet.marks = Default::default();
    fleet.heading = None;
    fleet.name = None;
    fleet.battle_plan = 0;
    fleet.repeat_orders = false;
    fleet.warp = None;
    let here = fleet.position;
    let orbiting = fleet.orbiting;
    fleet.waypoints = vec![crate::fleet::Waypoint {
        position: here,
        target: orbiting,
        target_class: if orbiting.is_some() { 1 } else { 4 },
        flags: stars_formats::waypoint_flags::VALID_TASK,
        warp: 0,
        task: stars_formats::task::NONE,
        transport: None,
        task_data: Vec::new(),
    }];
    let object = fleet_object(fleet.word());
    let at = state.add_fleet(fleet);
    let new_name = state.fleet_name_word(at);
    for (player, id, params) in [
        (from, id::GIFT_GIVEN, vec![old_name, player_word(to)]),
        (to, id::GIFT_RECEIVED, vec![player_word(from), new_name]),
    ] {
        state.messages.push(Message {
            player,
            id,
            object,
            params,
        });
    }
    Some(at)
}

/// Send a fleet on to the route its planet sets.
///
/// `AutoRouteFleet` (`1080:1e52`): the fleet must be sitting at one of its
/// owner's planets, that planet must have a route destination, and the
/// destination must be a planet this state knows where to find. The original
/// chooses the speed with `IFindIdealWarp`, including a stargate case; this
/// keeps the fleet's own warp setting.
///
/// Returns whether a leg was added.
fn route_fleet(state: &mut GameState, index: usize) -> bool {
    let fleet = &state.fleets[index];
    let owner = fleet.owner;
    if fleet.waypoints.len() != 1 {
        return false;
    }
    let Some(here) = fleet.orbiting.and_then(|id| i16::try_from(id).ok()) else {
        return false;
    };
    let Some(destination) = state
        .planets
        .iter()
        .find(|p| p.id == here && p.owner == Some(owner))
        .and_then(|p| p.route_dest)
    else {
        return false;
    };
    // `AutoRouteFleet` (`1080:1e52`) lays the leg and chooses its warp —
    // the gate, the dock, the cruising speed — with a Route task at its
    // end, so the chain goes on; and the player is told, in one of two
    // ways depending on whether the fuel will stretch.
    crate::turn::auto_route_fleet(state, index, here);
    let fleet = &state.fleets[index];
    let Some(leg) = fleet.waypoints.get(1) else {
        return false;
    };
    let which = if leg.warp == 0 {
        crate::message::id::REROUTED_SHORT_OF_FUEL
    } else {
        crate::message::id::REROUTED
    };
    let word = fleet.word();
    if let Ok(player) = usize::try_from(owner) {
        state.messages.push(crate::message::Message {
            player,
            id: which,
            object: crate::message::fleet_object(word),
            params: vec![word as i16, here, destination],
        });
    }
    true
}

/// `AutoFleetOrder` (`1080:…`, `ship2.c`): a fleet just built, or a routed one
/// that has run out of route, at a planet nobody owns — or its own, for an
/// Alternate Reality race — that carries mining robots is put to work: merged into another
/// fleet of the owner's standing on the same spot that mines less than
/// 4,000 kT a year, or set to Remote Mining on its own. With work or without,
/// it fights by the default battle plan from then on (`16:1934` in 2.60i).
/// Returns the task given, if any.
pub(crate) fn auto_fleet_order(state: &mut GameState, index: usize) -> Option<u8> {
    state.fleets[index].battle_plan = 0;
    let fleet = &state.fleets[index];
    let owner = fleet.owner;
    let owner_index = usize::try_from(owner).ok()?;
    let designs = state.designs.get(owner_index)?;
    let planet = fleet
        .orbiting
        .and_then(|id| i16::try_from(id).ok())
        .and_then(|id| state.planets.iter().find(|p| p.id == id))?;
    let alternate = state
        .players
        .get(owner_index)
        .is_some_and(|p| p.race.prt() == Some(crate::race::Prt::Ar));
    let workable = planet.owner.is_none() || (alternate && planet.owner == Some(owner));
    if !workable || crate::mining::remote_mines(designs, &fleet.stacks) == 0 {
        return None;
    }
    let partner = if planet.owner.is_none() {
        state.fleets.iter().find(|other| {
            other.owner == owner
                && other.id != fleet.id
                && !other.is_empty()
                && other.position == fleet.position
                && (1..4000).contains(&crate::mining::remote_mines(designs, &other.stacks))
        })
    } else {
        None
    };
    let (job, target) = match partner {
        Some(other) => (stars_formats::task::MERGE, Some((other.owner, other.id))),
        None => (stars_formats::task::REMOTE_MINING, None),
    };
    let waypoint = &mut state.fleets[index].waypoints[0];
    waypoint.task = job;
    if let Some((o, id)) = target {
        waypoint.target_class = crate::fleet::grobj::FLEET;
        waypoint.target = Some((u16::try_from(o).unwrap_or(0) << 9) | (id & 0x1ff));
    }
    Some(job)
}

/// Take a fleet's colonists off it to land on a planet, where
/// [`resolve_colonist_drops_with`] settles what comes of them.
pub(crate) fn unload_colonists(
    state: &mut GameState,
    fleet: usize,
    planet: i16,
) -> Option<ColonistDrop> {
    let fleet = &mut state.fleets[fleet];
    let colonists = std::mem::take(&mut fleet.cargo.colonists);
    (colonists > 0).then_some(ColonistDrop {
        planet,
        player: fleet.owner,
        fleet: fleet.id,
        colonists,
        can_colonize: true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fleet::{Cargo, Fleet, ShipStack, Waypoint};
    use crate::message::id;
    use crate::movement::Point;
    use crate::planet::Planet;
    use crate::race::Race;
    use crate::Player;
    use stars_formats::CargoTransferRecord;

    fn game() -> GameState {
        let mut state = GameState::new(0);
        state.players = vec![Player::new(Race::humanoid()), Player::new(Race::humanoid())];
        state.designs = vec![Vec::new(), Vec::new()];
        state
    }

    fn fleet(owner: i16, id: u16, cargo: Cargo) -> Fleet {
        Fleet {
            name: None,
            repeat_orders: false,
            marks: Default::default(),
            heading: None,
            id,
            owner,
            position: Point::new(0, 0),
            orbiting: Some(1),
            stacks: vec![ShipStack {
                design: 0,
                count: 1,
                damaged_pct: 0,
                damage_pct: 0,
            }],
            cargo,
            battle_plan: 0,
            warp: None,
            waypoints: vec![Waypoint {
                position: Point::new(0, 0),
                target: Some(1),
                target_class: 1,
                flags: stars_formats::waypoint_flags::VALID_TASK,
                warp: 0,
                task: 0,
                transport: None,
                task_data: Vec::new(),
            }],
        }
    }

    fn transfer(source: u16, destination: u16, colonists: i32) -> CargoTransferRecord {
        let mut quantities = [0i32; CARGO_KINDS];
        quantities[COLONISTS] = colonists;
        CargoTransferRecord {
            source,
            destination,
            source_class: Some(GrobjClass::Fleet),
            destination_class: Some(GrobjClass::Planet),
            mode: 0x12,
            selector: 1 << COLONISTS,
            quantities,
        }
    }

    /// Unloading colonists onto an unowned planet through a cargo
    /// transfer does **not** settle it: `DropColonists` kills colonists
    /// "forced to transport down" to a planet nobody colonised first, which
    /// only a Colonize order does.
    #[test]
    fn dropping_colonists_on_an_empty_planet_kills_them() {
        let mut state = game();
        let mut planet = Planet::unowned(1);
        planet.pop = 0;
        state.planets = vec![planet];
        state.fleets = vec![fleet(
            0,
            3,
            Cargo {
                minerals: [0; 3],
                colonists: 25,
                fuel: 0,
            },
        )];

        // Negative: the source (the fleet) loses 25.
        let mut orders = TurnOrders::default();
        let moved = apply_cargo_transfer(&mut state, &transfer(3, 1, -25), &mut orders);
        assert_eq!(moved[COLONISTS], -25);
        assert_eq!(state.planets[0].pop, 0, "they have not landed yet");
        assert_eq!(
            orders.landings,
            vec![ColonistDrop {
                planet: 1,
                player: 0,
                fleet: 3,
                colonists: 25,
                can_colonize: false,
            }]
        );

        let changed = resolve_colonist_drops(&mut state, &orders.landings);
        assert_eq!(changed, Vec::<i16>::new());
        assert_eq!(state.planets[0].owner, None);
        assert_eq!(state.planets[0].pop, 0);
        assert_eq!(state.fleets[0].cargo.colonists, 0);
        assert_eq!(
            state.messages.last().map(|m| m.id),
            Some(crate::message::id::LANDING_NOT_COLONISED)
        );
    }

    /// A Small Freighter design (hull 0, a 70 kT hold) in slot 0 of player
    /// 0's list, for a fleet that can carry something.
    fn freighter(state: &mut GameState) {
        state.designs[0] = vec![crate::design::ShipDesign {
            name: "Teamster".to_string(),
            picture: 0,
            stored_armor: 0,
            obsolete: false,
            designed: 0,
            built: 0,
            gift: false,
            hull_id: 0,
            slots: Vec::new(),
        }];
    }

    /// Minerals come off a packet or salvage into a fleet's hold, named by
    /// the thing's `idFull`, and nothing goes back in past the packet's
    /// shell. (Colonists never move on a packet — `ChgCargo` returns 0 for
    /// any kind past the minerals — which the client's dialog respects
    /// before it logs anything.)
    #[test]
    fn minerals_are_taken_from_a_packet() {
        let mut state = game();
        freighter(&mut state);
        state.planets = vec![Planet::unowned(1)];
        let mut carrier = fleet(
            0,
            3,
            Cargo {
                minerals: [0; 3],
                colonists: 5,
                fuel: 0,
            },
        );
        carrier.orbiting = None;
        state.fleets = vec![carrier];
        state.packets = vec![crate::packet::Packet {
            id: 7,
            owner: -1,
            position: Point::new(0, 0),
            target: 0x3ff,
            warp: 0,
            minerals: [12, 0, 3],
            size: 3,
            decay_rate: 0,
            moved: false,
            include: true,
            turn: 0,
        }];
        let word = packet_word(state.packets[0].owner, state.packets[0].id);
        assert_eq!(word, (1 << 13) | 7);

        // The client clamps its asking to what the packet has, as it does
        // for a planet; the replay trusts the figures.
        let mut quantities = [0i32; CARGO_KINDS];
        quantities[0] = 12;
        let record = CargoTransferRecord {
            source: 3,
            destination: word,
            source_class: Some(GrobjClass::Fleet),
            destination_class: Some(GrobjClass::Thing),
            mode: 0x82,
            selector: 1 << 0,
            quantities,
        };
        let moved = apply_cargo_transfer(&mut state, &record, &mut TurnOrders::default());
        assert_eq!(moved[0], 12);
        assert_eq!(state.packets[0].minerals, [0, 0, 3]);
        assert_eq!(state.fleets[0].cargo.minerals[0], 12);

        // Some of it back in: its size is what it was.
        assert_eq!(packet_capacity(&state.packets[0]), 30);
        quantities = [0i32; CARGO_KINDS];
        quantities[0] = -7;
        let record = CargoTransferRecord {
            selector: 1 << 0,
            quantities,
            ..record
        };
        let moved = apply_cargo_transfer(&mut state, &record, &mut TurnOrders::default());
        assert_eq!(moved[0], -7);
        assert_eq!(state.packets[0].minerals, [7, 0, 3]);

        // Reverse the ends and exchange two minerals in a full packet.
        // The first withdrawal makes room for the deposit, but only on the copy.
        state.packets[0].minerals = [7, 0, 23];
        state.fleets[0].cargo.minerals[1] = 7;
        let aboard = state.fleets[0].cargo.minerals[0];
        let reversed = CargoTransferRecord {
            source: word,
            source_class: Some(GrobjClass::Thing),
            destination: 3,
            destination_class: Some(GrobjClass::Fleet),
            mode: 0x28,
            selector: 3,
            quantities: [-7, 7, 0, 0, 0],
        };
        let moved = apply_cargo_transfer(&mut state, &reversed, &mut TurnOrders::default());
        assert_eq!(moved, reversed.quantities);
        assert_eq!(state.fleets[0].cargo.minerals[0], aboard + 7);
        assert_eq!(state.fleets[0].cargo.minerals[1], 0);
        assert_eq!(state.packets[0].minerals, [7, 0, 23]);
    }

    /// A jettison names no destination: the cargo leaves and is gone.
    #[test]
    fn a_jettison_goes_nowhere() {
        let mut state = game();
        freighter(&mut state);
        state.planets = vec![Planet::unowned(1)];
        let mut carrier = fleet(
            0,
            3,
            Cargo {
                minerals: [10, 0, 0],
                colonists: 0,
                fuel: 0,
            },
        );
        carrier.orbiting = None;
        state.fleets = vec![carrier];
        let mut quantities = [0i32; CARGO_KINDS];
        quantities[0] = -6;
        let record = CargoTransferRecord {
            source: 3,
            destination: 0xffff,
            source_class: Some(GrobjClass::Fleet),
            destination_class: Some(GrobjClass::None),
            mode: 0x42,
            selector: 1 << 0,
            quantities,
        };
        let moved = apply_cargo_transfer(&mut state, &record, &mut TurnOrders::default());
        assert_eq!(moved[0], -6);
        assert_eq!(state.fleets[0].cargo.minerals, [4, 0, 0]);
    }

    /// Moving colonists onto a planet you already own is cargo, not a landing.
    #[test]
    fn unloading_onto_your_own_planet_is_not_a_landing() {
        let mut state = game();
        let mut planet = Planet::unowned(1);
        planet.owner = Some(0);
        planet.pop = 100;
        state.planets = vec![planet];
        state.fleets = vec![fleet(
            0,
            3,
            Cargo {
                minerals: [0; 3],
                colonists: 25,
                fuel: 0,
            },
        )];

        let mut orders = TurnOrders::default();
        apply_cargo_transfer(&mut state, &transfer(3, 1, -25), &mut orders);
        assert_eq!(orders.landings, vec![], "it is their own planet");
        // The colonists still arrive; they are simply added to the population.
        assert_eq!(state.planets[0].pop, 125);
    }

    /// On a player's own machine what is given to others is there to be taken
    /// back until the year ends: a planet they have only seen shows it, and a
    /// fleet of somebody else's takes minerals whatever its ships are, but no
    /// colonists.
    #[test]
    fn a_players_own_view_takes_what_is_given_to_others() {
        let mut state = game();
        state.viewer = Some(0);
        state.designs[0] = vec![crate::startup::SHIPS[crate::startup::ship::TEAMSTER].design()];
        state.known_planets = vec![Planet::unowned(1)];
        let cargo = Cargo {
            minerals: [40, 0, 0],
            colonists: 30,
            fuel: 0,
        };
        state.fleets = vec![fleet(0, 3, cargo), fleet(1, 4, Cargo::default())];

        let mut orders = TurnOrders::default();
        apply_cargo_transfer(&mut state, &transfer(3, 1, -25), &mut orders);
        assert_eq!(orders.landings, vec![]);
        assert_eq!(state.known_planets[0].pop, 25);

        let gift = CargoTransferRecord {
            destination: (1 << 9) | 4,
            destination_class: Some(GrobjClass::Fleet),
            mode: 0x22,
            selector: 0b1001,
            quantities: [-40, 0, 0, -5, 0],
            ..transfer(3, 1, 0)
        };
        apply_cargo_transfer(&mut state, &gift, &mut orders);
        let theirs = state.fleets[1].cargo;
        assert_eq!((theirs.minerals, theirs.colonists), ([40, 0, 0], 0));
    }

    /// A fleet given away changes hands, taking its designs with it.
    #[test]
    fn a_given_fleet_changes_hands() {
        use crate::design::ShipDesign;
        use stars_formats::task;

        let mut state = game();
        state.planets = vec![Planet::unowned(1)];
        let design = ShipDesign {
            name: "Scout".to_string(),
            picture: 0,
            stored_armor: 0,
            obsolete: false,
            designed: 0,
            built: 0,
            gift: false,
            hull_id: 4,
            slots: Vec::new(),
        };
        state.designs = vec![vec![design], Vec::new()];
        let mut mine = fleet(0, 3, Cargo::default());
        mine.waypoints[0].task = task::TRANSFER;
        // Player 1, named among "everybody but me": 0 shifts up to 1.
        mine.waypoints[0].target = Some(0);
        state.fleets = vec![mine];

        let (done, _) = execute_arrival_tasks(&mut state);
        assert_eq!(done, vec![(3, task::TRANSFER)]);
        assert!(state.fleets[0].is_empty(), "the giver has it no more");
        let given = &state.fleets[1];
        assert_eq!(given.owner, 1, "player 1 has it now");
        assert_eq!(given.id, 0, "and it takes their first free number");
        // The design came with it.
        assert_eq!(state.designs[1].len(), 1);
        assert_eq!(state.designs[1][0].name, "Scout");
        assert_eq!(given.stacks[0].design, 0);
        // Both are told, each with the number the fleet has for them.
        let ids: Vec<(usize, u16, Vec<i16>)> = state
            .messages
            .iter()
            .map(|m| (m.player, m.id, m.params.clone()))
            .collect();
        assert_eq!(
            ids,
            vec![
                (0, id::GIFT_GIVEN, vec![3, 1 | 0x30]),
                (1, id::GIFT_RECEIVED, vec![0x30, 0]),
            ]
        );
    }

    /// Colonists are not a gift, and a design with nowhere to go stops the
    /// whole thing.
    #[test]
    fn a_gift_can_be_refused() {
        use crate::design::ShipDesign;
        use stars_formats::task;

        let design = |name: &str| ShipDesign {
            name: name.to_string(),
            picture: 0,
            stored_armor: 0,
            obsolete: false,
            designed: 0,
            built: 0,
            gift: false,
            hull_id: 4,
            slots: Vec::new(),
        };

        // Carrying colonists.
        let mut state = game();
        state.planets = vec![Planet::unowned(1)];
        state.designs = vec![vec![design("Scout")], Vec::new()];
        let mut mine = fleet(
            0,
            3,
            Cargo {
                minerals: [0; 3],
                colonists: 10,
                fuel: 0,
            },
        );
        mine.waypoints[0].task = task::TRANSFER;
        mine.waypoints[0].target = Some(0);
        state.fleets = vec![mine];
        let (done, _) = execute_arrival_tasks(&mut state);
        assert!(done.is_empty(), "people are not a gift");
        assert_eq!(state.fleets[0].owner, 0);

        // The recipient's design list is full.
        let mut state = game();
        state.planets = vec![Planet::unowned(1)];
        let full: Vec<ShipDesign> = (0..16).map(|i| design(&format!("theirs {i}"))).collect();
        state.designs = vec![vec![design("Scout")], full];
        let mut mine = fleet(0, 3, Cargo::default());
        mine.waypoints[0].task = task::TRANSFER;
        mine.waypoints[0].target = Some(0);
        state.fleets = vec![mine];
        let (done, _) = execute_arrival_tasks(&mut state);
        assert!(done.is_empty(), "nowhere to put the design");
        assert_eq!(state.fleets[0].owner, 0);
        assert_eq!(state.designs[1].len(), 16, "and nothing was copied in");
        let ids: Vec<(usize, u16, Vec<i16>)> = state
            .messages
            .iter()
            .map(|m| (m.player, m.id, m.params.clone()))
            .collect();
        assert_eq!(
            ids,
            vec![
                (0, id::GIFT_NO_ROOM, vec![3, 1 | 0x30]),
                (1, id::GIFT_NO_ROOM_THEIRS, vec![0x30]),
                (0, id::ORDERS_COMPLETE, vec![3]),
            ]
        );

        // A computer player, or an enemy, snubs it.
        for (computer, enemy) in [(true, false), (false, true)] {
            let mut state = game();
            state.planets = vec![Planet::unowned(1)];
            state.designs = vec![vec![design("Scout")], Vec::new()];
            if computer {
                state.players[1].control = crate::ai::Control::Computer {
                    personality: None,
                    skill_bits: 0,
                };
            }
            if enemy {
                state.players[1].relations = vec![2, 0];
            }
            let mut mine = fleet(0, 3, Cargo::default());
            mine.waypoints[0].task = task::TRANSFER;
            mine.waypoints[0].target = Some(0);
            state.fleets = vec![mine];
            let (done, _) = execute_arrival_tasks(&mut state);
            assert!(done.is_empty(), "snubbed");
            assert_eq!(state.fleets[0].owner, 0);
            assert_eq!(
                state.messages.first().map(|m| (m.id, m.params.clone())),
                Some((id::GIFT_SNUBBED, vec![1 | 0x30]))
            );
        }

        // A dead player takes nothing.
        let mut state = game();
        state.planets = vec![Planet::unowned(1)];
        state.designs = vec![vec![design("Scout")], Vec::new()];
        state.players[1].dead = true;
        let mut mine = fleet(0, 3, Cargo::default());
        mine.waypoints[0].task = task::TRANSFER;
        mine.waypoints[0].target = Some(0);
        state.fleets = vec![mine];
        let (done, _) = execute_arrival_tasks(&mut state);
        assert!(done.is_empty());
        assert_eq!(
            state.messages.first().map(|m| (m.id, m.params.clone())),
            Some((id::GIFT_PLAYER_DEAD, vec![3]))
        );
    }

    /// Patrolling has nothing to do with a planet and goes on without one, but
    /// a fleet without the parts to lay mines or to mine is relieved of it.
    #[test]
    fn a_deep_space_task_survives_the_arrival_pass() {
        use stars_formats::task;

        for (job, left) in [
            (task::LAY_MINES, task::NONE),
            (task::PATROL, task::PATROL),
            (task::REMOTE_MINING, task::NONE),
        ] {
            let mut state = game();
            state.planets = vec![Planet::unowned(1)];
            let mut mine = fleet(0, 3, Cargo::default());
            mine.orbiting = None;
            mine.waypoints[0].task = job;
            state.fleets = vec![mine];

            let (done, _) = execute_arrival_tasks(&mut state);
            assert!(done.is_empty(), "task {job} does nothing here");
            assert_eq!(state.fleets[0].waypoints[0].task, left, "task {job}");
        }
    }

    /// A Merge task moves the fleet into the one its waypoint names, and the
    /// fleet carrying the order is the one that goes.
    #[test]
    fn a_merge_task_folds_the_fleet_into_its_target() {
        use stars_formats::task;

        let mut state = game();
        state.planets = vec![Planet::unowned(1)];
        let mut mine = fleet(
            0,
            3,
            Cargo {
                minerals: [10, 0, 0],
                colonists: 5,
                fuel: 20,
            },
        );
        mine.waypoints[0].task = task::MERGE;
        mine.waypoints[0].target = Some(7);
        mine.waypoints[0].target_class = 2; // a fleet, not planet 7
        let other = fleet(0, 7, Cargo::default());
        state.fleets = vec![mine, other];

        let (done, _) = execute_arrival_tasks(&mut state);
        assert_eq!(done, vec![(3, task::MERGE)]);
        assert!(state.fleets[0].is_empty(), "the merging fleet is gone");
        let survivor = &state.fleets[1];
        assert_eq!(survivor.id, 7);
        assert_eq!(survivor.stacks[0].count, 2);
        assert_eq!(survivor.cargo.minerals[0], 10);
        assert_eq!(survivor.cargo.colonists, 5);
        assert_eq!(survivor.cargo.fuel, 20);
    }

    /// The same waypoint pointing at a *planet* with that id is not a merge:
    /// the class nibble is what tells them apart.
    #[test]
    fn a_merge_task_needs_a_fleet_target() {
        use stars_formats::task;

        let mut state = game();
        state.planets = vec![Planet::unowned(1)];
        let mut mine = fleet(0, 3, Cargo::default());
        mine.waypoints[0].task = task::MERGE;
        mine.waypoints[0].target = Some(7);
        mine.waypoints[0].target_class = 1; // planet 7
        state.fleets = vec![mine, fleet(0, 7, Cargo::default())];

        let (done, _) = execute_arrival_tasks(&mut state);
        assert!(done.is_empty());
        assert_eq!(state.fleets.len(), 2);
        assert_eq!(state.fleets[0].waypoints[0].task, task::NONE, "order spent");
    }

    /// Scrapped ships leave a share of what they cost, and all of their cargo:
    /// more at a starbase, and more again for Ultimate Recycling.
    #[test]
    fn a_scrap_task_recovers_minerals() {
        use crate::race::lrt;
        use stars_formats::task;

        for (starbase, recycling, share, of) in [
            (false, false, 1, 3),
            (true, false, 4, 5),
            (false, true, 9, 20),
            (true, true, 9, 10),
        ] {
            let mut state = game();
            if recycling {
                state.players[0].race.lrt_bits |= 1 << lrt::ULTIMATE_RECYCLING;
            }
            let cost = scout().cost().expect("a hull cost");
            state.designs = vec![vec![scout()], Vec::new()];
            let mut planet = Planet::unowned(1);
            planet.owner = Some(0);
            planet.starbase = starbase;
            state.planets = vec![planet];

            let mut mine = fleet(
                0,
                3,
                Cargo {
                    minerals: [30, 0, 0],
                    ..Cargo::default()
                },
            );
            mine.stacks[0].count = 3;
            mine.waypoints[0].task = task::SCRAP;
            state.fleets = vec![mine];

            let (done, _) = execute_arrival_tasks(&mut state);
            assert_eq!(done, vec![(3, task::SCRAP)]);
            assert!(state.fleets[0].is_empty(), "the fleet is gone");
            let left: [i32; MINERALS] =
                std::array::from_fn(|i| 3 * cost.minerals[i] * share / of + [30, 0, 0][i]);
            assert_eq!(
                state.planets[0].surface_min, left,
                "starbase {starbase}, recycling {recycling}"
            );
        }
    }

    #[test]
    fn recycling_caps_each_fleet_but_wraps_the_planets_total() {
        let mut state = game();
        state.players[0].race.lrt_bits |= 1 << crate::race::lrt::ULTIMATE_RECYCLING;
        let mut planet = Planet::unowned(1);
        planet.owner = Some(0);
        state.planets.push(planet);
        state.designs[0] = vec![scout()];
        let mut scrap = fleet(0, 0, Cargo::default());
        scrap.orbiting = Some(1);
        scrap.stacks[0].count = 10_000;
        scrap.waypoints[0].task = stars_formats::task::SCRAP;
        state.fleets.push(scrap);
        let mut recycled = crate::dismantle::Recycled::from([(1, 20)]);
        crate::dismantle::dismantle(&mut state, 0, &mut crate::Rng::randomize(7), &mut recycled);
        assert_eq!(recycled[&1], 19);
    }

    /// Scrapped in deep space, a third of the minerals is left as salvage.
    #[test]
    fn scrapping_in_deep_space_leaves_salvage() {
        use stars_formats::task;

        let mut state = game();
        let cost = scout().cost().expect("a hull cost");
        state.designs = vec![vec![scout()], Vec::new()];
        state.planets = vec![Planet::unowned(1)];
        let mut mine = fleet(0, 3, Cargo::default());
        mine.stacks[0].count = 3;
        mine.orbiting = None;
        mine.waypoints[0].task = task::SCRAP;
        state.fleets = vec![mine];

        let (done, _) = execute_arrival_tasks(&mut state);
        assert_eq!(done, vec![(3, task::SCRAP)]);
        assert!(state.fleets[0].is_empty());
        assert_eq!(state.planets[0].surface_min, [0; MINERALS]);
        let left = cost
            .minerals
            .map(|m| i16::try_from(3 * m / 3).expect("small"));
        assert_eq!(state.packets[0].minerals, left);
    }

    /// A hull with nothing on it.
    fn scout() -> crate::design::ShipDesign {
        crate::design::ShipDesign {
            name: "Scout".to_string(),
            picture: 0,
            stored_armor: 0,
            obsolete: false,
            designed: 0,
            built: 0,
            gift: false,
            hull_id: 0,
            slots: Vec::new(),
        }
    }

    /// A Route task sends the fleet on to wherever its planet routes to.
    #[test]
    fn a_route_task_follows_the_planet() {
        use stars_formats::task;

        let mut state = game();
        let mut home = Planet::unowned(1);
        home.owner = Some(0);
        home.position = Some(Point::new(100, 100));
        home.route_dest = Some(4);
        let mut away = Planet::unowned(4);
        away.position = Some(Point::new(300, 400));
        state.planets = vec![home, away];

        let mut mine = fleet(0, 3, Cargo::default());
        mine.warp = Some(7);
        mine.waypoints[0].task = task::ROUTE;
        state.fleets = vec![mine];

        let (done, _) = execute_arrival_tasks(&mut state);
        assert_eq!(done, vec![(3, task::ROUTE)]);
        let leg = &state.fleets[0].waypoints[1];
        assert_eq!(leg.position, Point::new(300, 400));
        assert_eq!(leg.target, Some(4));
        // The warp is `AutoRouteFleet`'s own choice, not the fleet's
        // setting, and the leg carries the Route on so the chain goes on.
        assert!(leg.warp > 0);
        assert_eq!(leg.task, task::ROUTE);
        assert_eq!(
            state.fleets[0].waypoints[0].task,
            task::ROUTE,
            "2.60i keeps the route at both ends"
        );
        assert_eq!(
            state.fleets[0].waypoints.len(),
            2,
            "one new leg across all four passes"
        );
        assert!(state
            .messages
            .iter()
            .any(|m| m.id == crate::message::id::REROUTED));
    }

    /// A routed leg is as slow as the years over it stay the same, each
    /// division cut off: 72 light years are 72 / 5 / 5 = 2 at warp 5, as at 6.
    /// A gate is for a jump unharmed over the light years begun, not 260 of 250.
    #[test]
    fn a_routed_leg_is_as_slow_as_its_years_allow() {
        use crate::components::slot;

        let fitted = |hull_id, category, item| ShipDesign {
            hull_id,
            slots: vec![crate::design::DesignSlot {
                category,
                item,
                count: 1,
            }],
            ..ShipDesign::none()
        };
        for (away, gated, warp) in [
            (Point::new(166, 127), false, 5),
            (Point::new(359, 100), true, crate::stargate::WARP),
            (Point::new(359, 117), true, 6),
        ] {
            let mut state = game();
            state.designs[0] = vec![fitted(1, slot::ENGINE, 3)];
            state.designs[0].resize_with(16, ShipDesign::none);
            state.designs[0].push(fitted(32, slot::SPECIAL_SB, 0));
            let planet = |id, at| {
                let mut planet = Planet::unowned(id);
                (planet.owner, planet.position) = (Some(0), Some(at));
                planet.starbase = gated;
                planet.starbase_design = gated.then_some(0);
                planet
            };
            let home = Point::new(100, 100);
            state.planets = vec![planet(1, home), planet(4, away)];
            state.planets[0].route_dest = Some(4);
            let mut mine = fleet(0, 3, Cargo::default());
            mine.cargo.fuel = 500;
            mine.position = home;
            mine.waypoints[0].task = stars_formats::task::ROUTE;
            state.fleets = vec![mine];

            execute_arrival_tasks(&mut state);
            assert_eq!(state.fleets[0].waypoints[1].warp, warp, "to {away:?}");
        }
    }

    #[test]
    fn a_route_back_to_the_same_planet_still_gets_a_leg() {
        let mut state = game();
        let mut home = Planet::unowned(1);
        home.owner = Some(0);
        home.position = Some(Point::new(0, 0));
        home.route_dest = Some(1);
        state.planets.push(home);
        let mut ship = scout();
        ship.slots.push(DesignSlot {
            category: crate::components::slot::ENGINE,
            item: 3,
            count: 1,
        });
        state.designs[0] = vec![ship];
        let mut ours = fleet(0, 3, Cargo::default());
        ours.waypoints[0].task = stars_formats::task::ROUTE;
        state.fleets.push(ours);

        execute_arrival_tasks(&mut state);
        let legs = &state.fleets[0].waypoints;
        assert_eq!(legs.len(), 2);
        assert_eq!((legs[1].target, legs[1].warp), (Some(1), 2));
        assert_eq!(state.messages[0].id, id::REROUTED);
    }

    /// A routed fleet that arrives with mining robots at a planet nobody
    /// owns and no route on is put to work (`AutoFleetOrder`): merged into
    /// another of the owner's miners there, else set to remote mining.
    #[test]
    fn a_route_that_ends_at_an_unowned_planet_sets_the_robots_mining() {
        use stars_formats::task;

        let mut state = game();
        state.designs[0] = vec![crate::design::ShipDesign {
            name: "Miner".to_string(),
            picture: 0,
            stored_armor: 0,
            obsolete: false,
            designed: 0,
            built: 0,
            gift: false,
            hull_id: 22,
            slots: vec![crate::design::DesignSlot {
                category: crate::components::slot::MINING,
                item: 0,
                count: 1,
            }],
        }];
        let mut rock = Planet::unowned(4);
        rock.position = Some(Point::new(300, 400));
        state.planets = vec![rock];
        let mut mine = fleet(0, 3, Cargo::default());
        mine.position = Point::new(300, 400);
        mine.orbiting = Some(4);
        mine.waypoints[0].target = Some(4);
        mine.waypoints[0].task = task::ROUTE;
        mine.battle_plan = 2;
        state.fleets = vec![mine];

        let (done, _) = execute_arrival_tasks(&mut state);
        assert_eq!(done, vec![(3, task::ROUTE)]);
        assert_eq!(state.fleets[0].waypoints[0].task, task::REMOTE_MINING);
        assert_eq!(
            state.fleets[0].battle_plan, 0,
            "the default one from now on"
        );

        // With another miner of ours already there, it merges instead.
        let mut state2 = game();
        state2.designs = state.designs.clone();
        state2.planets = state.planets.clone();
        let mut other = fleet(0, 5, Cargo::default());
        other.position = Point::new(300, 400);
        other.orbiting = Some(4);
        let mut mine = fleet(0, 3, Cargo::default());
        mine.position = Point::new(300, 400);
        mine.orbiting = Some(4);
        mine.waypoints[0].target = Some(4);
        mine.waypoints[0].task = task::ROUTE;
        state2.fleets = vec![other, mine];
        let (done, _) = execute_arrival_tasks(&mut state2);
        assert_eq!(done, vec![(3, task::ROUTE)]);
        assert!(state2.fleets[1].is_empty(), "merged away");
        assert_eq!(state2.fleets[0].id, 5);
        assert_eq!(state2.fleets[0].stacks[0].count, 2);
    }

    /// A planet with no route set, or someone else's planet, routes nowhere.
    #[test]
    fn a_route_task_needs_a_route() {
        use stars_formats::task;

        let mut state = game();
        let mut home = Planet::unowned(1);
        home.owner = Some(1); // not this fleet's owner
        home.position = Some(Point::new(100, 100));
        home.route_dest = Some(4);
        state.planets = vec![home];
        let mut mine = fleet(0, 3, Cargo::default());
        mine.waypoints[0].task = task::ROUTE;
        mine.battle_plan = 2;
        state.fleets = vec![mine];

        let (done, _) = execute_arrival_tasks(&mut state);
        assert!(done.is_empty());
        assert_eq!(state.fleets[0].waypoints.len(), 1);
        assert_eq!(state.fleets[0].battle_plan, 0);
    }

    /// A Colonize task settles the planet the fleet is orbiting.
    #[test]
    fn a_colonise_task_settles_the_planet() {
        use stars_formats::task;

        let mut state = game();
        let mut planet = Planet::unowned(1);
        planet.pop = 0;
        state.planets = vec![planet];
        let mut colony_ship = scout();
        colony_ship.slots = vec![crate::design::DesignSlot {
            category: crate::components::slot::SPECIAL_M,
            item: 0,
            count: 1,
        }];
        state.designs = vec![vec![colony_ship], Vec::new()];
        let mut fleet = fleet(
            0,
            3,
            Cargo {
                minerals: [0; 3],
                colonists: 40,
                fuel: 0,
            },
        );
        fleet.waypoints[0].task = task::COLONIZE;
        state.fleets = vec![fleet];

        let (done, drops) = execute_arrival_tasks(&mut state);
        assert_eq!(done, vec![(3, task::COLONIZE)]);
        assert_eq!(drops.len(), 1);
        // The colony ship does not outlive its colony: the fleet is
        // dismantled on landing and the player told so, the way a scrapping
        // is told.
        assert!(
            state.fleets[0].is_empty(),
            "the colony fleet was dismantled"
        );
        assert_eq!(
            state.messages.iter().map(|m| m.id).collect::<Vec<_>>(),
            vec![crate::message::id::FLEET_DISMANTLED]
        );
        assert_eq!(state.messages[0].object, 1, "about the planet");
        assert_eq!(state.messages[0].params.len(), 4);

        resolve_colonist_drops(&mut state, &drops);
        assert_eq!(state.planets[0].owner, Some(0));
        assert_eq!(state.planets[0].pop, 40);
        assert_eq!(
            state.messages.last().map(|m| m.id),
            Some(crate::message::id::COLONISTS_CONTROL)
        );
    }

    #[test]
    fn settling_consumes_an_artifact_even_with_random_events_off() {
        let mut state = game();
        state.random_events = false;
        let mut planet = Planet::unowned(1);
        planet.artifact = true;
        state.planets.push(planet);
        let landing = ColonistDrop {
            planet: 1,
            player: 0,
            fleet: 3,
            colonists: 4,
            can_colonize: true,
        };
        let mut rng = crate::Rng::randomize(77);
        resolve_colonist_drops_with(&mut state, &[landing], Some(&mut rng));
        assert_eq!(state.planets[0].owner, Some(0));
        assert!(!state.planets[0].artifact);
        assert_eq!(rng, crate::Rng::randomize(77));
    }

    /// Colonising is refused where it would make no sense, and the order is
    /// still consumed.
    #[test]
    fn a_colonise_task_is_refused_on_an_owned_planet() {
        use stars_formats::task;

        let mut state = game();
        let mut planet = Planet::unowned(1);
        planet.owner = Some(1);
        planet.pop = 500;
        state.planets = vec![planet];
        let mut fleet = fleet(
            0,
            3,
            Cargo {
                minerals: [0; 3],
                colonists: 40,
                fuel: 0,
            },
        );
        fleet.waypoints[0].task = task::COLONIZE;
        state.fleets = vec![fleet];

        let (done, drops) = execute_arrival_tasks(&mut state);
        assert!(done.is_empty(), "someone else's planet is not colonised");
        assert!(drops.is_empty());
        assert_eq!(
            state.fleets[0].cargo.colonists, 40,
            "the colonists stay put"
        );
        assert_eq!(state.fleets[0].waypoints[0].task, task::NONE, "order spent");
    }

    /// A Transport task unloads what it is told to.
    #[test]
    fn a_transport_task_unloads() {
        use stars_formats::{task, ItemAction, TransportTask, XferAction};

        let mut state = game();
        let mut planet = Planet::unowned(1);
        planet.owner = Some(0);
        planet.surface_min = [0, 0, 0];
        state.planets = vec![planet];
        let mut fleet = fleet(
            0,
            3,
            Cargo {
                minerals: [50, 0, 0],
                colonists: 0,
                fuel: 0,
            },
        );
        fleet.waypoints[0].task = task::TRANSPORT;
        let mut items = [ItemAction {
            quantity: 0,
            action: XferAction::None,
        }; 5];
        items[0] = ItemAction {
            quantity: 0,
            action: XferAction::UnloadAll,
        };
        fleet.waypoints[0].transport = Some(TransportTask { items });
        state.fleets = vec![fleet];

        let (done, _) = execute_arrival_tasks(&mut state);
        assert_eq!(done, vec![(3, task::TRANSPORT)]);
        assert_eq!(state.fleets[0].cargo.minerals[0], 0);
        assert_eq!(state.planets[0].surface_min[0], 50);
    }

    /// A task in deep space is cancelled rather than performed.
    #[test]
    fn a_task_with_nowhere_to_do_it_is_cancelled() {
        use stars_formats::task;

        let mut state = game();
        let mut fleet = fleet(
            0,
            3,
            Cargo {
                minerals: [0; 3],
                colonists: 40,
                fuel: 0,
            },
        );
        fleet.orbiting = None;
        fleet.waypoints[0].task = task::COLONIZE;
        state.fleets = vec![fleet];

        let (done, drops) = execute_arrival_tasks(&mut state);
        assert!(done.is_empty());
        assert!(drops.is_empty());
        assert_eq!(state.fleets[0].waypoints[0].task, task::NONE);
    }

    /// A planet can never give more than it holds — and an impossible load
    /// destroys what it gave up, which is what the original does.
    ///
    /// For a positive quantity the destination is settled on pass 0 and the
    /// source on pass 1, so the planet hands over what it has *before* the
    /// fleet discovers it has nowhere to put it. `rgcXfer[i]` is then corrected
    /// down to what the fleet could take, but the planet is never credited
    /// back. A real client never emits a transfer its own fleet cannot hold, so
    /// the quirk does not bite in practice; it is reproduced here rather than
    /// quietly repaired.
    #[test]
    fn an_impossible_load_still_costs_the_planet() {
        let mut state = game();
        let mut planet = Planet::unowned(1);
        planet.owner = Some(0);
        planet.surface_min = [10, 0, 0];
        state.planets = vec![planet];
        state.fleets = vec![fleet(0, 3, Cargo::default())];

        // Ask to load 50 ironium from a planet that has 10. The fleet has no
        // cargo capacity without a design, so nothing moves at all.
        let mut record = transfer(3, 1, 0);
        record.quantities = [50, 0, 0, 0, 0];
        record.selector = 1;
        let moved = apply_cargo_transfer(&mut state, &record, &mut TurnOrders::default());
        assert_eq!(moved[0], 0, "with no hold the fleet loads nothing");
        assert_eq!(state.fleets[0].cargo.minerals[0], 0);
        assert_eq!(
            state.planets[0].surface_min[0], 0,
            "the planet still gave up what it had, as the original does"
        );
    }
}
