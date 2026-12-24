//! Computer orders from a player's files, not the host's omniscient state.

use super::{Control, StarbaseHistoryEntry};
use crate::{rng::Rng, save, GameState, Planet};
use stars_formats::orders::{
    FleetOrderDelete, LogRecord, OrderLog, ResearchOrder, ShipDesignChange, WaypointOrder,
};
use stars_formats::{FormatError, StarsFile, Universe};

/// State shared by all computer players in one orders pass.
pub struct OrderRun {
    rng: Rng,
    design_scratch: u16,
}

impl OrderRun {
    #[must_use]
    pub fn new(seed: u32) -> Self {
        Self {
            rng: Rng::randomize(seed),
            design_scratch: 0,
        }
    }
}

/// The host supplies only the control word. The map supplies positions even
/// for worlds the player has never visited.
pub struct PlayerFiles<'a> {
    pub universe: &'a Universe,
    pub turn: &'a StarsFile,
    pub history: Option<&'a StarsFile>,
    pub starbases: Option<&'a super::starbases::Catalogue>,
    pub control: Control,
}

fn history_entries(bytes: &[u8]) -> Vec<StarbaseHistoryEntry> {
    let [_, _, lo, hi, rest @ ..] = bytes else {
        return Vec::new();
    };
    let count = usize::from(u16::from_le_bytes([*lo, *hi]));
    if count > 64 {
        return Vec::new();
    }
    rest.as_chunks::<20>()
        .0
        .iter()
        .take(count)
        .map(|row| {
            let n = usize::from(u16::from_le_bytes([row[2], row[3]]));
            StarbaseHistoryEntry {
                planet: i16::from_le_bytes([row[0], row[1]]),
                fleets: row[4..]
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .take(if n <= 8 { n } else { 0 })
                    .map(|id| u16::from_le_bytes([id[0], id[1]]) & 511)
                    .collect(),
            }
        })
        .collect()
}

impl PlayerFiles<'_> {
    fn load(&self, player: usize) -> Result<GameState, FormatError> {
        let (mut state, _) = GameState::from_file(self.turn);
        let me = state.players.get_mut(player).ok_or_else(|| {
            FormatError::Malformed(format!("missing player {player} in turn file"))
        })?;
        me.control = self.control;
        let mut worlds: Vec<_> = (0..self.universe.game()?.planets)
            .map(|id| Planet {
                detail: crate::planet::Detail::Minimal,
                ..Planet::unowned(id)
            })
            .collect();
        let mut known = Vec::new();
        if let Some(history) = self.history {
            let (past, _) = GameState::from_file(history);
            for mut planet in past.known_planets.into_iter().chain(past.planets) {
                // Only the current turn file can establish that we still own it.
                if planet.owner.and_then(|id| usize::try_from(id).ok()) == Some(player) {
                    planet.owner = None;
                }
                known.push(planet);
            }
            if let Some(block) = history.blocks.iter().find(|b| b.type_id == 41) {
                match self.control {
                    Control::Computer {
                        personality: Some(super::AiPersonality::Cyber),
                        ..
                    } => {
                        me.cyber_words = block
                            .data
                            .as_chunks::<2>()
                            .0
                            .iter()
                            .skip(1)
                            .map(|word| u16::from_le_bytes(*word))
                            .collect();
                    }
                    Control::Computer {
                        personality: Some(super::AiPersonality::Macinti),
                        ..
                    }
                    | Control::Human => {}
                    Control::Computer { .. } => me.starbase_history = history_entries(&block.data),
                }
            }
        }
        known.append(&mut state.known_planets);
        known.append(&mut state.planets);
        for world in known {
            let Some(slot) = worlds.get_mut(usize::from(world.id.unsigned_abs())) else {
                return Err(FormatError::Malformed(format!(
                    "invalid planet {}",
                    world.id
                )));
            };
            if world.detail != crate::planet::Detail::Minimal {
                me.explored.insert(world.id);
            }
            if world.detail >= slot.detail {
                *slot = world;
            }
        }
        state.planets = worlds;
        state.apply_universe(self.universe);
        Ok(state)
    }

    /// Play one slot. The same generator continues into the next player's turn.
    /// The log currently captures research, designs, waypoints and final queues;
    /// intermediate changes and transfers are not reconstructed by a state diff.
    pub fn orders(&self, run: &mut OrderRun) -> Result<OrderLog, FormatError> {
        let rng = &mut run.rng;
        let number = self.turn.latest_segment().header.player;
        let player = usize::from(number);
        let mut state = self.load(player)?;
        let mut log = OrderLog::new(0, [0; 11]);
        if let Control::Computer {
            personality: Some(kind),
            ..
        } = self.control
        {
            if !state.players[player].dead {
                let before = state.clone();
                let mut profile = super::personality::Profile::of(kind);
                profile.starbases = self.starbases;
                let report = super::play_one(&mut state, player, &profile, rng);
                let me = &state.players[player];
                let research = (report.research != super::turindrone::PLAN_DONE
                    || before.players[player].research.current_field != me.research.current_field
                    || me.research.levels.iter().all(|&l| l >= 24))
                .then(|| {
                    LogRecord::research_settings(ResearchOrder {
                        pct_resources: me.research_pct,
                        current_field: u8::try_from(me.research.current_field).unwrap_or(0),
                        next_field: me.research.next_field.raw(),
                    })
                });
                for (slot, (old, current)) in
                    (0u8..).zip(before.designs[player].iter().zip(&state.designs[player]))
                {
                    if old.hull_id >= 0 && !old.obsolete && current.obsolete {
                        log.records.push(LogRecord::ship_design(&ShipDesignChange {
                            mode: 0,
                            player: number,
                            design_index: slot,
                            header_high: 0,
                            design: None,
                        })?);
                    }
                }
                // 9:5815 changes only five bits of the slot byte. Macinti's
                // starbase call frame overlaps Cyber's factory count at
                // 9:48ed. A ship change can overwrite it in between.
                let inherited = if kind == super::AiPersonality::Macinti
                    && log.records.is_empty()
                    && report.designed.iter().all(|&(slot, _)| slot >= 16)
                {
                    u8::try_from(run.design_scratch >> 13).unwrap_or(0)
                } else {
                    0
                };
                run.design_scratch =
                    if kind == super::AiPersonality::Cyber && report.counted_factories {
                        0x5a64 + u16::from(number) * 0xc0
                    } else {
                        0
                    };
                let mut early = 0;
                for (slot, _) in report.designed {
                    let design = &state.designs[player][usize::from(slot)];
                    if before.designs[player]
                        .get(usize::from(slot))
                        .is_some_and(|d| !d.obsolete && d.hull_id >= 0)
                    {
                        log.records.push(LogRecord::ship_design(&ShipDesignChange {
                            mode: 0,
                            player: number,
                            design_index: slot,
                            header_high: inherited,
                            design: None,
                        })?);
                    }
                    let mut record = save::design_record(design, slot & 15, slot >= 16, 0);
                    // The order precedes the host's inclusion pass (14:343d).
                    record.flags1 &= !1;
                    log.records.push(LogRecord::ship_design(&ShipDesignChange {
                        mode: 1,
                        player: number,
                        design_index: slot,
                        header_high: inherited,
                        design: Some(record),
                    })?);
                    if slot >= 16 && kind != super::AiPersonality::Macinti {
                        early = log.records.len();
                    }
                }
                if let Some(research) = research {
                    log.records.insert(early, research);
                }
                let mut speed_orders = Vec::new();
                for (id, previous) in report.speed_changes {
                    if let Some(fleet) = state
                        .fleets
                        .iter_mut()
                        .find(|f| f.owner == i16::from(number) && f.id == id)
                    {
                        speed_orders.push(waypoint(fleet.word(), 1, &fleet.waypoints[1], false));
                        fleet.waypoints[1].warp = previous;
                    }
                }
                log.records
                    .extend(changes(&before, &state, number, speed_orders));
            }
        }
        // Random parts of the .X and .H headers (14:5478, called from
        // 9:7da0 and 9:80ec). Both advance the simulation stream.
        rng.random(2000);
        rng.random(2000);
        Ok(log)
    }
}

fn changes(
    before: &GameState,
    after: &GameState,
    player: u8,
    speed_orders: Vec<LogRecord>,
) -> Vec<LogRecord> {
    let mut records = Vec::new();
    let owner = i16::from(player);
    for fleet in after.fleets.iter().filter(|f| f.owner == owner) {
        let Some(old) = before
            .fleets
            .iter()
            .find(|f| f.owner == owner && f.id == fleet.id)
        else {
            continue;
        };
        let fleet_id = fleet.word();
        if let Some(planet) = old.orbiting {
            let delta = fleet.cargo.colonists - old.cargo.colonists;
            if delta != 0 && fleet.stacks == old.stacks {
                records.push(LogRecord::cargo(&stars_formats::orders::CargoTransfer {
                    id1: fleet_id,
                    id2: planet,
                    grobj1: crate::fleet::grobj::FLEET,
                    grobj2: crate::fleet::grobj::PLANET,
                    items_mask: 8,
                    quantities: vec![delta],
                    quantity_bytes: Vec::new(),
                }));
            }
        }
        for (waypoint_index, wp) in (0u16..).zip(&fleet.waypoints) {
            let prior = old.waypoints.get(usize::from(waypoint_index));
            if prior == Some(wp) {
                continue;
            }
            records.push(waypoint(fleet_id, waypoint_index, wp, prior.is_none()));
        }
        if fleet.waypoints.len() < old.waypoints.len() {
            records.push(LogRecord::delete_waypoint(FleetOrderDelete {
                fleet_id,
                order_index: u16::try_from(fleet.waypoints.len()).unwrap_or(u16::MAX),
                delete_extra: true,
            }));
        }
    }
    records.extend(speed_orders);
    for (old, planet) in before.planets.iter().zip(&after.planets) {
        if planet.owner == Some(owner) && planet.queue != old.queue {
            let mut queue = save::queue_record(planet);
            queue.planet_id = Some(planet.id.unsigned_abs());
            records.push(LogRecord::production_queue(&queue));
        }
    }
    records
}

fn waypoint(
    fleet_id: u16,
    waypoint_index: u16,
    wp: &crate::fleet::Waypoint,
    insert: bool,
) -> LogRecord {
    LogRecord::waypoint(
        &WaypointOrder {
            fleet_id,
            waypoint_index,
            x: wp.position.x,
            y: wp.position.y,
            target_id: wp
                .target
                .map_or(-1, |id| i16::from_le_bytes(id.to_le_bytes())),
            task: wp.task,
            warp: wp.warp,
            grobj: wp.target_class,
            valid_task: wp.flags & stars_formats::waypoint_flags::VALID_TASK != 0,
            flags_high: (wp.flags >> 5) & 6,
            task_data: wp.task_data.clone(),
        },
        insert,
    )
}
