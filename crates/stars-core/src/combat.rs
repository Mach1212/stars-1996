//! The year's battles — `DoBattles` (`10f0:3a26`), which `DoOrders(1)`
//! (`10b0:179a`) runs after movement and before the arrival tasks.
//!
//! The fighting itself is [`crate::battle`]: the board, the movement
//! search, the firing loops. This module is the frame around it —
//! `LinkFleets` (which fleets share a place), `CplrBattle` (who fights
//! whom, from the battle plans and the relations), `InitializeBoard`
//! (tokens from fleets and the starbase), the round loop of
//! `FDoCoolBattle`, and what the battle leaves behind: the fleets' ship
//! counts and damage (`KillShips`), a dead starbase, salvage
//! (`CreateSalvage`), the messages (`SendBattleMessages`) and the
//! recording every player present gets to watch (`lpbBattleLog`).
//!
//! What is not here yet: the over-255-token exclusion of `CplrBattle`.
//! Battles are checked against the original's with `compare_turn`, draw by
//! draw.

use stars_formats::battle::{BattleAction, BattleRecord, BattleToken, Kill};

use crate::battle::{self, CombatToken, Damage, Square, Tactic, TargetClass, TokenState};
use crate::fleet::Fleet;
use crate::message::{design_word, id, Message};
use crate::movement::Point;
use crate::rng::Rng;
use crate::GameState;

/// How many rounds a battle lasts at most (`for (iRound = 0; iRound < 16;
/// ...)` in `FDoCoolBattle`).
pub const ROUNDS: u8 = 16;
/// The most tokens a battle holds (`vrgtok` is 256 `TOK`s).
pub const MAX_TOKENS: usize = 255;
/// The "attack who" values of a battle plan (`mdAttack`).
pub mod attack_who {
    /// Nobody.
    pub const NOBODY: u8 = 0;
    /// Enemies.
    pub const ENEMIES: u8 = 1;
    /// Neutrals and enemies.
    pub const NEUTRALS_AND_ENEMIES: u8 = 2;
    /// Everyone.
    pub const EVERYONE: u8 = 3;
    /// A named player: the value less this.
    pub const PLAYER_BASE: u8 = 4;
}

/// Who fights whom at one place — `CplrBattle`'s answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Encounter {
    /// Where.
    pub position: Point,
    /// The planet there, as an index into [`GameState::planets`].
    pub planet: Option<usize>,
    /// The fleets there, as indices into [`GameState::fleets`].
    pub fleets: Vec<usize>,
    /// Those of them that are kept out for want of room on the board
    /// (`FLEET.fSkipped`).
    pub skipped: Vec<usize>,
    /// For each player, the players they attack (`rggrfAttack`).
    pub attack: [u16; 16],
    /// The players on the board (`grfPlayer`). A starbase stands on it even when
    /// its owner fights nobody there, unless they have a fleet there as well.
    pub present: u16,
    /// How many of them fight (what `CplrBattle` returns).
    pub players: u8,
    /// The players who see it happen without being in it — a planet's
    /// owner with no starbase, or a fleet whose plan attacks nobody
    /// (`grfSpectator`).
    pub spectators: u16,
}

/// What one battle did — for the turn report and the tests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    /// The recording, as every player present receives it.
    pub record: BattleRecord,
    /// Ships lost, as `(player, design slot, ships)`.
    pub losses: Vec<(i16, u8, i32)>,
    /// The designs with ships that were hit through their shields, as
    /// `(player, design slot)`; a starbase's is [`STARBASE_SLOTS`] and up.
    pub hurt: std::collections::BTreeSet<(i16, u8)>,
    /// The planet whose starbase was destroyed, if one was.
    pub starbase_destroyed: Option<i16>,
    /// Salvage left in space, as `(position, minerals)`.
    pub salvage: Vec<(Point, [i32; 3])>,
    /// The highest technology the ships destroyed asked for, field by field
    /// (`rgTechBattle`), and the Mystery Trader parts they carried
    /// (`rgTechTrader`).
    pub tech_seen: [u8; 6],
    /// See [`Outcome::tech_seen`].
    pub trader_seen: [u8; 13],
    /// What each player learned from the wreckage.
    pub wreckage: Vec<(usize, crate::ground::WreckageFind)>,
}

/// The relation a player holds toward another (`PLAYER.rgmdRelation`):
/// `0` neutral, `1` friend, `2` enemy.
fn relation(state: &GameState, player: usize, other: usize) -> u8 {
    state
        .players
        .get(player)
        .and_then(|p| p.relations.get(other))
        .copied()
        .unwrap_or(0)
}

/// The players a plan's "attack who" names, for `player`.
fn attack_mask(state: &GameState, player: usize, who: u8) -> u16 {
    let me = 1u16 << (player & 15);
    match who {
        attack_who::NOBODY => 0,
        attack_who::ENEMIES | attack_who::NEUTRALS_AND_ENEMIES => {
            let mut mask = 0u16;
            for other in 0..state.players.len().min(16) {
                if other == player {
                    continue;
                }
                let r = relation(state, player, other);
                if r == 2 || (r == 0 && who == attack_who::NEUTRALS_AND_ENEMIES) {
                    mask |= 1 << other;
                }
            }
            mask
        }
        attack_who::EVERYONE => !me,
        named => 1u16 << ((named - attack_who::PLAYER_BASE) & 15),
    }
}

/// Whether a fleet's battle plan attacks a player (`FAttackPlayer`).
pub(crate) fn attacks(state: &GameState, fleet: &Fleet, target: usize) -> bool {
    let Ok(player) = usize::try_from(fleet.owner) else {
        return false;
    };
    let plans = &state.players[player].battle_plans;
    let named = |p: &&stars_formats::BattlePlanRecord| p.plan_id == fleet.battle_plan;
    let plan = plans.iter().find(|p| named(p) && !p.deleted());
    plan.or(plans.first())
        .is_some_and(|plan| attack_mask(state, player, plan.attack_who) & (1 << (target & 15)) != 0)
}

/// Whether a design carries a weapon (`FHullHasTeeth`).
fn has_teeth(design: Option<&crate::design::ShipDesign>) -> bool {
    design.is_some_and(crate::design::ShipDesign::is_armed)
}

/// Whether a fleet carries any armed design (`FFleetHasTeeth`).
fn fleet_has_teeth(state: &GameState, fleet: &Fleet) -> bool {
    let Ok(owner) = usize::try_from(fleet.owner) else {
        return false;
    };
    fleet.stacks.iter().any(|s| {
        s.count != 0
            && has_teeth(
                state
                    .designs
                    .get(owner)
                    .and_then(|d| d.get(usize::from(s.design))),
            )
    })
}

/// The battle plan a fleet fights under, or the player's first plan.
fn plan_of(state: &GameState, owner: usize, plan: u8) -> Option<&stars_formats::BattlePlanRecord> {
    let plans = &state.players.get(owner)?.battle_plans;
    plans
        .iter()
        .find(|p| p.plan_id == plan && !p.deleted())
        .or_else(|| plans.first())
}

/// `CplrBattle` (`10f0:2952`): whether the fleets at one place fight, and
/// who attacks whom.
///
/// Each attacker's mask comes from its battle plan's "attack who" —
/// enemies, neutrals and enemies, everyone, or a named player — for a
/// fleet with teeth whose plan has a primary target; a starbase attacks by
/// its owner's first plan. The players attacked by anyone present are
/// **fighting**; anyone attacking a fighter joins them, and a fighter
/// fights back against everyone attacking it. A present player attacked
/// by nobody joins on a **friend's** side, taking that friend's targets,
/// unless one of those targets is a friend too. That is asked of the players
/// with a fleet there, in the order of the fleets. Those who do not join are
/// spectators, and so is the owner of a planet with no starbase.
#[must_use]
pub fn who_fights(state: &GameState, fleets: &[usize], planet: Option<usize>) -> Option<Encounter> {
    participants(state, fleets, planet, 1)
}

fn participants(
    state: &GameState,
    fleets: &[usize],
    planet: Option<usize>,
    station_row: usize,
) -> Option<Encounter> {
    let count = state.players.len().min(16);
    let mut attack = [0u16; 16];
    let mut present = 0u16;
    let mut spectators = 0u16;
    let mut anyone_attacks = false;
    let mut starbase_owner: Option<usize> = None;

    if let Some(p) = planet.and_then(|i| state.planets.get(i)) {
        if let Some(owner) = p.owner.and_then(|o| usize::try_from(o).ok()) {
            if p.starbase {
                starbase_owner = Some(owner);
                present |= 1 << owner;
                let design = p.starbase_design.and_then(|s| {
                    state.designs.get(owner).and_then(|d| {
                        d.get(usize::from(crate::startup::FIRST_STARBASE_SLOT) + usize::from(s))
                    })
                });
                if let Some(plan) = state.players[owner].battle_plans.first() {
                    if has_teeth(design) && plan.attack_who != attack_who::NOBODY {
                        // For everyone or a named player the original uses
                        // the stale loop index, not the owner (30:1c16, 1bb3).
                        let row = if plan.attack_who >= attack_who::EVERYONE {
                            station_row
                        } else {
                            owner
                        };
                        if let Some(mask) = attack.get_mut(row) {
                            *mask |= attack_mask(state, owner, plan.attack_who);
                        }
                    }
                }
            } else {
                spectators |= 1 << owner;
            }
        }
    }

    for &index in fleets {
        let fleet = &state.fleets[index];
        if fleet.is_empty() {
            continue;
        }
        let Ok(owner) = usize::try_from(fleet.owner) else {
            continue;
        };
        if owner >= 16 {
            continue;
        }
        present |= 1 << owner;
        let Some(plan) = plan_of(state, owner, fleet.battle_plan) else {
            continue;
        };
        if plan.primary_target != 0
            && plan.attack_who != attack_who::NOBODY
            && fleet_has_teeth(state, fleet)
        {
            anyone_attacks = true;
            attack[owner] |= attack_mask(state, owner, plan.attack_who);
        }
    }
    // Only a fleet's plan opens a battle: a starbase's mask counts once
    // one does (`bVar5` is set in the fleet loop alone).
    if !anyone_attacks {
        return None;
    }
    // Who is attacked by someone present.
    let mut fighting = 0u16;
    for mask in attack.iter().take(count) {
        fighting |= present & mask;
    }
    if fighting == 0 {
        return None;
    }
    // Attackers of fighters fight; fighters fight back.
    for p in 0..count {
        if attack[p] & fighting != 0 {
            fighting |= 1 << p;
        }
        if fighting & (1 << p) != 0 {
            for q in 0..count {
                if attack[q] & (1 << p) != 0 {
                    attack[p] |= 1 << q;
                }
            }
        }
    }
    // The rest with a fleet there: on a friend's side, or out.
    for &index in fleets {
        let Ok(p) = usize::try_from(state.fleets[index].owner) else {
            continue;
        };
        if p >= 16 || present & !fighting & (1 << p) == 0 {
            continue;
        }
        attack[p] = 0;
        for q in 0..count {
            if q == p || relation(state, p, q) != 1 || fighting & (1 << q) == 0 {
                continue;
            }
            if attack[p] & (1 << q) != 0 {
                attack[p] = 0;
                break;
            }
            attack[p] |= attack[q];
        }
        if attack[p] == 0 {
            present &= !(1 << p);
        } else {
            fighting |= 1 << p;
        }
    }
    // Fleets of players not in it watch.
    for &index in fleets {
        let fleet = &state.fleets[index];
        if let Ok(owner) = usize::try_from(fleet.owner) {
            if owner < 16 && present & (1 << owner) == 0 {
                spectators |= 1 << owner;
            }
        }
    }
    let players = fighting.count_ones() as u8;
    if players < 2 {
        return None;
    }
    let position = fleets
        .first()
        .map(|&i| state.fleets[i].position)
        .or_else(|| planet.and_then(|i| state.planets[i].position))?;
    let bases = usize::from(starbase_owner.is_some_and(|o| present & (1 << o) != 0));
    let skipped = kept_out(state, fleets, present, bases, usize::from(players));
    Some(Encounter {
        position,
        planet,
        fleets: fleets.to_vec(),
        skipped,
        attack,
        present,
        players,
        spectators,
    })
}

/// The fleets of the players in a battle that there is no room for on its board,
/// which holds 255 tokens (`CplrBattle`): everybody gets an equal share, and
/// what is left of it then goes to those still out, first come, first served.
fn kept_out(
    state: &GameState,
    fleets: &[usize],
    present: u16,
    bases: usize,
    players: usize,
) -> Vec<usize> {
    const TOKENS: usize = 255;
    let tokens = |index: usize| {
        let stacks = state.fleets[index].stacks.iter();
        stacks.filter(|s| s.count != 0).count()
    };
    let owner = |index: usize| usize::try_from(state.fleets[index].owner).unwrap_or(0) & 15;
    let mut coming = fleets.to_vec();
    coming.retain(|&f| present & (1 << owner(f)) != 0);
    if bases + coming.iter().map(|&f| tokens(f)).sum::<usize>() <= TOKENS {
        return Vec::new();
    }
    let mut taken = [0; 16];
    let mut on_board = bases;
    let mut out = Vec::new();
    for fleet in coming {
        let of_player = &mut taken[owner(fleet)];
        if *of_player + tokens(fleet) > TOKENS / players {
            out.push(fleet);
        } else {
            *of_player += tokens(fleet);
            on_board += tokens(fleet);
        }
    }
    out.retain(|&fleet| {
        let fits = on_board + tokens(fleet) <= TOKENS;
        on_board += if fits { tokens(fleet) } else { 0 };
        !fits
    });
    out
}

/// `SpdOfShip` (`10f0:339c`): a design's battle speed, as the stored
/// quarter-square index (`0..=8`).
///
/// The base is the engine's: 10 for the warp-10 engines (the Interspace-10,
/// Enigma Pulsar, Trans-Star 10, Trans-Galactic Mizer Scoop and Galaxy
/// Scoop), else the highest warp at which it burns no more than 120 % —
/// less four; plus one per Maneuvering Jet or Multi Function Pod, two per
/// Overthruster, one per two Enigma Pulsars or Alien Miners (rounded up),
/// and two for a War Monger; less the ship's mass (with its share of the
/// fleet's cargo) over 70, per engine; clamped to `0..=8`. A dampening
/// field takes four off every ship afterwards.
#[must_use]
pub fn battle_speed(
    design: &crate::design::ShipDesign,
    race: &crate::race::Race,
    cargo_share: i32,
) -> u8 {
    battle_speed_of(
        design,
        race.prt() == Some(crate::race::Prt::Wm),
        cargo_share,
    )
}

/// [`battle_speed`] with the War Monger bonus given outright — which
/// `SpdOfShip` leaves out when it is asked about a design with no fleet
/// behind it, as `LComputePower` asks (`1038:0d6e`).
#[must_use]
pub fn battle_speed_of(
    design: &crate::design::ShipDesign,
    war_monger: bool,
    cargo_share: i32,
) -> u8 {
    let mass = design.mass().unwrap_or(0) + cargo_share.max(0);
    battle_speed_at_mass(design, war_monger, mass)
}

/// [`battle_speed_of`] for a ship of a given mass, which the designer takes as the stored one:
/// nothing for a design seen on another player's ship.
#[must_use]
pub fn battle_speed_at_mass(design: &crate::design::ShipDesign, war_monger: bool, mass: i32) -> u8 {
    use crate::components::slot;
    let mut engine: Option<(usize, i32)> = None;
    let mut halves = 0i32;
    let mut whole = 0i32;
    for s in &design.slots {
        if s.count == 0 {
            continue;
        }
        let n = i32::from(s.count);
        let item = usize::from(s.item);
        if s.category == slot::ENGINE {
            engine = Some((item, n));
            if item == 8 {
                halves += n;
            }
        } else if s.category == slot::MINING && item == 6 {
            halves += n;
        } else if s.category == slot::SPECIAL_E && item == 4 {
            whole += n;
        } else if s.category == slot::SPECIAL_M {
            if item == 7 {
                whole += n;
            } else if item == 8 {
                whole += 2 * n;
            }
        }
    }
    let Some((engine, engines)) = engine else {
        return 0;
    };
    let base = if matches!(engine, 7 | 8 | 9 | 14 | 15) {
        10
    } else {
        let fuel = crate::components::ENGINES
            .get(engine)
            .map_or([0i16; 12], |e| e.fuel_used);
        let mut warp = 9;
        while warp > 0 && fuel[warp] > 120 {
            warp -= 1;
        }
        i32::try_from(warp).unwrap_or(0)
    };
    let mut speed = base - 4 + whole + (halves + 1) / 2;
    if war_monger {
        speed += 2;
    }
    speed -= mass / 70 / engines.max(1);
    u8::try_from(speed.clamp(0, 8)).unwrap_or(0)
}

/// What `CheckWeapons` and `InitFromHuldef` read off a design: the
/// electrical and special parts' percentages, and the hull initiative.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Fittings {
    /// Torpedo jamming, in percent (`pctJam`): the product of the parts'
    /// `100 - jam`, from the Jammers, the Multi Function Pod, the Langston
    /// Shell, the Mega Poly Shell and the Alien Miner, at most 95.
    pub pct_jam: i32,
    /// Battle-computer accuracy bonus (`pctBC`), from the three computers
    /// and the Multi Contained Munition.
    pub pct_computer: i32,
    /// Capacitor damage bonus (`pctCap`): the product of `100 + bonus`
    /// over the Energy and Flux Capacitors, over ten; `0` for none.
    pub pct_capacitor: i32,
    /// Beam deflection (`pctBeamDef`): the product of `100 - deflection`
    /// over the Beam Deflectors, over ten; `100` for none.
    pub pct_beam_defence: i32,
    /// Hull initiative plus one, two and three per Battle Computer, Super
    /// Computer and Nexus, at most 63.
    pub initiative: i32,
    /// Whether an Energy Dampener is fitted.
    pub dampener: bool,
    /// Whether a Tachyon Detector is fitted.
    pub detector: bool,
}

/// Read a design's [`Fittings`].
#[must_use]
pub fn fittings(design: &crate::design::ShipDesign) -> Fittings {
    use crate::components::{slot, SPECIALS_E, SPECIALS_M};
    let mut jam: i64 = 10_000;
    let mut cap: i64 = 1_000;
    let mut deflect: i64 = 1_000;
    let mut bc: i64 = 0;
    let mut init = i32::from(design.hull().map_or(0, |h| h.initiative)) & 0x3f;
    let mut dampener = false;
    let mut detector = false;
    for s in &design.slots {
        if s.count == 0 {
            continue;
        }
        let n = i64::from(s.count);
        let item = usize::from(s.item);
        // A part's share of the jamming product, per copy.
        let mut jam_each: i64 = 100;
        if s.category == slot::SHIELD {
            if item == 6 {
                jam_each = 95;
            }
        } else if s.category == slot::ARMOR {
            if item == 9 {
                jam_each = 80;
            }
        } else if s.category == slot::MINING {
            if item == 6 {
                jam_each = 70;
            }
        } else if s.category == slot::SPECIAL_E {
            match item {
                4 => jam_each = 90,
                5..=7 => {
                    let ability = i64::from(SPECIALS_E.get(item).map_or(0, |p| p.ability));
                    init += i32::try_from((item as i64 - 4) * n).unwrap_or(0);
                    for _ in 0..n {
                        bc += (100 - bc) * ability / 100;
                    }
                }
                8..=11 => {
                    jam_each = 100 - i64::from(SPECIALS_E.get(item).map_or(0, |p| p.ability));
                }
                12 | 13 => {
                    let ability = i64::from(SPECIALS_E.get(item).map_or(0, |p| p.ability));
                    for _ in 0..n {
                        cap = cap * (100 + ability) / 100;
                    }
                }
                14 => dampener = true,
                15 => detector = true,
                _ => {}
            }
        } else if s.category == slot::SPECIAL_M && item == 10 {
            let ability = i64::from(SPECIALS_M.get(item).map_or(0, |p| p.ability));
            for _ in 0..n {
                deflect = deflect * (100 - ability) / 100;
            }
        } else if s.category == slot::BEAM && item == 18 {
            for _ in 0..n {
                bc += (100 - bc) * 10 / 100;
            }
        }
        if jam_each < 100 {
            for _ in 0..n {
                jam = jam * jam_each / 100;
            }
        }
    }
    let pct_jam = if jam == 10_000 {
        0
    } else {
        (100 - (jam + 50) / 100).min(95)
    };
    Fittings {
        pct_jam: i32::try_from(pct_jam).unwrap_or(0),
        pct_computer: i32::try_from(bc).unwrap_or(0),
        pct_capacitor: if cap == 1_000 {
            0
        } else {
            i32::try_from(cap.min(2_550) / 10).unwrap_or(0)
        },
        pct_beam_defence: i32::try_from(deflect / 10).unwrap_or(100),
        initiative: init.min(63),
        dampener,
        detector,
    }
}

/// `CheckTarget`'s class for a design (`mdTarget0`).
fn class_of(design: &crate::design::ShipDesign) -> TargetClass {
    use crate::components::slot;
    if design.is_armed() {
        TargetClass::ArmedShips
    } else if design.slots.iter().any(|s| {
        // An Orbital Construction Module falls on a planet like a bomb.
        s.count > 0 && (s.is(slot::BOMB) || s.is(slot::SPECIAL_M) && s.item == 1)
    }) {
        TargetClass::BombersFreighters
    } else if design.is_fuel_transport() {
        TargetClass::FuelTransports
    } else if design.cargo_capacity().unwrap_or(0) == 0 {
        TargetClass::UnarmedShips
    } else {
        TargetClass::Freighters
    }
}

/// One token's provenance, kept beside the board.
#[derive(Debug, Clone, Copy)]
struct Origin {
    /// The fleet it came from, as an index, or `None` for the starbase.
    fleet: Option<usize>,
    /// The design slot.
    design: u8,
    /// The design's shields per ship, for regeneration.
    shields_max: i32,
    /// Whether it carries a Tachyon Detector.
    detector: bool,
    /// Whether its shields come back in the course of the battle.
    regenerates: bool,
    /// The id and class the recording names it by: a fleet's is its [`Fleet::word`].
    id: u16,
    object_class: u8,
}

/// A battle's tokens, with where each came from.
struct Board {
    tokens: Vec<CombatToken>,
    origins: Vec<Origin>,
}

/// `InitializeBoard` (`10f0:45b4`): the tokens — one per design stack of
/// every fleet of a player in the battle, and the starbase — placed on
/// the starting squares by `rgbrcStart`, then shuffled
/// (`RandomizeTokOrder`).
/// `FDumpCargo` (`10f0:234a`), as the board is set up: a fleet whose
/// battle plan says to **dump cargo** puts its minerals on the planet it
/// orbits — whosever it is — or leaves them as salvage in space, and
/// keeps the rest. Returns the fleets that dumped, by index, whose ships
/// then move one square slower for the year (`SpdOfShip`, `10f0:339c`).
fn dump_cargo(
    state: &mut GameState,
    encounter: &Encounter,
    salvage: &mut Option<Salvage>,
    rng: &mut Rng,
) -> Vec<usize> {
    let mut dumped = Vec::new();
    for &index in &encounter.fleets {
        let Some(fleet) = state.fleets.get(index) else {
            continue;
        };
        let Ok(owner) = usize::try_from(fleet.owner) else {
            continue;
        };
        let fights = encounter.present & (1 << (owner & 15)) != 0;
        if !fights || encounter.skipped.contains(&index) {
            continue;
        }
        if fleet.cargo.minerals.iter().all(|m| *m == 0) {
            continue;
        }
        let dumps = plan_of(state, owner, fleet.battle_plan).is_some_and(|p| p.dump_cargo());
        if !dumps {
            continue;
        }
        let mut minerals = fleet.cargo.minerals;
        let at = fleet.position;
        let planet = fleet
            .orbiting
            .and_then(|p| i16::try_from(p).ok())
            .and_then(|id| state.planets.iter().position(|p| p.id == id));
        match planet {
            Some(p) => {
                for (kind, held) in minerals.iter().enumerate() {
                    state.planets[p].surface_min[kind] += held;
                }
            }
            None => {
                let owner = state.fleets[index].owner;
                drop_salvage(state, owner, at, &mut minerals, salvage, rng);
            }
        }
        state.fleets[index].cargo.minerals = [0; 3];
        dumped.push(index);
    }
    dumped
}

/// What one ship of a design is worth as a target: its price in resources and
/// boranium.
fn worth_shooting(state: &GameState, owner: usize, design: &crate::design::ShipDesign) -> i32 {
    let cost = state.ship_cost(owner, design);
    cost.resources + cost.minerals[1]
}

fn build_board(state: &GameState, encounter: &Encounter, dumped: &[usize], rng: &mut Rng) -> Board {
    let players = encounter.players;
    let mut side_of = [0u8; 16];
    let mut side = 0u8;
    for (p, slot) in side_of.iter_mut().enumerate() {
        if encounter.present & (1 << p) != 0 {
            *slot = side;
            side += 1;
        }
    }
    let mut tokens: Vec<CombatToken> = Vec::new();
    let mut origins: Vec<Origin> = Vec::new();
    let mut dampened = false;

    // The starbase.
    if let Some(planet) = encounter.planet.and_then(|i| state.planets.get(i)) {
        if let (Some(owner), true, Some(slot)) = (
            planet.owner.and_then(|o| usize::try_from(o).ok()),
            planet.starbase,
            planet.starbase_design,
        ) {
            if encounter.present & (1 << (owner & 15)) != 0 {
                let design = state.designs.get(owner).and_then(|d| {
                    d.get(usize::from(crate::startup::FIRST_STARBASE_SLOT) + usize::from(slot))
                });
                if let Some(design) = design {
                    let race = &state.players[owner].race;
                    let regen = race.has_lrt(crate::race::lrt::REGENERATING_SHIELDS);
                    let fit = fittings(design);
                    dampened |= fit.dampener;
                    let weapons = design.weapons();
                    let armed = !weapons.is_empty();
                    let damage = Damage {
                        pct_ships: if planet.starbase_damage != 0 { 100 } else { 0 },
                        pct_damage: i32::from(planet.starbase_damage),
                    };
                    tokens.push(CombatToken {
                        player: u8::try_from(owner).unwrap_or(0),
                        active: true,
                        square: battle::start_square(players, side_of[owner])
                            .unwrap_or(Square::new(0, 0)),
                        initiative_base: fit.initiative,
                        capacitor_pct: fit.pct_capacitor,
                        beam_deflection_pct: fit.pct_beam_defence,
                        weapons,
                        value: worth_shooting(state, owner, design),
                        state: TokenState {
                            ships: 1,
                            shields: design.shields(regen),
                            armor: design.armor(regen).unwrap_or(0),
                            damage,
                        },
                        tactic: Tactic::MaximiseDamage,
                        disengage: 0,
                        speed_index: 0,
                        moves_left: 0,
                        // One without weapons too: the original looks for that
                        // in the wrong field (`30:2df2` in 2.60i).
                        class: TargetClass::ArmedShips,
                        primary_target: if armed {
                            TargetClass::Any
                        } else {
                            TargetClass::None
                        },
                        secondary_target: TargetClass::Any,
                        jitter: 0,
                        is_starbase: true,
                        pct_jam: fit.pct_jam - fit.pct_jam / 4,
                        pct_computer: fit.pct_computer,
                        mass: i32::MAX / 2,
                        enemies: encounter.attack[owner & 15],
                    });
                    origins.push(Origin {
                        fleet: None,
                        design: 16 + slot,
                        shields_max: design.shields(regen),
                        detector: fit.detector,
                        regenerates: regen && design.shields(regen) != 0,
                        id: u16::try_from(planet.id).unwrap_or(0),
                        object_class: crate::fleet::grobj::PLANET,
                    });
                }
            }
        }
    }

    // The fleets.
    for &index in &encounter.fleets {
        if encounter.skipped.contains(&index) {
            continue;
        }
        let fleet = &state.fleets[index];
        let Ok(owner) = usize::try_from(fleet.owner) else {
            continue;
        };
        if owner >= 16 || encounter.present & (1 << owner) == 0 {
            continue;
        }
        let Some(designs) = state.designs.get(owner) else {
            continue;
        };
        let race = &state.players[owner].race;
        let regen = race.has_lrt(crate::race::lrt::REGENERATING_SHIELDS);
        let plan = plan_of(state, owner, fleet.battle_plan);
        let capacity = fleet.cargo_capacity(designs).max(0);
        let cargo = fleet.cargo.mass();
        for stack in &fleet.stacks {
            if stack.count == 0 || tokens.len() >= MAX_TOKENS {
                continue;
            }
            let Some(design) = designs.get(usize::from(stack.design)) else {
                continue;
            };
            if design.hull().is_none() {
                continue;
            }
            let fit = fittings(design);
            dampened |= fit.dampener;
            let weapons = design.weapons();
            let class = class_of(design);
            let (primary, secondary, tactic) = plan.map_or(
                (TargetClass::Any, TargetClass::Any, Tactic::MaximiseDamage),
                |p| {
                    (
                        TargetClass::from_raw(p.primary_target),
                        TargetClass::from_raw(p.secondary_target),
                        Tactic::from_raw(p.tactic_nibble()).unwrap_or(Tactic::MaximiseDamage),
                    )
                },
            );
            let tactic = if class == TargetClass::ArmedShips {
                tactic
            } else {
                Tactic::Disengage
            };
            let (primary, secondary) = if weapons.is_empty() {
                (TargetClass::None, secondary)
            } else {
                (primary, secondary)
            };
            // Its share of the fleet's cargo: the design's hold over the
            // fleet's, per ship.
            let hold = design.cargo_capacity().unwrap_or(0);
            let share = if capacity > 0 && hold > 0 {
                i32::try_from(i64::from(cargo) * i64::from(hold) / i64::from(capacity)).unwrap_or(0)
            } else {
                0
            };
            let mut speed = battle_speed(design, race, share);
            // Dumping the cargo costs a ship with a hold a square a round.
            if dumped.contains(&index) && hold > 0 {
                speed = speed.saturating_sub(1);
            }
            // `SpdOfShip` draws the token's movement jitter as it goes.
            let jitter = u8::try_from(rng.random(15)).unwrap_or(0);
            tokens.push(CombatToken {
                jitter,
                player: u8::try_from(owner).unwrap_or(0),
                active: true,
                square: battle::start_square(players, side_of[owner]).unwrap_or(Square::new(0, 0)),
                initiative_base: fit.initiative,
                capacitor_pct: fit.pct_capacitor,
                beam_deflection_pct: fit.pct_beam_defence,
                weapons,
                value: worth_shooting(state, owner, design),
                state: TokenState {
                    // The fleet can have -1 ships after gating. The token
                    // takes the same word unsigned (30:2f3e, 30:3372).
                    ships: i32::from(stack.count as u16),
                    shields: design.shields(regen),
                    armor: design.armor(regen).unwrap_or(0),
                    damage: Damage {
                        pct_ships: stack.damaged_pct,
                        pct_damage: stack.damage_pct,
                    },
                },
                tactic,
                disengage: if tactic == Tactic::Disengage {
                    battle::DISENGAGE_MOVES
                } else {
                    0
                },
                speed_index: speed,
                moves_left: 0,
                class,
                primary_target: primary,
                secondary_target: secondary,
                is_starbase: false,
                pct_jam: fit.pct_jam,
                pct_computer: fit.pct_computer,
                mass: design.mass().unwrap_or(0) + share,
                enemies: encounter.attack[owner & 15],
            });
            origins.push(Origin {
                fleet: Some(index),
                design: stack.design,
                shields_max: design.shields(regen),
                detector: fit.detector,
                regenerates: regen && design.shields(regen) != 0,
                id: fleet.word(),
                object_class: crate::fleet::grobj::FLEET,
            });
        }
    }

    // `RandomizeTokOrder`: a forward shuffle with the game's generator.
    let n = tokens.len();
    for i in 0..n {
        let span = i16::try_from(n - i).unwrap_or(i16::MAX);
        let j = i + usize::try_from(rng.random(span)).unwrap_or(0);
        if j != i && j < n {
            tokens.swap(i, j);
            origins.swap(i, j);
        }
    }
    if dampened {
        for t in tokens.iter_mut().filter(|t| !t.is_starbase) {
            t.speed_index = t.speed_index.saturating_sub(4);
        }
    }
    Board { tokens, origins }
}

/// Whether two players or more are left who have an enemy among each other.
/// One without is taken off the board's count, which can leave the next
/// without one.
fn still_a_fight(tokens: &[CombatToken]) -> bool {
    let mut left = battle::players_left(tokens);
    for player in 0..16u8 {
        let mut theirs = tokens.iter().filter(|t| t.player == player);
        if theirs.next().is_some_and(|t| t.enemies & left == 0) {
            left &= !(1 << player);
        }
    }
    left.count_ones() >= 2
}

/// A token's record for the recording.
fn record_token(token: &CombatToken, origin: Origin) -> BattleToken {
    let init_min = token
        .firing_initiatives()
        .first()
        .copied()
        .map_or(0xff, |i| u8::try_from(i).unwrap_or(0xff));
    let init_max = token
        .firing_initiatives()
        .last()
        .copied()
        .map_or(0xff, |i| u8::try_from(i).unwrap_or(0xff));
    BattleToken {
        id: origin.id,
        player: token.player,
        object_class: origin.object_class,
        design: origin.design,
        square: stars_formats::battle::Square {
            x: token.square.x,
            y: token.square.y,
        },
        initiative_base: u8::try_from(token.initiative_base).unwrap_or(0),
        initiative_min: init_min,
        initiative_max: init_max,
        target: 0,
        pct_cloak: 0,
        pct_jam: u8::try_from(token.pct_jam).unwrap_or(0),
        pct_computer: u8::try_from(token.pct_computer).unwrap_or(0),
        pct_capacitor: u8::try_from(token.capacitor_pct).unwrap_or(0),
        pct_beam_defence: u8::try_from(token.beam_deflection_pct).unwrap_or(100),
        mass: u16::try_from(token.mass.clamp(0, 65_535)).unwrap_or(u16::MAX),
        shields: u16::try_from(token.state.shields.clamp(0, 65_535)).unwrap_or(u16::MAX),
        ships: token.state.ships as u16,
        damage: token.state.damage.to_raw(),
        tactics: u16::from(token.primary_target as u8)
            | (u16::from(token.secondary_target as u8) << 4)
            | (u16::from(token.tactic as u8) << 8)
            | (u16::from(token.class as u8) << 12),
        movement: u16::try_from(token.reach()).unwrap_or(0)
            | (u16::try_from(token.shortest_reach()).unwrap_or(0) << 4)
            | (u16::from(token.speed_index & 0x0f) << 8),
        // Active, and about to move.
        flags: 0x11
            | (u16::from(origin.detector) << 1)
            | (u16::from(token.weapons.iter().any(|w| w.torpedo)) << 2)
            | (u16::from(origin.regenerates) << 3)
            | (u16::from(token.disengage & 0x1f) << 5)
            | (u16::from(token.jitter & 0x0f) << 10),
    }
}

/// `FDoCoolBattle` (`10f0:8bcc`): one battle, from its tokens to its
/// recording. The fleets are not touched here — [`apply`] does that from
/// the tokens afterwards.
fn fight(
    state: &GameState,
    encounter: &Encounter,
    board: &mut Board,
    battle_id: u16,
    rng: &mut Rng,
    station_row: &mut usize,
) -> (BattleRecord, std::collections::BTreeSet<(i16, u8)>) {
    let mut hurt = std::collections::BTreeSet::new();
    let tokens_at_start: Vec<BattleToken> = board
        .tokens
        .iter()
        .zip(board.origins.iter())
        .map(|(t, o)| record_token(t, *o))
        .collect();
    let mut actions: Vec<BattleAction> = Vec::new();

    for round in 0..ROUNDS {
        // Regenerating shields, from the second round.
        if round > 0 {
            for (t, o) in board.tokens.iter_mut().zip(board.origins.iter()) {
                if !t.alive() {
                    continue;
                }
                if o.regenerates && t.state.shields > 0 {
                    // `RegenShield`: a tenth of the design's shields back.
                    t.state.shields = (t.state.shields + o.shields_max / 10).min(o.shields_max);
                }
            }
        }
        if battle::players_left(&board.tokens).count_ones() < 2 {
            break;
        }

        // Movement, phase by phase, the disengaging tokens counting down.
        for t in board.tokens.iter_mut() {
            t.moves_left = if t.is_starbase {
                0
            } else {
                battle::movement_this_round(t.speed_index, round)
            };
        }
        let mut order: Vec<usize> = (0..board.tokens.len())
            .filter(|&i| board.tokens[i].alive())
            .collect();
        order.sort_by_key(|&i| {
            (
                std::cmp::Reverse(battle::jittered_mass(&board.tokens[i])),
                i,
            )
        });
        for phase in (1..=battle::MOVEMENT_PHASES).rev() {
            for &mover in &order {
                if !board.tokens[mover].alive() || phase > board.tokens[mover].moves_left {
                    continue;
                }
                let token = &mut board.tokens[mover];
                let disengage = token.disengage;
                let mut step = |destination: Option<Square>| {
                    actions.push(BattleAction {
                        token: u8::try_from(mover).unwrap_or(0),
                        destination: destination
                            .map(|s| stars_formats::battle::Square { x: s.x, y: s.y }),
                        round,
                        disengage: disengage & 0xf,
                        target: u8::try_from(mover).unwrap_or(0),
                        kills: Vec::new(),
                    });
                };
                let leaving = token.tactic == Tactic::Disengage;
                if leaving {
                    if disengage == 0 {
                        token.active = false;
                        step(None);
                        continue;
                    }
                    token.disengage -= 1;
                }
                let primary = battle::primary_target_exists(&board.tokens, mover);
                let search = battle::move_search(&board.tokens, mover, primary, rng);
                let square = battle::choose_move(&board.tokens, mover, search, rng);
                let token = &mut board.tokens[mover];
                token.moves_left -= 1;
                // A step is recorded even if it goes nowhere for a token that
                // is on its way out, or has nothing to fire later.
                if leaving || square != token.square || token.weapons.is_empty() {
                    step(Some(square));
                }
                token.square = square;
            }
        }
        // Every active token re-rolls its movement jitter for the next
        // round before the firing (`10f0:92d0`).
        battle::reroll_jitter(&mut board.tokens, rng);
        if !still_a_fight(&board.tokens) {
            break;
        }

        // Fire.
        let (volleys, stop) = battle::fire_round_with_stop(&mut board.tokens, rng);
        // This counter (30:5f03) shares the next CplrBattle's slot.
        *station_row = stop.unwrap_or(usize::MAX);
        for volley in volleys {
            for hit in volley.hits.iter().filter(|hit| hit.reached_armour) {
                let player = i16::from(board.tokens[hit.target].player);
                hurt.insert((player, board.origins[hit.target].design));
            }
            let square = board.tokens[volley.attacker].square;
            let number = |token: usize| u8::try_from(token).unwrap_or(0);
            let kills = volley.hits.iter().map(|hit| Kill {
                token: number(hit.target),
                weapon: hit.flags,
                ships_killed: u16::try_from(hit.ships_killed).unwrap_or(u16::MAX),
                shield_damage: crate::score::pack(hit.shield_damage),
                damage: hit.damage_after.to_raw(),
            });
            actions.push(BattleAction {
                token: number(volley.attacker),
                destination: Some(stars_formats::battle::Square {
                    x: square.x,
                    y: square.y,
                }),
                round,
                disengage: volley.disengage & 0xf,
                target: number(volley.hits[0].target),
                kills: kills.collect(),
            });
        }
    }

    let record = BattleRecord {
        id: battle_id,
        players: encounter.players,
        player_mask: encounter.present,
        planet: encounter
            .planet
            .and_then(|i| u16::try_from(state.planets[i].id).ok())
            .unwrap_or(u16::MAX),
        position: (encounter.position.x, encounter.position.y),
        tokens: tokens_at_start,
        actions,
        declared_len: 0,
    };
    (record, hurt)
}

/// What the battle left: every loss in the order it was suffered
/// (`KillShips`), and then the damage of what is still there.
fn apply(
    state: &mut GameState,
    encounter: &Encounter,
    board: &Board,
    outcome: &mut Outcome,
    dropped: &mut Option<Salvage>,
    rng: &mut Rng,
) {
    let kills = outcome.record.actions.iter().flat_map(|a| &a.kills);
    let losses: Vec<(Origin, i32)> = kills
        .filter(|k| k.ships_killed > 0)
        .map(|k| {
            (
                board.origins[usize::from(k.token)],
                i32::from(k.ships_killed),
            )
        })
        .collect();
    for (origin, lost) in losses {
        match (origin.fleet, encounter.planet) {
            (Some(index), _) => {
                kill_ships(
                    state,
                    encounter,
                    (index, origin.design, lost),
                    outcome,
                    dropped,
                    rng,
                );
            }
            (None, Some(planet)) => {
                let base = &mut state.planets[planet];
                outcome.starbase_destroyed = Some(base.id);
                // An Alternate Reality race's is where its people live, and
                // goes with them.
                let owner = base.owner.and_then(|o| usize::try_from(o).ok());
                let players = &state.players;
                if !owner.is_some_and(|o| players[o].race.is_ar()) {
                    base.starbase = false;
                    base.starbase_design = None;
                    base.starbase_damage = 0;
                    base.fling_dest = None;
                    base.drop_queued_ships();
                    base.drop_queued_packets();
                }
            }
            (None, None) => {}
        }
    }
    for (token, origin) in board.tokens.iter().zip(&board.origins) {
        let damage = token.state.damage;
        match (origin.fleet, encounter.planet) {
            (Some(index), _) => {
                let stacks = &mut state.fleets[index].stacks;
                if let Some(stack) = stacks.iter_mut().find(|s| s.design == origin.design) {
                    stack.damaged_pct = damage.pct_ships;
                    stack.damage_pct = damage.pct_damage;
                }
            }
            (None, Some(planet)) if token.state.ships > 0 => {
                state.planets[planet].starbase_damage =
                    u16::try_from(damage.pct_damage).unwrap_or(0);
            }
            (None, _) => {}
        }
    }
}

/// `KillShips` (`30:4f0c` in 2.60i): ships of one design go down with their
/// share of the fleet's cargo, or with all of it if they are its last. What
/// they were made of and the minerals they carried become salvage
/// (`CreateSalvage`): a third of the ore, and at a planet eight tenths of the
/// whole with a starbase there and half without, in space three quarters.
fn kill_ships(
    state: &mut GameState,
    encounter: &Encounter,
    (index, design_slot, lost): (usize, u8, i32),
    outcome: &mut Outcome,
    dropped: &mut Option<Salvage>,
    rng: &mut Rng,
) {
    let owner = state.fleets[index].owner;
    outcome.losses.push((owner, design_slot, lost));
    let player = usize::try_from(owner).unwrap_or(0);
    let design = &state.designs[player][usize::from(design_slot)];
    design.mark_techs_seen(&mut outcome.tech_seen, &mut outcome.trader_seen);
    let ore = state.recycled_cost(player, design).minerals;

    let fleet = &mut state.fleets[index];
    let before = fleet.stacks.clone();
    if let Some(stack) = fleet.stacks.iter_mut().find(|s| s.design == design_slot) {
        stack.count -= lost;
    }
    let mut dead = Fleet {
        cargo: crate::fleet::Cargo::default(),
        ..fleet.clone()
    };
    for (stack, was) in dead.stacks.iter_mut().zip(&before) {
        stack.count = was.count - stack.count;
    }
    if fleet.is_empty() {
        dead.cargo.minerals = fleet.cargo.minerals;
        // Its last ships are not booked out of a fleet that is gone.
        fleet.stacks = before;
        fleet.marks.gone = true;
    } else {
        crate::fleet::balance_cargo([fleet, &mut dead], [&before, &[]], &state.designs[player]);
    }

    let mut minerals = dead.cargo.minerals;
    for (held, each) in minerals.iter_mut().zip(ore) {
        *held += lost.wrapping_mul(each) / 3;
    }
    if let Some(planet) = encounter.planet {
        let planet = &mut state.planets[planet];
        let tenths = if planet.starbase { 8 } else { 5 };
        for (stock, left) in planet.surface_min.iter_mut().zip(minerals) {
            *stock += left.wrapping_mul(tenths) / 10;
        }
    } else {
        let mut left = minerals.map(|m| m - m / 4);
        if left != [0; 3] {
            outcome.salvage.push((encounter.position, left));
            drop_salvage(state, owner, encounter.position, &mut left, dropped, rng);
        }
    }
}

/// The most salvage in one place, in tens of kilotons: what is over goes in
/// another.
const FULLEST_SALVAGE: u16 = 3000;

/// Salvage by its owner and number.
pub(crate) type Salvage = (i16, u16);

/// `DropSalvage` (`30:183a` in 2.60i): minerals left in space as a stationary
/// packet of the player who lost them. Nothing is left on a planet's position,
/// and something is left anywhere else: with no minerals to leave, up to nine
/// of each are drawn until there are some. They are taken out of `minerals`.
///
/// `into` is the salvage to add to, if there is one already, and becomes the
/// one the minerals ended up in.
pub(crate) fn drop_salvage(
    state: &mut GameState,
    owner: i16,
    at: Point,
    minerals: &mut [i32; 3],
    into: &mut Option<Salvage>,
    rng: &mut Rng,
) {
    if state.planets.iter().any(|p| p.position == Some(at)) {
        return;
    }
    while *minerals == [0; 3] {
        *minerals = std::array::from_fn(|_| i32::from(rng.random(10)));
    }
    let there = into.and_then(|which| {
        let mut packets = state.packets.iter();
        packets.position(|p| (p.owner, p.id) == which)
    });
    let Some(mut index) = there.or_else(|| new_salvage(state, owner, at)) else {
        return;
    };
    // What it has already goes back in with the rest.
    let packet = &mut state.packets[index];
    for (left, has) in minerals.iter_mut().zip(&mut packet.minerals) {
        *left += i32::from(std::mem::take(has));
    }
    packet.size = 0;
    packet.moved = true;
    while *minerals != [0; 3] {
        for (kind, left) in minerals.iter_mut().enumerate() {
            let packet = &mut state.packets[index];
            let room = i32::from(FULLEST_SALVAGE - packet.size) * 10;
            let taken = (*left).min(room);
            packet.minerals[kind] += i16::try_from(taken).unwrap_or(0);
            packet.size += u16::try_from((taken + 9) / 10).unwrap_or(0);
            *left -= taken;
            if *left > 0 {
                let Some(next) = new_salvage(state, owner, at) else {
                    return;
                };
                index = next;
            }
        }
    }
    let packet = &state.packets[index];
    *into = Some((packet.owner, packet.id));
}

/// An empty packet that lies still.
fn new_salvage(state: &mut GameState, owner: i16, at: Point) -> Option<usize> {
    state.add_packet(crate::packet::Packet {
        id: 0,
        owner,
        position: at,
        target: 0x3ff,
        warp: 0,
        minerals: [0; 3],
        size: 0,
        decay_rate: 0,
        moved: false,
        include: true,
        turn: 0,
    })
}

/// Where the starbases' designs start among a player's design slots.
const STARBASE_SLOTS: u8 = crate::startup::FIRST_STARBASE_SLOT;

/// Who is at a place as the fighting starts, for the reports afterwards.
struct Forces {
    /// Ships and starbases there (`cShipsInvolved`), those that only watch too.
    ships: i32,
    /// The different designs they are of (`cShdefsInvolved`).
    designs: usize,
    /// The starbase, by its player and design slot.
    starbase: Option<(i16, u8)>,
}

impl Forces {
    fn gather(state: &GameState, encounter: &Encounter) -> Self {
        let stacks = encounter.fleets.iter().flat_map(|&index| {
            let fleet = &state.fleets[index];
            fleet.stacks.iter().map(|s| (fleet.owner, s))
        });
        let planet = encounter.planet.map(|p| &state.planets[p]);
        let starbase = planet.filter(|p| p.starbase).and_then(|p| {
            let slot = STARBASE_SLOTS + p.starbase_design?;
            Some((p.owner?, slot))
        });
        let fights = starbase.is_some_and(|(owner, _)| encounter.present & (1 << owner) != 0);
        let mut kinds = std::collections::BTreeSet::new();
        let mut ships = i32::from(fights);
        for (owner, stack) in stacks.filter(|(_, s)| s.count > 0) {
            ships += stack.count;
            kinds.insert((owner, stack.design));
        }
        Self {
            ships,
            designs: kinds.len() + usize::from(fights),
            starbase,
        }
    }
}

/// One design's part in a battle, as a player is told of it.
#[derive(Clone, Copy)]
struct Part {
    /// The design as a message names it: its player and slot.
    word: i16,
    /// How many were lost, and how many are left.
    lost: i32,
    left: i32,
    /// Whether any were hit through their shields.
    hurt: bool,
}

/// `SendBattleMessages` (`10f0:9c0e`; `30:62a0` on in 2.60i): every player in
/// the battle hears how it went, in the words for how it was matched: one ship
/// against another, one design against another, two players, or more. The
/// object word is the battle id with bit 14 set and the first two parameters
/// the place (`-1` and the planet, or the coordinates).
///
/// Then the wreckage: a player who fought and has something left picks through
/// it (`ITechLearnATech`, `0xef`) unless the battle was in orbit of somebody
/// else's planet; a player whose planet it was in orbit of, not fighting, does
/// the same (`0xf1`); and an onlooker with a fleet there (`0xf0`).
///
/// The original takes the onlookers for a player's number and not for a bit of
/// it (`TEST [BP+16h], DI` at `30:6cc2`), so the first player never hears of a
/// battle he only watched, and others only of some. In a battle of more than
/// two, even those who lost everything pick through the wreckage.
fn send_messages(
    state: &mut GameState,
    encounter: &Encounter,
    outcome: &mut Outcome,
    forces: &Forces,
    battle_id: u16,
    rng: &mut Rng,
) {
    let place: [i16; 2] = match encounter.planet {
        Some(i) => [-1, state.planets[i].id],
        None => [encounter.position.x, encounter.position.y],
    };
    let object = i16::from_le_bytes((battle_id | 0x4000).to_le_bytes());
    let planet_owner = encounter.planet.and_then(|i| state.planets[i].owner);
    let base_lost = outcome.starbase_destroyed.is_some();
    let races = i16::from(encounter.players);
    let base = forces.starbase.map(|(owner, slot)| Part {
        word: design_word(owner, slot),
        lost: i32::from(base_lost),
        left: i32::from(!base_lost),
        hurt: outcome.hurt.contains(&(owner, slot)) && !base_lost,
    });
    let base_owner = forces.starbase.map(|(owner, _)| owner);

    // Every design that was there and lost ships, was hurt or has any left.
    let mut parts: std::collections::BTreeMap<(i16, u8), Part> = std::collections::BTreeMap::new();
    let mut part = |owner: i16, design: u8, change: &dyn Fn(&mut Part)| {
        change(parts.entry((owner, design)).or_insert(Part {
            word: design_word(owner, design),
            lost: 0,
            left: 0,
            hurt: false,
        }));
    };
    for &(owner, design, lost) in &outcome.losses {
        part(owner, design, &|p| p.lost += lost);
    }
    for &(owner, design) in outcome.hurt.iter().filter(|(_, d)| *d < STARBASE_SLOTS) {
        part(owner, design, &|p| p.hurt = true);
    }
    let fleets = encounter.fleets.iter().map(|&i| &state.fleets[i]);
    for fleet in fleets.filter(|fleet| !fleet.is_empty()) {
        for stack in fleet.stacks.iter().filter(|s| s.count > 0) {
            part(fleet.owner, stack.design, &|p| p.left += stack.count);
        }
    }

    // An Alternate Reality race goes down with its starbase.
    let mut gone = None;
    if let (true, Some(planet), Some(owner)) = (base_lost, encounter.planet, base_owner) {
        if state.players[usize::from(owner as u16)].race.is_ar() {
            let planet = &mut state.planets[planet];
            gone = Some(planet.pop);
            crate::bombing::uninhabit(planet, false);
        }
    }

    let mut learn = |state: &mut GameState, player: usize, idm: u16, rng: &mut Rng| {
        let seen = (outcome.tech_seen, outcome.trader_seen);
        let find = crate::ground::learn_from_battle(state, player, place, idm, seen.0, seen.1, rng);
        outcome.wreckage.extend(find.map(|find| (player, find)));
    };
    for player in 0..state.players.len().min(16) {
        let me = i16::try_from(player).unwrap_or(-1);
        if encounter.present & (1 << player) != 0 {
            let us = |owner: i16| owner == me;
            let tell = |state: &mut GameState, id: u16, more: &[i16]| {
                state.messages.push(Message {
                    player,
                    id,
                    object,
                    params: [&place[..], more].concat(),
                });
            };
            if let (Some(people), Some(base)) = (gone, base) {
                let [low, high] = Message::long(people);
                let id = match people {
                    _ if base_owner != Some(me) => id::BATTLE_KILLED_THEIR_COLONISTS,
                    1001.. => id::BATTLE_KILLED_OUR_COLONISTS,
                    _ => id::BATTLE_KILLED_OUR_FEW_COLONISTS,
                };
                tell(state, id, &[base.word, low, high]);
                continue;
            }
            // The last design on each side stands for it, and the starbase
            // does where there is none.
            let side = |ours: bool| {
                let mut all = parts.iter().filter(|((owner, _), _)| us(*owner) == ours);
                all.next_back().map(|(_, part)| *part)
            };
            let (our_ships, their_ships) = (side(true), side(false));
            let mut survived = true;
            if races == 2 && (forces.ships == 2 || forces.designs == 2) {
                let (Some(ours), Some(theirs)) = (our_ships.or(base), their_ships.or(base)) else {
                    continue;
                };
                let one_each = forces.ships == 2;
                let dead = |p: Part| if one_each { p.lost > 0 } else { p.left == 0 };
                survived = !dead(ours);
                let id = match (dead(ours), dead(theirs)) {
                    (true, _) if theirs.hurt => id::BATTLE_SHIP_LOST_DAMAGING_IT,
                    (true, _) => id::BATTLE_SHIP_LOST,
                    (false, false) => id::BATTLE_SHIPS_BOTH_LEFT,
                    (false, true) if ours.hurt => id::BATTLE_SHIP_WON_DAMAGED,
                    (false, true) => id::BATTLE_SHIP_WON,
                };
                if one_each {
                    tell(state, id, &[ours.word, theirs.word]);
                } else {
                    let count = |p: Part| n_i16(p.lost + p.left);
                    let more = [ours.word, count(ours), theirs.word, count(theirs)];
                    // The same five for designs come right after.
                    tell(state, id + id::BATTLE_DESIGNS, &more);
                }
            } else {
                // Everybody's ships, and the starbase.
                let mut all = [0; 2];
                let mut lost = [0; 2];
                let mut enemy = 0;
                for ((owner, _), part) in &parts {
                    let side = usize::from(!us(*owner));
                    all[side] += part.lost + part.left;
                    lost[side] += part.lost;
                    if !us(*owner) {
                        enemy = *owner;
                    }
                }
                if let Some((owner, _)) = forces.starbase {
                    let side = usize::from(!us(owner));
                    all[side] += 1;
                    lost[side] += i32::from(base_lost);
                    if !us(owner) {
                        enemy = owner;
                    }
                }
                let [our_count, their_count] = all;
                let [our_lost, their_lost] = lost;
                let n = n_i16;
                if races == 2 {
                    let word = |part: Option<Part>, theirs: bool| {
                        let owner = if theirs { enemy } else { me };
                        let part = base.filter(|_| base_owner == Some(owner)).or(part);
                        part.map_or(0, |p| p.word)
                    };
                    let (ours, theirs) = (word(our_ships, false), word(their_ships, true));
                    let enemy = enemy | 0x30;
                    let (id, more) = if their_lost == their_count {
                        match (their_lost, our_lost, our_count) {
                            (1, 0, _) => (id::BATTLE_WON_OVER_ONE, vec![n(our_count), theirs]),
                            (1, _, _) => (
                                id::BATTLE_WON_OVER_ONE_WITH_LOSSES,
                                vec![n(our_count), theirs, n(our_lost)],
                            ),
                            (_, 0, 1) => (id::BATTLE_ONE_WON, vec![ours, n(their_lost)]),
                            (_, 0, _) => (id::BATTLE_WON, vec![n(our_count)]),
                            _ => (id::BATTLE_WON_WITH_LOSSES, vec![n(our_count), n(our_lost)]),
                        }
                    } else if our_lost == our_count {
                        match (our_lost, their_lost, their_count) {
                            (1, 0, _) => (id::BATTLE_LOST_ONE, vec![ours, n(their_count)]),
                            (1, _, _) => (
                                id::BATTLE_LOST_ONE_INFLICTING,
                                vec![ours, n(their_count), n(their_lost)],
                            ),
                            (_, 0, 1) => (id::BATTLE_LOST_TO_ONE, vec![n(our_lost), theirs]),
                            (_, 0, _) => (id::BATTLE_LOST, vec![n(their_count)]),
                            _ => (
                                id::BATTLE_LOST_INFLICTING,
                                vec![n(their_count), n(their_lost)],
                            ),
                        }
                    } else if our_count == 1 {
                        (
                            id::BATTLE_ONE_UNDECIDED,
                            vec![ours, n(their_count), n(their_lost)],
                        )
                    } else if their_count == 1 {
                        (
                            id::BATTLE_UNDECIDED_WITH_ONE,
                            vec![n(our_count), theirs, n(our_lost)],
                        )
                    } else {
                        let counts = [our_count, their_count, our_lost, their_lost];
                        (id::BATTLE_UNDECIDED, counts.map(n).to_vec())
                    };
                    tell(state, id, &[&[enemy], &more[..]].concat());
                    survived = our_lost != our_count;
                } else {
                    let (id, more) = if our_lost == 0 && their_lost == their_count {
                        (id::MELEE_WON, vec![our_count])
                    } else if our_lost == 0 || (their_lost == 0 && our_lost != our_count) {
                        (
                            id::MELEE_UNDECIDED,
                            vec![our_lost, our_count, their_lost, their_count],
                        )
                    } else if their_lost == 0 {
                        (id::MELEE_LOST, vec![our_count, their_count])
                    } else if their_lost == their_count {
                        (id::MELEE_WON_WITH_LOSSES, vec![our_lost, our_count])
                    } else if our_lost == our_count {
                        (
                            id::MELEE_LOST_INFLICTING,
                            vec![our_count, their_count, their_lost],
                        )
                    } else {
                        (id::BATTLE_SEE_RECORDING, Vec::new())
                    };
                    let races = (id != id::BATTLE_SEE_RECORDING).then_some(races);
                    let more: Vec<i16> = races.into_iter().chain(more.into_iter().map(n)).collect();
                    tell(state, id, &more);
                }
            }
            if survived && planet_owner.is_none_or(|owner| owner == me) {
                learn(state, player, id::WRECKAGE_BOOSTED_RESEARCH, rng);
            }
        } else if planet_owner == Some(me) {
            state.messages.push(Message {
                player,
                id: id::BATTLE_SEEN_FROM_PLANET,
                object: place[1],
                params: vec![place[1]],
            });
            learn(state, player, id::FLEET_FOUND_WRECKAGE, rng);
        } else if encounter.spectators & u16::try_from(player).unwrap_or(0) != 0 {
            let mut there = encounter.fleets.iter().map(|&i| &state.fleets[i]);
            let Some(witness) = there.find(|f| f.owner == me) else {
                continue;
            };
            let (number, at) = (witness.word(), witness.position);
            state.messages.push(Message {
                player,
                id: id::BATTLE_SEEN,
                object: crate::message::fleet_object(number),
                params: vec![number as i16, at.x, at.y],
            });
            learn(state, player, id::WRECKAGE_IN_ORBIT_BOOSTED_RESEARCH, rng);
        }
    }

    // The two-player reports and a fallen AR station jump past the
    // no-room notice (30:6b94 and 30:6466). Only a melee reaches it.
    if races == 2 || gone.is_some() {
        return;
    }
    let mut told = 0u16;
    for &index in &encounter.skipped {
        let fleet = &state.fleets[index];
        let player = usize::try_from(fleet.owner).unwrap_or(0);
        if told & (1 << player) == 0 {
            told |= 1 << player;
            state.messages.push(Message {
                player,
                id: id::NO_ROOM_IN_BATTLE,
                object: crate::message::fleet_object(fleet.word()),
                params: place.to_vec(),
            });
        }
    }
}

/// A count as a message parameter word.
fn n_i16(n: i32) -> i16 {
    i16::try_from(n).unwrap_or(i16::MAX)
}

/// `DoBattles` (`10f0:3a26`): every place where fleets of two or more
/// players (or a fleet and a starbase) stand together is asked whether
/// they fight, and the battles are played out in fleet order. The
/// recordings go to [`GameState::battles`] for the players present.
pub fn do_battles(state: &mut GameState, rng: &mut Rng) -> Vec<Outcome> {
    let mut outcomes = Vec::new();
    for fleet in &mut state.fleets {
        fleet.marks.bombed = false;
    }
    // `idBattle = (game.turn & 0xf) * 0x100 + 1`.
    let mut battle_id = (u16::try_from(state.turn).unwrap_or(0) & 0xf) * 0x100 + 1;

    // `LinkFleets`: the fleets at each place in a ring, each one put right
    // behind the first, so that the rest follow it last to first. The board
    // is filled in that order before it is shuffled.
    let mut places: Vec<(Point, Vec<usize>)> = Vec::new();
    for (index, fleet) in state.fleets.iter().enumerate() {
        if fleet.is_empty() {
            continue;
        }
        match places.iter_mut().find(|(p, _)| *p == fleet.position) {
            Some((_, list)) => list.insert(1, index),
            None => places.push((fleet.position, vec![index])),
        }
    }
    // A battle removes fleets, which shifts the indices: work by fleet
    // identity instead.
    let places: Vec<(Point, Vec<(i16, u16)>)> = places
        .into_iter()
        .map(|(p, list)| {
            (
                p,
                list.iter()
                    .map(|&i| (state.fleets[i].owner, state.fleets[i].id))
                    .collect(),
            )
        })
        .collect();

    let mut station_row = 1;
    for (position, keys) in places {
        let fleets: Vec<usize> = keys
            .iter()
            .filter_map(|(owner, id)| {
                state
                    .fleets
                    .iter()
                    .position(|f| f.owner == *owner && f.id == *id && !f.is_empty())
            })
            .collect();
        let planet = state
            .planets
            .iter()
            .position(|p| p.position == Some(position));
        let owners: std::collections::BTreeSet<i16> = fleets
            .iter()
            .map(|&i| state.fleets[i].owner)
            .chain(
                planet
                    .filter(|&i| state.planets[i].starbase)
                    .and_then(|i| state.planets[i].owner),
            )
            .collect();
        if owners.len() < 2 {
            continue;
        }
        let Some(encounter) = participants(state, &fleets, planet, station_row) else {
            continue;
        };
        // CplrBattle sets both marks (30:20b6). DoBattles clears the
        // bombing mark as it reaches each later fleet (30:2503).
        for &fleet in &encounter.skipped {
            let marks = &mut state.fleets[fleet].marks;
            marks.skipped = true;
            marks.bombed = fleet == fleets[0];
        }
        let mut salvage = None;
        let dumped = dump_cargo(state, &encounter, &mut salvage, rng);
        let mut board = build_board(state, &encounter, &dumped, rng);
        if board.tokens.len() < 2 {
            continue;
        }
        let forces = Forces::gather(state, &encounter);
        let (record, hurt) = fight(
            state,
            &encounter,
            &mut board,
            battle_id,
            rng,
            &mut station_row,
        );
        let mut outcome = Outcome {
            record,
            losses: Vec::new(),
            hurt,
            starbase_destroyed: None,
            salvage: Vec::new(),
            tech_seen: [0; 6],
            trader_seen: [0; 13],
            wreckage: Vec::new(),
        };
        for token in &outcome.record.tokens {
            if token.object_class == 1 {
                let mut planets = state.planets.iter_mut();
                if let Some(planet) = planets.find(|p| p.id == token.id as i16) {
                    planet.starbase_attacked = true;
                }
            } else {
                let key = (i16::from(token.player), token.id & 0x1ff);
                let mut fleets = state.fleets.iter_mut();
                if let Some(fleet) = fleets.find(|f| (f.owner, f.id) == key) {
                    fleet.marks.no_heal = true;
                }
            }
        }
        apply(state, &encounter, &board, &mut outcome, &mut salvage, rng);
        send_messages(state, &encounter, &mut outcome, &forces, battle_id, rng);
        state.battles.push(outcome.record.clone());
        outcomes.push(outcome);
        battle_id = battle_id.wrapping_add(1);
    }
    outcomes
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A battle plan that attacks enemies names only the players marked
    /// enemy; one that attacks everyone names all the others.
    #[test]
    fn attack_masks_follow_the_relations() {
        let (config, seed) = crate::newgame::tutorial();
        let mut rng = Rng::randomize(seed);
        let mut state = crate::newgame::generate(&config, &mut rng)
            .expect("generates")
            .state;
        state.players[0].relations = vec![0, 2];
        assert_eq!(attack_mask(&state, 0, attack_who::ENEMIES), 0b10);
        state.players[0].relations = vec![0, 0];
        assert_eq!(attack_mask(&state, 0, attack_who::ENEMIES), 0);
        assert_eq!(
            attack_mask(&state, 0, attack_who::NEUTRALS_AND_ENEMIES),
            0b10
        );
        assert_eq!(attack_mask(&state, 0, attack_who::EVERYONE), !1u16);
        assert_eq!(attack_mask(&state, 0, attack_who::PLAYER_BASE + 1), 0b10);
    }

    /// The tutorial's Armed Probe (a Scout with a Quick Jump 5 and no
    /// thrusters) fights at the index its engine gives it.
    #[test]
    fn battle_speed_comes_from_the_engine() {
        let (config, seed) = crate::newgame::tutorial();
        let mut rng = Rng::randomize(seed);
        let state = crate::newgame::generate(&config, &mut rng)
            .expect("generates")
            .state;
        let race = &state.players[0].race;
        for design in &state.designs[0] {
            if design.hull().is_none() {
                continue;
            }
            let speed = battle_speed(design, race, 0);
            assert!(speed <= 8);
        }
    }
}
