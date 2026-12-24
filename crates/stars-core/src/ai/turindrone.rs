//! The TurinDrone's turn — `DoTurinDroneAiTurn` (`1088:3670`), the
//! personality the tutorial's Berserkers use.
//!
//! The turn fits ships, fills queues and dispatches scouts, colony ships,
//! miners, haulers, mine layers and war fleets. Other opponents share the
//! research, history and production helpers. See `docs/formulas/ai.md`.

use std::collections::BTreeSet;

use crate::ai::colonise::{mark_planet, nearest_colonisable, pct_planet_opt_value, Mark};
use crate::ai::dispatch::ideal_warp;
use crate::ai::AiPersonality;
use crate::components::slot;
use crate::fleet::{grobj, Waypoint};
use crate::movement::Point;
use crate::parts::Builder;
use crate::production::QueueItem;
use crate::rng::Rng;
use crate::GameState;

/// The design slot the personality keeps its scouts in.
pub const SCOUT_SLOT: u8 = 0;
/// The design slot it keeps its colony ships in.
pub const COLONY_SLOT: u8 = 1;
/// How many colonists a colony ship is loaded with: `XferAiSupply(..., 3,
/// 0x19)`, twenty-five kT.
pub const COLONISTS_ABOARD: i32 = 25;
/// A planet's queue is only filled when it has a starbase and this many kT
/// of colonists (`rgwtMin[3] < 200` is skipped).
pub const QUEUE_MIN_POP: i32 = 200;

/// The personality's research plan, `vrgbTurinDroneRes` — the thirty-one
/// bytes at `1088:3650` that `DoTurinDroneAiTurn` hands `IroEnsureAi`
/// (`1088:36a4`). Each is a field in its top three bits and a level in its
/// low five: Propulsion 2, Construction 4, Biotechnology 4, Energy 4,
/// Weapons 5, Propulsion 6, Construction 6, Weapons 8, Energy 6,
/// Electronics 6, Propulsion 9, Biotechnology 7, Construction 8,
/// Electronics 8, Biotechnology 5 (already passed by then — the table's
/// own quirk), Construction 9, Energy 7, Electronics 10, Weapons 10,
/// Propulsion 12, Construction 11, Energy 10, Weapons 12, Electronics 13,
/// Propulsion 16, Weapons 14, Construction 15, Electronics 14,
/// Biotechnology 10, Weapons 16, Energy 14.
pub const RESEARCH_PLAN: &[u8] = &[
    0x42, 0x64, 0xa4, 0x04, 0x25, 0x46, 0x66, 0x28, 0x06, 0x86, 0x49, 0xa7, 0x68, 0x88, 0xa5, 0x69,
    0x07, 0x8a, 0x2a, 0x4c, 0x6b, 0x0a, 0x2c, 0x8d, 0x50, 0x2e, 0x6f, 0x8e, 0xaa, 0x30, 0x0e,
];
/// The share of resources the personality puts into research: the `0xf`
/// pushed for `IroEnsureAi`'s `pct` at `1088:36a4`.
pub const RESEARCH_PCT: u8 = 15;
/// What `IroEnsureAi` returns once every level of the plan is reached
/// (`1090:425a`).
pub const PLAN_DONE: usize = 0x39e;

/// What the turn did, for a test to look at.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    /// The single shuffled list used by all the planet passes (17:00fb).
    pub planet_order: Vec<i16>,
    /// Whether the last planet reached the factory count in the final pass.
    pub counted_factories: bool,
    /// Where the research plan stands: the index of the entry being worked
    /// toward, or [`PLAN_DONE`].
    pub research: usize,
    /// Fleets given a scouting leg, by fleet id, and where to.
    pub scouted: Vec<(u16, i16)>,
    /// Fleet and speed before KeepFleetsMoving changed the first leg.
    pub speed_changes: Vec<(u16, u8)>,
    /// Salvage can replace the selected fleet without changing its cached ID.
    pub(crate) stale_selection: Option<u16>,
    /// Best planet score from the most recent hauler search.
    pub(crate) hauler_score: u16,
    /// High flag bits left in the return-to-base order by the hauler search.
    pub(super) return_flags: u8,
    /// Per-planet work bytes that can overlap a later player's history.
    pub(super) planet_work: Vec<[u8; 16]>,
    /// Type 41 retains the ID in a slot after its hauler moves away.
    pub(crate) vacated: Vec<(usize, usize, u16)>,
    /// Transfers whose order or direction cannot be recovered from net cargo.
    pub(crate) transfers: Vec<stars_formats::CargoTransfer>,
    /// Whole stacks moved to surviving fleets during the merge passes.
    pub(crate) ship_transfers: Vec<stars_formats::CargoTransfer>,
    /// Cyber submits the starbase return leg before the pickup search.
    pub(crate) return_legs: Vec<(u16, Waypoint)>,
    /// Cyber rendezvous after a planet lookup: fleet, planet, scratch word.
    pub(crate) buddy_frames: Vec<(u16, u16, u16)>,
    pub(super) cyber_returns: Vec<(u16, super::cyber::ReturnFrame)>,
    pub(super) cyber_refuels: Vec<u16>,
    /// A slot-seven recall can be followed by a task-only scrap order.
    pub(super) recalled_here: Vec<u16>,
    pub(super) cyber_armadas: Vec<(u16, super::cyber::ReturnFrame)>,
    /// Fleet orders submitted before a later pass can change them.
    pub fleet_passes: Vec<Vec<crate::fleet::Fleet>>,
    /// Fleets sent to settle, by fleet id, and where.
    pub colonising: Vec<(u16, i16)>,
    /// Ships queued, as `(planet, design slot, count)`.
    pub queued: Vec<(i16, u8, i32)>,
    /// Queue as submitted by the personality, before the common passes.
    pub production: Vec<(i16, Vec<QueueItem>)>,
    /// Queue before the last production pass, for planets that pass changes.
    pub before_fill: Vec<(i16, Vec<QueueItem>)>,
    /// New bases are ordered in planet ID order before the shuffled upgrades.
    pub(crate) new_bases: Vec<(i16, Vec<QueueItem>)>,
    /// The queue submitted before the blocked-item ETA is recalculated.
    pub(crate) blocked: Vec<(i16, Vec<QueueItem>)>,
    /// Unsubmitted ETA edit on the last selected production queue.
    pub(super) selected_queue: Option<(i16, Vec<QueueItem>)>,
    /// Stations before Cyber's separate packet pass.
    pub(crate) before_packets: Vec<crate::Planet>,
    /// Designs made this turn, as `(slot, hull)`.
    pub designed: Vec<(u8, i16)>,
    /// Earlier iterations of a slot fitted more than once in a single pass.
    pub(super) replaced: Vec<(usize, crate::design::ShipDesign)>,
    pub(super) name_retries: Vec<(usize, u8)>,
    /// Slots already retired by the status scan before ship fitting starts.
    pub(crate) retired_before_fitting: Vec<u8>,
    pub(super) retired_after_merges: Vec<u8>,
    /// Direct deletions with no replacement, in fitting order.
    pub(super) failed_refits: Vec<(usize, u8)>,
    /// Fleets given the Scrap task, by fleet id.
    pub scrapped: Vec<u16>,
    /// Miners sent to dig, by fleet id, and where.
    pub mining: Vec<(u16, i16)>,
    /// Mine layers told to lay, by fleet id.
    pub laying: Vec<u16>,
    /// Haulers sent, by fleet id, and where.
    pub hauling: Vec<(u16, i16)>,
    /// Fleets merged into another at the same place, as `(gone, into)`.
    pub merged: Vec<(u16, u16)>,
    /// Armadas sent, by fleet id, and where.
    pub attacking: Vec<(u16, i16)>,
    /// Starbases queued, by planet.
    pub starbases: Vec<i16>,
    /// Mines and factories queued by `FillProductionQueue`, as
    /// `(planet, mines, factories)`.
    pub filled: Vec<(i16, i32, i32)>,
    /// Defences queued by `FQueueAiDefenses`, as `(planet, count)`.
    pub defended: Vec<(i16, i32)>,
    /// Mass drivers aimed by `FAIFling`, as `(planet, target)`.
    pub flung: Vec<(i16, i16)>,
    /// Queues unblocked by `AddMinesToBlockedQueues`, as `(planet, mines)`
    /// — `0` mines is auto alchemy put in front instead.
    pub unblocked: Vec<(i16, i32)>,
    /// Planets fortified by `FixPlanetsUnderAttack`, as
    /// `(planet, defences, alchemy)` put at the front of the queue.
    pub fortified: Vec<(i16, i32, i32)>,
    pub(super) before_defence: Vec<(i16, Vec<QueueItem>)>,
    /// Fleets split by `SplitOutShdefs`, as `(fleet, new fleet)`.
    pub split: Vec<(u16, u16)>,
    /// Split-off fleets before the orders pass modifies their copied routes.
    pub(crate) split_fleets: Vec<crate::fleet::Fleet>,
    /// Fleets whose stale orders the first pass cut, by fleet id.
    pub cleaned: Vec<u16>,
    /// Fleets sent to drop their colonists on somebody's planet and head
    /// for the nearest starbase, as `(fleet, planet)`.
    pub dropping: Vec<(u16, i16)>,
}

impl Report {
    pub(super) fn queue_groups(
        &mut self,
        planet: &mut crate::Planet,
        ships: &[(u8, i32)],
        items: &[(u16, i32)],
    ) {
        if items.is_empty() && ships.is_empty() {
            return;
        }
        for &(item, count) in items {
            planet.queue.push(QueueItem {
                item,
                count,
                ship: false,
                completion: 0,
            });
        }
        for &(slot, count) in ships {
            planet.queue.push(QueueItem {
                item: u16::from(slot),
                count,
                ship: true,
                completion: 0,
            });
            self.queued.push((planet.id, slot, count));
        }
        self.production.push((planet.id, planet.queue.clone()));
    }

    pub(super) fn queue(&mut self, planet: &mut crate::Planet, ships: &[(u8, i32)]) {
        if ships.is_empty() {
            return;
        }
        for &(design, count) in ships {
            // TurinDrone pushes layers and bombers as one group
            // (17:29ca, 17:2db9). Rototill submits only slot 1.
            let grouped = matches!(design, 12..=14);
            for _ in 0..if grouped { 1 } else { count } {
                planet.queue.push(QueueItem {
                    count: if grouped { count } else { 1 },
                    item: u16::from(design),
                    ship: true,
                    completion: 0,
                });
            }
            self.queued.push((planet.id, design, count));
        }
        self.production.push((planet.id, planet.queue.clone()));
    }

    pub(super) fn start(state: &GameState, player: usize, rng: &mut Rng) -> Self {
        let mut report = Self::default();
        if state.players.get(player).is_some_and(|p| !p.dead) {
            let owned: Vec<_> = state
                .planets
                .iter()
                .filter(|p| p.owner.and_then(|n| usize::try_from(n).ok()) == Some(player))
                .map(|p| p.id)
                .collect();
            report.planet_order = super::planet_order(&owned, rng, !state.tutorial);
        }
        report
    }
}

/// Run the personality's turn for `player`, as the host does before the
/// year is generated. The orders it gives are written straight into the
/// state, which is what replaying the AI's log would do.
pub fn turn(state: &mut GameState, player: usize, rng: &mut Rng) -> Report {
    turn_as(
        state,
        player,
        rng,
        &crate::ai::personality::Profile::of(AiPersonality::TurinDrone),
    )
}

/// `DoMaidAiTurn` (19:0000). Mode seven has no ship plan, but fits bases
/// and dispatches idle scouts and colony hulls before the shared speed pass.
pub fn basic_turn(
    state: &mut GameState,
    player: usize,
    rng: &mut Rng,
    profile: &crate::ai::personality::Profile,
) -> Report {
    let mut report = Report::start(state, player, rng);
    let Some(me) = i16::try_from(player).ok() else {
        return report;
    };
    if state.players.get(player).is_none_or(|p| p.dead) {
        return report;
    }
    profile.observe(state, player);
    if let Some(bases) = profile.starbases {
        bases.refresh(state, player, rng, &mut report);
    }
    report.research = ensure_research(
        state,
        player,
        profile.plan,
        profile.research_pct(state.turn),
    );
    let logged_share = state.players[player].research_pct;
    // 18:2923 sets the working budget even if 18:2a59 skips the order.
    if state.players[player]
        .research
        .levels
        .iter()
        .any(|&l| l < 24)
    {
        state.players[player].research_pct = profile.research_pct(state.turn);
    }
    validate_starbase_history(state, player, me, &mut report);
    let mut targets = marks(
        state,
        player,
        me,
        &state.players[player].explored,
        profile.personality,
    );
    for index in 0..state.fleets.len() {
        let fleet = &state.fleets[index];
        if fleet.owner != me || fleet.waypoints.len() != 1 {
            continue;
        }
        // 16:179f and 16:1739 test hull masks, not design numbers.
        let stacks: Vec<_> = fleet
            .stacks
            .iter()
            .filter_map(|s| {
                state.designs[player]
                    .get(usize::from(s.design))
                    .map(|d| (d, s.count))
            })
            .collect();
        let scout = stacks.iter().any(|(d, _)| (4..=6).contains(&d.hull_id));
        if !scout && !stacks.iter().any(|(d, _)| (14..=15).contains(&d.hull_id)) {
            continue;
        }
        let owned = state
            .planets
            .iter()
            .position(|p| p.owner == Some(me) && Some(p.id.unsigned_abs()) == fleet.orbiting);
        if scout && fleet.cargo.fuel < 2 && owned.is_none() {
            state.fleets[index].waypoints[0].task = stars_formats::task::SCRAP;
            continue;
        }
        // 19:01a2 tests the fifth cargo word (fuel), not colonists.
        if !scout && fleet.cargo.fuel == 0 && owned.is_none_or(|i| state.planets[i].pop < 50) {
            if owned.is_some_and(|i| state.planets[i].starbase)
                || !move_to_nearest_starbase(state, me, index, false)
            {
                state.fleets[index].waypoints[0].task = stars_formats::task::SCRAP;
            }
            continue;
        }
        let wanted = if scout {
            Mark::Unknown
        } else {
            Mark::Colonisable
        };
        let best = state
            .planets
            .iter()
            .filter_map(|p| {
                let id = usize::try_from(p.id).ok()?;
                let at = p.position?;
                let dx = i64::from(at.x) - i64::from(fleet.position.x);
                let dy = i64::from(at.y) - i64::from(fleet.position.y);
                (targets[id] == wanted).then_some((dx * dx + dy * dy, p.id, at))
            })
            .min_by_key(|entry| entry.0);
        let warp = ideal_warp(&stacks, true);
        if scout && fleet.orbiting.is_some() && rng.random(100) < 5 {
            if let Some(hole) = super::automitron::wormhole(
                &state.wormholes,
                fleet,
                best.map_or(99_999_999, |e| e.0),
                rng,
            ) {
                let f = &mut state.fleets[index];
                lay_leg(f, hole.position, 0, stars_formats::task::NONE, warp);
                f.waypoints[1].target_class = grobj::THING;
                f.waypoints[1].target = Some(hole.id | 0x4000);
                f.waypoints[1].flags = 0;
                continue;
            }
        }
        let Some((_, id, at)) = best else { continue };
        let f = &mut state.fleets[index];
        if scout {
            lay_leg(f, at, id, stars_formats::task::NONE, 4);
            report.scouted.push((f.id, id));
        } else {
            if let Some(i) = owned {
                let take = COLONISTS_ABOARD
                    .min(state.planets[i].pop)
                    .min((f.cargo_capacity(&state.designs[player]) - f.cargo.colonists).max(0));
                state.planets[i].pop -= take;
                f.cargo.colonists += take;
            }
            lay_leg(f, at, id, stars_formats::task::COLONIZE, warp);
            report.colonising.push((f.id, id));
        }
        targets[usize::from(id.unsigned_abs())] = Mark::Claimed;
    }
    basic_tasks(
        state,
        player,
        me,
        &[],
        profile.personality,
        rng,
        &mut report,
    );
    fill_production_queues(state, player, profile.personality, &mut report);
    state.players[player].research_pct = logged_share;
    report
}

/// The TurinDrone's turn run under a personality's profile — its own
/// research plan and share.
pub fn turn_as(
    state: &mut GameState,
    player: usize,
    rng: &mut Rng,
    profile: &crate::ai::personality::Profile,
) -> Report {
    turn_with_colony_count(state, player, rng, profile, 0)
}

pub(super) fn turn_with_colony_count(
    state: &mut GameState,
    player: usize,
    rng: &mut Rng,
    profile: &crate::ai::personality::Profile,
    previous_count: u32,
) -> Report {
    let mut report = Report::start(state, player, rng);
    let Some(me) = i16::try_from(player).ok() else {
        return report;
    };
    if state.players.get(player).is_none_or(|p| p.dead) {
        return report;
    }

    // What the player has seen so far: `det & 0xff > 2` on a planet record
    // is a planet that has been scanned, and the AI keeps that knowledge
    // from year to year as its file does.
    profile.observe(state, player);
    let explored = state.players[player].explored.clone();

    // `IroEnsureAi(vrgbTurinDroneRes, 31, &ishdefSBLatest, 15)`: the field
    // under study, from the personality's plan.
    if let Some(bases) = profile.starbases {
        bases.refresh(state, player, rng, &mut report);
    }
    report.research = ensure_research(
        state,
        player,
        profile.plan,
        profile.research_pct(state.turn),
    );
    // `ValidateStarbaseHistory`, which `IroEnsureAi` runs for the
    // personality: the planets the haulers work from.
    validate_starbase_history(state, player, me, &mut report);
    let history_count =
        i32::try_from(state.players[player].starbase_history.len()).unwrap_or(i32::MAX);

    // `MergeAllShdefs`, four times: the armada classes together (slots 4
    // to 7 and 13 to 15), the mine layers, the destroyers and the miners —
    // each fleet of ours at a place joining the first of its kind there.
    for mask in [0xe0f0u16, 0x1000, 0x0c00, 0x000c] {
        merge_all(state, me, mask, &mut report);
    }

    let mut marks = marks(state, player, me, &explored, profile.personality);
    // 17:2584 counts good empty worlds before any queue is filled.
    // A fleet claim affects its destination search, not this count.
    let race = &state.players[player].race;
    let levels = state.players[player].research.levels;
    let empty_world = state.planets.iter().any(|p| {
        p.owner.is_none()
            && explored.contains(&p.id)
            && pct_planet_opt_value(p, race, crate::terraform::optimal_env(p, race, levels)) > 0
    });
    let mut valued = valued_planets(state, player, me);

    // `CheckAiShdefStatus` over each slot range: how many ships of the
    // range exist, the newest design in it, and the recycling of old ones.
    let recycle: i16 = if state.turn < 120 {
        50
    } else if state.turn < 200 {
        70
    } else {
        100
    };
    let mut old = [false; 16];
    let scan_miners = state.players[player].research.levels[3] >= 7;
    let mut scan = |from, to| {
        let status = check_status(state, player, me, from, to, recycle, &mut old);
        report
            .retired_before_fitting
            .extend((from..=to).filter(|slot| status.retired & (1 << slot) != 0));
        status
    };
    let freighters = scan(6, 7);
    let cruisers = scan(8, 9);
    let bombers = scan(13, 14);
    let battleships = scan(4, 5);
    scan(12, 12);
    let fifteens = scan(15, 15);
    if scan_miners {
        scan(2, 3);
    }
    let destroyers = scan(10, 11);
    // `SplitOutShdefs` from turn 61: the old designs into fleets of their
    // own.
    if state.turn > 60 {
        split_out_designs(state, player, me, &old, &mut report);
    }
    // `EnsureTurinDroneShdefs` (`1088:3942`), after the status checks so a
    // design retired this year is redrawn this year: the designs the
    // personality wants in its slots, made when the tech allows.
    ensure_designs(state, player, rng, &mut report);

    // --- The planet pass: the queue at every planet with a starbase and
    // people enough.
    let colony_design = colony_design(state, player);
    let ships_of = |state: &GameState, slot: u8| -> i32 {
        state
            .fleets
            .iter()
            .filter(|f| f.owner == me)
            .flat_map(|f| f.stacks.iter())
            .filter(|s| s.design == slot)
            .map(|s| s.count)
            .sum()
    };
    let colony_ships = if state.designs[player].get(1).is_some_and(|d| d.hull_id >= 0) {
        state.ships_of(player, usize::from(COLONY_SLOT))
    } else {
        previous_count
    };
    let scout_design = state
        .designs
        .get(player)
        .and_then(|d| d.get(usize::from(SCOUT_SLOT)))
        .filter(|d| d.hull().is_some() && !d.obsolete)
        .cloned();
    let planet_count = i32::try_from(state.planets.len()).unwrap_or(0);
    let owned =
        i32::try_from(state.planets.iter().filter(|p| p.owner == Some(me)).count()).unwrap_or(0);
    let potency = potency(state.turn);
    state.ai_armada_potency = potency;
    for index in 0..state.planets.len() {
        let planet = &mut state.planets[index];
        if planet.owner != Some(me)
            || crate::hab::pct_planet_desirability(planet, &state.players[player].race) < 0
        {
            continue;
        }
        if !planet.starbase || planet.pop < QUEUE_MIN_POP {
            planet.no_research = planet.pop < QUEUE_MIN_POP;
            continue;
        }
        // A ship already in the queue and nothing more is added.
        if planet.queue.iter().any(|q| q.ship && q.item < 16) {
            continue;
        }
        let id = planet.id;
        let mut added: Vec<(u8, i32)> = Vec::new();
        if state.turn == 0 {
            // One scout per thirty planets, per hundred past a hundred and
            // ninety: `for (n = cPlanMax; n > 0; n -= n < 191 ? 30 : 100)`.
            if scout_design.is_some() {
                let mut left = planet_count;
                let mut scouts = 0;
                while left > 0 {
                    scouts += 1;
                    left -= if left < 191 { 30 } else { 100 };
                }
                added.push((SCOUT_SLOT, scouts));
            }
        } else if let Some(scout) = scout_design.as_ref().filter(|d| d.hull_id == 5) {
            // A Frigate scout, while fewer than `min(cPlanMax/4, 32)` exist
            // and the built count divided by ten is below the live
            // count (unsigned DIV at 17:2806, compare at 17:2809).
            let limit = (planet_count / 4).min(32);
            let existing = ships_of(state, SCOUT_SLOT);
            if existing < limit && i64::from(scout.built / 10) < i64::from(existing) {
                added.push((SCOUT_SLOT, 1));
            }
        }
        // A cruiser: Propulsion past 4 (`rgTech + 2`), and fewer than the
        // larger of a tenth of the planets owned and twice the starbase
        // history's entries, or under ten sevenths of that with one roll
        // in four.
        let want_cruisers = (owned / 10).max(history_count * 2);
        if levels[2] > 4 {
            if let Some(latest) = cruisers.latest {
                let count = cruisers.count;
                if count < want_cruisers || (count < want_cruisers * 10 / 7 && rng.random(4) == 0) {
                    added.push((latest, 1));
                }
            }
        }
        // 17:26b1 also counts favourable foreign planets, but only
        // as the queue pass reaches them in planet-number order.
        if colony_ships < 2 && (empty_world || valued.planets.range(..id).next().is_some()) {
            // 17:28ad queues slot one without checking the free bit.
            added.push((COLONY_SLOT, 4));
        }
        // Mine layers: slot 12 live, one roll in three, the fleet of them
        // here under ten (under seventeen with one in eight), and a roll of
        // `2 × count + 1` coming up zero — three at a time.
        let layer_live = state.designs[player]
            .get(12)
            .is_some_and(|d| d.hull().is_some() && !d.obsolete);
        if layer_live && rng.random(3) == 0 {
            let here = state
                .fleets
                .iter()
                .find(|f| {
                    f.owner == me
                        && f.orbiting == Some(u16::try_from(id).unwrap_or(u16::MAX))
                        && f.stacks.iter().any(|s| s.design == 12 && s.count > 0)
                })
                .map_or(0, |f| {
                    f.stacks
                        .iter()
                        .filter(|s| s.design == 12)
                        .map(|s| s.count)
                        .sum::<i32>()
                });
            if (here < 10 || (here < 17 && rng.random(8) == 0))
                && rng.random(i16::try_from(here * 2 + 1).unwrap_or(i16::MAX)) == 0
            {
                added.push((12, 3));
            }
        }
        // 17:2a28 stops at the first potent fleet. 17:20f4 counts
        // designs 2..5 once and 6..7 twice, regardless of hull.
        if let Some(latest) = bombers.latest {
            let armada = state.fleets.iter().find(|f| {
                f.owner == me
                    && f.orbiting == Some(u16::try_from(id).unwrap_or(u16::MAX))
                    && f.stacks
                        .iter()
                        .map(|s| match s.design {
                            2..=5 => s.count,
                            6..=7 => 2 * s.count,
                            _ => 0,
                        })
                        .sum::<i32>()
                        >= i32::from(potency[0])
            });
            if armada.is_some_and(|f| {
                f.stacks
                    .iter()
                    .filter(|s| s.design == 13 || s.design == 14)
                    .map(|s| s.count)
                    .sum::<i32>()
                    >= i32::from(potency[2])
            }) {
                // 17:2db9 submits a group of four and ends this queue pass.
                added.push((latest, 4));
                report.queue(&mut state.planets[index], &added);
                continue;
            }
        }
        // Then the classes paid for out of what is left: up to five of each
        // while fewer than the limit exist, stopping at the first that
        // cannot be paid, and stopping the whole pass there.
        let mut paid = true;
        for (status, limit) in [
            (&battleships, planet_count / 24 + 4),
            (&freighters, planet_count / 12 + 8),
            (&destroyers, planet_count / 4 + 12),
            (&fifteens, planet_count / 12 + 8),
        ] {
            if !paid {
                break;
            }
            let Some(latest) = status.latest else {
                continue;
            };
            if status.count >= limit {
                continue;
            }
            let race = state.players[player].race.clone();
            let mut left = crate::ai::production::resources_available(
                &state.planets[index],
                &race,
                state.players[player].research_pct,
                i16::from(levels[0]),
            );
            let committed = crate::ai::production::committed(state, player, &state.planets[index]);
            for (have, spent) in left.iter_mut().zip(committed.iter()) {
                *have -= spent;
                if *have < 0 {
                    paid = false;
                }
            }
            if !paid {
                break;
            }
            let who = Builder::player(&state.players[player]);
            let Some(cost) = state.designs[player]
                .get(usize::from(latest))
                .and_then(|d| d.true_cost(&who))
            else {
                continue;
            };
            let mut n = 0;
            for _ in 0..5 {
                let each = [
                    cost.minerals[0],
                    cost.minerals[1],
                    cost.minerals[2],
                    cost.resources,
                ];
                let mut ok = true;
                for (have, spent) in left.iter_mut().zip(each.iter()) {
                    *have -= spent;
                    if *have < 0 {
                        ok = false;
                    }
                }
                if !ok {
                    paid = false;
                    break;
                }
                n += 1;
            }
            if n > 0 {
                added.push((latest, n));
            }
        }
        report.queue(&mut state.planets[index], &added);
    }

    // --- The fleet pass: every fleet of ours with no orders.
    let positions: Vec<(i16, Point)> = state
        .planets
        .iter()
        .filter_map(|p| p.position.map(|at| (p.id, at)))
        .collect();
    let mut worth = mineral_worth(state, &explored, marks.len());
    // The first walk over the fleets: stale orders cut, colonists dropped
    // where they would be wanted, and the miners' planets claimed.
    first_pass(state, player, me, &mut valued, &mut worth, &mut report);
    let mut drop_targets = BTreeSet::new();
    report.fleet_passes.push(
        state
            .fleets
            .iter()
            .filter(|f| f.owner == me)
            .cloned()
            .collect(),
    );
    let attackers: Vec<_> = state
        .fleets
        .iter()
        .filter(|f| f.owner == me && is_attack_fleet(state, player, f))
        .map(|f| f.id)
        .collect();
    for index in 0..state.fleets.len() {
        let fleet = &state.fleets[index];
        if fleet.owner != me || fleet.is_empty() {
            continue;
        }
        let fleet_id = fleet.id;
        let carries = |slot: u8| fleet.stacks.iter().any(|s| s.design == slot && s.count > 0);
        let has_miners = carries(2) || carries(3);
        let has_orders = fleet.waypoints.len() > 1;

        // At year 0 the starting miners, and any cruiser standing idle, are
        // recycled: the Berserkers scrap their Potato Bugs.
        if state.turn == 0 && (has_miners || (!has_orders && (carries(8) || carries(9)))) {
            let fleet = &mut state.fleets[index];
            fleet.waypoints.truncate(1);
            if let Some(first) = fleet.waypoints.first_mut() {
                first.task = stars_formats::task::SCRAP;
            }
            report.scrapped.push(fleet_id);
            continue;
        }

        // Miners: at a planet worth less than four, move to the best of the
        // rest (`LpplFindBestEnum` over `FEnumCalcMinerDest`) and dig
        // there; a claimed planet is passed over three times in four.
        if has_miners {
            let Some(here) = fleet.orbiting.and_then(|p| i16::try_from(p).ok()) else {
                continue;
            };
            let here_worth = usize::try_from(here)
                .ok()
                .and_then(|i| worth.get(i).copied())
                .unwrap_or(0);
            if here_worth >= 4 {
                continue;
            }
            let from = fleet.position;
            let mut best: Option<(u8, i64, i16, Point)> = None;
            for (id, at) in &positions {
                if *id == here {
                    continue;
                }
                let w = usize::try_from(*id)
                    .ok()
                    .and_then(|i| worth.get(i).copied())
                    .unwrap_or(0);
                let score = if w == 0 || (rng.random(100) > 0x18 && w & 0x80 != 0) {
                    0
                } else {
                    w
                };
                if score <= 1 {
                    continue;
                }
                let dx = i64::from(at.x) - i64::from(from.x);
                let dy = i64::from(at.y) - i64::from(from.y);
                let d2 = dx * dx + dy * dy;
                if best.is_none_or(|(s, d, _, _)| score > s || (score == s && d2 < d)) {
                    best = Some((score, d2, *id, *at));
                }
            }
            if let Some((_, _, target, at)) = best {
                // `0x1163`: the Remote Mining task, at warp 6.
                lay_leg(
                    &mut state.fleets[index],
                    at,
                    target,
                    stars_formats::task::REMOTE_MINING,
                    6,
                );
                if let Some(w) = usize::try_from(target).ok().and_then(|i| worth.get_mut(i)) {
                    *w |= 0x80;
                }
                if let Some(w) = usize::try_from(here).ok().and_then(|i| worth.get_mut(i)) {
                    *w &= 0x80;
                }
                report.mining.push((fleet_id, target));
            }
            continue;
        }
        if has_orders {
            continue;
        }
        let designs = state.designs.get(player).cloned().unwrap_or_default();
        let is_colony = fleet
            .stacks
            .iter()
            .any(|s| Some(s.design) == colony_design && s.count > 0);
        let stacks: Vec<(&crate::design::ShipDesign, i32)> = fleet
            .stacks
            .iter()
            .filter_map(|s| designs.get(usize::from(s.design)).map(|d| (d, s.count)))
            .collect();
        let warp = ideal_warp(&stacks, true);
        let from = fleet.position;
        let fleet_id = fleet.id;

        if is_colony {
            let owned = fleet
                .orbiting
                .and_then(|p| i16::try_from(p).ok())
                .and_then(|p| state.planets.iter().position(|q| q.id == p))
                .filter(|&p| state.planets[p].owner == Some(me));
            // 17:35bf: an empty colonizer needs an owned world with 50
            // population units. Otherwise wait at a base, send a ship with
            // a better engine home, or scrap it at its current waypoint.
            if fleet.cargo.colonists == 0 && owned.is_none_or(|i| state.planets[i].pop < 50) {
                if !owned.is_some_and(|i| state.planets[i].starbase)
                    && !(designs[usize::from(COLONY_SLOT)]
                        .slots
                        .first()
                        .is_some_and(|s| s.item > 2)
                        && move_to_nearest_starbase(state, me, index, false))
                {
                    state.fleets[index].waypoints[0].task = stars_formats::task::SCRAP;
                    report.scrapped.push(fleet_id);
                }
                continue;
            }
            if let Some(planet) = owned {
                let want = (COLONISTS_ABOARD - state.fleets[index].cargo.colonists).max(0);
                let take = want.min(state.planets[planet].pop);
                state.planets[planet].pop -= take;
                state.fleets[index].cargo.colonists += take;
            }
            let candidates: Vec<(i16, (i32, i32), Mark)> = positions
                .iter()
                .map(|(id, at)| {
                    let mark = usize::try_from(*id)
                        .ok()
                        .and_then(|i| marks.get(i).copied())
                        .unwrap_or(Mark::Unknown);
                    (*id, (i32::from(at.x), i32::from(at.y)), mark)
                })
                .collect();
            let Some(target) =
                nearest_colonisable((i32::from(from.x), i32::from(from.y)), &candidates)
            else {
                // 17:36b9 falls back to the nearest habitable foreign
                // colony without a base. A drop sets bit 7, so the next
                // ship no longer sees the exact value 1 at 17:3cb5.
                let source = state.fleets[index]
                    .orbiting
                    .and_then(|id| {
                        state
                            .planets
                            .iter()
                            .find(|p| p.id.unsigned_abs() == id && p.owner == Some(me))
                    })
                    .or_else(|| {
                        state
                            .planets
                            .iter()
                            .find(|p| p.owner == Some(me) && p.homeworld)
                    });
                if let Some(origin) = source.and_then(|p| p.position) {
                    let closest = state
                        .planets
                        .iter()
                        .filter(|p| {
                            valued.planets.contains(&p.id)
                                && !p.starbase
                                && !drop_targets.contains(&p.id.unsigned_abs())
                        })
                        .filter(|p| {
                            !p.owner
                                .and_then(|n| usize::try_from(n).ok())
                                .and_then(|n| state.players.get(n))
                                .is_some_and(|p| p.race.is_ar())
                        })
                        .filter_map(|p| {
                            let at = p.position?;
                            let dx = i64::from(at.x) - i64::from(origin.x);
                            let dy = i64::from(at.y) - i64::from(origin.y);
                            Some((dx * dx + dy * dy, p.id, at))
                        })
                        .min_by_key(|v| v.0);
                    if let Some((_, id, at)) = closest {
                        // 17:36da marks the armada score too. A scout
                        // falling back to that search tests this claim.
                        drop_targets.insert(id.unsigned_abs());
                        let f = &mut state.fleets[index];
                        lay_leg(f, at, id, stars_formats::task::TRANSPORT, 6);
                        let mut items = [stars_formats::ItemAction {
                            quantity: 0,
                            action: stars_formats::XferAction::None,
                        }; 5];
                        items[3].action = stars_formats::XferAction::UnloadAll;
                        f.waypoints[1].transport = Some(stars_formats::TransportTask { items });
                    }
                }
                continue;
            };
            if let Some(at) = positions
                .iter()
                .find(|(id, _)| *id == target)
                .map(|(_, at)| *at)
            {
                lay_leg(
                    &mut state.fleets[index],
                    at,
                    target,
                    stars_formats::task::COLONIZE,
                    warp,
                );
                // `vlpbAiPlanet[+15] = 4`: claimed, for the colony ships
                // after this one.
                if let Some(mark) = usize::try_from(target).ok().and_then(|i| marks.get_mut(i)) {
                    *mark = Mark::Claimed;
                }
                report.colonising.push((fleet_id, target));
            }
            continue;
        }

        // 17:32b7 sets both the duration and repeat count to five.
        let only_layers = fleet.stacks.iter().all(|s| s.design == 12);
        if only_layers && carries(12) {
            let fleet = &mut state.fleets[index];
            if fleet.waypoints.len() == 1 && fleet.waypoints[0].task == stars_formats::task::NONE {
                fleet.waypoints[0].task = stars_formats::task::LAY_MINES;
                fleet.waypoints[0].task_data = vec![5, 0, 5, 0];
                report.laying.push(fleet_id);
            }
            continue;
        }
        // An armada — bombers aboard (slots 13, 14): waits at an own
        // starbase until it holds `potency[2]` bombers and `potency[1]`
        // battleships, stays at a foreign planet unless an enemy warship
        // is there too, and otherwise goes for the best of the other
        // players' planets by `FEnumCalcArmadaDest`.
        if carries(13) || carries(14) {
            if let Some(target) = target_armada(state, player, me, index, &potency, rng) {
                report.attacking.push((fleet_id, target));
            }
            continue;
        }
        // The haulers (slots 8 and 9): `IdTargetFreighter`.
        if carries(8) || carries(9) {
            // 17:2e37 walks the shuffled list until it finds a base.
            // If it runs out, SI still holds the last planet, not the
            // end pointer tested at 17:2e59.
            let Some(first_starbase) = report
                .planet_order
                .iter()
                .copied()
                .find(|id| state.planets.iter().any(|p| p.id == *id && p.starbase))
                .or_else(|| report.planet_order.last().copied())
            else {
                break;
            };
            let home = state.players[player]
                .starbase_history
                .iter()
                .find(|e| e.fleets.contains(&fleet_id))
                .map_or(first_starbase, |e| e.planet);
            if let Some(target) =
                target_freighter(state, player, me, index, &worth, home, &valued, &mut report)
            {
                report.hauling.push((fleet_id, target));
            }
            continue;
        }
        // The scouts and the destroyers (slots 0, 10 and 11) scout. A
        // fleet of battleships (4, 5) or Rogues (15) with no bombers gets
        // nothing here — the routine's own ladder of `rgcsh` tests ends
        // at the mine layer — and waits to be merged with bombers
        // (`MergeAllShdefs(0xe0f0)`); `IdTargetArmada` is the Robotoid's.
        // 17:325f–3272 tests presence, including mixed fleets that
        // could not split at the 501-fleet limit (18:5be2).
        if ![SCOUT_SLOT, 10, 11].into_iter().any(carries) {
            continue;
        }
        // 17:32ca retires the original Scout hull, not its Frigate replacement.
        if carries(SCOUT_SLOT)
            && levels[3] >= 6
            && scout_design.as_ref().is_some_and(|d| d.hull_id == 4)
        {
            state.fleets[index].waypoints[0].task = stars_formats::task::SCRAP;
            report.scrapped.push(fleet_id);
            continue;
        }
        if let Some(id) = super::automitron::target_scout(
            state,
            player,
            index,
            &attackers,
            &mut marks,
            &drop_targets,
            rng,
        ) {
            report.scouted.push((fleet_id, id));
        }
    }
    // `HandleBasicAiTasks`, then `FillProductionQueue`.
    basic_tasks(
        state,
        player,
        me,
        &worth,
        profile.personality,
        rng,
        &mut report,
    );
    fill_production_queues(state, player, profile.personality, &mut report);

    report
}

/// The mark on every planet, by id.
pub(crate) fn marks(
    state: &GameState,
    player: usize,
    me: i16,
    explored: &BTreeSet<i16>,
    personality: AiPersonality,
) -> Vec<Mark> {
    let personality = Some(personality);
    let race = &state.players[player].race;
    let count = state.planets.len().max(
        state
            .planets
            .iter()
            .map(|p| usize::try_from(p.id).unwrap_or(0) + 1)
            .max()
            .unwrap_or(0),
    );
    let mut marks = vec![crate::ai::colonise::unknown_mark(personality); count];
    for planet in &state.planets {
        let Ok(at) = usize::try_from(planet.id) else {
            continue;
        };
        // 18:09ff classifies every recorded planet. Even a minimal
        // sighting is no longer unknown to a scout (18:0e44).
        if !explored.contains(&planet.id)
            && !state.players[player].minimal_sightings.contains(&planet.id)
            && planet.owner.is_none()
        {
            continue;
        }
        // `PctPlanetOptValue`: the planet as terraforming could leave it.
        let reach =
            crate::terraform::optimal_env(planet, race, state.players[player].research.levels);
        let value = pct_planet_opt_value(planet, race, reach);
        marks[at] = mark_planet(planet, me, personality, value);
    }
    // Cyber primes the search with the first fleet in the table (21:054e).
    // The search ignores its caller's own route before marking claims (18:0aa9).
    let skip = usize::from(personality == Some(AiPersonality::Cyber));
    // 18:0ac5: only Robotoid and Macinti require a colonization task.
    for fleet in state.fleets.iter().skip(skip).filter(|f| f.owner == me) {
        if let Some(next) = fleet.waypoints.get(1) {
            if next.target_class == grobj::PLANET
                && (next.task == stars_formats::task::COLONIZE
                    || !super::colonise::settles_anywhere(personality))
            {
                if let Some(at) = next.target.map(usize::from) {
                    if let Some(mark) = marks.get_mut(at) {
                        *mark = Mark::Claimed;
                    }
                }
            }
        }
    }
    marks
}

/// `IroEnsureAi` (`1090:425a`): the research settings for the year. The
/// share goes to `pct`; a player at level 24 or more in every field stops
/// researching instead. The field is the one of the first entry of `plan`
/// whose level is not yet reached, and when that level is only one away
/// the *next* field is the following entry's, so the change is queued
/// rather than lost when the level comes. Past the end of the plan the
/// player studies whichever field is lowest (the first, on a tie), and the
/// routine answers [`PLAN_DONE`].
///
/// The caller handles starbase design refresh and history validation
/// separately from the research plan.
pub(crate) fn ensure_research(state: &mut GameState, player: usize, plan: &[u8], pct: u8) -> usize {
    use crate::research::NextField;

    let Some(p) = state.players.get_mut(player) else {
        return PLAN_DONE;
    };
    // What the AI does reaches the host as a logged order (`WriteMemRt
    // 0x22`, the share and the field together). The share is written to
    // the AI's own copy of the player at once, but the order carrying it
    // is only logged with a field: always when the plan names one, and
    // with no plan only when the lowest field is not the one under study
    // — so a personality without a plan keeps its old share until its
    // field changes. The corpus shows it: the Rototill's fifteen percent
    // stands from year 0, where its code would set 0 until turn 20.
    let mut share = pct;
    if p.research.levels.iter().all(|&l| l > 23) {
        share = 0;
        p.research_pct = 0;
    }
    let decode = |entry: u8| -> (usize, u8) { (usize::from(entry >> 5).min(5), entry & 0x1f) };
    for (i, &entry) in plan.iter().enumerate() {
        let (field, level) = decode(entry);
        let have = p.research.levels[field];
        if have < level {
            p.research_pct = share;
            p.research.current_field = field;
            if i + 1 < plan.len() && have + 1 == level {
                p.research.next_field = NextField::Field(decode(plan[i + 1]).0);
            }
            return i;
        }
    }
    let lowest = (0..6).min_by_key(|&f| p.research.levels[f]).unwrap_or(0);
    if p.research.current_field != lowest {
        p.research.current_field = lowest;
        p.research_pct = share;
    }
    PLAN_DONE
}

/// The player's colony-ship design: the personality's slot, while it holds
/// a live design carrying a colonisation module.
pub(crate) fn colony_design(state: &GameState, player: usize) -> Option<u8> {
    let designs = state.designs.get(player)?;
    let has_module = |d: &crate::design::ShipDesign| {
        !d.obsolete
            && d.slots
                .iter()
                .any(|s| s.category == slot::SPECIAL_M && s.item == 0 && s.count > 0)
    };
    designs
        .get(usize::from(COLONY_SLOT))
        .is_some_and(has_module)
        .then_some(COLONY_SLOT)
}

/// `FMoveAiFleet` with a fresh order: the fleet's route becomes its own
/// position and this one leg.
pub(crate) fn lay_leg(fleet: &mut crate::fleet::Fleet, at: Point, planet: i16, task: u8, warp: u8) {
    fleet.waypoints.truncate(1);
    if fleet.waypoints.is_empty() {
        fleet.waypoints.push(Waypoint {
            position: fleet.position,
            target: fleet.orbiting,
            target_class: grobj::PLANET,
            flags: stars_formats::waypoint_flags::VALID_TASK,
            warp: 0,
            task: stars_formats::task::NONE,
            transport: None,
            task_data: Vec::new(),
        });
    }
    let order = Waypoint {
        position: at,
        target: u16::try_from(planet).ok(),
        target_class: grobj::PLANET,
        flags: stars_formats::waypoint_flags::VALID_TASK,
        warp,
        task,
        transport: None,
        task_data: Vec::new(),
    };
    // 18:26c3 compares coordinates, not planet IDs. Colonizing in
    // place updates waypoint zero and never reaches the speed pass.
    if task == stars_formats::task::COLONIZE && fleet.waypoints[0].position == at {
        fleet.waypoints[0] = order;
        fleet.warp = None;
    } else {
        fleet.waypoints.push(order);
        fleet.warp = Some(warp);
    }
}

/// 17:39a4 jumps over the direct deletion, not over the fitting at
/// 17:39ce. The old Privateer survives only if the replacement fails.
pub(super) fn direct_retirement(slot: u8, hull: i16) -> bool {
    matches!(slot, 0 | 2) || (slot == 1 && hull != 11)
}

/// `EnsureTurinDroneShdefs` (`1088:58ba`): fill the slots the personality
/// keeps for each role, each when its tech is reached and the slot is
/// empty, obsolete, or (for the scout, colony ship, miner and mine layer)
/// holds a design no ship of which exists. The scout, colony ship and
/// miner slots have their old design **retired first**, whether or not
/// the new one can be made — which leaves a young TurinDrone with no
/// scout design at all once its last starting scout is gone, until it
/// reaches Construction 6 for the Frigate. The fittings are
/// [`crate::ai::parts::fitting`].
///
/// The tech thresholds are the routine's own comparisons, `rgTech[f] > n`
/// — the bytes at `rgplr + 0x1b` to `0x1f`, `rgTech` starting at `0x1a`,
/// so fields 1 to 5: Weapons, Propulsion, Construction, Electronics,
/// Biotechnology. Energy is never asked about.
fn ensure_designs(state: &mut GameState, player: usize, rng: &mut Rng, report: &mut Report) {
    use crate::ai::parts::{create_design, fitting};

    let me = i16::try_from(player).unwrap_or(-1);
    let levels = state.players[player].research.levels;
    let above = |field: usize, n: u8| levels[field] > n;
    let exists = |state: &GameState, slot: u8| -> bool {
        state
            .fleets
            .iter()
            .filter(|f| f.owner == me)
            .any(|f| f.stacks.iter().any(|s| s.design == slot && s.count > 0))
    };
    let slot_state = |state: &GameState, slot: u8| -> (bool, bool) {
        let design = state
            .designs
            .get(player)
            .and_then(|d| d.get(usize::from(slot)));
        // An empty slot carries the retired bit in the original, which is
        // how "free" is told.
        let present = design.is_some_and(|d| d.hull().is_some());
        let obsolete = design.is_none_or(|d| d.obsolete || d.hull().is_none());
        (present, obsolete)
    };

    // (slot, hull, fittings to try in turn, needs,
    //  make when no ship of it exists)
    struct Want {
        slot: u8,
        hull: i16,
        fittings: Vec<crate::ai::parts::Fitting>,
        needs: bool,
        when_none_exist: bool,
    }
    let wants = [
        Want {
            slot: 8,
            hull: 12,
            fittings: vec![fitting::ROGUE],
            needs: above(2, 4) && above(3, 7),
            when_none_exist: false,
        },
        Want {
            slot: 9,
            hull: 13,
            fittings: vec![fitting::GALLEON],
            needs: above(2, 6) && above(3, 10),
            when_none_exist: false,
        },
        Want {
            slot: 10,
            hull: 6,
            fittings: vec![fitting::DESTROYER],
            needs: above(1, 4) && above(4, 4) && above(3, 3) && above(2, 4),
            when_none_exist: false,
        },
        Want {
            slot: 1,
            hull: 15,
            fittings: vec![fitting::COLONY_SHIP],
            needs: true,
            when_none_exist: true,
        },
        Want {
            slot: 0,
            hull: 5,
            fittings: vec![fitting::SCOUT],
            needs: true,
            when_none_exist: true,
        },
        Want {
            slot: 2,
            hull: 22,
            fittings: vec![fitting::MINER],
            needs: above(3, 6) && above(4, 3),
            when_none_exist: true,
        },
        Want {
            slot: 12,
            hull: 11,
            fittings: vec![fitting::MINE_LAYER],
            needs: above(3, 3) && above(5, 3),
            when_none_exist: true,
        },
        Want {
            slot: 13,
            hull: 18,
            fittings: vec![fitting::STEALTH_BOMBER],
            needs: above(1, 7) && above(4, 6) && above(3, 5),
            when_none_exist: false,
        },
        Want {
            slot: 14,
            hull: 18,
            fittings: vec![fitting::STEALTH_BOMBER],
            needs: above(1, 10) && above(4, 11) && above(3, 14) && above(2, 8),
            when_none_exist: false,
        },
        Want {
            slot: 4,
            hull: 9,
            fittings: fitting::BATTLESHIPS.to_vec(),
            needs: above(1, 4) && above(4, 5) && above(3, 12) && above(2, 6),
            when_none_exist: false,
        },
        Want {
            slot: 15,
            hull: 12,
            fittings: vec![fitting::ROGUE],
            needs: above(1, 4) && above(4, 5) && above(3, 12) && above(2, 6),
            when_none_exist: false,
        },
    ];

    for want in wants {
        let (present, obsolete) = slot_state(state, want.slot);
        let wanted = obsolete || (want.when_none_exist && !exists(state, want.slot));
        if !wanted || !want.needs {
            continue;
        }
        let retire = present
            && !obsolete
            && direct_retirement(
                want.slot,
                state.designs[player][usize::from(want.slot)].hull_id,
            );
        if retire {
            state.designs[player][usize::from(want.slot)].obsolete = true;
        }
        let who = Builder::player(&state.players[player]);
        // 17:3957 and 17:3bab draw on each attempt, even for a single fitting.
        let design = match want.slot {
            4 | 10 => (0..if want.slot == 4 { 5 } else { 4 }).find_map(|_| {
                let pick = usize::try_from(rng.random(if want.slot == 4 { 4 } else { 1 })).ok()?;
                create_design(want.hull, want.fittings[pick], &who)
            }),
            _ => want
                .fittings
                .iter()
                .find_map(|f| create_design(want.hull, f, &who)),
        };
        let Some(design) = design else {
            if retire {
                report
                    .failed_refits
                    .push((report.designed.len(), want.slot));
            }
            continue;
        };
        install_design(state, player, want.slot, design, rng, report);
    }
}

/// `FCreateAiShdef`'s tail (`1090:012c`): the design named and given its
/// hull's picture by `PickANameAndBmp`, then `FChangeAiShdef`
/// (`1090:08a2`) stamps it with the year and writes it into the slot,
/// its counts of built and existing ships at zero.
pub(crate) fn install_design(
    state: &mut GameState,
    player: usize,
    slot: u8,
    mut design: crate::design::ShipDesign,
    rng: &mut Rng,
    report: &mut Report,
) {
    use crate::ai::parts::pick_name_in_buffer;

    let hull = design.hull_id;
    let taken: Vec<String> = state
        .designs
        .get(player)
        .map(|d| {
            d.iter()
                .filter(|d| !d.obsolete)
                .map(|d| d.name.clone())
                .collect()
        })
        .unwrap_or_default();
    // 18:048a scans the live designs before picking the name. Only
    // exhaustion of all four pictures costs a random draw.
    let first = crate::components::HULLS
        .get(usize::try_from(hull).unwrap_or(0))
        .and_then(|h| u8::try_from(h.picture).ok())
        .unwrap_or(0);
    design.picture = (first..=first.saturating_add(3))
        .find(|&picture| {
            !state.designs[player]
                .iter()
                .take(16)
                .any(|d| !d.obsolete && d.hull_id == hull && d.picture == picture)
        })
        .unwrap_or_else(|| first + u8::try_from(rng.random(4)).unwrap_or(0));
    let (name, previous) = pick_name_in_buffer(hull, &taken, rng);
    if let Some(byte) = previous.filter(|_| name.len() < 9) {
        report.name_retries.push((report.designed.len(), byte));
    }
    design.name = name;
    store_design(state, player, slot, design, report);
}

pub(super) fn store_design(
    state: &mut GameState,
    player: usize,
    slot: u8,
    mut design: crate::design::ShipDesign,
    report: &mut Report,
) {
    let hull = design.hull_id;
    design.designed = state.turn;
    design.built = 0;
    let regenerating = state.players[player]
        .race
        .has_lrt(crate::race::lrt::REGENERATING_SHIELDS);
    design.stored_armor = design
        .armor(regenerating)
        .and_then(|dp| u16::try_from(dp).ok())
        .unwrap_or(0);
    let designs = &mut state.designs[player];
    let at = usize::from(slot);
    if designs.len() <= at {
        designs.resize_with(at + 1, crate::design::ShipDesign::none);
    }
    let previous = std::mem::replace(&mut designs[at], design);
    if let Some(i) = report.designed.iter().rposition(|&(s, _)| s == slot) {
        report.replaced.push((i, previous));
    }
    report.designed.push((slot, hull));
}

/// What `CheckAiShdefStatus` reports of a slot range.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Status {
    retired: u16,
    /// Ships of the range's live designs, capped at 32,000.
    pub count: i32,
    /// The newest live design in the range, by the year it was made.
    pub latest: Option<u8>,
}

impl Status {
    pub(super) fn retirements(self) -> impl Iterator<Item = u8> {
        (0..16).filter(move |slot| self.retired & (1 << slot) != 0)
    }
}

/// `CheckAiShdefStatus` (`1090:9b70`): count the ships of the live designs
/// in a slot range and find the newest; a design older than `recycle`
/// years is retired if no ship of it exists, and marked in `old` for
/// [`split_out_designs`] otherwise.
#[allow(clippy::too_many_arguments)]
pub(crate) fn check_status(
    state: &mut GameState,
    player: usize,
    me: i16,
    from: u8,
    to: u8,
    recycle: i16,
    old: &mut [bool; 16],
) -> Status {
    let mut status = Status::default();
    let mut total: i64 = 0;
    for slot in from..=to {
        let live = state.designs[player]
            .get(usize::from(slot))
            .is_some_and(|d| d.hull().is_some() && !d.obsolete);
        if !live {
            continue;
        }
        let existing: i64 = state
            .fleets
            .iter()
            .filter(|f| f.owner == me)
            .flat_map(|f| f.stacks.iter())
            .filter(|s| s.design == slot)
            .map(|s| i64::from(s.count))
            .sum();
        total += existing;
        let designed = state.designs[player][usize::from(slot)].designed;
        let newer = status
            .latest
            .is_none_or(|l| state.designs[player][usize::from(l)].designed < designed);
        if newer {
            status.latest = Some(slot);
        }
        // Past the recycling period: retired when none is left, and
        // otherwise marked for `SplitOutShdefs`.
        // 18:5da6 compares the 16-bit age unsigned, including when a
        // starting ship was designed in year one and the game is in year zero.
        if state
            .turn
            .cast_unsigned()
            .wrapping_sub(designed.cast_unsigned())
            > recycle.cast_unsigned()
        {
            if existing == 0 {
                let design = &mut state.designs[player][usize::from(slot)];
                design.obsolete = true;
                status.retired |= 1 << slot;
                // 18:065a stamps the turn even on deletion. Subsequent
                // slots compare their year against the stamped design.
                design.designed = state.turn;
            } else if let Some(mark) = old.get_mut(usize::from(slot)) {
                *mark = true;
            }
        }
    }
    status.count = i32::try_from(total.min(32_000)).unwrap_or(32_000);
    status
}

/// The first walk over every fleet of ours (`1088:4932`–`1088:4a70` and
/// the labels `LBlowAwayOrders` and `LCheckForColDrop`). The attack-fleet
/// chain it builds (`FIsTurinDroneAiAttack`) and the `det` bit 15 it
/// clears are not kept — the fleets are scanned where they are wanted.
/// For a fleet with no miners aboard, or whose last order has no task:
///
/// * a **colony ship** (slot 1, no freighters): its destination — the
///   planet it orbits with no orders, else its next waypoint's planet —
///   is looked at when somebody else's planet with a positive opt value
///   (`vlpbAiPlanet[+3]`) as below; a destination taken by another player
///   otherwise has the orders blown away;
/// * a **freighter** (slots 8, 9): with no destination, a next waypoint
///   on a bare point has the orders blown away; a destination that is
///   gone or another player's has them blown away too — unless it is a
///   valued planet of theirs, the fleet carries colonists, we are not
///   Alternate Reality and the planet has no starbase, in which case the
///   colonists are **dropped** there: at the planet, the current waypoint
///   gets a Transport task unloading all colonists (`0x1101`, the item
///   word `0x2000`), and the fleet then heads for the nearest starbase
///   (`FMoveToNearestStarbase`, at `0x1140`); away from it, the drop
///   order the routine writes into the next waypoint is overwritten by
///   that same move, so the fleet only heads for the starbase.
///
/// Blowing the orders away (`LBlowAwayOrders`) cuts them to the current
/// waypoint and clears its task (`ClearAiCurrentTask`).
///
/// A fleet **with miners** and a task on its last order: in deep space
/// with a next waypoint, that waypoint's task becomes Remote Mining and
/// its planet is claimed (`vlpbAiPlanet[+1] |= 0x80`); at a planet that
/// is unowned the planet is claimed, and at one that is owned the orders
/// are blown away.
fn first_pass(
    state: &mut GameState,
    player: usize,
    me: i16,
    valued: &mut Valued,
    worth: &mut [u8],
    report: &mut Report,
) {
    use crate::race::Prt;
    use stars_formats::{task, ItemAction, TransportTask, XferAction};

    let we_are_ar = state.players[player].race.prt() == Some(Prt::Ar);

    for index in 0..state.fleets.len() {
        let fleet = state.fleets[index].clone();
        if fleet.owner != me || fleet.is_empty() {
            continue;
        }
        let carries = |slot: u8| fleet.stacks.iter().any(|s| s.design == slot && s.count > 0);
        let has_orders = fleet.waypoints.len() > 1;
        let no_miners = !carries(2) && !carries(3);
        let last_task_none = fleet.waypoints.last().is_none_or(|w| w.task == task::NONE);
        let blow_away = |state: &mut GameState, report: &mut Report| {
            let fleet = &mut state.fleets[index];
            fleet.waypoints.truncate(1);
            if let Some(first) = fleet.waypoints.first_mut() {
                first.task = task::NONE;
            }
            fleet.warp = None;
            report.cleaned.push(fleet.id);
        };
        let planet_of = |id: i16| state.planets.iter().find(|p| p.id == id).cloned();

        if no_miners || last_task_none {
            let dest: Option<i16> = if !has_orders {
                fleet.orbiting.and_then(|p| i16::try_from(p).ok())
            } else if fleet.waypoints[1].target_class == grobj::PLANET {
                fleet.waypoints[1]
                    .target
                    .and_then(|p| i16::try_from(p).ok())
            } else {
                None
            };
            let freighter = carries(8) || carries(9);
            if !freighter {
                if !carries(1) {
                    continue;
                }
                let Some(dest) = dest else {
                    continue;
                };
                if !valued.planets.contains(&dest) {
                    if planet_of(dest).is_some_and(|p| p.owner.is_some_and(|o| o != me)) {
                        blow_away(state, report);
                    }
                    continue;
                }
            }
            // `LCheckForColDrop`.
            let Some(dest) = dest else {
                if has_orders && fleet.waypoints[1].target_class == grobj::POSITION {
                    blow_away(state, report);
                }
                continue;
            };
            let planet = planet_of(dest);
            let gone_or_theirs = planet
                .as_ref()
                .is_none_or(|p| p.owner.is_some_and(|o| o != me));
            if !gone_or_theirs {
                continue;
            }
            let drop = valued.planets.contains(&dest)
                && fleet.cargo.colonists > 0
                && !we_are_ar
                && planet.as_ref().is_some_and(|p| !p.starbase);
            if !drop {
                blow_away(state, report);
                continue;
            }
            let at_planet = fleet.waypoints.first().is_some_and(|w| {
                w.target_class == grobj::PLANET && w.target == u16::try_from(dest).ok()
            });
            let order_index = usize::from(!at_planet);
            if let Some(order) = state.fleets[index].waypoints.get_mut(order_index) {
                let mut items = [ItemAction {
                    quantity: 0,
                    action: XferAction::None,
                }; 5];
                items[3] = ItemAction {
                    quantity: 0,
                    action: XferAction::UnloadAll,
                };
                // 17:313e uses waypoint one if the destination is still
                // ahead. The speed pass adjusts the fresh zero-warp order.
                order.warp = 0;
                order.flags = stars_formats::waypoint_flags::VALID_TASK;
                order.task = task::TRANSPORT;
                order.transport = Some(TransportTask { items });
                order.task_data = Vec::new();
            }
            // `vlpbAiPlanet[+3] |= 0x80`: claimed, so no hauler goes for it
            // this turn.
            valued.claimed.insert(dest);
            report.dropping.push((fleet.id, dest));
            move_to_nearest_starbase(state, me, index, false);
            continue;
        }

        // Miners with a task on their last order.
        let claimed: Option<i16> = match fleet.orbiting {
            None => {
                if !has_orders {
                    continue;
                }
                state.fleets[index].waypoints[1].task = task::REMOTE_MINING;
                fleet.waypoints[1]
                    .target
                    .and_then(|p| i16::try_from(p).ok())
            }
            Some(here) => {
                let here = i16::try_from(here).ok();
                if here.and_then(planet_of).is_some_and(|p| p.owner.is_some()) {
                    blow_away(state, report);
                    continue;
                }
                here
            }
        };
        if let Some(w) = claimed
            .and_then(|id| usize::try_from(id).ok())
            .and_then(|i| worth.get_mut(i))
        {
            *w |= 0x80;
        }
    }
}

/// `vlpbAiPlanet[+3]`: the other players' planets with a positive opt
/// value (`PctPlanetOptValue`) for us, and which of them a fleet has
/// claimed this turn (the byte's `0x80`).
#[derive(Debug, Default)]
pub(crate) struct Valued {
    /// The planets, by id.
    pub(crate) planets: BTreeSet<i16>,
    /// Those a colonist drop is already bound for.
    pub(crate) claimed: BTreeSet<i16>,
}

/// The mineral worth of every unowned scanned planet
/// (`vlpbAiPlanet[id*16 + 1]`): each concentration halved, capped at 75,
/// summed, capped at 127 — with the top bit for a planet one of our
/// miners is at or bound for.
pub(crate) fn mineral_worth(state: &GameState, explored: &BTreeSet<i16>, len: usize) -> Vec<u8> {
    let mut worth: Vec<u8> = vec![0; len];
    for planet in &state.planets {
        let Ok(at) = usize::try_from(planet.id) else {
            continue;
        };
        if planet.owner.is_some() || !explored.contains(&planet.id) || at >= worth.len() {
            continue;
        }
        let sum: u32 = planet
            .min_conc
            .iter()
            .map(|c| if *c < 0x43 { u32::from(*c) / 2 } else { 0x4b })
            .sum();
        worth[at] = u8::try_from(sum.min(0x7f)).unwrap_or(0x7f);
    }
    worth
}

/// The planet pass's `vlpbAiPlanet[+3]` marks.
pub(crate) fn valued_planets(state: &GameState, player: usize, me: i16) -> Valued {
    let race = &state.players[player].race;
    let levels = state.players[player].research.levels;
    Valued {
        planets: state
            .planets
            .iter()
            .filter(|p| p.owner.is_some_and(|o| o != me))
            .filter(|p| {
                let reach = crate::terraform::optimal_env(p, race, levels);
                pct_planet_opt_value(p, race, reach) > 0
            })
            .map(|p| p.id)
            .collect(),
        claimed: BTreeSet::new(),
    }
}

/// `ValidateStarbaseHistory` (`1090:4cf0`), which `IroEnsureAi` runs for
/// every personality but the Cybertron and the Macinti, from turn 20: the
/// **starbase history** in `vlpbAiData` — up to 64 entries of a planet and
/// the haulers (at most eight) assigned to it.
///
/// 1. Entries whose planet is no longer ours are dropped, and a count out
///    of range reset.
/// 2. Every own planet with a starbase not yet listed is added.
/// 3. Every own planet without one that has 8,000 people or more, mines
///    and factories both past nineteen, and minerals worth 7,000 kT —
///    each surface stock plus four times its squared concentration
///    — is added too, unless (the Robotoid only) it lies within fifty
///    light years of a listed planet.
/// 4. Every unlisted transport is assigned to the nearest listed planet
///    with room. 18:32ac uses the same test as dispatch, including Meta Morphs.
/// 5. An entry with fewer than four haulers takes the last hauler of the
///    first entry with at least two more than it.
///
/// The original keeps the table in the player's history file; here it
/// lives with the [`crate::Player`] for the game in hand.
pub(crate) fn validate_starbase_history(
    state: &mut GameState,
    player: usize,
    me: i16,
    report: &mut Report,
) {
    use crate::ai::StarbaseHistoryEntry;

    let personality = match state.players[player].control {
        crate::ai::Control::Computer { personality, .. } => personality,
        crate::ai::Control::Human => None,
    };
    if matches!(
        personality,
        Some(AiPersonality::Cyber) | Some(AiPersonality::Macinti)
    ) {
        return;
    }
    if state.turn < 20 {
        return;
    }
    let mut history = std::mem::take(&mut state.players[player].starbase_history);
    history.truncate(64);

    // 1. Only planets still ours.
    history.retain(|e| {
        state
            .planets
            .iter()
            .any(|p| p.id == e.planet && p.owner == Some(me))
    });
    for entry in &mut history {
        entry.fleets.truncate(8);
    }

    // 2. Every starbase of ours.
    for planet in report
        .planet_order
        .iter()
        .filter_map(|id| state.planets.iter().find(|p| p.id == *id && p.starbase))
    {
        if history.len() >= 64 {
            break;
        }
        if !history.iter().any(|e| e.planet == planet.id) {
            history.push(StarbaseHistoryEntry {
                planet: planet.id,
                fleets: Vec::new(),
            });
        }
    }

    // 3. Grown planets without one.
    for planet in state
        .planets
        .iter()
        .filter(|p| p.owner == Some(me) && !p.starbase)
    {
        if history.len() >= 64 {
            break;
        }
        if planet.pop < 80 || planet.mines <= 19 || planet.factories <= 19 {
            continue;
        }
        let minerals: i64 = (0..3)
            .map(|k| {
                let conc = i64::from(planet.min_conc[k]);
                i64::from(planet.surface_min[k]) + conc * conc * 4
            })
            .sum();
        if minerals < 7000 {
            continue;
        }
        if history.iter().any(|e| e.planet == planet.id) {
            continue;
        }
        if personality == Some(AiPersonality::Robotoid) {
            let near = history.iter().any(|e| {
                let (Some(a), Some(b)) = (
                    planet.position,
                    state
                        .planets
                        .iter()
                        .find(|p| p.id == e.planet)
                        .and_then(|p| p.position),
                ) else {
                    return false;
                };
                let dx = i64::from(a.x) - i64::from(b.x);
                let dy = i64::from(a.y) - i64::from(b.y);
                dx * dx + dy * dy < 2500
            });
            if near {
                continue;
            }
        }
        history.push(StarbaseHistoryEntry {
            planet: planet.id,
            fleets: Vec::new(),
        });
    }

    // 4. Every transport of ours listed nowhere goes to the nearest entry
    //    with room.
    for fleet in state
        .fleets
        .iter()
        .filter(|f| f.owner == me && !f.is_empty())
    {
        if !super::robotoid::is_transport(state, player, fleet)
            || history.iter().any(|e| e.fleets.contains(&fleet.id))
        {
            continue;
        }
        let mut best: Option<(i64, usize)> = None;
        for (i, entry) in history.iter().enumerate() {
            if entry.fleets.len() >= 8 {
                continue;
            }
            let Some(at) = state
                .planets
                .iter()
                .find(|p| p.id == entry.planet)
                .and_then(|p| p.position)
            else {
                continue;
            };
            let dx = i64::from(at.x) - i64::from(fleet.position.x);
            let dy = i64::from(at.y) - i64::from(fleet.position.y);
            let d2 = dx * dx + dy * dy;
            if d2 < 10_000_000 && best.is_none_or(|(b, _)| d2 < b) {
                best = Some((d2, i));
            }
        }
        if let Some((_, i)) = best {
            history[i].fleets.push(fleet.id);
        }
    }

    // 5. Evening out.
    for i in 0..history.len() {
        if history[i].fleets.len() >= 4 {
            continue;
        }
        let want = history[i].fleets.len() + 2;
        if let Some(j) = history.iter().position(|e| e.fleets.len() >= want) {
            if let Some(fleet) = history[j].fleets.pop() {
                report.vacated.push((j, history[j].fleets.len(), fleet));
                history[i].fleets.push(fleet);
            }
        }
    }
    state.players[player].starbase_history = history;
}

/// `FMoveToNearestStarbase` (`1090:6f7e`): a leg at `0x1140` — warp 4, no
/// task — to the nearest own planet with a starbase
/// (`IdplFindClosestStarbase`, `1090:6e04`; with `big_ones`, one of more
/// than 25,000 people), measured from the fleet's current waypoint. The
/// leg replaces whatever orders followed (`FMoveAiFleet` with `fAppend`
/// 0). Answers whether there was one.
pub(crate) fn move_to_nearest_starbase(
    state: &mut GameState,
    me: i16,
    index: usize,
    big_ones: bool,
) -> bool {
    let from = state.fleets[index]
        .waypoints
        .first()
        .map_or(state.fleets[index].position, |w| w.position);
    let mut best: Option<(i64, i16, Point)> = None;
    for planet in &state.planets {
        if planet.owner != Some(me) || !planet.starbase {
            continue;
        }
        if big_ones && planet.pop <= 250 {
            continue;
        }
        let Some(at) = planet.position else {
            continue;
        };
        let dx = i64::from(at.x) - i64::from(from.x);
        let dy = i64::from(at.y) - i64::from(from.y);
        let d2 = dx * dx + dy * dy;
        if d2 < 10_000_000 && best.is_none_or(|(b, _, _)| d2 < b) {
            best = Some((d2, planet.id, at));
        }
    }
    let Some((_, target, at)) = best else {
        return false;
    };
    let fleet = &mut state.fleets[index];
    if fleet.waypoints.first().is_some_and(|w| w.position == at) {
        // Already there: the orders shrink to this one, and the new order
        // — which has no task — is written over it.
        fleet.waypoints.truncate(1);
        // 18:26f7 copies the requested order even at the present position.
        fleet.waypoints[0] = Waypoint {
            position: at,
            target: Some(target.unsigned_abs()),
            target_class: grobj::PLANET,
            flags: stars_formats::waypoint_flags::VALID_TASK,
            warp: 4,
            task: stars_formats::task::NONE,
            transport: None,
            task_data: Vec::new(),
        };
        fleet.warp = None;
        return true;
    }
    lay_leg(fleet, at, target, stars_formats::task::NONE, 4);
    true
}

/// `SplitOutShdefs` (`1090:98d8`): while the player has fewer than 501
/// fleets, the first live fleet of theirs carrying both an old design
/// (marked by `CheckAiShdefStatus`) and a current one is split, the old
/// designs' ships going to a new fleet (`LpflNewSplit`, which copies the
/// orders) and the cargo following them (`FleetTransferCargoBalance`);
/// then the search starts over, until no such fleet is left.
pub(crate) fn split_out_designs(
    state: &mut GameState,
    player: usize,
    me: i16,
    old: &[bool; 16],
    report: &mut Report,
) {
    if !old.iter().any(|&o| o) {
        return;
    }
    let designs = state.designs.get(player).cloned().unwrap_or_default();
    loop {
        if state.fleets.iter().filter(|f| f.owner == me).count() >= 501 {
            return;
        }
        let Some(index) = state.fleets.iter().position(|f| {
            f.owner == me
                && !f.is_empty()
                && f.stacks
                    .iter()
                    .any(|s| s.count > 0 && old.get(usize::from(s.design)) == Some(&true))
                && f.stacks
                    .iter()
                    .any(|s| s.count > 0 && old.get(usize::from(s.design)) == Some(&false))
        }) else {
            return;
        };
        let source = &state.fleets[index];
        let before = source.stacks.clone();
        let new_id = crate::turn::next_fleet_id(state, me);
        let mut split = crate::fleet::Fleet {
            id: new_id,
            owner: source.owner,
            position: source.position,
            orbiting: source.orbiting,
            stacks: Vec::new(),
            cargo: crate::fleet::Cargo::default(),
            battle_plan: source.battle_plan,
            warp: source.warp,
            waypoints: source.waypoints.clone(),
            name: None,
            repeat_orders: source.repeat_orders,
            marks: Default::default(),
            heading: None,
        };
        let source = &mut state.fleets[index];
        let (moved, kept): (Vec<_>, Vec<_>) = source
            .stacks
            .drain(..)
            .partition(|s| old.get(usize::from(s.design)) == Some(&true));
        source.stacks = kept;
        split.stacks = moved;
        let source_id = source.id;
        crate::fleet::balance_cargo([source, &mut split], [&before, &[]], &designs);
        crate::fleet::balance_damage([source, &mut split], [&before, &[]]);
        report.split_fleets.push(split.clone());
        state.add_fleet(split);
        report.split.push((source_id, new_id));
    }
}

/// The armada potencies for the year — `vrgAiArmadaPotency`, four figures
/// the personality sizes its fleets by.
fn potency(turn: i16) -> [u8; 4] {
    let a = if turn > 130 { 3 + (turn - 120) / 20 } else { 3 }.min(50);
    let c = if turn > 115 { 6 + (turn - 100) / 22 } else { 6 }.min(12);
    let d = if c / 2 - 1 < 4 { (c / 2 - 1).max(0) } else { 3 };
    [
        u8::try_from(a).unwrap_or(50),
        u8::try_from(a / 2).unwrap_or(25),
        u8::try_from(c).unwrap_or(12),
        u8::try_from(d).unwrap_or(3),
    ]
}

/// `FIsTurinDroneAiAttack`: any hull from the Destroyer to the Dreadnought
/// aboard — hull ids 4 to 10 in the original's numbering, the Scout and
/// Frigate included.
pub(crate) fn is_attack_fleet(
    state: &GameState,
    player: usize,
    fleet: &crate::fleet::Fleet,
) -> bool {
    fleet.stacks.iter().any(|s| {
        s.count > 0
            && state.designs[player]
                .get(usize::from(s.design))
                .is_some_and(|d| (4..=10).contains(&d.hull_id))
    })
}

/// `IdTargetFreighter` (`1090:286c`): where a hauler goes next, and what
/// it moves when it gets there. `home` is the planet the hauler works
/// from — its starbase-history entry's, else the first with a starbase.
///
/// Home's **scarcity** is read first: its least-stocked mineral is the
/// *scarce* one, and the scarcity is 2 when that stock is under a quarter
/// of the next-least, 1 under a half, else 0. What a planet "has" of use
/// is then its stock of the scarce mineral alone at scarcity 2, or the
/// sum of the three with the other two halved at scarcity 1.
///
/// Every planet but the one we are at and those another hauler of the
/// same design is bound for is scored, the best score winning; distance
/// enters as `(d + 24) / 25`, at least 1:
///
/// * an unowned planet a miner of ours has claimed: its mineral worth
///   times 500 over the distance;
/// * home, when the hold is more than a third full: 25,000 when full,
///   else the fill times twenty over the distance;
/// * an own planet without a starbase and without a starbase at the head
///   of its queue: 25,000 when it is hostile to us and we are at home;
///   else what it has, over nine, as a share of the hold capped at the
///   room left, times a hundred over the distance;
/// * another player's planet, for the TurinDrone: only one worth
///   settling (`vlpbAiPlanet[+3]`) that no colonist drop has claimed this
///   turn (the byte's `0x80`), while we are at home, scored like an own
///   planet — the colonists aboard are dropped on it;
/// * salvage (`FSalvageTargetFreighter2`, `1090:395a`): a stationary
///   packet within 200 light years, scored like a planet on what it has;
///   one at our own position is emptied into the hold on the spot, and a
///   hold that is then full sends us home.
///
/// The orders (`0x1041`, Transport at warp 4, re-speeded afterwards): to
/// home, unload all three minerals; anywhere else, load all three — or,
/// when home is short, only the scarce one, unless the planet is owned
/// and holds less of it than the hold has room for, when all three are
/// loaded to 66 % (the scarce) and 33 % — and no task at all to salvage.
/// At home with 12,000 people or more, a thousand kT of colonists come
/// aboard for an owned planet with fewer people than home; and to an
/// owned planet other than home the colonists are unloaded.
#[allow(clippy::too_many_arguments)]
pub(crate) fn target_freighter(
    state: &mut GameState,
    player: usize,
    me: i16,
    index: usize,
    worth: &[u8],
    home: i16,
    valued: &Valued,
    report: &mut Report,
) -> Option<i16> {
    use stars_formats::{ItemAction, TransportTask, XferAction};

    let designs = state.designs.get(player).cloned().unwrap_or_default();
    let home = state.planets.iter().find(|p| p.id == home)?.clone();
    let fleet = state.fleets[index].clone();
    let here = fleet.orbiting.and_then(|p| i16::try_from(p).ok());
    let at_home = here == Some(home.id);
    let capacity = fleet.cargo_capacity(&designs);
    if capacity <= 0 {
        return None;
    }
    let held: i32 = fleet.cargo.minerals.iter().sum::<i32>() + fleet.cargo.colonists;
    let free = (capacity - held).max(0);
    let fill = 100 - free * 100 / capacity;

    // 18:1a49 remembers the previous minimum, not the runner-up.
    let mut scarce = 0;
    let mut least = 1_000_000_000;
    let mut next = least;
    for (index, stock) in home.surface_min.into_iter().enumerate() {
        if stock < least {
            next = least;
            least = stock;
            scarce = index;
        }
    }
    let scarcity = i32::from(least < next >> 1) + i32::from(least < next >> 2);
    // 18:1a23 initializes the previous minimum to a billion. Its top
    // byte also supplies the return order's flags at 18:453b.
    report.return_flags = next.to_le_bytes()[3] & 0xe0;
    let useful = |stock: [i64; 3]| -> i64 {
        if scarcity == 2 {
            stock[scarce]
        } else {
            (0..3)
                .map(|k| {
                    if scarcity == 0 || k == scarce {
                        stock[k]
                    } else {
                        stock[k] >> 1
                    }
                })
                .sum()
        }
    };

    // Planets another hauler of the same design is already bound for.
    let design = fleet.stacks.iter().find(|s| s.count > 0).map(|s| s.design);
    let taken: BTreeSet<u16> = state
        .fleets
        .iter()
        .filter(|f| f.owner == me && f.id != fleet.id && f.waypoints.len() > 1)
        .filter(|f| {
            f.stacks
                .iter()
                .any(|s| Some(s.design) == design && s.count > 0)
        })
        .filter(|f| f.waypoints[1].target_class == grobj::PLANET)
        .filter_map(|f| f.waypoints[1].target)
        .filter(|t| Some(*t) != u16::try_from(home.id).ok())
        .collect();

    let from = fleet.position;
    let distance = |at: Point| -> i64 {
        let dx = i64::from(at.x) - i64::from(from.x);
        let dy = i64::from(at.y) - i64::from(from.y);
        #[allow(clippy::cast_possible_truncation)]
        let d = ((dx * dx + dy * dy) as f64).sqrt() as i64;
        ((d + 24) / 25).max(1)
    };
    let race = state.players[player].race.clone();
    let mut best: Option<(i64, i16, Point)> = None;
    let kind = match state.players[player].control {
        super::Control::Computer { personality, .. } => personality,
        super::Control::Human => None,
    };
    for planet in &state.planets {
        let Some(at) = planet.position else {
            continue;
        };
        if Some(planet.id) == here || taken.contains(&u16::try_from(planet.id).unwrap_or(u16::MAX))
        {
            continue;
        }
        let worth_here = usize::try_from(planet.id)
            .ok()
            .and_then(|i| worth.get(i).copied())
            .unwrap_or(0);
        let estimate = planet.pop_guess.unwrap_or(0) / 400;
        let score = if planet.owner.is_none() && worth_here & 0x80 != 0 {
            // 18:1ca2 multiplies in AX. 18:1f99 sign-extends before
            // division, so a worth of 66 through 127 loses to zero.
            i64::from(i16::from(worth_here & 0x7f).wrapping_mul(500)) / distance(at)
        } else if kind == Some(AiPersonality::Robotoid)
            && at_home
            && planet.owner != Some(me)
            // 18:1cb0 walks the recorded planets, including a minimal
            // sighting with no known owner or measured environment.
            && state.players[player].has_planet_record(planet)
            && ((home.pop > 1100 && estimate < 62) || (home.pop > 300 && estimate < 15))
        {
            report.return_flags = 0; // 18:1d0c stores 65 in the same word.
            6500 / distance(at)
        } else if planet.owner.is_none()
            || (planet.owner != Some(me)
                && !(valued.planets.contains(&planet.id)
                    && !valued.claimed.contains(&planet.id)
                    && at_home))
        {
            // Unowned and unclaimed, or somebody else's that is not worth
            // settling from home.
            continue;
        } else if planet.id == home.id {
            if fill <= 34 {
                continue;
            }
            if fill == 100 {
                25_000
            } else {
                i64::from(fill) * 20 / distance(at)
            }
        } else if planet.starbase
            || planet
                .queue
                .first()
                .is_some_and(|q| q.ship && q.item >= u16::from(crate::startup::FIRST_STARBASE_SLOT))
        {
            continue;
        } else if planet.owner == Some(me)
            && at_home
            && crate::hab::pct_planet_desirability(planet, &race) < 0
        {
            25_000
        } else {
            let have = useful([
                i64::from(planet.surface_min[0]),
                i64::from(planet.surface_min[1]),
                i64::from(planet.surface_min[2]),
            ]);
            if have <= 9 {
                continue;
            }
            report.return_flags = 0; // 18:1ef0 stores the load percentage.
            let share = (have * 100 / i64::from(capacity)).min(i64::from(100 - fill));
            share * 100 / distance(at)
        };
        if score <= 0 {
            continue;
        }
        if best.is_none_or(|(b, _, _)| score > b) {
            best = Some((score, planet.id, at));
        }
    }

    // 18:1fb6 leaves this score in the following Robotoid armada's
    // order frame, even if the subsequent salvage search changes the target.
    report.hauler_score = best.map_or(0, |(score, _, _)| score as u16);
    // Salvage: a stationary packet.
    let mut salvage: Option<(u16, Point)> = None;
    let mut took = false;
    for p in 0..state.packets.len() {
        if state.packets[p].warp != 0 {
            continue;
        }
        let at = state.packets[p].position;
        let packet = crate::orders::packet_word(state.packets[p].owner, state.packets[p].id);
        if at == from {
            let mut take = |k: usize, state: &mut GameState| {
                let room = (capacity - state.fleets[index].cargo.mass()).max(0);
                let amount = i32::from(state.packets[p].minerals[k]).min(room);
                if amount > 0 {
                    state.packets[p].minerals[k] -= i16::try_from(amount).unwrap_or(0);
                    state.fleets[index].cargo.minerals[k] += amount;
                    report.transfers.push(stars_formats::CargoTransfer {
                        id1: fleet.word(),
                        id2: packet,
                        grobj1: grobj::FLEET,
                        grobj2: grobj::THING,
                        items_mask: 1 << k,
                        quantities: vec![amount],
                        quantity_bytes: Vec::new(),
                    });
                }
            };
            if scarcity != 0 {
                take(scarce, state);
            }
            if scarcity != 2 {
                for k in 0..3 {
                    take(k, state);
                }
            }
            took = true;
            continue;
        }
        // 18:24e3 compares the larger signed difference, not its magnitude.
        let dx = i64::from(from.x) - i64::from(at.x);
        let dy = i64::from(from.y) - i64::from(at.y);
        if dx.max(dy) > 200 {
            continue;
        }
        let stock = state.packets[p].minerals.map(i64::from);
        let have = useful(stock);
        if have <= 9 {
            continue;
        }
        let share = (have * 100 / i64::from(capacity)).min(i64::from(100 - fill));
        let score = share * 100 / distance(at);
        // 18:2634 compares against an initial best of zero. A full
        // hauler gains nothing from salvage, even with no planet chosen.
        if score > best.map_or(0, |(b, _, _)| b) {
            best = Some((score, -1, at));
            salvage = Some((packet, at));
        }
    }
    let held: i32 = state.fleets[index].cargo.mass();
    if took && capacity - held <= 0 {
        best = Some((25_000, home.id, home.position?));
        salvage = None;
    }
    // 18:24cc reads into the selection buffer directly. A subsequent move
    // selects its fleet normally (18:2672), but a failed search leaves
    // the previous selection ID pointing at this idle freighter.
    if took && best.is_none() {
        report.stale_selection = report
            .hauling
            .iter()
            .chain(&report.scouted)
            .map(|&(id, _)| id)
            .max();
    }
    let (_, target, at) = best?;
    report.stale_selection = None;

    // 18:20ab sets warp four. The speed pass may adjust it later.
    let warp = 4;
    if let Some((id, at)) = salvage {
        let fleet = &mut state.fleets[index];
        lay_leg(fleet, at, 0, stars_formats::task::NONE, warp);
        if let Some(leg) = fleet.waypoints.get_mut(1) {
            leg.target = Some(id);
            leg.target_class = grobj::THING;
            // 18:231b clears the task and valid bit, not the three load actions.
            leg.flags = 0;
            leg.task_data = vec![0, 16, 0, 16, 0, 16];
        }
        return Some(-1);
    }

    let to_home = target == home.id;
    let target_planet = state.planets.iter().find(|p| p.id == target).cloned();
    let target_owned = target_planet.as_ref().is_some_and(|p| p.owner.is_some());
    let mineral = if to_home {
        XferAction::UnloadAll
    } else {
        XferAction::LoadAll
    };
    let mut items = [ItemAction {
        quantity: 0,
        action: XferAction::None,
    }; 5];
    for item in items.iter_mut().take(3) {
        item.action = mineral;
    }
    if let Some(dest) = target_planet.as_ref().filter(|_| target_owned && !to_home) {
        let requested = match kind {
            Some(AiPersonality::TurinDrone)
                if at_home && home.pop > 1200 && dest.pop < home.pop =>
            {
                1000
            }
            Some(AiPersonality::Robotoid) if at_home && dest.owner != Some(me) => {
                if home.pop > 900 {
                    300
                } else {
                    100
                }
            }
            Some(AiPersonality::Robotoid)
                if at_home && dest.pop < 1000 && home.pop > 500 && home.pop > 3 * dest.pop / 2 =>
            {
                let percent = match home.pop {
                    2001.. => 10,
                    1501.. => 8,
                    1001.. => 5,
                    pop => (pop - 400) / 100,
                };
                home.pop * percent / 100
            }
            _ => 0,
        };
        if requested > 0 || kind == Some(AiPersonality::TurinDrone) {
            items[3].action = XferAction::UnloadAll;
        }
        let take = requested.min((capacity - held).max(0)).min(home.pop);
        if let Some(h) = state.planets.iter_mut().find(|p| p.id == home.id) {
            h.pop -= take;
        }
        state.fleets[index].cargo.colonists += take;
    }
    // Home's scarcity shapes the loading.
    if !to_home && scarcity != 0 {
        let their_scarce = target_planet.as_ref().map_or(0, |p| p.surface_min[scarce]);
        if scarcity != 2 && their_scarce < free && target_owned {
            for (k, item) in items.iter_mut().take(3).enumerate() {
                item.action = XferAction::FillPercent;
                item.quantity = if k == scarce { 66 } else { 33 };
            }
        } else if scarcity == 2 || their_scarce >= free {
            for (k, item) in items.iter_mut().take(3).enumerate() {
                if k != scarce {
                    item.action = XferAction::None;
                }
            }
        }
    }
    lay_leg(
        &mut state.fleets[index],
        at,
        target,
        stars_formats::task::TRANSPORT,
        warp,
    );
    if let Some(leg) = state.fleets[index].waypoints.get_mut(1) {
        leg.transport = Some(TransportTask { items });
        leg.task_data = TransportTask { items }.encode();
    }
    Some(target)
}

/// `MergeAllShdefs` (`1090:5a6c`): every fleet of ours carrying a design of
/// the slots in `mask` joins the first such fleet found at the same planet
/// and place; the joined fleet's ships and cargo pass to the survivor.
pub(crate) fn merge_all(state: &mut GameState, me: i16, mask: u16, report: &mut Report) {
    let mut survivors: Vec<(Option<u16>, Point, usize)> = Vec::new();
    let mut restart = None;
    let mut next = 0;
    loop {
        if next >= state.fleets.len() {
            let Some(start) = restart.take() else { break };
            next = start;
            survivors.clear();
        }
        let index = next;
        next += 1;
        let fleet = &state.fleets[index];
        if fleet.owner != me || fleet.is_empty() {
            continue;
        }
        let in_mask = fleet
            .stacks
            .iter()
            .any(|s| s.count > 0 && s.design < 16 && mask & (1 << s.design) != 0);
        if !in_mask {
            continue;
        }
        let key = (fleet.orbiting, fleet.position);
        if let Some((_, _, into)) = survivors.iter().find(|(o, p, _)| (*o, *p) == key).copied() {
            // `Merge2Fleets`: the ships move, and the cargo follows them.
            let before_into = state.fleets[into].stacks.clone();
            let before_gone = state.fleets[index].stacks.clone();
            let mut counts = [0; 16];
            for stack in &before_gone {
                if let Some(n) = counts.get_mut(usize::from(stack.design)) {
                    *n += stack.count;
                }
            }
            let mut items_mask = 0;
            let mut quantities = Vec::new();
            for (slot, count) in counts.into_iter().enumerate() {
                if count > 0 {
                    items_mask |= 1 << slot;
                    quantities.push(count);
                }
            }
            report.ship_transfers.push(stars_formats::CargoTransfer {
                id1: state.fleets[into].word(),
                id2: fleet.word(),
                grobj1: grobj::FLEET,
                grobj2: grobj::FLEET,
                items_mask,
                quantities,
                quantity_bytes: Vec::new(),
            });
            let stacks = std::mem::take(&mut state.fleets[index].stacks);
            for stack in stacks {
                match state.fleets[into]
                    .stacks
                    .iter_mut()
                    .find(|s| s.design == stack.design)
                {
                    Some(s) => s.count += stack.count,
                    None => state.fleets[into].stacks.push(stack),
                }
            }
            let designs = state
                .designs
                .get(usize::try_from(me).unwrap_or(usize::MAX))
                .cloned()
                .unwrap_or_default();
            // Survivors come from earlier in this forward pass. A
            // restart clears the list before revisiting any index.
            let (head, tail) = state.fleets.split_at_mut(index);
            let (a, b) = (&mut head[into], &mut tail[0]);
            crate::fleet::balance_cargo([a, b], [&before_into, &before_gone], &designs);
            crate::fleet::balance_damage([a, b], [&before_into, &before_gone]);
            report
                .merged
                .push((state.fleets[index].id, state.fleets[into].id));
            // 7:1e12 compacts the fleet table. The loop at 18:3846
            // advances anyway, passing over the fleet now at this index.
            state.delete_fleet(index);
        } else if survivors.len() < 32 {
            survivors.push((key.0, key.1, index));
        } else if restart.is_none() {
            restart = Some(index);
        }
    }
}

/// How a personality sends its armadas: which slots its bombers are in
/// (another armada bound for a planet claims it), when a fleet waiting
/// at an own starbase is ready to leave.
pub(crate) struct ArmadaRule<'a> {
    pub bombers: &'a [u8],
    pub ready: &'a dyn Fn(&crate::fleet::Fleet) -> bool,
}

/// `LpplFindBestEnum(base, FEnumCalcArmadaDest)` (`1088:3286`) over every
/// planet, from `base`: a foreign planet's mark — 1, or 2 with a starbase
/// — plus 7, 5, 4, 3, 2 or 1 for lying within 50, 100, 150, 200, 300 or
/// 500 light years, a claimed planet counting only one time in four; the
/// best score wins, the nearer breaking a tie, and a score of one is no
/// target. With the "computer players form alliances" option only human
/// players' planets are looked at first (`FEnumCalcArmadaHumanDest`,
/// `1088:3406`). `claimed` are the planets other armadas of ours are
/// bound for (`vlpbAiPlanet[+10] & 0x80`).
pub(crate) fn armada_dest(
    state: &GameState,
    player: usize,
    me: i16,
    base: i16,
    from: Point,
    claimed: &BTreeSet<u16>,
    rng: &mut Rng,
) -> Option<(i16, Point)> {
    let explored = &state.players[player].explored;
    let kind = match state.players[player].control {
        super::Control::Computer { personality, .. } => personality,
        super::Control::Human => None,
    };
    let population_score = matches!(
        kind,
        Some(AiPersonality::Robotoid | AiPersonality::Cyber | AiPersonality::Macinti)
    );
    let human = |owner: i16| {
        usize::try_from(owner)
            .ok()
            .and_then(|o| state.players.get(o))
            .is_some_and(|p| !p.control.is_computer())
    };
    let pick = |only_humans: bool, rng: &mut Rng| -> Option<(i16, Point)> {
        let mut best: Option<(u8, i64, i16, Point)> = None;
        for planet in &state.planets {
            let (Some(owner), Some(at)) = (planet.owner, planet.position) else {
                continue;
            };
            // A retreat sets bit 7 even when the original mark was zero
            // (21:353f). The scorer at 17:2196 tests the whole byte.
            let reserved = claimed.contains(&planet.id.unsigned_abs());
            if (owner == me && !(reserved && kind == Some(AiPersonality::Cyber)))
                || planet.id == base
                || (!population_score && !explored.contains(&planet.id))
            {
                continue;
            }
            if only_humans && !human(owner) {
                continue;
            }
            let mut score: u8 = if planet.starbase { 2 } else { 1 };
            if population_score {
                score +=
                    u8::try_from((planet.pop_guess.unwrap_or(0) / 100_000).min(5)).unwrap_or(5);
            }
            if owner == me {
                score = 0;
            }
            let dx = i64::from(at.x) - i64::from(from.x);
            let dy = i64::from(at.y) - i64::from(from.y);
            let d2 = dx * dx + dy * dy;
            score += match d2 {
                d if d < 2_500 => 7,
                d if d < 10_000 => 5,
                d if d < 22_500 => 4,
                d if d < 40_000 => 3,
                d if d < 90_000 => 2,
                d if d < 250_000 => 1,
                _ => 0,
            };
            if reserved {
                if rng.random(4) != 0 {
                    continue;
                }
                score |= 0x80;
            }
            if score <= 1 {
                continue;
            }
            if best.is_none_or(|(s, d, _, _)| score > s || (score == s && d2 < d)) {
                best = Some((score, d2, planet.id, at));
            }
        }
        best.map(|(_, _, id, at)| (id, at))
    };
    if state.ais_band {
        pick(true, rng).or_else(|| pick(false, rng))
    } else {
        pick(false, rng)
    }
}

/// The TurinDrone's armada dispatch: bombers in slots 13 and 14, a fleet
/// at an own starbase leaving once it holds `potency[2]` bombers and
/// `potency[1]` battleships (slots 4, 5).
pub(crate) fn target_armada(
    state: &mut GameState,
    player: usize,
    me: i16,
    index: usize,
    potency: &[u8; 4],
    rng: &mut Rng,
) -> Option<i16> {
    let ready = |fleet: &crate::fleet::Fleet| {
        let count = |slots: [u8; 2]| -> i32 {
            fleet
                .stacks
                .iter()
                .filter(|s| slots.contains(&s.design))
                .map(|s| s.count)
                .sum()
        };
        count([13, 14]) >= i32::from(potency[2]) && count([4, 5]) >= i32::from(potency[1])
    };
    target_armada_as(
        state,
        player,
        me,
        index,
        &ArmadaRule {
            bombers: &[13, 14],
            ready: &ready,
        },
        rng,
    )
}

/// The armada's leg, by a personality's [`ArmadaRule`]: a fleet in deep
/// space works from the first own planet with a starbase; at an own
/// starbase it waits until `ready`; at somebody else's planet it stays
/// unless one of their warships is there too; then [`armada_dest`] from
/// where it is, and a leg there.
pub(crate) fn target_armada_as(
    state: &mut GameState,
    player: usize,
    me: i16,
    index: usize,
    rule: &ArmadaRule<'_>,
    rng: &mut Rng,
) -> Option<i16> {
    let fleet = state.fleets[index].clone();
    let here = fleet
        .orbiting
        .and_then(|p| i16::try_from(p).ok())
        .and_then(|id| state.planets.iter().find(|p| p.id == id).cloned());
    let base = match &here {
        None => state
            .planets
            .iter()
            .find(|p| p.owner == Some(me) && p.starbase)?
            .clone(),
        Some(planet) if planet.owner == Some(me) => {
            if planet.starbase && !(rule.ready)(&fleet) {
                return None;
            }
            planet.clone()
        }
        Some(planet) if planet.owner.is_some() => {
            // At somebody else's planet: stay, unless one of their warships
            // is here too.
            let contested = state.fleets.iter().any(|f| {
                f.owner != me
                    && f.position == fleet.position
                    && usize::try_from(f.owner).is_ok_and(|o| {
                        let hulls: Vec<(u8, i32)> = f
                            .stacks
                            .iter()
                            .filter_map(|s| {
                                state
                                    .designs
                                    .get(o)
                                    .and_then(|d| d.get(usize::from(s.design)))
                                    .and_then(|d| u8::try_from(d.hull_id).ok())
                                    .map(|h| (h, s.count))
                            })
                            .collect();
                        crate::ai::dispatch::is_attack_fleet_simple(&hulls)
                    })
            });
            if !contested {
                return None;
            }
            planet.clone()
        }
        Some(planet) => planet.clone(),
    };
    let from = base.position?;
    let claimed: BTreeSet<u16> = state
        .fleets
        .iter()
        .filter(|f| f.owner == me && f.id != fleet.id && f.waypoints.len() > 1)
        .filter(|f| {
            f.stacks
                .iter()
                .any(|s| rule.bombers.contains(&s.design) && s.count > 0)
        })
        .filter_map(|f| f.waypoints[1].target)
        .collect();
    let (target, at) = armada_dest(state, player, me, base.id, from, &claimed, rng)?;
    // 17:3494, 19:1048 and 19:20ca submit warp four before the speed pass.
    lay_leg(
        &mut state.fleets[index],
        at,
        target,
        stars_formats::task::NONE,
        4,
    );
    Some(target)
}

/// `HandleBasicAiTasks` (`1090:95a4`) and the two calls around it.
///
/// * `KeepFleetsMoving`: every fleet of ours with orders is re-speeded
///   (`SetAiFleetIdealSpeed`) — here to `IFindIdealWarp`'s warp;
/// * `QueueAiStarbases`: the newest starbase design queued at every planet
///   without one, by [`crate::ai::ships::queue_ai_starbase`];
/// * then for every own planet with 60 kT of people or more (or one marked
///   hostile), whose queue's minerals are already covered: a starbase
///   upgrade by [`crate::ai::ships::upgrade_ai_starbase`], or a mass driver
///   aimed and packets queued by [`ai_fling`], or a scanner by
///   `FQueueAiScanner` — which never queues one, see [`queue_ai_scanner`] —
///   or defences by [`queue_ai_defenses`]; and when none of those wrote,
///   terraforming by [`crate::ai::production::queue_ai_terraforming`];
/// * [`fix_planets_under_attack`], from turn `20 + 10 × size` and never in
///   a tutorial game;
/// * [`add_mines_to_blocked_queues`].
pub(crate) fn basic_tasks(
    state: &mut GameState,
    player: usize,
    me: i16,
    worth: &[u8],
    personality: AiPersonality,
    rng: &mut Rng,
    report: &mut Report,
) {
    let _ = worth;
    // KeepFleetsMoving.
    let designs = state.designs.get(player).cloned().unwrap_or_default();
    for index in 0..state.fleets.len() {
        let fleet = &state.fleets[index];
        if fleet.owner != me {
            continue;
        }
        let Some(warp) = super::dispatch::leg_warp(state, fleet, rng) else {
            continue;
        };
        // 9:2aa4 reuses the buffer when the requested ID is already selected.
        if report.stale_selection.take() == Some(fleet.id) {
            continue;
        }
        if warp != fleet.waypoints[1].warp {
            report
                .speed_changes
                .push((fleet.id, fleet.waypoints[1].warp));
            let fleet = &mut state.fleets[index];
            fleet.waypoints[1].warp = warp;
            fleet.warp = Some(warp);
        }
    }

    // 18:50a0 and 18:50c8 compare the first slots of the two banks.
    let newest = |base: u8| {
        let at = usize::from(base) + 16;
        let first = designs.get(at).map_or(0, |d| d.designed);
        if designs
            .get(at + 5)
            .is_some_and(|d| d.is_starbase() && !d.obsolete && d.designed > first)
        {
            base + 5
        } else {
            base
        }
    };
    let latest_starbase = newest(0);
    let latest_fort = newest(1);
    let ctx = crate::ai::production::Context {
        personality: Some(personality),
        research_pct: state.players[player].research_pct,
        tech: state.players[player].research.levels,
        turn: i32::from(state.turn),
        terraform_steps: 0,
        factories_cost_all_minerals: state.tutorial,
    };
    let race = state.players[player].race.clone();
    let owned: Vec<usize> = (0..state.planets.len())
        .filter(|&i| state.planets[i].owner == Some(me))
        .collect();
    for &index in &owned {
        let planet = &state.planets[index];
        let cyber = personality == AiPersonality::Cyber;
        let design = if cyber && planet.min_conc.iter().any(|&v| v <= 15) {
            latest_fort
        } else {
            latest_starbase
        };
        let tracked = if cyber {
            !planet.starbase
                && planet.pop >= 500
                && crate::hab::pct_planet_desirability(planet, &race) >= 15
        } else {
            state.players[player]
                .starbase_history
                .iter()
                .any(|entry| entry.planet == planet.id)
        };
        if let Some(slot) = crate::ai::ships::queue_ai_starbase(
            planet,
            &ctx,
            Some(design),
            crate::ai::ships::PlanetTask {
                tracked,
                free: matches!(personality, AiPersonality::Robotoid | AiPersonality::Maid)
                    || crate::hab::pct_planet_desirability(planet, &race) >= 0,
            },
        ) {
            let id = planet.id;
            state.planets[index]
                .queue
                .push(crate::ai::ships::starbase_entry(slot));
            report
                .new_bases
                .push((id, state.planets[index].queue.clone()));
            report.starbases.push(id);
        }
    }

    // The planets, in the AI's shuffled order.
    for position in 0..report.planet_order.len() {
        let id = report.planet_order[position];
        let Some(index) = state.planets.iter().position(|p| p.id == id) else {
            continue;
        };
        let planet = state.planets[index].clone();
        // Neither Maid nor Macinti sets the hostile-world byte at 18:5acf.
        let hostile = !matches!(personality, AiPersonality::Maid | AiPersonality::Macinti)
            && crate::hab::pct_planet_desirability(&planet, &race) < 0;
        let robotoid = personality == AiPersonality::Robotoid;
        let minimum = if robotoid {
            40
        } else if hostile {
            0
        } else {
            60
        };
        if planet.pop < minimum {
            continue;
        }
        let available = crate::ai::production::resources_available(
            &planet,
            &race,
            ctx.research_pct,
            i16::from(ctx.tech[0]),
        );
        let committed = crate::ai::production::committed(state, player, &planet);
        if personality != AiPersonality::Macinti && (0..3).any(|k| available[k] < committed[k]) {
            continue;
        }
        let mut written = false;
        if robotoid || !hostile || personality == AiPersonality::Cyber {
            if let Some(current) = planet.starbase_design {
                // `FUpgradeAiStarbase`.
                let starbase_design = |index: u8| {
                    designs
                        .get(usize::from(crate::startup::FIRST_STARBASE_SLOT) + usize::from(index))
                        .filter(|d| d.hull().is_some() && !d.obsolete)
                };
                let bank = if crate::ai::ships::is_orbital_fort_family(current) {
                    latest_fort
                } else {
                    latest_starbase
                };
                let inputs = crate::ai::ships::UpgradeInputs {
                    latest: latest_starbase,
                    latest_orbital_fort: latest_fort,
                    design_turn: i32::from(starbase_design(bank).map_or(0, |d| d.designed)),
                    // The sideways move wants a live design two above.
                    sideways_design_free: starbase_design(current + 2).is_some(),
                    recycle: state.players[player].mac_starbase_recycle,
                    capacity_pct: i16::try_from(crate::ai::macinti::capacity(
                        &planet, &race, &designs,
                    ))
                    .unwrap_or(999),
                };
                if let Some(slot) =
                    crate::ai::ships::upgrade_ai_starbase(&planet, &ctx, &inputs, rng)
                {
                    state.planets[index]
                        .queue
                        .push(crate::ai::ships::starbase_entry(slot));
                    report.starbases.push(id);
                    written = true;
                }
            }
            if !written {
                written = ai_fling(state, player, me, index, &available, rng, report);
            }
            if !written {
                written = queue_ai_scanner(&state.planets[index]);
            }
            if !written {
                if let Some(count) = queue_ai_defenses(&state.planets[index], &race) {
                    state.planets[index].queue.push(QueueItem {
                        count,
                        item: crate::production::item::DEFENSE,
                        ship: false,
                        completion: 0,
                    });
                    report.defended.push((id, count));
                    written = true;
                }
            }
        }
        if !written && !robotoid {
            let ctx = crate::ai::production::Context {
                terraform_steps: crate::terraform::terraform_steps(&planet, &race, ctx.tech),
                ..ctx
            };
            let steps = crate::ai::production::queue_ai_terraforming(&planet, &race, &ctx);
            if steps > 0 {
                state.planets[index].queue.push(QueueItem {
                    count: steps,
                    item: crate::production::item::TERRAFORM,
                    ship: false,
                    completion: 0,
                });
            }
        }
        if state.planets[index].queue != planet.queue {
            validate_ship_entries(&mut state.planets[index], &designs);
            validate_installations(&mut state.planets[index], &race);
            // Macinti can submit Genesis and terraforming even without
            // either in inventory. On reopening, 26:0343 tests planetary
            // part 14 and 26:05ec checks the remaining improvements.
            // 26:0734 changes missing entries to zero-count alchemy.
            if personality == AiPersonality::Macinti {
                use crate::production::item;
                let builder = Builder::player(&state.players[player]);
                for entry in state.planets[index]
                    .queue
                    .iter_mut()
                    .take(planet.queue.len())
                {
                    if entry.ship {
                        continue;
                    }
                    let unavailable = match entry.item {
                        item::GENESIS => !crate::parts::availability(&builder, slot::PLANETARY, 14)
                            .is_available(),
                        item::TERRAFORM => {
                            crate::terraform::terraform_steps(&planet, &race, ctx.tech) == 0
                        }
                        _ => false,
                    };
                    if unavailable {
                        entry.item = item::ALCHEMY;
                        entry.count = 0;
                    }
                }
            }
        }
    }

    // `1090:9776`: not in a tutorial game, and only from the turn the
    // galaxy's size sets.
    if !state.tutorial_game && i32::from(state.turn) >= 20 + 10 * i32::from(state.galaxy_size) {
        fix_planets_under_attack(state, player, me, report);
    }

    add_mines_to_blocked_queues(state, player, me, report);
}

/// `MarkPlanetsUnderAttack` (`1090:6982`), run by `DoAiTurn` before the
/// personality's turn: an own planet is under attack when another
/// player's fleet in orbit of it carries a **bomber** — any stack whose
/// design's hull is 16 to 19, the Mini Bomber through the B-52.
pub(crate) fn planets_under_attack(state: &GameState, me: i16) -> Vec<i16> {
    let mut out = Vec::new();
    for fleet in state.fleets.iter().filter(|f| f.owner != me) {
        let Some(orbiting) = fleet.orbiting.and_then(|p| i16::try_from(p).ok()) else {
            continue;
        };
        let designs = usize::try_from(fleet.owner)
            .ok()
            .and_then(|o| state.designs.get(o))
            .map_or(&[][..], Vec::as_slice);
        let bombers = fleet.stacks.iter().any(|s| {
            s.count > 0
                && designs
                    .get(usize::from(s.design))
                    .is_some_and(|d| (16..=19).contains(&d.hull_id))
        });
        if !bombers {
            continue;
        }
        if state
            .planets
            .iter()
            .any(|p| p.id == orbiting && p.owner == Some(me))
            && !out.contains(&orbiting)
        {
            out.push(orbiting);
        }
    }
    out
}

/// `FixPlanetsUnderAttack` (`1090:69e6`) and `QuickBuildDefenses`
/// (`1090:6a7e`): every own planet a bomber fleet sits over gets defences
/// rushed to the front of its queue.
///
/// Nothing is done for a planet whose queue already holds defences, or
/// with fewer than fifty resources available, or with no room for more
/// (`CMaxDefenses` less those built). Otherwise the planet can afford
/// `min(minerals / 5)` defences by its minerals (at most 100) and
/// `resources / 25` by its resources — less a sixth of that when it is
/// more than five — capped at the room; and after a tenth of the
/// resources is set aside, if the minerals are the shorter, mineral
/// alchemy makes up the difference: `(resources − alchemy cost ×
/// mineral count) / 150` more defences, and five units of alchemy for
/// each. The alchemy goes in front of the defences, both in front of
/// everything else (`AddItemToQueue` with `mdAddItem` 0).
fn fix_planets_under_attack(state: &mut GameState, player: usize, me: i16, report: &mut Report) {
    use crate::production::item;
    use crate::race::lrt;

    let attacked = planets_under_attack(state, me);
    if attacked.is_empty() {
        return;
    }
    let race = state.players[player].race.clone();
    let research_pct = state.players[player].research_pct;
    let energy = i16::from(state.players[player].research.levels[0]);
    let alchemy_cost = if race.has_lrt(lrt::MINERAL_ALCHEMY) {
        25
    } else {
        100
    };
    // 18:41aa walks the shuffled planet list, not the bomber list.
    for &id in &report.planet_order {
        if !attacked.contains(&id) {
            continue;
        }
        let Some(index) = state.planets.iter().position(|p| p.id == id) else {
            continue;
        };
        let planet = &state.planets[index];
        if planet
            .queue
            .iter()
            .any(|e| !e.ship && e.item == item::DEFENSE)
        {
            continue;
        }
        let available =
            crate::ai::production::resources_available(planet, &race, research_pct, energy);
        let mut resources = available[3];
        if resources < 50 {
            continue;
        }
        let room =
            i32::from(crate::resources::max_defenses(planet, &race)) - i32::from(planet.defenses);
        if room <= 0 {
            continue;
        }
        let by_minerals = (0..3).map(|k| available[k] / 5).fold(100, i32::min);
        let mut by_resources = resources / 25;
        if by_resources > 5 {
            by_resources -= by_resources / 6;
        }
        resources -= resources / 10;
        let by_resources = by_resources.min(room);
        let (defenses, alchemy) = if by_minerals < by_resources {
            let more = ((resources - alchemy_cost * by_minerals) / 150).max(0);
            (by_minerals + more, more * 5)
        } else {
            (by_resources, 0)
        };
        let queue = &mut state.planets[index].queue;
        if defenses > 0 || alchemy > 0 {
            report.before_defence.push((id, queue.clone()));
        }
        if defenses > 0 {
            queue.insert(
                0,
                QueueItem {
                    count: defenses,
                    item: item::DEFENSE,
                    ship: false,
                    completion: 0,
                },
            );
        }
        if alchemy > 0 {
            queue.insert(
                0,
                QueueItem {
                    count: alchemy,
                    item: item::ALCHEMY,
                    ship: false,
                    completion: 0,
                },
            );
        }
        if defenses > 0 || alchemy > 0 {
            report.fortified.push((id, defenses, alchemy));
        }
    }
}

/// `FQueueAiScanner` (`1090:90d6`): a planetary scanner for a planet without
/// one — which **never** queues anything. The routine looks through the
/// queue and then the production inventory for a planetary item numbered
/// 18 to 26 (`0x11 < iItem < 0x1b` at `1090:912c`–`1090:9199`), the ids
/// of the individual scanners, but `InitProduction` (`10d0:015e`) offers a
/// scanner only as the generic item 27, so the search always comes up
/// empty and the routine answers 0. Kept as the no-op it is, so the order
/// of the housekeeping reads as the original's.
fn queue_ai_scanner(planet: &crate::planet::Planet) -> bool {
    let _ = planet;
    false
}

/// `FQueueAiDefenses` (`1090:939a`): a planet of 160,000 people or more
/// (`rgwtMin[3] > 0x63f`) wants one defence per 8,000 (`pop / 80`); with
/// fewer than that, and no defences already in the queue, it queues as
/// many as the inventory offers (`CMaxDefenses` less those built), at most
/// four, at the back. The resources are not looked at.
fn queue_ai_defenses(planet: &crate::planet::Planet, race: &crate::race::Race) -> Option<i32> {
    use crate::production::item;
    if planet.pop < 1600 {
        return None;
    }
    let wanted = planet.pop / 80;
    if wanted <= i32::from(planet.defenses) {
        return None;
    }
    if planet
        .queue
        .iter()
        .any(|e| !e.ship && e.item == item::DEFENSE)
    {
        return None;
    }
    let room = i32::from(crate::resources::max_defenses(planet, race)) - i32::from(planet.defenses);
    if room <= 0 {
        return None;
    }
    Some(room.min(4))
}

/// `FAIFling` (`1090:7dd6`): a mass driver aimed at a neighbour, and packets
/// queued to throw at them. Only for a player of skill 2 or more (bits 10
/// to 12 of the player's `det`), never for the Cybertron, and not while a
/// packet (items 14 to 17) is already queued. The planet must have a
/// starbase whose driver flings at warp 10 or better (`IWarpMAFromLppl`),
/// more than 3,000 kT of minerals available between the three, and win a
/// one-in-four roll.
///
/// The target is drawn, one-in-*n* reservoir fashion, from the other
/// players' planets within 84 light years
/// (a pair of drivers, 225; the squares at `1090:7dce`, tripled when a
/// surface mineral tops 12,500 kT). A sighting lasts two turns beyond
/// the observation. Defence below 14 or population below 300,000 suffices.
/// The pass excludes
/// Alternate Reality and, at a starbase, Packet Physics.
/// The driver is set to warp 13 (stored as 9) and
/// the packets follow: eighty germanium ones when over 20,000 kT are to
/// hand and a two-in-three roll comes up; then thirty mixed at 3,001 /
/// 4,001 / 3,001 kT of ironium / boranium / germanium, fifteen at 1,501 /
/// 2,251 / 1,501, or otherwise, per mineral over 1,250 kT (boranium
/// 2,500), one packet of it per 200 kT over, one to twenty-five.
#[allow(clippy::too_many_arguments)]
fn ai_fling(
    state: &mut GameState,
    player: usize,
    me: i16,
    index: usize,
    available: &[i32; 4],
    rng: &mut Rng,
    report: &mut Report,
) -> bool {
    use crate::production::item;
    use crate::race::Prt;

    let planet = state.planets[index].clone();
    let control = state.players[player].control;
    let (personality, skill) = match control {
        crate::ai::Control::Computer {
            personality,
            skill_bits,
        } => (personality, skill_bits),
        crate::ai::Control::Human => (None, 0),
    };
    if personality == Some(AiPersonality::Cyber) {
        return false;
    }
    if planet
        .queue
        .iter()
        .any(|e| !e.ship && (item::PACKET_IRONIUM..=item::PACKET_MIXED).contains(&e.item))
    {
        return false;
    }
    if skill < 2 {
        return false;
    }
    if i64::from(available[0]) + i64::from(available[1]) + i64::from(available[2]) <= 3000 {
        return false;
    }
    if !planet.starbase {
        return false;
    }
    let designs = state.designs.get(player).cloned().unwrap_or_default();
    let driver = crate::production::mass_driver(&planet, &designs);
    if driver.warp < 10 || rng.random(4) != 0 {
        return false;
    }
    let Some(from) = planet.position else {
        return false;
    };
    let mut range2: i64 = if driver.paired { 50_625 } else { 7_056 };
    if planet.surface_min.iter().any(|&m| m > 12_500) {
        range2 *= 3;
    }
    let mut seen = 0i16;
    let mut target: Option<i16> = None;
    for other in &state.planets {
        let (Some(owner), Some(at)) = (other.owner, other.position) else {
            continue;
        };
        if owner == me {
            continue;
        }
        let Some(their_race) = usize::try_from(owner)
            .ok()
            .and_then(|o| state.players.get(o))
            .map(|p| &p.race)
        else {
            continue;
        };
        // 18:4e6e adds two to the unsigned observation turn. 18:4e7d
        // tests the high nibble and low twelve bits of the same word.
        if other
            .sighted_turn
            .is_some_and(|turn| turn.wrapping_add(2) < state.turn.cast_unsigned())
        {
            continue;
        }
        let (population, defence) = super::cyber::guesses(other);
        if defence >= 14 && population >= 750 {
            continue;
        }
        if their_race.prt() == Some(Prt::Ar) {
            continue;
        }
        if other.starbase && their_race.prt() == Some(Prt::Pp) {
            continue;
        }
        let dx = i64::from(from.x) - i64::from(at.x);
        let dy = i64::from(from.y) - i64::from(at.y);
        if dx * dx + dy * dy > range2 {
            continue;
        }
        seen = seen.saturating_add(1);
        if rng.random(seen) == 0 {
            target = Some(other.id);
        }
    }
    let Some(target) = target else {
        return false;
    };
    let planet = &mut state.planets[index];
    planet.fling_dest = Some(target);
    planet.fling_warp = 13 - 4;
    let mut queue = |item: u16, count: i32| {
        planet.queue.push(QueueItem {
            count,
            item,
            ship: false,
            completion: 0,
        });
    };
    // 18:4f8b reads the third mineral, not the resource budget.
    if available[2] > 20_000 && rng.random(3) != 0 {
        queue(item::PACKET_GERMANIUM, 80);
    }
    let [ir, bo, ge, _] = *available;
    if ir >= 3001 && bo >= 4001 && ge >= 3001 {
        queue(item::PACKET_MIXED, 30);
    } else if ir >= 1501 && bo >= 2251 && ge >= 1501 {
        queue(item::PACKET_MIXED, 15);
    } else {
        for (i, &amount) in available.iter().take(3).enumerate() {
            let over = if i == 1 { 2500 } else { 1250 };
            if amount > over {
                let count = ((amount - over) / 200).clamp(1, 25);
                queue(item::PACKET_IRONIUM + u16::try_from(i).unwrap_or(0), count);
            }
        }
    }
    report.flung.push((planet.id, target));
    true
}

/// `AddMinesToBlockedQueues` (`1090:1792`): at every own planet whose
/// queue's first item is neither a mine, alchemy (auto or plain) nor
/// terraforming, and is not due next year (`PszProductionETA`; "as needed"
/// counts as 600 years), the planet's resources — less the research share
/// — over the years until it is due are compared with the item's resource
/// cost: when they would cover it, the item is waiting on minerals, and
/// mines go in front of it — as many as the resources buy at the race's
/// mine cost, capped at what the planet could operate over what it has —
/// or, when that is none, one auto alchemy.
///
/// The queue is submitted at 18:110c before the selected copy is used
/// to compare the delivery dates with mines and with alchemy.
fn add_mines_to_blocked_queues(state: &mut GameState, player: usize, me: i16, report: &mut Report) {
    use crate::production::{eta_with_orbit, item, planetary_item_cost, QueueItem};
    use crate::race::RaceStat;

    let race = state.players[player].race.clone();
    let research_pct = state.players[player].research_pct;
    let designs = state.designs.get(player).cloned().unwrap_or_default();
    let energy = i16::from(state.players[player].research.levels[0]);
    let who = Builder::player(&state.players[player]);
    for &id in &report.planet_order {
        let Some(index) = state.planets.iter().position(|p| p.id == id) else {
            continue;
        };
        let planet = state.planets[index].clone();
        if planet.owner != Some(me) {
            continue;
        }
        let Some(head) = planet.queue.first().copied() else {
            continue;
        };
        if !head.ship
            && matches!(
                head.item,
                item::MINE | item::AUTO_ALCHEMY | item::ALCHEMY | item::TERRAFORM
            )
        {
            continue;
        }
        // 18:0fac selects this planet before estimating its queue.
        report.selected_queue = None;
        let orbital: Vec<_> =
            crate::mining::orbital_mines(&planet, &race, &designs, &state.fleets).collect();
        let due = eta_with_orbit(&planet, &who, research_pct, &designs, 0, &orbital).first;
        if due == 1 {
            continue;
        }
        let due = i64::from(if due == -1 { 600 } else { due });
        let cost = if head.ship {
            crate::production::design_cost_at(&planet, &designs, usize::from(head.item), &who, &who)
                .map(|c| c.resources)
        } else {
            planetary_item_cost(head.item, &race, state.tutorial).map(|c| c.resources)
        };
        let Some(cost) = cost else {
            continue;
        };
        let mut resources =
            i64::from(crate::resources::resources_at_planet(&planet, &race, energy).unwrap_or(0));
        if !planet.no_research {
            resources -= resources * i64::from(research_pct) / 100;
        }
        if i64::from(cost) > resources * (due - 1) {
            continue;
        }
        let room = (i64::from(crate::resources::max_operable_mines(&planet, &race, true))
            - i64::from(planet.mines))
        .max(0);
        let each = i64::from(race.stat(RaceStat::MineBuild)).max(1);
        let mines = room.min(resources / each);
        let mines = i32::try_from(mines).unwrap_or(i32::MAX);
        state.planets[index].queue.insert(
            0,
            QueueItem {
                count: mines.max(1),
                item: if mines == 0 {
                    item::AUTO_ALCHEMY
                } else {
                    item::MINE
                },
                ship: false,
                completion: 0,
            },
        );
        if mines > 0 {
            // 18:1125 compares the original item (now row one) with
            // mines in front, then with a single auto-alchemy in front.
            let mut selected = state.planets[index].clone();
            let next = |p: &crate::Planet| {
                let eta = eta_with_orbit(p, &who, research_pct, &designs, 1, &orbital).first;
                if eta == -1 {
                    700
                } else {
                    i64::from(eta)
                }
            };
            let with_mines = next(&selected);
            selected.queue[0].item = item::AUTO_ALCHEMY;
            selected.queue[0].count = 1;
            let with_alchemy = next(&selected);
            if with_alchemy < due && with_alchemy < with_mines {
                report.selected_queue = Some((id, selected.queue));
            } else if due < with_mines {
                selected.queue.remove(0);
                report.selected_queue = Some((id, selected.queue));
            }
        }
        report.blocked.push((planet.id, planet.queue));
        report.unblocked.push((planet.id, mines));
    }
}

/// 26:041d and 26:0491 omit factories and mines with no room left.
/// 26:0734 replaces their old entries with zero-count alchemy.
pub(super) fn validate_installations(planet: &mut crate::Planet, race: &crate::race::Race) {
    use crate::production::item;
    let full_mines = planet.mines >= crate::resources::max_mines(planet, race);
    let full_factories = planet.factories >= crate::resources::max_factories(planet, race);
    for entry in &mut planet.queue {
        if !entry.ship
            && ((entry.item == item::MINE && full_mines)
                || (entry.item == item::FACTORY && full_factories))
        {
            entry.item = item::ALCHEMY;
            entry.count = 0;
        }
    }
}

/// Reopening production matches entries against the inventory. Submit
/// the corrected copy only when this pass writes the queue (26:0734).
pub(super) fn validate_ship_entries(
    planet: &mut crate::Planet,
    designs: &[crate::design::ShipDesign],
) {
    for entry in &mut planet.queue {
        if entry.ship
            && designs
                .get(usize::from(entry.item))
                .is_none_or(|d| d.hull_id < 0 || d.obsolete)
        {
            entry.ship = false;
            entry.item = crate::production::item::ALCHEMY;
            entry.count = 0;
        }
    }
}

/// `FillProductionQueue` (`1090:9c1c`): `FFillProdMinesAndFactories` at
/// every own planet, mines at the front of the queue and factories at
/// the back.
pub(crate) fn fill_production_queues(
    state: &mut GameState,
    player: usize,
    personality: AiPersonality,
    report: &mut Report,
) {
    let race = state.players[player].race.clone();
    let ctx = crate::ai::production::Context {
        personality: Some(personality),
        research_pct: state.players[player].research_pct,
        tech: state.players[player].research.levels,
        turn: i32::from(state.turn),
        terraform_steps: 0,
        factories_cost_all_minerals: state.tutorial,
    };
    for &id in &report.planet_order {
        let Some(index) = state.planets.iter().position(|p| p.id == id) else {
            continue;
        };
        let planet = &state.planets[index];
        let committed = crate::ai::production::committed(state, player, planet);
        let hull = crate::production::starbase_hull(planet, &state.designs[player]);
        let left = crate::ai::production::remaining(planet, &race, &ctx, committed, hull);
        report.counted_factories = left[3] >= 0;
        let queued: i32 = planet
            .queue
            .iter()
            .filter(|q| !q.ship && q.item == crate::production::item::TERRAFORM)
            .map(|q| q.count)
            .sum();
        let ctx = crate::ai::production::Context {
            terraform_steps: crate::terraform::terraform_steps(planet, &race, ctx.tech) - queued,
            ..ctx
        };
        let selected = report
            .selected_queue
            .take()
            .filter(|(p, _)| *p == id)
            .map(|(_, queue)| queue);
        // Counts use the selected queue (21:1ef9); the alchemy guard
        // reads the queue on the planet (21:228c), before that edit.
        let decision = crate::ai::production::fill_queue(
            planet,
            &race,
            &ctx,
            left,
            selected.as_deref().unwrap_or(&planet.queue),
        );
        if !decision.changed() {
            continue;
        }
        report.before_fill.push((id, planet.queue.clone()));
        if let Some(selected) = selected {
            state.planets[index].queue = selected;
        }
        validate_ship_entries(&mut state.planets[index], &state.designs[player]);
        validate_installations(&mut state.planets[index], &race);
        let (mines, factories) = (decision.mines, decision.factories);
        for entry in decision.entries() {
            if entry.item == crate::production::item::FACTORY
                || entry.item == crate::production::item::ALCHEMY
            {
                state.planets[index].queue.push(entry);
            } else {
                state.planets[index].queue.insert(0, entry);
            }
        }
        report.filled.push((id, mines, factories));
    }
}
