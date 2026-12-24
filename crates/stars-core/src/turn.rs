//! Turn generation: the order in which a year happens.
//!
//! Source: `FGenerateTurn` (`10b0:0000`) and `Produce` (`10b8:0000`) in
//! `stars.2.7j.exe`. Full derivation in `docs/formulas/turn-order.md`.
//!
//! The original's pipeline is:
//!
//! ```text
//! DoOrders(0) → UnmarkMineFields → MoveThings(0) → MoveFleets →
//! ThingDecay → BreedColonistsInTransit → Produce → MoveThings(1) →
//! FuelFleets → DoOrders(1) → SweepForMines → HealShips →
//! AutoTerraform → RemoteTerraforming → SpankTheCheaters →
//! ValidateWaypoints → UpdateGuesses → turn++ → UpdatePlayerScores
//! ```
//!
//! and `Produce` itself is:
//!
//! ```text
//! MineMinerals → (per planet: resources → research skim → build queue)
//!              → UpdatePopulations → UpdateResearchStatus → RandomEvents
//! ```
//!
//! [`generate_turn`] implements the steps whose formulas are recovered. The
//! steps that need fleets, orders, ship designs or the components table are
//! listed in [`TurnReport::skipped`] rather than silently omitted, so a caller
//! can never mistake a partial turn for a complete one. `RandomEvents`
//! (see [`crate::events`]) is skipped only when the game was set up
//! without random events.

use crate::fleet::Fleet;
use crate::mining::mine_minerals;
use crate::movement::Point;
use crate::planet::Planet;
use crate::population::update_population;
use crate::research::Breakthrough;
use crate::rng::Rng;
use crate::{GameState, Player};

use crate::fleet::grobj::{FLEET as GROBJ_FLEET, POSITION as GROBJ_POSITION, THING as GROBJ_THING};

/// Whether a waypoint aimed at a `THING` names this particular object.
///
/// A thing's id in a waypoint is its **full** id: the nine-bit id, the owning
/// player, and in the top three bits the `ith` that says what kind of thing it
/// is. The models here keep the nine-bit id alone, so the kind has to be
/// checked against those top bits — without it, a fleet bound for wormhole 1
/// would be caught by anything else that happened to be object 1. Every one of
/// the 3,686 thing waypoints in the fixtures carries its kind: 3,346 name a
/// mineral packet and 340 a wormhole.
pub(crate) fn names_thing(target: Option<u16>, ith: u16, id: u16) -> bool {
    target.is_some_and(|t| t >> 13 == ith && t & 0x01FF == id)
}

/// `ith` for a minefield.
pub(crate) const ITH_MINEFIELD: u16 = 0;
/// `ith` for a wormhole.
pub(crate) const ITH_WORMHOLE: u16 = 2;
/// `ith` for the Mystery Trader.
pub(crate) const ITH_TRADER: u16 = 3;

/// What one generated turn did.
#[derive(Debug, Clone, Default)]
pub struct TurnReport {
    /// The year the game advanced to.
    pub year: i32,
    /// Minerals mined, per planet id, in kT.
    pub mined: Vec<(i16, [i32; 3])>,
    /// What each planet completed, as `(planet id, [(item id, count)])`.
    pub built: Vec<(i16, Vec<(u16, i32)>)>,
    /// Ships finished this year, as `(planet id, design slot, count)`. They are
    /// added to a fleet in orbit over the planet that built them.
    pub ships_built: Vec<(i16, u8, i32)>,
    /// Starbases finished this year, as `(planet id, design slot)` — the
    /// slot counted from 16, as the queue names it.
    pub starbases_built: Vec<(i16, u8)>,
    /// Fleets that moved, as `(fleet id, light years travelled)`.
    pub moved: Vec<(u16, i32)>,
    /// Population change per planet id, in units of 100 colonists.
    pub population: Vec<(i16, i32)>,
    /// Resources each player put into research.
    pub research_spending: Vec<i32>,
    /// Technology levels gained, per player.
    pub breakthroughs: Vec<Vec<Breakthrough>>,
    /// The year's battles — see [`crate::combat::do_battles`].
    pub battles: Vec<crate::combat::Outcome>,
    /// The year's bombings — see [`crate::bombing::do_bombing`].
    pub bombings: Vec<crate::bombing::Bombing>,
    /// Planets `AutoTerraform` moved this year — Claim Adjusters only.
    pub terraformed: Vec<i16>,
    /// Planets remote terraforming moved, as `(planet id, clicks applied)`.
    pub remote_terraformed: Vec<(i16, i32)>,
    /// Planets a colonist landing settled, invaded or defended.
    pub colonised: Vec<i16>,
    /// Waypoint tasks executed on arrival, as `(fleet id, task)`.
    pub tasks_done: Vec<(u16, u8)>,
    /// Planets mined from orbit, as `(planet id, minerals added)`.
    pub remote_mined: Vec<(i16, [i32; 3])>,
    /// Mines laid this year, as `(fleet id, kind, mines)`.
    pub mines_laid: Vec<(u16, u8, i32)>,
    /// Fleets that ran into a minefield, and what it cost them.
    pub mine_hits: Vec<(u16, crate::minefield::MineHit)>,
    /// Mines lost to decay, as `(field id, owner, mines)`.
    pub mines_decayed: Vec<(u16, i16, i32)>,
    /// Mines swept, as `(field id, owner, mines)`.
    pub mines_swept: Vec<(u16, i16, i32)>,
    /// Packets that landed, and what each did — see [`crate::packet::land`].
    pub packets_landed: Vec<crate::packet::Landing>,
    /// Packets thrown this year — see [`crate::packet::fling`].
    pub packets_flung: Vec<crate::packet::Flung>,
    /// Wormholes that jumped this year, by id.
    pub wormholes_moved: Vec<u16>,
    /// What became of each Mystery Trader, as `(trader id, event)`.
    pub trader_events: Vec<(u16, crate::wormhole::Event)>,
    /// Fleets that went through a wormhole, as `(fleet id, entered, left)`.
    pub wormhole_trips: Vec<(u16, u16, u16)>,
    /// Fleets that reached the Mystery Trader, and what came of it.
    pub trades: Vec<(u16, crate::wormhole::Gift)>,
    /// Trades a computer player made from a planet rather than a fleet, as
    /// `(planet id, gift)`. See [`crate::wormhole`].
    pub ai_trades: Vec<(i16, crate::wormhole::Gift)>,
    /// Interceptions a patrol ordered, as `(patrolling fleet, target fleet)`.
    pub patrols: Vec<(u16, u16)>,
    /// The scoreboard, one entry per player, after the year's events.
    pub scores: Vec<crate::score::PlayerScore>,
    /// Which victory conditions each player meets.
    pub victory: Vec<crate::victory::Met>,
    /// Players who have won, if the game is old enough for anyone to.
    pub winners: Vec<usize>,
    /// The year's random events — see [`crate::events`].
    pub events: crate::events::EventReport,
}

/// Advance the game by one year.
///
/// The steps performed, in the original's order, are: mining, the per-planet
/// resource and research split, population update, the research advance, the
/// Claim Adjuster's free terraforming, and remote terraforming from orbit.
/// Everything else is reported in [`TurnReport::skipped`].
///
/// `rng` supplies the mining rounding draws; pass a generator seeded from the
/// game to reproduce a specific turn.
pub fn generate_turn(state: &mut GameState, rng: &mut Rng) -> TurnReport {
    generate_turn_with_orders(state, &TurnOrders::default(), rng)
}

/// What the players' orders leave for the turn itself to settle.
///
/// A `.x` file is a replay of what a player's client already did, so
/// [`crate::replay`] has carried it out by the time a turn is generated. This
/// is what is not over with that.
#[derive(Debug, Clone, Default)]
pub struct TurnOrders {
    /// Colonists put down on planets of others, whose landings are settled
    /// together with those the first orders of the year make (`DropColonists`).
    pub landings: Vec<crate::orders::ColonistDrop>,
    /// What the replay has to tell the players, which comes before the rest of
    /// the year's news.
    pub news: Vec<crate::message::Message>,
    /// Messages the players wrote to one another, which the host delivers
    /// with the year's news.
    pub messages: Vec<stars_formats::PlayerMessage>,
    /// Fleets whose ships the players split, merged or moved about
    /// (`FLEET.fCompChg`), by owner and number.
    pub regrouped: std::collections::BTreeSet<(i16, u16)>,
}

/// Advance the game by one year, settling what the players' orders left open.
pub fn generate_turn_with_orders(
    state: &mut GameState,
    orders: &TurnOrders,
    rng: &mut Rng,
) -> TurnReport {
    let mut report = TurnReport {
        research_spending: vec![0; state.players.len()],
        breakthroughs: vec![Vec::new(); state.players.len()],
        ..TurnReport::default()
    };

    // Last year's news is last year's. The original reloads the host file at
    // the head of `FGenerateTurn`, so nothing a previous year said survives
    // into this one. What the replay of the orders had to say comes first.
    state.messages.clone_from(&orders.news);
    state.battles.clear();
    state.revealed_designs.clear();
    state.levels_at_load = state.players.iter().map(|p| p.research.levels).collect();
    let books = state.designs.iter().enumerate();
    let counted = books.map(|(player, designs)| {
        let slots = 0..designs.len();
        slots.map(|slot| state.ships_of(player, slot)).collect()
    });
    state.ships_counted = counted.collect();
    // The players' letters to one another go out with this year's news
    // (`FLoadLogFile` gathers them into `vlpmsgplrOut`, and
    // `WritePlayerMessages` puts each into the files of those it is for).
    state.player_messages = orders.messages.clone();
    for player in &mut state.players {
        player.learned_tech_this_year = false;
    }
    for fleet in &mut state.fleets {
        fleet.marks.no_heal = false;
        fleet.marks.skipped = false;
    }
    for planet in &mut state.planets {
        planet.starbase_attacked = false;
    }
    // Armour goes by the race that has the plans (`UpdateShdefCost`), which
    // new ones did not come with.
    for (player, designs) in state.players.iter().zip(&mut state.designs) {
        // The plans of one who is dead are forgotten the year after.
        if player.dead {
            designs.fill(crate::design::ShipDesign::none());
        }
        let regenerating = player.race.has_lrt(crate::race::lrt::REGENERATING_SHIELDS);
        for design in designs {
            design.resolve_picture();
            if let Some(armor) = design.armor(regenerating) {
                design.stored_armor = u16::try_from(armor).unwrap_or(u16::MAX);
            }
        }
    }
    // What is in space is as of this year (`FReadPlrFile` stamps it).
    let year = state.turn.unsigned_abs();
    state.minefields.iter_mut().for_each(|f| f.turn = year);
    state.packets.iter_mut().for_each(|p| p.turn = year);
    state.wormholes.iter_mut().for_each(|w| w.turn = year);
    state.traders.iter_mut().for_each(|t| t.turn = year);

    // A player who has never designed anything has no designs.
    let players = state.players.len();
    state.designs.resize_with(players, Vec::new);

    // --- ValidateWaypoints, for the first of three times, and the fleets that
    // follow others.
    let mut chases = follow_fleets(state, &orders.regrouped, rng);

    // --- DoOrders(0) -> SatisfyOrders(1), DropColonists, SatisfyOrders(2):
    // the tasks on the waypoint a fleet already stands at, before it
    // moves — a Transport set at the current planet unloads and then
    // loads, a Colonize colonises, a Scrap scraps — each pass's landings
    // settled before the next, and with the first those of the orders.
    // `SatisfyOrders(1)` forgets who is chased and who was regrouped.
    note_inhabited(state);
    chases.targeted.clear();
    let nobody = std::collections::BTreeSet::new();
    let mut recycled = crate::dismantle::Recycled::new();
    let mut landings = orders.landings.clone();
    for pass in [1u8, 2] {
        let drops = crate::orders::execute_tasks_pass(state, pass, rng, &mut recycled, &mut report);
        landings.extend(drops);
        let settled = crate::orders::resolve_colonist_drops_with(state, &landings, Some(rng));
        landings.clear();
        report.colonised.extend(settled);
        if pass == 1 {
            update_research(state, false, &mut report);
        }
    }

    check_races(state);

    // --- UnmarkMineFields (`10b8:7638`): who can see each field *now*
    // starts the year empty; the scanners fill it in again at the end.
    for field in &mut state.minefields {
        field.visible_to = 0;
    }

    // --- MoveThings(0): the packets already in flight cross a year, and the
    // Mystery Trader does too, before anything else happens.
    let any_flies = !state.traders.is_empty() || state.packets.iter().any(|p| p.flies(false));
    report.packets_landed = move_packets(state, false, rng);
    report.trader_events = move_traders(state, rng);
    if any_flies {
        validate_waypoints(state, &mut chases, &nobody, rng);
    }

    // --- MoveFleets, which happens before Produce. It zeroes every fleet's
    // heading, and the mark that it is chased with it (`22:1f92`).
    chases.targeted.clear();
    crate::flight::move_fleets(state, &chases.following, &mut report, rng);

    // --- ThingDecay: an armed field goes off under everyone inside it, and
    // then every field loses a slice of itself. A field that runs out is gone.
    report.mine_hits.extend(detonate_minefields(state, rng));
    report.mines_decayed = decay_minefields(state);
    decay_packets(state);

    // --- BreedColonistsInTransit.
    crate::population::breed_in_transit(state, rng);

    // --- Produce: mine first, so this year's minerals are on the surface
    // before anything can spend them.
    for index in 0..state.planets.len() {
        // A planet the file only scanned has no population or installations to
        // simulate; it is present so the player's own view of the galaxy is
        // complete, not so it can be run.
        if !state.planets[index].detail.is_full() {
            continue;
        }
        let Some(race) = owner_race(state, index) else {
            continue;
        };
        let mut mined = mine_minerals(&mut state.planets[index], &race, None, rng);
        let id = state.planets[index].id;
        // An Alternate Reality race's own fleets in orbit mine along with it,
        // and have then done their work for the year.
        if race.is_ar() && state.planets[index].pop != 0 {
            let here = |f: &Fleet| {
                !f.is_empty()
                    && f.owner == state.planets[index].owner.unwrap_or(-1)
                    && f.orbiting == u16::try_from(id).ok()
                    && matches!(&f.waypoints[..], [here] if here.task == TASK_REMOTE_MINE)
            };
            let miners: Vec<(usize, i32)> = (0..state.fleets.len())
                .filter(|at| here(&state.fleets[*at]))
                .filter_map(|at| {
                    let fleet = &state.fleets[at];
                    let designs = state.designs.get(usize::try_from(fleet.owner).ok()?)?;
                    let mines = crate::mining::remote_mines(designs, &fleet.stacks);
                    (mines > 0).then_some((at, mines))
                })
                .collect();
            for (at, mines) in miners {
                let more = mine_minerals(&mut state.planets[index], &race, Some(mines), rng);
                for (sum, more) in mined.iter_mut().zip(more) {
                    *sum += more;
                }
                state.fleets[at].marks.here_all_turn = false;
            }
        }
        report.mined.push((id, mined));
    }

    // --- Produce: every planet works through its queue, and what that leaves
    // of its resources goes to research with the share taken off the top.
    for index in 0..state.planets.len() {
        if state.planets[index].detail.is_full() {
            let extra = recycled.get(&state.planets[index].id).copied();
            crate::produce::produce(state, index, extra.unwrap_or(0), rng, &mut report);
        }
    }

    // --- Produce: population update.
    for index in 0..state.planets.len() {
        let Some(race) = owner_race(state, index) else {
            continue;
        };
        let hull = starbase_hull_of(state, index);
        let change = crate::population::update_population_with_starbase(
            &mut state.planets[index],
            &race,
            hull,
        );
        if let Some(change) = change {
            let planet = &state.planets[index];
            report.population.push((planet.id, change.delta));
            let owner = planet.owner.and_then(|o| usize::try_from(o).ok());
            if let (Some(player), true) = (owner, change.delta < 0 && planet.pop > 0) {
                use crate::message::{id, Message};
                let lost = Message::long(-change.delta);
                let desirability = crate::hab::pct_planet_desirability(planet, &race);
                let (id, more) = if desirability < 0 {
                    let before = Message::long(planet.pop - change.delta);
                    let after = Message::long(planet.pop);
                    (id::POPULATION_FELL, [before, after].concat())
                } else {
                    (id::POPULATION_OVERCROWDED, lost.to_vec())
                };
                state.messages.push(Message {
                    player,
                    id,
                    object: planet.id,
                    params: [vec![planet.id], more].concat(),
                });
            }
        }
        // `UpdatePopulations` (`10b8:50a0`): a planet with an owner and
        // nobody left on it is given up — "died off" when this year's
        // change took the last of them, "jumped ship" when there were
        // none to begin with — and `UninhabitPlanet` clears it.
        let planet = &state.planets[index];
        if planet.owner.is_some() && planet.pop <= 0 {
            let id = planet.id;
            let owner = usize::try_from(planet.owner.unwrap_or(-1)).ok();
            let died = change.is_some_and(|c| c.delta < 0);
            let ar = race.prt() == Some(crate::race::Prt::Ar);
            if let Some(player) = owner {
                let base = if died {
                    crate::message::id::COLONISTS_DIED_OFF
                } else {
                    crate::message::id::COLONISTS_JUMPED_SHIP
                };
                state.messages.push(crate::message::Message {
                    player,
                    id: base + u16::from(ar),
                    object: id,
                    params: vec![id],
                });
            }
            let ca = race.prt() == Some(crate::race::Prt::Ca);
            crate::bombing::uninhabit(&mut state.planets[index], ca);
        }
    }

    // --- Produce: research advance.
    for (player, resources) in state.players.iter_mut().zip(&report.research_spending) {
        player.research_last_year = *resources;
    }
    update_research(state, true, &mut report);

    // --- Produce: random events, the last thing `Produce` does
    // (`10b8:0c87`), unless the game was set up without them.
    if state.random_events {
        report.events = crate::events::random_events(state, rng);
    }

    // --- MoveThings(1): a packet thrown this year covers half a year, and
    // decays for it; and the wormholes think about moving.
    let any_flies = state.packets.iter().any(|p| p.flies(true));
    report.packets_landed.extend(move_packets(state, true, rng));
    report.wormholes_moved = move_wormholes(state, rng);
    if any_flies {
        validate_waypoints(state, &mut chases, &nobody, rng);
    }

    // --- FuelFleets: a fleet in orbit of a starbase with a dock — its own
    // or a friend's — leaves the year with a full tank.
    fuel_fleets(state);

    // --- DoOrders(1) -> DoBattles: fleets that have come to share a place
    // with an enemy fight, before anything lands or unloads.
    note_inhabited(state);
    report.battles = crate::combat::do_battles(state, rng);
    // --- DoBombing, straight after the battles: the bombers in orbit of an
    // enemy planet with no starbase left.
    report.bombings = crate::bombing::do_bombing(state, rng);

    // --- DoOrders(1) -> DoThingInteractions(1): a fleet that has come to rest
    // on the Mystery Trader trades with it, and a computer player with a
    // starbase planet near one trades without sending anything. It happens
    // here, after movement and before the arrival tasks, which is why a fleet
    // cannot both trade and carry out a task in the same year: the Trader
    // keeps the fleet.
    let (trades, ai_trades) = trade_with_trader(state, &mut report, rng);
    report.trades = trades;
    report.ai_trades = ai_trades;

    // --- DoOrders(1) -> SatisfyOrders(3), DropColonists, SatisfyOrders(4):
    // the tasks a fleet performs on arrival. Laying mines and remote mining
    // are tasks of the first of the two passes.
    for pass in [3u8, 4] {
        let drops = crate::orders::execute_tasks_pass(state, pass, rng, &mut recycled, &mut report);
        let settled = crate::orders::resolve_colonist_drops_with(state, &drops, Some(rng));
        report.colonised.extend(settled);
        if pass == 3 {
            update_research(state, false, &mut report);
        }
    }

    // --- SweepForMines, which the original runs late, after the second pass
    // of orders: everything armed with beams clears what it is sitting in.
    report.mines_swept = sweep_minefields(state);

    // --- HealShips: damaged ships mend a share of their armour, faster
    // the safer they sit; a fleet that fought, hit a mine or jumped a gate
    // this year does not, and neither does a starbase that was attacked.
    heal_ships(state);

    // --- Patrol: every patrolling fleet looks for something to intercept.
    // The original does this as it writes each player's file, after
    // everything else has happened, because a patrol is decided from that
    // player's view — so it is done in `detect_things`, at the year's end.

    // --- AutoTerraform: the Claim Adjuster's free terraforming, which the
    // pipeline runs after Produce. It is a no-op for every other race.
    for index in 0..state.planets.len() {
        if !state.planets[index].detail.is_full() {
            continue;
        }
        let Some(owner) = state.planets[index].owner else {
            continue;
        };
        let Some(player) = usize::try_from(owner)
            .ok()
            .and_then(|i| state.players.get(i))
        else {
            continue;
        };
        let (race, tech) = (player.race.clone(), player.research.levels);
        let planet = &mut state.planets[index];
        let done = crate::terraform::auto_terraform(planet, &race, tech, rng);
        let mut tell = |id: u16, param: i16| {
            state.messages.push(crate::message::Message {
                player: usize::try_from(owner).unwrap_or(0),
                id,
                object: planet.id,
                params: vec![planet.id, param],
            });
        };
        if let Some(variable) = done.underlying {
            tell(crate::message::id::ENGINEERS_IMPROVED, variable as i16);
        }
        if done.terraformed {
            let value = crate::hab::pct_planet_desirability(planet, &race);
            tell(crate::message::id::AUTO_TERRAFORMED, value);
        }
        if done.underlying.is_some() || done.terraformed {
            report.terraformed.push(planet.id);
        }
    }

    // --- RemoteTerraforming: Orbital Adjusters acting from orbit, step 17.
    for index in 0..state.fleets.len() {
        use crate::message::{fleet_object, id, Message};
        let fleet = &state.fleets[index];
        let Some(orbiting) = fleet.orbiting.filter(|_| !fleet.is_empty()) else {
            continue;
        };
        let owner = fleet.owner;
        let Some(designs) = usize::try_from(owner)
            .ok()
            .and_then(|i| state.designs.get(i))
        else {
            continue;
        };
        let stacks: Vec<_> = fleet
            .stacks
            .iter()
            .filter_map(|st| designs.get(usize::from(st.design)).map(|d| (d, st.count)))
            .collect();
        let clicks = crate::terraform::orbital_adjusters(&stacks);
        if clicks <= 0 {
            continue;
        }
        let Some(planet_index) = state
            .planets
            .iter()
            .position(|p| p.id == i16::try_from(orbiting).unwrap_or(-1))
        else {
            continue;
        };
        let planet = &state.planets[planet_index];
        let Some(planet_owner) = planet.owner else {
            continue;
        };
        let has_starbase = planet.starbase;
        let same_owner = planet_owner == owner;
        let friendly = usize::try_from(owner)
            .ok()
            .and_then(|i| state.players.get(i))
            .is_some_and(|p| p.regards_as_friend(planet_owner));
        let Some(intent) = crate::terraform::remote_intent(same_owner, friendly, has_starbase)
        else {
            continue;
        };
        let (Some(fleet_player), Some(planet_player)) = (
            usize::try_from(owner)
                .ok()
                .and_then(|i| state.players.get(i)),
            usize::try_from(planet_owner)
                .ok()
                .and_then(|i| state.players.get(i)),
        ) else {
            continue;
        };
        let race = crate::terraform::remote_race(&fleet_player.race, &planet_player.race);
        let tech = fleet_player.research.levels;
        let inhabitants = planet_player.race.clone();
        let value = |planet: &Planet| crate::hab::pct_planet_desirability(planet, &inhabitants);
        let before = value(planet);
        let done = crate::terraform::remote_terraform(
            &mut state.planets[planet_index],
            &race,
            tech,
            clicks,
            intent,
        );
        let planet = &state.planets[planet_index];
        if done > 0 {
            report.remote_terraformed.push((planet.id, done));
        }
        let after = value(planet);
        let (changed, unable) = match intent {
            crate::terraform::Intent::Help => (id::PLANET_IMPROVED, id::PLANET_AT_ITS_BEST),
            crate::terraform::Intent::Harm => (id::PLANET_DEGRADED, id::PLANET_AT_ITS_WORST),
        };
        let word = state.fleets[index].word();
        let mut news = vec![(owner, fleet_object(word))];
        if after != before && !same_owner {
            news.push((planet_owner, planet.id));
        }
        for (player, object) in news {
            let mut params = vec![word as i16, planet.id, before];
            params.extend((after != before).then_some(after));
            state.messages.push(Message {
                player: usize::try_from(player).unwrap_or(0),
                id: if after == before { unable } else { changed },
                object,
                params,
            });
        }
    }

    // --- ValidateWaypoints: legs aimed at things that moved follow them,
    // legs aimed at fleets that are gone from the spot pick another there.
    validate_waypoints(state, &mut chases, &nobody, rng);
    // The fleets destroyed during the year are not written out.
    state.fleets.retain(|f| !f.is_empty());

    // --- UpdateGuesses: what everybody else's scanners will say of each
    // inhabited planet next year.
    update_guesses(state, rng);

    state.turn += 1;
    report.year = state.year();

    // --- UpdatePlayerScores, which the original runs near the end of the
    // year, once everything that could change a score has happened.
    report.scores = crate::score::scores(state);
    mark_the_dead(state, &report.scores);
    let (met, winners) = crate::victory::resolve(state, &report.scores);
    report.victory = met;
    report.winners = winners;
    declare_the_winners(state, &report.scores, &report.winners);

    crate::score::update_standings(state, &report.scores, &report.victory, &report.winners);

    // Only ship plans can become gifts. 22:0be0 advances by 0x8d bytes
    // until 0x8d0, stopping before the first starbase slot.
    for (player, designs) in state.players.iter().zip(&mut state.designs) {
        let who = crate::parts::Builder::player(player).in_tutorial(state.tutorial);
        for design in designs
            .iter_mut()
            .take(usize::from(crate::startup::FIRST_STARBASE_SLOT))
            .filter(|d| d.hull_id >= 0)
        {
            design.gift |= !design.can_be_built(&who);
        }
    }

    // --- SetVisiblePlanFleet, run for each player as their file is written:
    // what their scanners found among the space objects is remembered on
    // the objects themselves.
    report.patrols = detect_things(state, chases, rng);
    report
}

/// `UpdateResearchStatus` (`23:4c50` in 2.60i): every player's research goes
/// on, with what the year gave to it when `year` is set, and otherwise with
/// what turned up in a landing or came from the Mystery Trader. One message a
/// level, and one for each part it brings.
///
/// When the year's research is done, each Super Stealth race learns something
/// from everybody's.
fn update_research(state: &mut GameState, year: bool, report: &mut TurnReport) {
    let slow_tech = state.slow_tech;
    let mut spent = [0; crate::research::TECH_FIELDS];
    for index in 0..state.players.len() {
        let player = &mut state.players[index];
        let resources = year.then_some(player.research_last_year);
        let limit = player.tech_limit();
        let advance = crate::research::advance_research(
            &mut player.research,
            &player.race,
            resources,
            slow_tech,
            limit,
        );
        for (sum, more) in spent.iter_mut().zip(advance.spent) {
            *sum += more;
        }
        tell_of_research(state, index, &advance.gained);
        report.breakthroughs[index].extend(advance.gained);
    }
    let alive = state.players.iter().filter(|p| !p.dead).count();
    if !year || alive <= 1 {
        return;
    }
    let mut learned = false;
    for (index, player) in state.players.iter_mut().enumerate() {
        let gain = crate::research::super_stealth_gain(
            &player.race,
            &spent,
            i32::try_from(alive).unwrap_or(0),
        );
        for (field, gain) in gain.into_iter().enumerate().filter(|(_, gain)| *gain > 0) {
            learned = true;
            state.messages.push(crate::message::Message {
                player: index,
                id: crate::message::id::RESEARCH_FROM_SPYING,
                object: crate::message::RESEARCH_OBJECT,
                params: vec![field as i16, gain as i16],
            });
            player.research.points[field] += if slow_tech { (gain + 1) >> 1 } else { gain };
        }
    }
    if learned {
        update_research(state, false, report);
    }
}

/// Tell a player of the levels they have gained and what those bring.
fn tell_of_research(state: &mut GameState, index: usize, gained: &[Breakthrough]) {
    let general = state.players[index]
        .race
        .has_lrt(crate::race::lrt::GENERALIZED_RESEARCH);
    let tutorial = state.tutorial;
    for (nth, gain) in gained.iter().enumerate() {
        state.messages.push(crate::message::Message {
            player: index,
            id: if general {
                crate::message::id::TECH_LEVEL_GAINED_GENERAL
            } else {
                crate::message::id::TECH_LEVEL_GAINED
            },
            object: crate::message::RESEARCH_OBJECT,
            params: vec![
                i16::from(gain.level),
                n_i16(i32::try_from(gain.field).unwrap_or(0)),
                n_i16(i32::try_from(gain.continues_in).unwrap_or(0)),
            ],
        });
        // And what the level brings: `UpdateResearchStatus` walks the
        // categories from the engines up, one bit at a time, and for
        // each part the player may now build whose requirement in
        // this field is exactly the new level sends a word about it —
        // its browser word as the object for a component, the Ship
        // Design dialog for a hull. A Total Terraforming race skips
        // the three terraforming modules its trait replaces.
        let mut builder =
            crate::parts::Builder::player(&state.players[index]).in_tutorial(tutorial);
        // The levels that came after this one are not known of yet.
        for later in &gained[nth + 1..] {
            builder.levels[later.field] -= 1;
        }
        let total_terraforming = builder.race.has_lrt(crate::race::lrt::TT);
        for (category_index, category) in (0..16u16).map(|i| (i, 1u16 << i)) {
            let mut item = 0usize;
            loop {
                let status = crate::parts::availability(&builder, category, item);
                if status == crate::parts::Availability::Missing {
                    break;
                }
                let skipped = category == crate::components::slot::TERRA
                    && total_terraforming
                    && matches!(item, 8 | 12 | 16);
                if status.is_available()
                    && !skipped
                    && crate::parts::part(category, item).is_some_and(|p| {
                        p.tech[gain.field] == i8::try_from(gain.level).unwrap_or(i8::MAX)
                    })
                {
                    use crate::components::slot;
                    use crate::message::id;
                    let (id, object) = match category {
                        slot::SB_HULL => (id::BREAKTHROUGH_STARBASE_HULL, -3),
                        slot::HULL => (id::BREAKTHROUGH_HULL, -3),
                        slot::PLANETARY if (9..14).contains(&item) => {
                            (id::BREAKTHROUGH_DEFENSE, part_word(category_index, item))
                        }
                        slot::PLANETARY if item < 9 => {
                            (id::BREAKTHROUGH_SCANNER, part_word(category_index, item))
                        }
                        _ => (id::BREAKTHROUGH_PART, part_word(category_index, item)),
                    };
                    state.messages.push(crate::message::Message {
                        player: index,
                        id,
                        object,
                        params: vec![
                            n_i16(i32::try_from(gain.field).unwrap_or(0)),
                            category as i16,
                            n_i16(i32::try_from(item).unwrap_or(0)),
                        ],
                    });
                }
                item += 1;
            }
        }
    }
}

/// A message put at the front of the year's news (`FSendPrependedPlrMsg`).
fn prepend_message(state: &mut GameState, player: usize, id: u16, params: Vec<i16>) {
    state.messages.insert(
        0,
        crate::message::Message {
            player,
            id,
            object: -4,
            params,
        },
    );
}

/// `UpdatePlayerScores` (`10b8:6258`), the first thing it does with a
/// score: a player with no planet, no ship of any kind and not yet dead
/// is dead from now on, and everybody else hears it (`0xbb`).
fn mark_the_dead(state: &mut GameState, scores: &[crate::score::PlayerScore]) {
    for player in 0..state.players.len() {
        let Some(score) = scores.get(player) else {
            continue;
        };
        let nothing_left = score.planets == 0
            && score.unarmed_ships == 0
            && score.escort_ships == 0
            && score.capital_ships == 0;
        if !nothing_left || state.players[player].dead {
            continue;
        }
        state.players[player].dead = true;
        let word = i16::try_from(player).unwrap_or(0) | 0x30;
        for other in (0..state.players.len()).filter(|o| *o != player) {
            prepend_message(
                state,
                other,
                crate::message::id::PLAYER_ELIMINATED,
                vec![word],
            );
        }
    }
}

/// The end of `UpdatePlayerScores` (`10b8:6258`): with the winners known,
/// the game is over (`gd.fGameOverMan`) and everybody is told — the
/// winner alone (`0xb6`), the winners together (`0xb7`, each with the
/// others), the rest (`0xb5`, with the winners), the dead (`0xb8`); or,
/// with one player left standing, that player (`0xbc`) and the dead
/// (`0xb8`). Nothing is said while the game goes on.
fn declare_the_winners(
    state: &mut GameState,
    scores: &[crate::score::PlayerScore],
    winners: &[usize],
) {
    use crate::message::id;
    let decided = crate::victory::decided(state);
    state.game_over = decided || !winners.is_empty();
    if !state.game_over {
        return;
    }
    if decided {
        // The leader is the one the original congratulates, dead or not.
        let leader = scores.iter().rposition(|s| s.rank == 1).unwrap_or(0);
        for player in 0..state.players.len() {
            if player == leader {
                if !state.players[player].dead {
                    prepend_message(state, player, id::LAST_ONE_STANDING, Vec::new());
                }
            } else {
                prepend_message(state, player, id::GAME_OVER_DEAD, Vec::new());
            }
        }
        return;
    }
    let mask: u16 = winners.iter().fold(0, |m, w| {
        m | (1u16 << (u16::try_from(*w).unwrap_or(0) & 15))
    });
    for player in 0..state.players.len() {
        let mine = 1u16 << (u16::try_from(player).unwrap_or(0) & 15);
        let word = |m: u16| i16::from_ne_bytes(m.to_ne_bytes());
        // The original hands every one of these the mask; the record
        // keeps only what the message's parameter count allows.
        let (which, params) = if state.players[player].dead {
            (id::GAME_OVER_DEAD, Vec::new())
        } else if mask & mine == 0 {
            (id::GAME_WON_BY_OTHERS, vec![word(mask)])
        } else if mask == mine {
            (id::GAME_WON, Vec::new())
        } else {
            (id::GAME_WON_SHARED, vec![word(mask & !mine)])
        };
        prepend_message(state, player, which, params);
    }
}

/// Holds every race to the bounds of the race wizard, and a person's to its
/// budget as well, once the orders are in (`22:06e0` in 2.60i).
fn check_races(state: &mut GameState) {
    use crate::message::{id, Message};
    use crate::race::{STAT_MAX, STAT_MIN};
    for (index, player) in state.players.iter_mut().enumerate() {
        let bounds = STAT_MIN.iter().zip(STAT_MAX);
        for (value, (least, most)) in player.race.attrs.iter_mut().zip(bounds) {
            *value = (*value).clamp(*least, most);
        }
        if player.research_pct > 100 {
            player.research_pct = 15;
        }
        player.race.pct_ideal_growth = player.race.pct_ideal_growth.clamp(1, 20);
        let person = !player.control.is_computer();
        if person && crate::advantage::cut_to_budget(&mut player.race) {
            state.messages.push(Message {
                player: index,
                id: id::RACE_ALTERED,
                object: -1,
                params: Vec::new(),
            });
        }
    }
}

/// The marks the file-writing passes leave on the space objects
/// (`SetVisPFPlanets` `1070:abde`, `SetVisPFFleets` `1070:a100`,
/// `SetVisPFThings` `1070:b9ee`), for every player in turn: a minefield a
/// scanner reaches is detected for good (`grbitPlr`) and seen this year
/// (`grbitPlrNow`); a wormhole end a scanner reaches is seen (`grbitPlr`),
/// which a jump later forgets. What cloaked fleets a Space Demolition race's
/// minefields catch is rolled for. Then, from the same view, the player's
/// patrols pick their targets and their orders are looked over
/// (`FWriteDataFile`, `1070:5964`). Returns the interceptions the patrols
/// ordered.
///
/// The files get a number of the year they were made in and a salt each, which
/// come out of the same generator in between.
fn detect_things(state: &mut GameState, chases: Chases, rng: &mut Rng) -> Vec<(u16, u16)> {
    const GENERATIONS: i16 = 8;
    // WriteBOF (14:5470) adds GetTickCount to each draw. The turn
    // clock starts on 1 Jan 1980 and reads noon on 1 Jan 1996.
    const TICKS: u64 = (5844 * 24 + 12) * 3_600_000;
    let salt =
        |rng: &mut Rng| ((TICKS as u16).wrapping_add(rng.random(2000).unsigned_abs())) & 0x7ff;
    state.player_salts.clear();
    state.generation = u8::try_from(rng.random(GENERATIONS)).unwrap_or(0);
    state.caught_in_minefields.clear();
    state.patrol_marks.clear();
    state.targeted = chases.targeted;
    state.minefields_found.clear();
    state.minefields_scanned.clear();
    state.wormholes_found.clear();
    let mut patrols = Vec::new();
    for player in 0..state.players.len() {
        let mut caught = Vec::new();
        let view = crate::visibility::view_with(state, player, |fleet, cloak| {
            let found = i32::from(rng.random(100)) >= cloak;
            if found {
                caught.push((player, fleet.owner, fleet.id));
            }
            found
        });
        state.caught_in_minefields.extend(caught);
        let bit = 1u16 << (u16::try_from(player).unwrap_or(0) & 15);
        for &index in &view.minefields {
            if let Some(field) = state.minefields.get_mut(index) {
                let key = (field.owner, field.id);
                if field.detected_by & bit == 0 {
                    *state.minefields_found.entry(key).or_default() |= bit;
                }
                if field.visible_to & bit == 0 {
                    *state.minefields_scanned.entry(key).or_default() |= bit;
                }
                field.detected_by |= bit;
                field.visible_to |= bit;
            }
        }
        for &index in &view.wormholes {
            if let Some(hole) = state.wormholes.get_mut(index) {
                if hole.detected_by & bit == 0 {
                    *state.wormholes_found.entry(hole.id).or_default() |= bit;
                }
                hole.detected_by |= bit;
            }
        }
        let ordered = crate::patrol::look_over_fleets(state, player, &view);
        patrols.extend(ordered);
        state.player_salts.push(salt(rng));
    }
    state.host_salt = Some(salt(rng));
    patrols
}

/// The first thing `DoOrders` does, before the battles.
fn note_inhabited(state: &mut GameState) {
    for planet in &mut state.planets {
        planet.was_inhabited = planet.owner.is_some();
    }
}

/// The race owning `planets[index]`, cloned so the planet can be mutated.
/// What a planet produces in resources this year, by itself.
pub(crate) fn planet_resources(state: &GameState, index: usize) -> i32 {
    let planet = &state.planets[index];
    let owner = planet.owner.and_then(|o| usize::try_from(o).ok());
    owner
        .and_then(|o| state.players.get(o))
        .and_then(|player| {
            crate::resources::resources_at_planet_with_starbase(
                planet,
                &player.race,
                i16::from(player.research.levels[0]),
                starbase_hull_of(state, index),
            )
        })
        .map_or(0, i32::from)
}

/// The hull of a planet's starbase, for the Alternate Reality maximum.
pub(crate) fn starbase_hull_of(state: &GameState, index: usize) -> Option<i16> {
    let planet = &state.planets[index];
    let owner = usize::try_from(planet.owner?).ok()?;
    crate::production::starbase_hull(planet, state.designs.get(owner)?)
}

fn owner_race(state: &GameState, index: usize) -> Option<crate::Race> {
    let owner = state.planets[index].owner?;
    let owner_index = usize::try_from(owner).ok()?;
    state.players.get(owner_index).map(|p| p.race.clone())
}

/// Advance every planet's population by one year without a full turn.
///
/// This is the `UpdatePopulations` step on its own, kept for callers that want
/// to study growth in isolation.
pub fn update_populations(planets: &mut [Planet], players: &[Player]) {
    for planet in planets.iter_mut() {
        let Some(owner) = planet.owner else { continue };
        let Ok(index) = usize::try_from(owner) else {
            continue;
        };
        let Some(player) = players.get(index) else {
            continue;
        };
        update_population(planet, &player.race);
    }
}

/// `AutoRouteFleet` (`1080:1e52`; `16:13f8` in 2.60i): a ship built at a
/// planet with a **route** leaves the yard with a leg to the route's end — a
/// Route task, at a warp found thus: `IFindIdealWarp`'s cruising warp; "Use
/// Stargate" instead when both planets are the owner's, both starbases carry a
/// gate, the fleet carries nothing and its heaviest design would jump undamaged
/// (`MdCalcStargateDamage`); else, below warp 9 with a **dock** at the far
/// end to refuel at, the fastest warp up to 9 whose range covers the leg;
/// then the slowest warp from 2 up that takes no more years over the leg than
/// that one, counted as the light years divided by the warp twice, cut off each
/// time; then lower still while the tank will not cover the leg.
pub(crate) fn auto_route_fleet(state: &mut GameState, index: usize, planet: i16) {
    let owner = state.fleets[index].owner;
    // AutoRouteFleet adds the leg even when its end is here (16:1404).
    let Some(destination) = state
        .planets
        .iter()
        .find(|p| p.id == planet && p.owner == Some(owner))
        .and_then(|p| p.route_dest)
    else {
        return;
    };
    let Some(to) = state
        .planets
        .iter()
        .chain(state.known_planets.iter())
        .find(|p| p.id == destination)
        .and_then(|p| p.position)
    else {
        return;
    };
    let designs = usize::try_from(owner)
        .ok()
        .and_then(|o| state.designs.get(o))
        .cloned()
        .unwrap_or_default();
    let ife = usize::try_from(owner)
        .ok()
        .and_then(|o| state.players.get(o))
        .is_some_and(|p| p.race.has_lrt(crate::race::lrt::IFE));
    let fleet = &state.fleets[index];
    #[allow(clippy::cast_possible_truncation)]
    let distance = (crate::movement::distance(fleet.position, to) + 0.999) as i32;
    let years = |warp: i32| distance / warp / warp;
    let mut warp = i32::from(crate::movement::ideal_warp(&fleet.stacks, &designs, false));
    // The gate, and the dock, at the route's end.
    let here = state.planets.iter().find(|p| p.id == planet);
    let there = state
        .planets
        .iter()
        .chain(state.known_planets.iter())
        .find(|p| p.id == destination);
    if let (Some(here), Some(there)) = (here, there) {
        if here.owner == there.owner && here.starbase && there.starbase {
            let gates = (
                crate::stargate::gate_of(here, &designs),
                crate::stargate::gate_of(there, &designs),
            );
            let empty = fleet.cargo.minerals.iter().all(|m| *m == 0) && fleet.cargo.colonists == 0;
            if let (Some(src), Some(dst)) = gates {
                let heaviest = fleet
                    .stacks
                    .iter()
                    .filter(|s| s.count != 0)
                    .filter_map(|s| designs.get(usize::from(s.design)))
                    .filter_map(crate::design::ShipDesign::mass)
                    .max()
                    .unwrap_or(0);
                if empty
                    && crate::stargate::verdict(src, dst, distance, heaviest)
                        == crate::stargate::Verdict::Damage(0)
                {
                    warp = i32::from(crate::stargate::WARP);
                }
            }
            if warp < 9 {
                let dock = crate::production::starbase_hull(there, &designs)
                    .and_then(crate::components::hull)
                    .is_some_and(|h| h.cargo_max != 0);
                if dock {
                    warp = (1..=9)
                        .rev()
                        .find(|w| {
                            fleet.fuel_range(&designs, u8::try_from(*w).unwrap_or(0), ife)
                                >= distance
                        })
                        .unwrap_or(0);
                }
            }
        }
    }
    if (1..11).contains(&warp) {
        let at_ideal = years(warp);
        while warp >= 3 && years(warp - 1) <= at_ideal {
            warp -= 1;
        }
        while warp > 0
            && fleet.fuel_use(&designs, u8::try_from(warp).unwrap_or(0), distance, ife)
                > fleet.cargo.fuel
        {
            warp -= 1;
        }
    }
    let warp = u8::try_from(warp.clamp(0, i32::from(crate::stargate::WARP))).unwrap_or(0);
    let fleet = &mut state.fleets[index];
    fleet.waypoints.push(crate::fleet::Waypoint {
        position: to,
        target: u16::try_from(destination).ok(),
        target_class: crate::fleet::grobj::PLANET,
        flags: stars_formats::waypoint_flags::VALID_TASK,
        warp,
        task: stars_formats::task::ROUTE,
        transport: None,
        task_data: Vec::new(),
    });
    fleet.warp = Some(warp);
}

/// The waypoint task ordering a fleet to mine from orbit (`grTaskMine`).
const TASK_REMOTE_MINE: u8 = 3;

/// Remote mining, a task of `SatisfyOrders` on its third pass (`10b0:8fc5`):
/// mining robots that stayed put all turn over a planet nobody owns dig there,
/// and leave the minerals on the surface. At an inhabited planet the order is
/// cancelled, unless the miner is an Alternate Reality race, which is the one
/// that mines its own planets this way and does so while it produces.
pub(crate) fn mine_remotely(
    state: &mut GameState,
    index: usize,
    rng: &mut Rng,
    report: &mut TurnReport,
) {
    use crate::message::{fleet_object, id, Message};
    let fleet = &state.fleets[index];
    let Some(owner) = usize::try_from(fleet.owner).ok() else {
        return;
    };
    if !fleet.marks.here_all_turn {
        return;
    }
    let mines = crate::mining::remote_mines(&state.designs[owner], &fleet.stacks);
    let below = fleet.orbiting.and_then(|p| i16::try_from(p).ok());
    let planet = below.and_then(|id| state.planets.iter().position(|p| p.id == id));
    let race = state.players[owner].race.clone();
    let (refused, whither) = match planet {
        None => (id::MINING_IN_DEEP_SPACE, None),
        Some(at) if mines == 0 => (id::MINING_WITHOUT_ROBOTS, Some(at)),
        Some(at) if state.planets[at].owner.is_some() => {
            if race.is_ar() {
                return;
            }
            (id::MINING_INHABITED, Some(at))
        }
        Some(at) => {
            let mined =
                crate::mining::mine_minerals(&mut state.planets[at], &race, Some(mines), rng);
            report.remote_mined.push((state.planets[at].id, mined));
            return;
        }
    };
    let word = fleet.word();
    let mut params = vec![word as i16];
    params.extend(whither.map(|at| state.planets[at].id));
    state.messages.push(Message {
        player: owner,
        id: refused,
        object: fleet_object(word),
        params,
    });
    crate::orders::cancel_task(state, index);
}

/// Laying mines, a task of `SatisfyOrders` on its third pass (`10b0:999e`).
///
/// A fleet must have been **here all turn** to lay, unless its player is Space
/// Demolition, who lays while moving at half rate, and also on the way to a
/// waypoint where it is to lay. The task's payload counts the years down: `5`
/// means *indefinitely* and is never spent, `0` clears the order, and anything
/// else loses a year.
pub(crate) fn lay_mines(state: &mut GameState, index: usize, report: &mut TurnReport) {
    use crate::message::{fleet_object, id, Message};
    use crate::minefield::Place;
    use stars_formats::task::{LAY_MINES, NONE};
    let fleet = &state.fleets[index];
    let Ok(owner) = usize::try_from(fleet.owner) else {
        return;
    };
    let demolition = state.players[owner].race.prt() == Some(crate::race::Prt::Sd);
    let laying_here = fleet.waypoints[0].task == LAY_MINES;
    let on_the_way = demolition && fleet.waypoints.get(1).is_some_and(|w| w.task == LAY_MINES);
    let moved = !fleet.marks.here_all_turn;
    if !(laying_here || on_the_way) || moved && !demolition {
        return;
    }
    let (number, word) = (fleet.id, fleet.word());
    let laid = crate::minefield::lay(state, index, moved);
    let mut tell = |id: u16, more: &[i16]| {
        state.messages.push(Message {
            player: owner,
            id,
            object: fleet_object(word),
            params: [&[word as i16], more].concat(),
        });
    };
    if laid.is_empty() {
        tell(id::NO_MINES_TO_LAY, &[]);
        crate::orders::cancel_task(state, index);
        return;
    }
    // Once some have gone into a field of their kind, all of them are said to.
    let mut joined = false;
    for field in laid {
        if field.place == Place::NoRoom {
            tell(id::NO_ROOM_FOR_MINES, &[]);
            continue;
        }
        joined |= field.place == Place::Grown;
        let kind_of_news = if joined {
            id::MINEFIELD_GROWN
        } else {
            id::MINES_LAID
        };
        tell(kind_of_news, &Message::long(field.mines));
        report.mines_laid.push((number, field.kind, field.mines));
    }

    let here = &mut state.fleets[index].waypoints[0];
    if here.task != LAY_MINES {
        return;
    }
    let settings = here.task_data.get(0..2);
    match settings.map_or(0, |b| u16::from_le_bytes([b[0], b[1]])) {
        0 => here.task = NONE,
        5 => {}
        years => here.task_data[..2].copy_from_slice(&(years - 1).to_le_bytes()),
    }
}

/// What a minefield does to a fleet once it has it: the damage
/// ([`crate::minefield::apply_damage`]), the cargo the dead ships can no
/// longer carry dropped as salvage (`FleetTransferCargoBalance` into a fleet of
/// the dead, then `DropSalvage`, `10b0:5f2c`), and the two owners told.
///
/// `flying` is where a fleet on its way was hit. One that was in a field when
/// it went off leaves no salvage, and its owner hears of the field's center.
///
/// A Space Demolition field owner learns the designs it hit. The fleet,
/// if emptied, is left for the movement pass to prune.
pub(crate) fn mine_hit(
    state: &mut GameState,
    index: usize,
    field: &crate::minefield::Minefield,
    flying: Option<Point>,
    travelled: i32,
    rng: &mut Rng,
) -> Option<crate::minefield::MineHit> {
    use crate::message::{fleet_object, id, Message, THING_OBJECT};

    let detonation = flying.is_none();
    let at = flying.unwrap_or(field.position);

    let owner = usize::try_from(state.fleets[index].owner).ok()?;
    let designs = state.designs.get(owner).cloned().unwrap_or_default();
    let regen = state
        .players
        .get(owner)
        .is_some_and(|p| p.race.has_lrt(crate::race::lrt::REGENERATING_SHIELDS));
    let before = state.fleets[index].stacks.clone();
    let named = state.fleet_name_word(index);
    let hit = crate::minefield::apply_damage(
        &mut state.fleets[index],
        &designs,
        regen,
        field,
        travelled,
        detonation,
    );
    // Speed bumps bypass the damage loop (22:357a) and its early return
    // for an owner's immune mine layers (22:3847).
    if detonation && field.kind != 2 && hit.damage == 0 {
        return None;
    }
    // Every hit, moving or stationary, prevents repairs (22:3eb1).
    state.fleets[index].marks.no_heal = true;

    // The dead ships' share of the cargo goes down with them, unless they are
    // the last (`22:3854`).
    if hit.ships_lost > 0 && !state.fleets[index].is_empty() {
        let mut dead = Fleet {
            stacks: before
                .iter()
                .map(|was| {
                    let now = state.fleets[index]
                        .stacks
                        .iter()
                        .find(|s| s.design == was.design)
                        .map_or(0, |s| s.count);
                    crate::fleet::ShipStack {
                        design: was.design,
                        count: was.count - now,
                        damaged_pct: 0,
                        damage_pct: 0,
                    }
                })
                .collect(),
            ..state.fleets[index].clone()
        };
        dead.cargo = crate::fleet::Cargo::default();
        crate::fleet::balance_cargo(
            [&mut state.fleets[index], &mut dead],
            [&before, &[]],
            &designs,
        );
    }
    // It joins what lies there already, whosever that is.
    let mut packets = state.packets.iter();
    let there = packets.find(|p| p.position == at && p.warp == 0);
    let mut salvage = there.map(|p| (p.owner, p.id));
    if hit.ships_lost > 0 && !detonation {
        // The original leaves what the fleet still has, and not what the dead
        // ships had (`22:39a1`).
        let fleet = &state.fleets[index];
        let (whose, mut hold) = (fleet.owner, fleet.cargo.minerals);
        crate::combat::drop_salvage(state, whose, at, &mut hold, &mut salvage, rng);
        state.fleets[index].cargo.minerals = hold;
    }

    // Both sides hear of it.
    let word = state.fleets[index].word();
    let field_owner = usize::try_from(field.owner).ok();
    // A Space Demolition player's field reads every design of what it hits
    // (`10b0:6174`), which their file this year then describes in full.
    if let Some(fo) = field_owner.filter(|fo| {
        *fo != owner
            && state
                .players
                .get(*fo)
                .is_some_and(|p| p.race.prt() == Some(crate::race::Prt::Sd))
    }) {
        for stack in before.iter().filter(|s| s.count > 0) {
            state
                .revealed_designs
                .insert((fo, owner, usize::from(stack.design)));
        }
    }
    let kind = i16::from(field.kind);
    let thing_full = |ith: u16, owner: i16, id: u16| -> i16 {
        ((ith << 13) | (u16::try_from(owner).unwrap_or(0) & 0xf) << 9 | (id & 0x1ff)) as i16
    };
    let damage = i16::try_from(hit.damage).unwrap_or(i16::MAX);
    let lost = i16::try_from(hit.ships_lost).unwrap_or(i16::MAX);
    let object = fleet_object(word);
    let mut push = |player: usize, id: u16, object: i16, params: Vec<i16>| {
        state.messages.push(Message {
            player,
            id,
            object,
            params,
        });
    };
    if hit.damage == 0 {
        if Some(owner) != field_owner {
            push(
                owner,
                id::MINE_HIT_NO_DAMAGE,
                object,
                vec![object, field.owner, kind, at.x, at.y],
            );
        }
        if let Some(fo) = field_owner {
            push(
                fo,
                id::YOUR_FIELD_HIT_NO_DAMAGE,
                object,
                vec![object, kind, at.x, at.y],
            );
        }
    } else if hit.ships_lost == 0 {
        if Some(owner) != field_owner {
            let id = if detonation {
                id::MINE_DETONATED_ON
            } else {
                id::MINE_HIT
            };
            push(
                owner,
                id,
                object,
                vec![object, field.owner, kind, at.x, at.y, damage],
            );
        }
        if let Some(fo) = field_owner {
            let id = if detonation {
                id::YOUR_FIELD_DETONATED_ON
            } else {
                id::YOUR_FIELD_HIT
            };
            push(fo, id, object, vec![object, kind, at.x, at.y, damage]);
        }
    } else if hit.fleet_destroyed {
        match salvage {
            None => {
                if Some(owner) != field_owner {
                    push(
                        owner,
                        id::MINE_HIT_DESTROYED,
                        -1,
                        vec![named, field.owner, kind, at.x, at.y],
                    );
                }
                if let Some(fo) = field_owner {
                    if fo == owner {
                        push(
                            fo,
                            id::YOUR_FIELD_DESTROYED_YOURS,
                            -1,
                            vec![named, kind, at.x, at.y],
                        );
                    } else {
                        push(
                            fo,
                            id::YOUR_FIELD_DESTROYED_FLEET,
                            THING_OBJECT,
                            vec![
                                thing_full(0, field.owner, field.id),
                                word as i16,
                                kind,
                                at.x,
                                at.y,
                            ],
                        );
                    }
                }
            }
            Some((whose, number)) => {
                let salvage_full = crate::orders::packet_word(whose, number) as i16;
                if Some(owner) != field_owner {
                    push(
                        owner,
                        id::MINE_HIT_DESTROYED_SALVAGE,
                        THING_OBJECT,
                        vec![salvage_full, named, field.owner, kind, at.x, at.y],
                    );
                }
                if let Some(fo) = field_owner {
                    push(
                        fo,
                        id::YOUR_FIELD_DESTROYED_FLEET,
                        THING_OBJECT,
                        vec![salvage_full, word as i16, kind, at.x, at.y],
                    );
                }
            }
        }
    } else {
        if Some(owner) != field_owner {
            let id = if detonation {
                id::MINE_DETONATED_ON_SHIPS_LOST
            } else {
                id::MINE_HIT_SHIPS_LOST
            };
            push(
                owner,
                id,
                object,
                vec![object, field.owner, kind, at.x, at.y, damage, lost],
            );
        }
        if let Some(fo) = field_owner {
            let id = if detonation {
                id::YOUR_FIELD_DETONATED_ON_SHIPS_LOST
            } else {
                id::YOUR_FIELD_HIT_SHIPS_LOST
            };
            push(fo, id, object, vec![object, kind, at.x, at.y, damage, lost]);
        }
    }
    Some(hit)
}

/// Set off every field that is armed to detonate.
///
/// `ThingDecay` (`10b8:70c6`) walks **every** fleet inside an armed field —
/// the owner's own included, though its mine-layer hulls are spared — and
/// takes it through `FTravelThroughMineFields` with no roll: the mines are
/// going off whether or not the fleet was moving. A fleet is caught once a
/// year however many fields go off under it (`det` bit 12), and a
/// fleet of immune mine layers is spared.
fn detonate_minefields(
    state: &mut GameState,
    rng: &mut Rng,
) -> Vec<(u16, crate::minefield::MineHit)> {
    let mut hits = Vec::new();
    let armed: Vec<crate::minefield::Minefield> = state
        .minefields
        .iter()
        .filter(|f| f.detonating)
        .cloned()
        .collect();
    for fleet in &mut state.fleets {
        fleet.marks.bombed = false;
    }
    for field in &armed {
        for index in 0..state.fleets.len() {
            let fleet = &state.fleets[index];
            if fleet.is_empty() || fleet.marks.bombed || !field.contains(fleet.position) {
                continue;
            }
            if let Some(hit) = mine_hit(state, index, field, None, 0, rng) {
                hits.push((state.fleets[index].id, hit));
                state.fleets[index].marks.bombed = true;
            }
        }
    }
    hits
}

/// Decay the packets and the salvage in space (`ThingDecay`). A packet loses a
/// year's worth of its decay rate; salvage that was there last year loses a
/// tenth of each mineral, and at least ten kilotons of it.
fn decay_packets(state: &mut GameState) {
    let players = &state.players;
    state.packets.retain_mut(|packet| {
        if packet.warp != 0 {
            let thrower = usize::try_from(packet.owner).ok();
            let physics = thrower
                .and_then(|o| players.get(o))
                .is_some_and(|p| p.race.prt() == Some(crate::race::Prt::Pp));
            return !crate::packet::decay(packet, physics, 100);
        }
        if std::mem::take(&mut packet.moved) {
            return true;
        }
        for mineral in &mut packet.minerals {
            *mineral = (*mineral - (*mineral / 10).max(10)).max(0);
        }
        packet.size = packet.size_after_decay();
        packet.mass() != 0
    });
}

/// Decay every minefield, and remove the ones that run out.
///
/// `ThingDecay` (`10b8:70c6`). See [`crate::minefield::decay_amount`] for the
/// rate; the planets that speed it up are the ones inside the field, which is
/// `CPlanetsInCircle`.
fn decay_minefields(state: &mut GameState) -> Vec<(u16, i16, i32)> {
    let mut lost = Vec::new();
    let positions: Vec<crate::movement::Point> = state
        .planets
        .iter()
        .chain(state.known_planets.iter())
        .filter_map(|p| p.position)
        .collect();

    for field in &mut state.minefields {
        let inside = positions
            .iter()
            .filter(|p| field.contains(**p))
            .count()
            .min(i32::MAX as usize);
        let demolition = usize::try_from(field.owner)
            .ok()
            .and_then(|i| state.players.get(i))
            .is_some_and(|p| p.race.prt() == Some(crate::race::Prt::Sd));
        let amount = crate::minefield::decay_amount(
            field,
            i32::try_from(inside).unwrap_or(i32::MAX),
            demolition,
        );
        lost.push((field.id, field.owner, amount.min(field.mines)));
        field.mines -= amount;
    }
    state.minefields.retain(|f| f.mines > 0);
    lost
}

/// `SweepForMines` (`23:45c8` in 2.60i): everything with beams clears mines from
/// the fields it is sitting in, first the fleets and then the starbases, each
/// from every field in turn: a fleet from those of the players its battle plan
/// attacks, a starbase from those of everybody who is not a friend. Whoever
/// swept is told, and so is the owner of the field.
///
/// Returns what was swept, as `(field, its owner, mines)`.
fn sweep_minefields(state: &mut GameState) -> Vec<(u16, i16, i32)> {
    use crate::message::{fleet_object, id};
    let mut swept = Vec::new();
    for index in 0..state.fleets.len() {
        let fleet = &state.fleets[index];
        let Ok(owner) = usize::try_from(fleet.owner) else {
            continue;
        };
        if fleet.is_empty() {
            continue;
        }
        let sweep = crate::minefield::fleet_sweep(fleet, &state.designs[owner]);
        let targets: Vec<bool> = (0..state.players.len())
            .map(|other| crate::combat::attacks(state, fleet, other))
            .collect();
        let sweeper = Sweeper {
            owner,
            position: fleet.position,
            sweep,
            word: fleet.word() as i16,
            object: fleet_object(fleet.word()),
            message: id::FLEET_SWEPT,
            marked: owner,
        };
        sweeper.clear(state, &targets, &mut swept);
    }
    // The original marks a field a starbase swept as detected by the owner of
    // the last fleet there is, and not of the starbase (`23:4a72`).
    let last = state
        .fleets
        .last()
        .and_then(|f| usize::try_from(f.owner).ok());
    for index in 0..state.planets.len() {
        let planet = &state.planets[index];
        let owner = planet.owner.and_then(|o| usize::try_from(o).ok());
        let (Some(owner), Some(position), true) = (owner, planet.position, planet.starbase) else {
            continue;
        };
        let slot = usize::from(planet.starbase_design.unwrap_or(0));
        let first = usize::from(crate::startup::FIRST_STARBASE_SLOT);
        let base = state.designs[owner].get(first + slot);
        let friends = &state.players[owner].relations;
        let targets: Vec<bool> = (0..state.players.len())
            .map(|other| friends.get(other) != Some(&1))
            .collect();
        let sweeper = Sweeper {
            owner,
            position,
            sweep: base.map_or(0, crate::minefield::sweep_capacity),
            word: planet.id,
            object: planet.id,
            message: id::STARBASE_SWEPT,
            marked: last.unwrap_or(owner),
        };
        sweeper.clear(state, &targets, &mut swept);
    }
    swept
}

/// Something that clears minefields.
struct Sweeper {
    owner: usize,
    position: crate::movement::Point,
    /// The mines it can clear in a year.
    sweep: i32,
    /// What its owner is told: the message, what it is about, and the fleet or
    /// planet as a parameter.
    message: u16,
    object: i16,
    word: i16,
    /// The player who has then detected the field.
    marked: usize,
}

impl Sweeper {
    /// Clear what it can from each field of the `targets` it is in.
    fn clear(&self, state: &mut GameState, targets: &[bool], swept: &mut Vec<(u16, i16, i32)>) {
        if self.sweep <= 0 {
            return;
        }
        let messages = &mut state.messages;
        for field in &mut state.minefields {
            let owner = usize::try_from(field.owner).unwrap_or(usize::MAX);
            let distance = field.distance_squared(self.position);
            let target = owner != self.owner && targets.get(owner) == Some(&true);
            if !target || distance > i64::from(field.mines) {
                continue;
            }
            let count = crate::minefield::swept(field, self.sweep, distance);
            let [low, high] = crate::message::Message::long(count);
            let (kind, at) = (i16::from(field.kind), field.position);
            messages.push(crate::message::Message {
                player: self.owner,
                id: self.message,
                object: self.object,
                params: vec![self.word, low, high, field.owner, kind, at.x, at.y],
            });
            let word = (field.owner as u16) << 9 | field.id;
            messages.push(crate::message::Message {
                player: owner,
                id: crate::message::id::YOUR_FIELD_SWEPT,
                object: crate::message::THING_OBJECT,
                params: vec![word as i16, low, high, kind, at.x, at.y],
            });
            field.mines -= count;
            field.detected_by |= 1 << (self.marked & 15);
            swept.push((field.id, field.owner, count));
        }
        state.minefields.retain(|f| f.mines > 0);
    }
}

/// Move every packet, land the ones that arrive, and decay the rest.
///
/// `MoveThings` (`10b0:18f4`) runs twice a year. The first pass, before
/// production, moves every packet a full year's distance — the square of its
/// warp — and marks it moved. The second, after production, moves only the
/// packets that have *not* moved, which are the ones thrown this year, and
/// gives them **half** a year: launched mid-year, they arrive that much later.
/// A packet that moves without arriving decays for the part of a year it flew.
///
/// Returns what landed.
fn move_packets(
    state: &mut GameState,
    after_production: bool,
    rng: &mut Rng,
) -> Vec<crate::packet::Landing> {
    let mut landed = Vec::new();
    let mut arrived: Vec<usize> = Vec::new();

    for index in 0..state.packets.len() {
        let packet = &state.packets[index];
        if !packet.flies(after_production) {
            if packet.warp != 0 && packet.mass() == 0 {
                arrived.push(index);
            }
            continue;
        }
        let Ok(target_id) = i16::try_from(packet.target) else {
            continue;
        };
        let Some(target) = state
            .planets
            .iter()
            .chain(state.known_planets.iter())
            .find(|p| p.id == target_id)
            .and_then(|p| p.position)
        else {
            continue;
        };

        let range = if after_production {
            packet.range() / 2
        } else {
            packet.range()
        };
        let physics = usize::try_from(packet.owner)
            .ok()
            .and_then(|i| state.players.get(i))
            .is_some_and(|p| p.race.prt() == Some(crate::race::Prt::Pp));

        let distance = crate::movement::distance(state.packets[index].position, target);
        let packet = &mut state.packets[index];
        packet.moved = true;
        if crate::packet::advance(packet, target, range) {
            // It got there. What is left of it decays for the fraction of the
            // move it actually used before it lands.
            #[allow(clippy::cast_possible_truncation)]
            let part = ((distance as i32 * 100 + range / 2) / range).clamp(0, 100);
            let part = if after_production { part / 2 } else { part };
            if crate::packet::decay(packet, physics, part) {
                arrived.push(index);
                continue;
            }
            let packet = state.packets[index].clone();
            if let Some(result) = crate::packet::land(state, &packet, rng) {
                landed.push(result);
            }
            arrived.push(index);
        } else {
            // Those that were under way all year decay with everything else
            // in space ([`decay_packets`]).
            if after_production && crate::packet::decay(packet, physics, 50) {
                arrived.push(index);
            }
        }
    }

    arrived.sort_unstable();
    arrived.dedup();
    for index in arrived.into_iter().rev() {
        state.packets.remove(index);
    }
    landed
}

/// Where the Mystery Trader heads for when it picks a new destination.
///
/// `MoveThings` (`10b0:1b5c`): a point on one **edge** of the galaxy — the far
/// side or the near one, and along the x axis or the y — so that whatever it
/// does next, it crosses the map rather than loitering.
fn trader_destination(size: i32, rng: &mut Rng) -> crate::movement::Point {
    let span = size * 400;
    let edge = if rng.random(2) == 0 {
        span + 1380
    } else {
        1020
    };
    let along = i32::from(rng.random(i16::try_from(span + 361).unwrap_or(i16::MAX))) + 1020;
    let (x, y) = if rng.random(2) == 0 {
        (edge, along)
    } else {
        (along, edge)
    };
    crate::movement::Point::new(
        i16::try_from(x).unwrap_or(i16::MAX),
        i16::try_from(y).unwrap_or(i16::MAX),
    )
}

/// Fly the Mystery Traders a year, and see what becomes of them.
///
/// `MoveThings` (`10b0:1af7`), before production.
///
/// **On the way**, one year in twenty-five it changes its mind: it always
/// speeds up, and one time in three it also picks a new destination. A Trader
/// already at warp 13 or better has stopped changing its mind. Then it covers
/// the square of its warp toward wherever it is going.
///
/// **On arrival** (`10b0:1da3`) it is finished with that pass, and what happens
/// then depends on whether the galaxy has another Trader in it:
///
/// * another Trader exists — this one **leaves for good**;
/// * it is the only one — a coin flip decides between leaving and staying.
///
/// A Trader that stays **makes another pass**: it sits where it arrived, picks
/// a fresh destination, and its warp becomes `max(warp − 2, 6) + 1` — slower
/// than the pass it just finished, but never below warp 7, and warp 6 or 7
/// actually comes back *faster*. It does not move that year. Everybody is told,
/// which is the one thing about the Trader every player learns at once.
///
/// Returns what happened, per Trader, as `(id, event)`.
fn move_traders(state: &mut GameState, rng: &mut Rng) -> Vec<(u16, crate::wormhole::Event)> {
    use crate::message::{id, Message};
    use crate::wormhole::Event;

    let size = i32::from(state.galaxy_size);
    let players = state.players.len();
    let mut events = Vec::new();

    // A Trader that leaves is taken out of the galaxy there and then, which is
    // what the original does — so a second Trader arriving the same year may
    // find itself alone by the time its turn comes.
    let mut index = 0;
    while index < state.traders.len() {
        // Both of the Trader's messages go to every player at once: what it is
        // doing is the one thing the whole galaxy learns together.
        let announce = |state: &mut GameState, id: u16, trader: u16| {
            for player in 0..players {
                state.messages.push(Message {
                    player,
                    id,
                    object: -6,
                    params: vec![(ITH_TRADER << 13 | trader) as i16],
                });
            }
        };

        let trader = &mut state.traders[index];
        let name = trader.id;

        // The course change: never for a Trader already at warp 13.
        if trader.warp <= 12 && rng.random(25) == 0 {
            if rng.random(3) == 0 {
                trader.destination = trader_destination(size, rng);
            }
            trader.warp = (trader.warp + 1) & 0x0F;
            events.push((name, Event::ChangedCourse));
            announce(state, id::TRADER_CHANGED_COURSE, name);
        }

        let range = state.traders[index].range();
        let target = state.traders[index].destination;
        let from = state.traders[index].position;
        if crate::movement::distance(from, target) as i32 > range {
            state.traders[index].position = crate::movement::advance(from, target, range);
            index += 1;
            continue;
        }

        // Arrived, which ends the pass. Another Trader in the galaxy means
        // this one is done; being the only one earns it a coin flip.
        let alone = state.traders.len() == 1;
        if alone && rng.random(2) != 0 {
            let trader = &mut state.traders[index];
            trader.position = target;
            // Slower than the pass it just flew, but never crawling.
            trader.warp = trader.warp.saturating_sub(2).max(6);
            trader.destination = trader_destination(size, rng);
            trader.warp = (trader.warp + 1) & 0x0F;
            events.push((name, Event::AnotherPass));
            announce(state, id::TRADER_ANOTHER_PASS, name);
            index += 1;
            continue;
        }

        events.push((name, Event::Departed));
        state.traders.remove(index);
    }
    events
}

/// Trade with the Mystery Trader.
///
/// `DoThingInteractions(1)` (`1110:0b3a`). Every fleet that has come to rest on
/// the Trader is considered in turn. A fleet carrying less than
/// [`crate::wormhole::TRADE_GOODS`] kilotons of minerals is turned away — and
/// told so once, on the year it arrives. A fleet carrying enough is **kept**:
/// the Trader absorbs it, and in exchange gives
///
/// * the technology it is carrying, if the player does not already have it;
/// * otherwise technology levels, [`crate::wormhole::tech_levels`] of them,
///   paid for through [`crate::research::pay_for_level`];
/// * otherwise, for a player who has already researched everything, a
///   one-in-five chance of nothing; otherwise it looks for a part or ship.
///
/// Each Trader trades once with each player, which is what its `grbitPlr` mask
/// records.
#[allow(clippy::type_complexity)]
fn trade_with_trader(
    state: &mut GameState,
    report: &mut TurnReport,
    rng: &mut Rng,
) -> (
    Vec<(u16, crate::wormhole::Gift)>,
    Vec<(i16, crate::wormhole::Gift)>,
) {
    let mut fleets = Vec::new();
    let mut planets = Vec::new();
    // One Trader at a time, fleets and then planets, which is the order the
    // original visits them in and so the order they draw from the generator.
    for trader in 0..state.traders.len() {
        let at = state.traders[trader].position;
        let carried = state.traders[trader].part;
        fleets.extend(trade_with_one(state, trader, at, carried, report, rng));
        planets.extend(ai_trades_from_a_planet(state, trader, rng));
    }
    (fleets, planets)
}

/// What a computer player gets for having a planet near the Mystery Trader.
///
/// `DoThingInteractions` (`1110:1631`) runs a second loop, over **planets**,
/// after the one over fleets. A computer player of skill 2 or better with a
/// starbase planet within a hundred light years of the Trader trades with it
/// where it stands — no fleet, no journey, nothing for anybody else to see.
/// It is the AI's substitute for the errand a person has to run.
///
/// The terms are the same shape as a fleet's and the prices are different:
///
/// * the planet must hold **3,500 kT** of minerals for a skill-2 player, or
///   **5,000** for a skill-3 one;
/// * a part the player has not had costs the planet **everything on its
///   surface**;
/// * failing that — no part carried, or fifty draws all held — six technology
///   levels, one at a time into whichever field is furthest behind, and the
///   planet pays only the threshold. This is refused outright to a player
///   within six levels of the ceiling.
///
/// Either way the Trader marks the player off, so this and a fleet meeting are
/// the same one chance.
///
/// Returns `(planet id, gift)` for each trade made.
fn ai_trades_from_a_planet(
    state: &mut GameState,
    trader: usize,
    rng: &mut Rng,
) -> Vec<(i16, crate::wormhole::Gift)> {
    use crate::wormhole::Gift;

    /// How near the Trader a planet has to be, squared.
    const REACH2: i64 = 10_000;
    /// The six technology levels a trade is worth.
    const LEVELS: i16 = 6;

    let at = state.traders[trader].position;
    let carried = state.traders[trader].part;
    let mut done = Vec::new();

    for index in 0..state.planets.len() {
        let planet = &state.planets[index];
        let (Some(owner), Some(position)) = (planet.owner, planet.position) else {
            continue;
        };
        let Ok(owner) = usize::try_from(owner) else {
            continue;
        };
        if !planet.starbase {
            continue;
        }
        // Only a computer player, and only a capable one.
        let Some(crate::ai::Control::Computer { skill_bits, .. }) =
            state.players.get(owner).map(|p| p.control)
        else {
            continue;
        };
        if skill_bits <= 1 {
            continue;
        }
        let bit = 1u16 << (owner & 0x0F);
        if state.traders[trader].detected_by & bit != 0 {
            continue;
        }
        // The original stops the scan at the first planet more than a hundred
        // light years east of the Trader, which it can do because the `.xy`
        // stores each planet's x as an offset from the one before and so holds
        // them in ascending order. Testing every planet comes to the same
        // thing.
        let dx = i64::from(position.x) - i64::from(at.x);
        let dy = i64::from(position.y) - i64::from(at.y);
        if dx * dx + dy * dy > REACH2 {
            continue;
        }

        let held = state.planets[index].surface_min.iter().sum::<i32>();
        let price = if skill_bits == 2 { 3_500 } else { 5_000 };
        if held < price {
            continue;
        }

        // A part the player has not had, or fifty draws looking for one.
        let mut giving = carried;
        let mut tries = 50;
        while giving != 0 && giving & state.players[owner].trader_parts != 0 && tries > 0 {
            tries -= 1;
            giving = 1 << rng.random(13);
        }
        let gift = if giving != 0 && tries > 0 {
            state.players[owner].trader_parts |= giving;
            Some((Gift::Part(giving), held))
        } else {
            // Technology instead, unless there is barely any left to give.
            let player = &mut state.players[owner];
            let cap = i16::from(player.tech_limit());
            let total: i16 = player.research.levels.iter().map(|l| i16::from(*l)).sum();
            if total >= cap * 6 - LEVELS {
                None
            } else {
                for _ in 0..LEVELS {
                    let field = (0..crate::research::TECH_FIELDS)
                        .min_by_key(|f| player.research.levels[*f])
                        .unwrap_or(0);
                    player.research.levels[field] += 1;
                }
                Some((Gift::Tech(LEVELS), price))
            }
        };
        let Some((gift, mut owed)) = gift else {
            continue;
        };

        state.traders[trader].detected_by |= bit;
        // Paid out of the surface stockpile, germanium first.
        let planet = &mut state.planets[index];
        for kind in (0..3).rev() {
            if owed <= 0 {
                break;
            }
            let take = planet.surface_min[kind].min(owed);
            planet.surface_min[kind] -= take;
            owed -= take;
        }
        done.push((planet.id, gift));
    }
    done
}

/// Trade with one Mystery Trader; see [`trade_with_trader`].
fn trade_with_one(
    state: &mut GameState,
    trader: usize,
    at: crate::movement::Point,
    carried: u16,
    report: &mut TurnReport,
    rng: &mut Rng,
) -> Vec<(u16, crate::wormhole::Gift)> {
    use crate::message::{fleet_object, id, Message};
    use crate::wormhole::{part, tech_levels, Gift, TRADE_GOODS};

    let mut done = Vec::new();
    // A ship gift can move the next customer down a slot. 2.60i reads
    // the fleet count again after each visit (33:0871).
    let mut next = 0;
    while next < state.fleets.len() {
        let index = next;
        next += 1;
        let fleet = &state.fleets[index];
        if fleet.is_empty() || fleet.position != at {
            continue;
        }
        let Ok(owner) = usize::try_from(fleet.owner) else {
            continue;
        };
        if state.players.len() <= owner {
            continue;
        }
        let (fleet_id, word) = (fleet.id, fleet.word());
        let object = fleet_object(word);
        let cargo: i32 = fleet.cargo.minerals.iter().sum();

        if cargo < TRADE_GOODS {
            // 33:084a tests fHereAllTurn. A fleet that arrived on its
            // last leg no longer has a warp set, but still gets the notice.
            if !fleet.marks.here_all_turn {
                state.messages.push(Message {
                    player: owner,
                    id: id::TRADER_REFUSED,
                    object,
                    params: vec![word as i16],
                });
                done.push((fleet_id, Gift::Refused));
            }
            continue;
        }

        let bit = 1u16 << (owner & 0x0F);
        if state.traders[trader].detected_by & bit != 0 {
            state.messages.push(Message {
                player: owner,
                id: id::TRADER_ALREADY_MET,
                object,
                params: vec![word as i16, 0],
            });
            done.push((fleet_id, Gift::AlreadyMet));
            continue;
        }

        // From here the trade happens: the Trader marks the player off, and
        // the fleet is gone. A message about a fleet that no longer exists
        // names it rather than pointing at it.
        state.traders[trader].detected_by |= bit;
        let named = state.fleet_name_word(index);
        // `FRemovePlayerMessage`: a fleet the Trader has taken did not finish
        // its orders, whatever the movement pass concluded.
        state
            .messages
            .retain(|m| !(m.player == owner && m.id == id::ORDERS_COMPLETE && m.object == object));
        let fleet = &mut state.fleets[index];
        fleet.marks.gone = true;
        fleet.waypoints.clear();

        let player = &state.players[owner];
        let held = player.trader_parts;
        // A shareware game stops at level 10 where a registered one goes to 26.
        let cap = i16::from(player.tech_limit());
        let levels: i16 = player.research.levels.iter().map(|l| i16::from(*l)).sum();
        let maxed = player.research.levels.iter().all(|l| i16::from(*l) >= cap);

        // The Trader's own cargo first: a part this player has not had.
        let has_new_part = carried != 0 && carried & held == 0;
        if !has_new_part && !maxed {
            // Nothing to hand over, but there is still research to buy.
            let count = tech_levels(cargo, levels);
            let message = if held & part::ALL == part::ALL {
                id::TRADER_GAVE_TECH_AGAIN
            } else {
                id::TRADER_GAVE_TECH
            };
            state.messages.push(Message {
                player: owner,
                id: message,
                object: -1,
                params: vec![named, count],
            });
            let mut given = 0;
            for _ in 0..count {
                let player = &mut state.players[owner];
                // 33:0ef3 branches around the field draw (33:0f0d) on a 3.
                let field = (rng.random(4) < 3)
                    .then(|| usize::from(rng.random(6).unsigned_abs()))
                    .filter(|&f| i16::from(player.research.levels[f]) < cap)
                    .unwrap_or_else(|| crate::research::lowest_field(&player.research));
                if i16::from(player.research.levels[field]) >= cap {
                    break;
                }
                let race = player.race.clone();
                crate::research::pay_for_level(&mut player.research, &race, state.slow_tech, field);
                update_research(state, false, report);
                given += 1;
            }
            done.push((fleet_id, Gift::Tech(given)));
            continue;
        }
        // 33:0a6e branches to the part search on a nonzero roll.
        if !has_new_part && rng.random(5) == 0 {
            state.messages.push(Message {
                player: owner,
                id: id::TRADER_GAVE_NOTHING,
                object: -1,
                params: vec![named, 0],
            });
            done.push((fleet_id, Gift::Nothing));
            continue;
        }

        // Pick a part. The Trader's own, if the player has not had it;
        // otherwise up to twenty-five draws for one they have not.
        let mut giving = carried;
        if giving == 0 {
            giving = 1 << rng.random(13);
        }
        let mut tries = 25;
        while giving & held != 0 && tries > 0 {
            tries -= 1;
            giving = 1 << rng.random(13);
        }
        if tries <= 0 {
            giving = part::LIFEBOAT;
        }

        if giving == part::LIFEBOAT {
            // Not a part at all: a ship of the Trader's own.
            if let Some(gift) = give_trader_ship(state, owner, at, named, rng) {
                done.push((fleet_id, gift));
            }
            continue;
        }

        state.players[owner].trader_parts |= giving;
        let (message, item) = crate::wormhole::part_gift(giving);
        state.messages.push(Message {
            player: owner,
            id: message,
            object: item as i16,
            params: vec![named, 0],
        });
        done.push((fleet_id, Gift::Part(giving)));
    }

    done
}

/// The ships the Mystery Trader gives when it has no technology left.
///
/// `DoThingInteractions` (`1110:1180`), the `grbitTraderLifeboat` arm. Twenty-
/// five draws that all come back as parts the player already holds mean there
/// is nothing left to hand over, so the Trader gives **ships** instead — one of
/// its own three designs, which are the last three entries of the game's
/// built-in template table and are not otherwise buildable by anybody.
///
/// Which design, and how many:
///
/// ```text
/// offset = Random(4 − (turn > 100))       0 a quarter of the time
/// if offset > 0: offset = Random(2) + 1   otherwise the Scout or the Probe
/// ships  = Random(3) == 0 ? 2 : 1
/// if turn > 100 and not a single-player game: ships += Random(turn / 100 + 1)
/// ships = min(ships, 5)
/// if offset > 0: ships += Random(ships + 1)
/// ```
///
/// So the Lifeboat comes alone or in pairs and the other two can come in
/// numbers, and a long game gives more of them — except in a single-player
/// game, which is held to the early-game figures.
///
/// The ships need a design slot. An identical design the player was given before
/// is reused (`IshFindSimilarDesign`, `1038:7c5e`); failing that the first free
/// slot is taken. With no slot free, or with 512 fleets already,
/// the Trader is reported as having tried and failed.
///
/// An AI player is given nothing at all, and not told either.
///
/// Returns `None` when nothing happened, which is only the AI case.
fn give_trader_ship(
    state: &mut GameState,
    owner: usize,
    at: crate::movement::Point,
    named: i16,
    rng: &mut Rng,
) -> Option<crate::wormhole::Gift> {
    use crate::message::{id, Message};
    use crate::startup::{ship::MT_LIFEBOAT, SHIPS};
    use crate::wormhole::Gift;

    /// A player may not have more fleets than this.
    const MAX_FLEETS: usize = 0x200;
    /// Ship designs occupy slots 0..16; starbases follow them.
    const SHIP_SLOTS: usize = crate::startup::FIRST_STARBASE_SLOT as usize;

    if matches!(
        state.players.get(owner).map(|p| &p.control),
        Some(crate::ai::Control::Computer { .. })
    ) {
        return None;
    }

    let turn = i32::from(state.turn);
    let late = i16::from(turn > 100);
    let mut offset = rng.random(4 - late);
    if offset > 0 {
        offset = rng.random(2) + 1;
    }
    let template = MT_LIFEBOAT + usize::try_from(offset).unwrap_or(0).min(2);
    let design = SHIPS[template].design();

    let designs = state.designs.get(owner).map_or(&[][..], Vec::as_slice);
    let slot = crate::orders::given_before(designs, &design)
        .or_else(|| (0..SHIP_SLOTS).find(|i| designs.get(*i).is_none_or(|d| d.hull_id < 0)));
    let fleets = state
        .fleets
        .iter()
        .filter(|f| usize::try_from(f.owner).is_ok_and(|o| o == owner))
        .count();

    let (Some(slot), true) = (slot, fleets < MAX_FLEETS) else {
        state.messages.push(Message {
            player: owner,
            id: id::TRADER_TRIED_SHIP,
            object: -1,
            params: vec![named, 0],
        });
        return Some(Gift::ShipRefused);
    };

    let mut ships = if rng.random(3) == 0 { 2 } else { 1 };
    if turn > 100 && !state.single_player {
        ships += rng.random(i16::try_from(turn / 100 + 1).unwrap_or(i16::MAX));
    }
    ships = ships.min(5);
    if offset > 0 {
        ships += rng.random(ships + 1);
    }
    let ships = i32::from(ships);

    // Install the design, unless the slot already held this very ship.
    if state.designs.len() <= owner {
        state.designs.resize_with(owner + 1, Vec::new);
    }
    let designs = &mut state.designs[owner];
    if designs.len() <= slot {
        designs.resize_with(slot + 1, crate::design::ShipDesign::none);
    }
    if designs[slot].hull_id < 0 {
        let regenerating = state.players[owner]
            .race
            .has_lrt(crate::race::lrt::REGENERATING_SHIELDS);
        designs[slot] = crate::design::ShipDesign {
            gift: true,
            designed: 1,
            stored_armor: u16::try_from(design.armor(regenerating).unwrap_or(0))
                .unwrap_or(u16::MAX),
            ..design
        };
    }
    let designs = designs.clone();

    let owner_id = i16::try_from(owner).unwrap_or(0);
    let id = next_fleet_id(state, owner_id);
    let mut fleet = Fleet {
        name: None,
        repeat_orders: false,
        marks: crate::fleet::Marks {
            here_all_turn: true,
            ..Default::default()
        },
        heading: None,
        id,
        owner: owner_id,
        position: at,
        orbiting: None,
        stacks: vec![crate::fleet::ShipStack {
            design: u8::try_from(slot).unwrap_or(0),
            count: ships,
            damaged_pct: 0,
            damage_pct: 0,
        }],
        cargo: crate::fleet::Cargo::default(),
        battle_plan: 0,
        // `fHereAllTurn`: it has not moved, so nothing this year treats it as
        // having just arrived.
        warp: None,
        waypoints: vec![crate::fleet::Waypoint {
            position: at,
            target: None,
            target_class: 4,
            flags: stars_formats::waypoint_flags::VALID_TASK,
            warp: 0,
            task: stars_formats::task::NONE,
            transport: None,
            task_data: Vec::new(),
        }],
    };
    // Full tanks.
    fleet.cargo.fuel = fleet.fuel_capacity(&designs);
    let object = crate::message::fleet_object(fleet.word());
    state.add_fleet(fleet);

    state.messages.push(Message {
        player: owner,
        id: id::TRADER_GAVE_SHIP,
        object,
        params: vec![named, i16::try_from(ships).unwrap_or(i16::MAX)],
    });
    Some(Gift::Ship {
        design: template,
        ships,
    })
}

/// Let the wormholes wander.
///
/// `MoveThings` (`10b0:194c`), after production. Each end rolls against
/// [`crate::wormhole::jump_chance`]; a **jump** puts it anywhere in the galaxy
/// and forgets who had seen it, while otherwise it merely drifts within twelve
/// light years of where it was. Either way the original tries up to a hundred
/// positions and takes the first that scores nothing against
/// [`crate::wormhole::position_score`], or the best it found.
///
/// Returns the ends that jumped.
fn move_wormholes(state: &mut GameState, rng: &mut Rng) -> Vec<u16> {
    if state.wormholes.is_empty() {
        return Vec::new();
    }
    let size = i32::from(state.galaxy_size).max(0);
    let span = size * 400;
    let planets: Vec<crate::movement::Point> = state
        .planets
        .iter()
        .chain(state.known_planets.iter())
        .filter_map(|p| p.position)
        .collect();
    // An end keeps off the spots of fleets and of everything else in space.
    let taken: Vec<crate::movement::Point> = (state.fleets.iter().map(|f| f.position))
        .chain(state.minefields.iter().map(|f| f.position))
        .chain(state.packets.iter().map(|p| p.position))
        .chain(state.traders.iter().map(|t| t.position))
        .collect();

    let mut jumped = Vec::new();
    for index in 0..state.wormholes.len() {
        let others: Vec<(u16, crate::movement::Point)> = state
            .wormholes
            .iter()
            .enumerate()
            .filter(|(other, _)| *other != index)
            .map(|(_, w)| (w.id, w.position))
            .collect();

        let hole = &state.wormholes[index];
        let base = hole.position;
        let chance = crate::wormhole::jump_chance(hole.stability, hole.years_still);
        let jumping = i32::from(rng.random(100)) < chance;
        let partner = hole.partner & 0x01FF;

        let mut best: Option<(u8, crate::movement::Point)> = None;
        for _ in 0..100 {
            let at = if jumping {
                crate::movement::Point::new(
                    i16::try_from(
                        i32::from(rng.random(i16::try_from(span + 400).unwrap_or(i16::MAX))) + 1000,
                    )
                    .unwrap_or(i16::MAX),
                    i16::try_from(
                        i32::from(rng.random(i16::try_from(span + 400).unwrap_or(i16::MAX))) + 1000,
                    )
                    .unwrap_or(i16::MAX),
                )
            } else {
                crate::movement::Point::new(
                    base.x + rng.random(25) - 12,
                    base.y + rng.random(25) - 12,
                )
            };
            if at == base {
                continue;
            }
            let score =
                crate::wormhole::position_score(at, size, partner, &others, &planets, &taken);
            if score == 0 {
                best = Some((0, at));
                break;
            }
            if best.is_none_or(|(worst, _)| score < worst) {
                best = Some((score, at));
            }
        }

        let hole = &mut state.wormholes[index];
        if let Some((_, at)) = best {
            hole.position = at;
        }
        if jumping {
            hole.years_still = 0;
            // Nobody knows where it went.
            hole.detected_by = 0;
            jumped.push(hole.id);
        } else {
            hole.years_still = hole.years_still.saturating_add(1);
        }
    }
    jumped
}

/// `FuelFleets` (`10b0:2efa`): fill the tank of every fleet sitting at a
/// starbase that can fill it.
///
/// The planet has to be owned, have a starbase, and be the fleet's own or
/// belong to a player who regards the fleet's owner as a **friend**; and
/// the base's hull has to have a dock (`wtCargoMax != 0`), which an Orbital
/// Fort has not. Fleets elsewhere gain what their fuel transports (two
/// hundred a year per hull 25 or 26) and Anti-matter Generators make, up to
/// their capacity.
fn fuel_fleets(state: &mut GameState) {
    use crate::components::slot;
    use crate::relations::{regard, Relation};

    for index in 0..state.fleets.len() {
        let fleet = &state.fleets[index];
        let Ok(owner) = usize::try_from(fleet.owner) else {
            continue;
        };
        if fleet.is_empty() {
            continue;
        }
        let designs = state.designs.get(owner).cloned().unwrap_or_default();
        let capacity = fleet.fuel_capacity(&designs);

        let dock = fleet
            .orbiting
            .and_then(|id| i16::try_from(id).ok())
            .and_then(|id| state.planets.iter().find(|p| p.id == id))
            .filter(|planet| planet.starbase)
            .and_then(|planet| planet.owner.map(|host| (planet, host)))
            .filter(|(_, host)| {
                *host == fleet.owner
                    || usize::try_from(*host)
                        .is_ok_and(|h| regard(state, h, owner) == Relation::Friend)
            })
            .is_some_and(|(planet, host)| {
                let base = planet
                    .starbase_design
                    .map(usize::from)
                    .map(|s| usize::from(crate::startup::FIRST_STARBASE_SLOT) + s)
                    .and_then(|s| {
                        usize::try_from(host)
                            .ok()
                            .and_then(|h| state.designs.get(h))
                            .and_then(|d| d.get(s))
                    });
                base.and_then(crate::design::ShipDesign::hull)
                    .is_some_and(|hull| hull.cargo_max != 0)
            });
        if dock {
            state.fleets[index].cargo.fuel = capacity;
            continue;
        }

        // What the fleet makes for itself.
        let mut made = 0;
        for stack in &fleet.stacks {
            let Some(design) = designs.get(usize::from(stack.design)) else {
                continue;
            };
            if design.is_fuel_transport() {
                made += 200 * stack.count;
            }
            for fitted in &design.slots {
                if fitted.category == slot::SPECIAL_E && fitted.item == 16 {
                    made += 50 * i32::from(fitted.count) * stack.count;
                }
            }
        }
        if made > 0 {
            let fleet = &mut state.fleets[index];
            fleet.cargo.fuel = (fleet.cargo.fuel + made).min(capacity);
        }
    }
}

/// A component's word for a message object: bits 14 and 15 set, the
/// category's index in bits 8..=11 and the item in the low byte
/// (`UpdateResearchStatus`, `10b8:80fe`), which Goto opens the
/// Technology Browser on.
fn part_word(category_index: u16, item: usize) -> i16 {
    (0xc000 | (category_index << 8) | (u16::try_from(item).unwrap_or(0) & 0xff)) as i16
}

/// A count as a message parameter carries it.
fn n_i16(count: i32) -> i16 {
    i16::try_from(count).unwrap_or(i16::MAX)
}

/// The lowest fleet number a player is not already using.
///
/// Fleet numbers are per player and are reused once a fleet is gone, which is
/// why this looks for the first gap rather than counting. `LpflNew`
/// (`1038:300c`) walks the player's fleets in order from a count of
/// `0xffff` and stops at the first whose number is not the last plus one, so
/// the numbers start at **zero** — the tutorial's Armed Probe #1 is fleet 0,
/// and the Teamster its Stove Top builds in 2413, after that probe is lost,
/// is Teamster #1 in its place.
#[must_use]
pub fn next_fleet_id(state: &GameState, owner: i16) -> u16 {
    let mut used: Vec<u16> = state
        .fleets
        .iter()
        .filter(|f| f.owner == owner)
        .map(|f| f.id)
        .collect();
    used.sort_unstable();
    let mut id = 0;
    for taken in used {
        if taken == id {
            id += 1;
        } else if taken > id {
            break;
        }
    }
    id
}

/// Repair rates (`HealShips`, `10b8:444c`), in 500ths of the armour a
/// year, by where the fleet sits: moving; stopped in space; at somebody
/// else's planet or nobody's; at its own planet without a starbase (or
/// with one that was attacked this year); at its own starbase without a
/// dock; at its own dock. The player's guide's *Damage Repair* topic gives
/// the same as 1, 2, 3, 5, 8 and 20 percent.
const HEAL_MOVING: i32 = 5;
const HEAL_STOPPED: i32 = 10;
const HEAL_FOREIGN_ORBIT: i32 = 15;
const HEAL_OWN_PLANET: i32 = 25;
const HEAL_OWN_STARBASE: i32 = 40;
const HEAL_OWN_DOCK: i32 = 100;
/// What a Fuel Transport (hull 25) or Super Fuel Xport (hull 26) in the
/// fleet adds, in the same units: 5 and 10 percent.
const HEAL_FUEL_TRANSPORT: i32 = 25;
const HEAL_SUPER_FUEL_XPORT: i32 = 50;
/// A starbase's own repair a year, and an Inner Strength starbase's:
/// 10 and 15 percent.
const HEAL_STARBASE: u16 = 50;
const HEAL_STARBASE_INNER_STRENGTH: u16 = 75;

/// `HealShips` (`10b8:444c`): every damaged design in every fleet that may
/// heal this year mends its armour by the rate its place earns
/// ([`HEAL_MOVING`] and the rest), plus a Fuel Transport's or Super Fuel
/// Xport's bonus — the better of the two, not both — the whole doubled for
/// an Inner Strength race. A design whose damage is no more than the rate
/// is whole again. Then every starbase not attacked this year mends
/// [`HEAL_STARBASE`] of its own, more for Inner Strength.
fn heal_ships(state: &mut GameState) {
    for index in 0..state.fleets.len() {
        let fleet = &state.fleets[index];
        if fleet.marks.no_heal || fleet.is_empty() {
            continue;
        }
        if !fleet
            .stacks
            .iter()
            .any(|s| s.damaged_pct != 0 || s.damage_pct != 0)
        {
            continue;
        }
        let Ok(owner) = usize::try_from(fleet.owner) else {
            continue;
        };
        let designs = state.designs.get(owner).cloned().unwrap_or_default();
        let mut bonus = 0;
        for stack in fleet.stacks.iter().filter(|s| s.count != 0) {
            match designs.get(usize::from(stack.design)).map(|d| d.hull_id) {
                Some(26) => bonus = HEAL_SUPER_FUEL_XPORT,
                Some(25) if bonus < 5 => bonus = HEAL_FUEL_TRANSPORT,
                _ => {}
            }
        }
        let planet = fleet
            .orbiting
            .and_then(|id| i16::try_from(id).ok())
            .and_then(|id| state.planets.iter().find(|p| p.id == id));
        let mut rate = if !fleet.marks.here_all_turn {
            HEAL_MOVING
        } else {
            match planet {
                None => HEAL_STOPPED,
                Some(p) if p.owner == Some(fleet.owner) => {
                    if !p.starbase || p.starbase_attacked {
                        HEAL_OWN_PLANET
                    } else {
                        let dock = crate::production::starbase_hull(p, &designs)
                            .and_then(crate::components::hull)
                            .is_some_and(|h| h.cargo_max != 0);
                        if dock {
                            HEAL_OWN_DOCK
                        } else {
                            HEAL_OWN_STARBASE
                        }
                    }
                }
                Some(_) => HEAL_FOREIGN_ORBIT,
            }
        };
        if state
            .players
            .get(owner)
            .is_some_and(|p| p.race.prt() == Some(crate::race::Prt::Is))
        {
            rate <<= 1;
        }
        let mend = rate + bonus;
        for stack in &mut state.fleets[index].stacks {
            if stack.damaged_pct == 0 && stack.damage_pct == 0 {
                continue;
            }
            if mend < stack.damage_pct {
                stack.damage_pct -= mend;
            } else {
                stack.damage_pct = 0;
                stack.damaged_pct = 0;
            }
        }
    }

    for planet in &mut state.planets {
        if !planet.starbase || planet.starbase_attacked || planet.starbase_damage == 0 {
            continue;
        }
        let inner_strength = planet
            .owner
            .and_then(|o| usize::try_from(o).ok())
            .and_then(|o| state.players.get(o))
            .is_some_and(|p| p.race.prt() == Some(crate::race::Prt::Is));
        let rate = if inner_strength {
            HEAL_STARBASE_INNER_STRENGTH
        } else {
            HEAL_STARBASE
        };
        planet.starbase_damage = planet.starbase_damage.saturating_sub(rate);
    }
}

/// What the year's looks at the fleets' orders remember from one to the next.
#[derive(Default)]
struct Chases {
    /// The fleets that had no order but to be where another fleet is
    /// (`FLEET.fMark`).
    following: std::collections::BTreeSet<(i16, u16)>,
    /// The fleets somebody's orders are aimed at (`FLEET.fTargeted`).
    targeted: std::collections::BTreeSet<(i16, u16)>,
}

/// How many fleets can follow one another, each the next.
const LONGEST_TAIL: usize = 8;

/// The first look at the orders, before any is carried out (`FGenerateTurn`,
/// `22:0449` in 2.60i). A fleet with no order but the fleet it is at goes
/// where that one goes next, at the same warp, with a task of its own. If that
/// one stays, its player is told.
fn follow_fleets(
    state: &mut GameState,
    regrouped: &std::collections::BTreeSet<(i16, u16)>,
    rng: &mut Rng,
) -> Chases {
    let follows = |f: &Fleet| f.waypoints.len() == 1 && f.waypoints[0].target_class == GROBJ_FLEET;
    let following = state.fleets.iter().filter(|f| follows(f));
    let mut chases = Chases {
        following: following.map(|f| (f.owner, f.id)).collect(),
        ..Chases::default()
    };
    validate_waypoints(state, &mut chases, regrouped, rng);

    let mut still_following = !chases.following.is_empty();
    for _ in 0..LONGEST_TAIL {
        if !std::mem::take(&mut still_following) {
            break;
        }
        for index in 0..state.fleets.len() {
            let fleet = &state.fleets[index];
            let key = (fleet.owner, fleet.id);
            if !follows(fleet) || !chases.following.contains(&key) {
                continue;
            }
            let leader = fleet.waypoints[0]
                .target
                .and_then(|word| state.fleets.iter().find(|f| f.word() == word));
            match leader {
                Some(leader) if leader.waypoints.len() > 1 => {
                    let mut next = leader.waypoints[1].clone();
                    next.transport = fleet.waypoints[0].transport;
                    next.task_data = fleet.waypoints[0].task_data.clone();
                    state.fleets[index].waypoints.push(next);
                    still_following = true;
                }
                // It follows another in turn, whose orders it has yet to get.
                Some(leader) if follows(leader) => {}
                _ => {
                    chases.following.remove(&key);
                    state.messages.push(crate::message::Message {
                        player: usize::try_from(key.0).unwrap_or(0),
                        id: crate::message::id::FOLLOWED_FLEET_STAYED,
                        object: crate::message::fleet_object(state.fleets[index].word()),
                        params: vec![state.fleets[index].word() as i16],
                    });
                }
            }
        }
    }
    chases
}

/// `ValidateWaypoints` (`1038:68c6`; `7:42c8` in 2.60i), before the year's
/// first orders, after anything in space has moved, and at the year's end:
/// every fleet's position is held inside the galaxy, the place it is at is the
/// planet there or a point in space, and each leg beyond is looked at again.
///
/// A leg aimed at a **thing** follows it to where it now is — a wormhole
/// or the Trader having moved — unless the thing is gone, or is a wormhole
/// the player has never seen and it has moved, when the leg becomes a
/// point in space where it last was, with `0xf8` said.
///
/// A leg aimed at a **fleet** (and not marked to stop tracking) whose
/// fleet is gone, or no longer where the leg points, or has had its ships
/// `regrouped` by another player this year, is aimed instead at the heaviest
/// fleet of the same owner still at the spot that the chaser's battle plan
/// would target, or at one of the others drawn by lot, those that nobody
/// chases yet with better odds. With nothing there the leg is left as it was.
fn validate_waypoints(
    state: &mut GameState,
    chases: &mut Chases,
    regrouped: &std::collections::BTreeSet<(i16, u16)>,
    rng: &mut Rng,
) {
    use crate::message::{fleet_object, id, Message};

    // `dGal`: 400 light years for a tiny universe, 400 more a size.
    let span = (state.galaxy_size.max(0) + 1) * 400;
    let (low, high) = (1000i16, 1000i16.saturating_add(span));

    for index in 0..state.fleets.len() {
        let fleet = &mut state.fleets[index];
        if fleet.is_empty() {
            continue;
        }
        let follows = chases.following.contains(&(fleet.owner, fleet.id));
        let at = fleet.position;
        fleet.position = Point::new(at.x.clamp(low, high), at.y.clamp(low, high));
        if let Some(here) = fleet.waypoints.first_mut() {
            use stars_formats::task::{MERGE, TRANSPORT};
            if fleet.position != at {
                here.position = fleet.position;
            }
            let needed = here.task == TRANSPORT || here.task == MERGE || follows;
            if here.target_class != crate::fleet::grobj::PLANET && !needed {
                (here.target_class, here.target) = match fleet.orbiting {
                    Some(planet) => (crate::fleet::grobj::PLANET, Some(planet)),
                    None => (GROBJ_POSITION, Some(0)),
                };
            }
        }
        let (owner, fleet_word) = (fleet.owner, fleet.word());
        let plan = usize::from(fleet.battle_plan);
        let Ok(player) = usize::try_from(owner) else {
            continue;
        };
        let wanted = state.players[player]
            .battle_plans
            .get(plan)
            .map_or(1, |p| p.primary_target);

        for leg in usize::from(!follows)..state.fleets[index].waypoints.len() {
            let waypoint = &state.fleets[index].waypoints[leg];
            let (Some(word), aimed_at) = (waypoint.target, waypoint.position) else {
                continue;
            };
            match waypoint.target_class {
                GROBJ_THING => {
                    let hole = state
                        .wormholes
                        .iter()
                        .find(|w| names_thing(Some(word), ITH_WORMHOLE, w.id))
                        .map(|w| (w.position, w.detected_by & (1 << player) != 0));
                    let trader = state
                        .traders
                        .iter()
                        .find(|t| names_thing(Some(word), ITH_TRADER, t.id))
                        .map(|t| (t.position, true));
                    let packet = state
                        .packets
                        .iter()
                        .find(|p| crate::orders::packet_word(p.owner, p.id) == word)
                        .map(|p| (p.position, true));
                    let named = |m: &&crate::minefield::Minefield| {
                        names_thing(Some(word), ITH_MINEFIELD, m.id)
                            && crate::orders::split_fleet_id(word).0 == m.owner
                    };
                    let mines = state.minefields.iter().find(named);
                    let field = mines.map(|m| (m.position, true));
                    let found = hole.or(trader).or(packet).or(field);
                    let waypoint = &mut state.fleets[index].waypoints[leg];
                    match found {
                        Some((at, seen)) if seen || at == aimed_at => waypoint.position = at,
                        _ => {
                            waypoint.target_class = GROBJ_POSITION;
                            waypoint.target = u16::try_from(leg).ok();
                            if found.is_some() {
                                state.messages.push(Message {
                                    player,
                                    id: id::WORMHOLE_VANISHED,
                                    object: fleet_object(fleet_word),
                                    params: vec![fleet_word as i16],
                                });
                            }
                        }
                    }
                }
                GROBJ_FLEET => {
                    if waypoint.flags & stars_formats::waypoint_flags::NO_AUTO_TRACK != 0 {
                        continue;
                    }
                    let (theirs, number) = crate::orders::split_fleet_id(word);
                    let quarry = (theirs, number);
                    let still_there = state
                        .fleets
                        .iter()
                        .any(|f| (f.owner, f.id) == quarry && f.position == aimed_at);
                    if still_there && (theirs == owner || !regrouped.contains(&quarry)) {
                        chases.targeted.insert(quarry);
                        continue;
                    }
                    let designs = usize::try_from(theirs)
                        .ok()
                        .and_then(|o| state.designs.get(o))
                        .map_or(&[][..], Vec::as_slice);
                    let wanted = crate::battle::TargetClass::from_raw(wanted);
                    let mut heaviest = None;
                    let mut weight = 0;
                    let mut by_lot = None;
                    let mut found = 0;
                    for (i, f) in state.fleets.iter().enumerate() {
                        if f.owner != theirs || f.position != aimed_at {
                            continue;
                        }
                        if crate::patrol::matches_target(state, f, wanted, true) {
                            let mass = f.mass(designs);
                            if mass > weight || (mass == weight && rng.random(2) == 0) {
                                weight = mass;
                                heaviest = Some(i);
                            }
                        }
                        found += 1;
                        if rng.random(found) == 0
                            && (found == 1
                                || !chases.targeted.contains(&(f.owner, f.id))
                                || rng.random(2) != 0)
                        {
                            by_lot = Some(i);
                        }
                    }
                    if let Some(chosen) = heaviest.or(by_lot) {
                        let quarry = &state.fleets[chosen];
                        chases.targeted.insert((quarry.owner, quarry.id));
                        let (word, at) = (quarry.word(), quarry.position);
                        let waypoint = &mut state.fleets[index].waypoints[leg];
                        waypoint.target = Some(word);
                        waypoint.position = at;
                    }
                }
                _ => {}
            }
        }
    }
}

/// `UpdateGuesses` (`10b8:532c`): the population and defence estimates a
/// planet shows to other players' scanners, written on every planet at
/// the end of the year.
///
/// The population guess is a quarter of the population in hundreds,
/// jittered — `(pop + Random(pop / 4) − pop / 8) / 4`, held to `1..=4090`
/// — and `0` for an Alternate Reality planet, whose people are not on the
/// ground; a planet with nobody on it has neither guess. The defence
/// guess is `(104 − pct) / 6` held to `1..=15`, `pct` the percentage of a
/// bombing run the defences let through (`CalcPctSurvive`), and `0`
/// without defences.
fn update_guesses(state: &mut GameState, rng: &mut Rng) {
    for index in 0..state.planets.len() {
        let planet = &state.planets[index];
        if planet.pop <= 0 {
            state.planets[index].pop_guess = Some(0);
            state.planets[index].defense_guess = Some(0);
            continue;
        }
        let owner = planet.owner.and_then(|o| usize::try_from(o).ok());
        let player = owner.and_then(|o| state.players.get(o));
        let alternate = player.is_some_and(|p| p.race.prt() == Some(crate::race::Prt::Ar));
        let pop = i64::from(planet.pop);
        let guess = if alternate {
            0
        } else {
            let jitter = i64::from(rng.random(i16::try_from(pop >> 2).unwrap_or(i16::MAX)));
            ((pop + jitter - (pop >> 3)) >> 2).clamp(1, 4090)
        };
        let defence = if planet.defenses == 0 {
            0
        } else {
            let pct = player.map_or(1.0, |p| {
                crate::bombing::pct_survive(planet, &p.race, p.research.levels).0
            });
            #[allow(clippy::cast_possible_truncation)]
            let pct = (pct * 100.0 + 0.5) as i64;
            ((104 - pct) / 6).clamp(1, 15)
        };
        let planet = &mut state.planets[index];
        planet.pop_guess = u32::try_from(guess * 400).ok();
        planet.defense_guess = u8::try_from(defence).ok();
    }
}
