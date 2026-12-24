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
    host_length: Option<u32>,
    fleet_heaps: FleetHeaps,
    memory_frame: Vec<u8>,
    factory_frame: Option<FactoryFrame>,
    fitting_header: u8,
    cyber_ship_header: u8,
    production_hab_header: u8,
    macinti_priced_alchemy: bool,
    priced_base_weapons: bool,
    design_years: [i16; 16],
    slot_zero_hull: Option<i16>,
    colony_count: u32,
    armada_potency: [u8; 4],
    cyber_yearly: Vec<u16>,
}

/// In 2.60i, two local words in Cyber's factory calculations overlap
/// the next player's design header. 9:5815 preserves their top three bits.
struct FactoryFrame {
    player_pointer: u16,
    reached_capacity_check: bool,
    catalogue_loaded: bool,
}

impl FactoryFrame {
    fn header_bits(&self) -> u8 {
        self.player_pointer.to_le_bytes()[1] >> 5
    }

    // The next Cyber base design reuses a different word. With a resource
    // deficit 21:1ed7 exits with the return address at 9:4c19 still there;
    // costing the factory queue instead leaves a pointer into the stack.
    fn cyber_base_bits(&self) -> u8 {
        if self.reached_capacity_check {
            0b101
        } else {
            0b010
        }
    }
}

impl OrderRun {
    #[must_use]
    pub fn new(seed: u32) -> Self {
        Self::with_host_fleets(seed, 0)
    }

    /// The host is loaded first. Its fleet count affects the Win16 heap
    /// selectors copied into unused order bytes, not player decisions.
    #[must_use]
    pub fn with_host_fleets(seed: u32, fleets: usize) -> Self {
        Self {
            rng: Rng::randomize(seed),
            host_length: None,
            fleet_heaps: FleetHeaps {
                pages: fleets.div_ceil(FLEETS_PER_HEAP).max(1),
                first: 0x548,
            },
            memory_frame: Vec::new(),
            factory_frame: None,
            fitting_header: 0,
            cyber_ship_header: 0,
            production_hab_header: 0,
            macinti_priced_alchemy: false,
            priced_base_weapons: false,
            design_years: [0; 16],
            slot_zero_hull: None,
            colony_count: 0,
            armada_potency: [0; 4],
            cyber_yearly: Vec::new(),
        }
    }

    /// Start from the host layout before opening each player's own files.
    #[must_use]
    pub fn with_host(seed: u32, host: &GameState) -> Self {
        let mut run = Self::with_host_fleets(seed, host.fleets.len());
        // A wandering layer can reuse the host loader's frame only on
        // the first computer turn. Avoid serializing hosts without one.
        if host.turn > 40
            && host.fleets.iter().any(|f| {
                f.stacks.iter().any(|s| s.design == 0 && s.count > 6)
                    && usize::try_from(f.owner)
                        .ok()
                        .and_then(|i| host.players.get(i))
                        .is_some_and(|p| {
                            matches!(
                                p.control,
                                Control::Computer {
                                    personality: Some(super::AiPersonality::Cyber),
                                    ..
                                }
                            )
                        })
            })
        {
            run.host_length = save::host_file(host)
                .ok()
                .and_then(|b| u32::try_from(b.len()).ok());
        }
        // 14:1112 allocates 16 designs of 141 bytes per seat. Seven
        // tables fit in the 17,472-byte design page. A production queue
        // (14:106f) needs a separate page before the fleet pages.
        let design_pages = host.players.len().div_ceil(7);
        let queue_page = usize::from(host.planets.iter().any(|p| !p.queue.is_empty()));
        run.fleet_heaps.first = 0x528 + 8 * u16::try_from(design_pages + queue_page).unwrap_or(0);
        run
    }
}

#[derive(Clone, Copy)]
struct FleetHeaps {
    pages: usize,
    first: u16,
}

// 14:1296 allocates each fleet in a 62 KiB heap, with a 16-byte heap
// header and a two-byte length prefix per 124-byte fleet (12:0232).
const FLEETS_PER_HEAP: usize = (62 * 1024 - 16) / 126;

fn order_heap_offset(turn: &StarsFile, fleet: Option<u16>) -> usize {
    // 14:1060 reserves two extra queue entries; 14:252e reserves
    // one spare waypoint. DI ends just past the selected 18-byte order.
    let mut end = 16;
    for block in turn.segment_blocks(turn.latest_segment()) {
        if block.type_id == 16 && fleet.is_some_and(|id| block.data.starts_with(&id.to_le_bytes()))
        {
            return end + 2;
        }
        end += match block.type_id {
            28 => 2 + 4 + 8 + block.data.len(),
            16 => 2 + 4 + 18,
            19 | 20 => 18,
            _ => 0,
        };
    }
    end
}

fn order_heap_top(
    turn: &StarsFile,
    before: &GameState,
    merges: &[stars_formats::CargoTransfer],
) -> usize {
    let mut end = order_heap_offset(turn, None);
    // 12:0519 releases space immediately only for the top allocation.
    let mut lists = before
        .fleets
        .iter()
        .rev()
        .filter(|f| f.owner == i16::from(turn.latest_segment().header.player))
        .peekable();
    for transfer in merges {
        if let Some(fleet) = lists.next_if(|f| f.word() == transfer.id2) {
            end = end.saturating_sub(24 + 18 * fleet.waypoints.len());
        }
    }
    end
}

/// Reconstruct the Win16 address, never an actual Rust pointer.
pub(super) fn fleet_offset(index: usize) -> u16 {
    u16::try_from(18 + (index % FLEETS_PER_HEAP) * 126).expect("fleet fits a 62 KiB heap")
}

fn fleet_pointer(heaps: FleetHeaps, index: usize) -> Option<(u16, u16)> {
    let page = heaps.pages.checked_sub(1 + index / FLEETS_PER_HEAP)?;
    let selector = heaps.first.checked_add(8 * u16::try_from(page).ok()?)?;
    Some((fleet_offset(index), selector))
}

/// A return leg writes the task but not its ten data bytes. They overlap
/// the previous fleet lookup's saved pointer, caller frame and DI (7:1542).
fn return_data(heaps: FleetHeaps, index: usize, frame: u16, top: usize) -> Option<Vec<u8>> {
    let (fleet, selector) = fleet_pointer(heaps, index)?;
    let words = [
        fleet,
        selector,
        0x118,
        frame,
        u16::try_from(top + 2 + 4 + 18).ok()?,
    ];
    Some(words.into_iter().flat_map(u16::to_le_bytes).collect())
}

// 21:07c6 and 21:35c4 overlap by six bytes. The colony search
// (18:0b25), fleet refresh (7:1590) and pickup search (21:23e7)
// leave different parts of their arguments in that space.
fn cyber_payloads(
    before: &GameState,
    state: &mut GameState,
    sightings: &[i16],
    heaps: FleetHeaps,
    report: &super::turindrone::Report,
) {
    let pointer = |word| {
        before
            .fleets
            .iter()
            .position(|f| f.word() == word)
            .and_then(|i| fleet_pointer(heaps, i))
    };
    for &word in &report.cyber_refuels {
        if let Some((_, selector)) = pointer(word) {
            if let Some(leg) = state
                .fleets
                .iter_mut()
                .find(|f| f.word() == word)
                .and_then(|f| f.waypoints.last_mut())
            {
                // The fuel-stat call leaves ES and DS in the no-task
                // union (10:2953, 10:2982). Even at the base, 18:270d
                // copies these words and logs the changed current order.
                leg.task_data = [selector, 0x118]
                    .into_iter()
                    .flat_map(u16::to_le_bytes)
                    .collect();
            }
        }
    }
    for (armada, events) in [
        (false, &report.cyber_returns),
        (true, &report.cyber_armadas),
    ] {
        for &(word, frame) in events {
            let Some(fleet) = state.fleets.iter_mut().find(|f| f.word() == word) else {
                continue;
            };
            let Some(leg) = fleet.waypoints.get_mut(1) else {
                continue;
            };
            let lookup = frame.lookup.and_then(pointer);
            let source = frame
                .pickup
                .and_then(|id| i16::try_from(id).ok())
                .and_then(|id| sightings.binary_search(&id).ok());
            let planet = source
                .and_then(|i| u16::try_from(18 + 56 * i).ok())
                .unwrap_or(0);
            // Reused planet heap selector (14:0785).
            let segment = if source.is_some() { 0x580 } else { 0 };
            let data = if armada {
                let Some((offset, page)) = lookup.filter(|_| frame.searched) else {
                    continue;
                };
                let distance = 99_999_999u32.to_le_bytes();
                [
                    u16::from_le_bytes([distance[0], distance[1]]),
                    u16::from_le_bytes([distance[2], distance[3]]),
                    offset,
                    page,
                    segment,
                ]
            } else {
                let Some((offset, _)) = pointer(word) else {
                    continue;
                };
                let Some(first) = frame
                    .colony
                    .map(|warp| 0x1102 | (u16::from(warp) << 4))
                    .or_else(|| lookup.map(|p| p.0))
                else {
                    continue;
                };
                let slot = fleet
                    .stacks
                    .iter()
                    .filter(|s| s.count > 0)
                    .map(|s| s.design)
                    .max()
                    .unwrap_or(0);
                [first, u16::from(slot), offset, planet, segment]
            };
            leg.task_data = data.into_iter().flat_map(u16::to_le_bytes).collect();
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
    fn load(&self, player: usize) -> Result<(GameState, Vec<i16>), FormatError> {
        let (mut state, current) = GameState::from_file(self.turn);
        // The short type-6 records have no race, but still carry the
        // control bit tested by 17:2279 and 18:3cd1 in alliance games.
        let mut controls = self
            .history
            .map(stars_formats::player_records)
            .transpose()?
            .unwrap_or_default();
        controls.extend(stars_formats::player_records(self.turn)?);
        for record in controls {
            let owner = usize::from(record.player_number);
            if let Some(other) = state.players.get_mut(owner) {
                other.control = Control::from_flags(record.flags_byte);
            }
        }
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
            // A previous full report still supplies the defending driver
            // at 21:2a6e, unless this turn shows a replacement hull.
            for (owner, designs) in past.designs.into_iter().enumerate() {
                if owner == player {
                    continue;
                }
                for (slot, design) in designs.into_iter().enumerate() {
                    if design.hull_id < 0
                        || current.designs_seen.iter().any(|(o, s, d)| {
                            *o == owner && *s == slot && i16::from(d.hull_id) != design.hull_id
                        })
                    {
                        continue;
                    }
                    if state.designs.len() <= owner {
                        state.designs.resize_with(owner + 1, Vec::new);
                    }
                    let known = &mut state.designs[owner];
                    if known.len() <= slot {
                        known.resize_with(slot + 1, crate::design::ShipDesign::none);
                    }
                    if known[slot].hull_id < 0 {
                        known[slot] = design;
                    }
                }
            }
            for mut planet in past.known_planets.into_iter().chain(past.planets) {
                // Only the current turn file can establish that we still own it.
                if planet.owner.and_then(|id| usize::try_from(id).ok()) == Some(player) {
                    planet.owner = None;
                }
                known.push(planet);
            }
            let bytes = crate::history::memory(history);
            if !bytes.is_empty() {
                match self.control {
                    Control::Computer {
                        personality: Some(super::AiPersonality::Cyber),
                        ..
                    } => {
                        me.cyber_words = bytes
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
                    Control::Computer { .. } => me.starbase_history = history_entries(&bytes),
                }
            }
        }
        // The attack alarm reads hull numbers even in partial designs.
        // Prefer a matching full design retained from history.
        for (owner, slot, design) in current.designs_seen {
            if owner == player || design.starbase || !(16..=19).contains(&design.hull_id) {
                continue;
            }
            if state.designs.len() <= owner {
                state.designs.resize_with(owner + 1, Vec::new);
            }
            let bank = &mut state.designs[owner];
            if bank.len() <= slot {
                bank.resize_with(slot + 1, crate::design::ShipDesign::none);
            }
            if bank[slot].hull_id < 0 {
                bank[slot] = crate::load::design_from_record(&design);
            }
        }
        known.append(&mut state.known_planets);
        known.append(&mut state.planets);
        let mut sightings: Vec<_> = known.iter().map(|p| p.id).collect();
        sightings.sort_unstable();
        sightings.dedup();
        for world in known {
            let Some(slot) = worlds.get_mut(usize::from(world.id.unsigned_abs())) else {
                return Err(FormatError::Malformed(format!(
                    "invalid planet {}",
                    world.id
                )));
            };
            if world.detail != crate::planet::Detail::Minimal {
                me.explored.insert(world.id);
            } else {
                me.minimal_sightings.insert(world.id);
            }
            if !world.starbase {
                if let Some(base) = slot.starbase_design {
                    me.former_base_slots.insert(world.id, base);
                }
            }
            if world.detail >= slot.detail {
                *slot = world;
            } else {
                // A passing fleet can see a new owner without resurveying
                // the environment remembered in the history.
                slot.sighted_turn = world.sighted_turn;
                slot.owner = world.owner;
                slot.starbase = world.starbase;
                slot.starbase_design = world.starbase_design;
            }
        }
        state.planets = worlds;
        state.apply_universe(self.universe);
        for design in state.designs.iter_mut().flatten() {
            design.resolve_picture();
        }
        Ok((state, sightings))
    }

    /// Play one slot. The same generator continues into the next player's turn.
    /// Fleet passes, cargo transfers and queue submissions retain the order
    /// of changes that a comparison of the initial and final states would lose.
    pub fn orders(&self, run: &mut OrderRun) -> Result<OrderLog, FormatError> {
        self.play(run).map(|(log, _)| log)
    }

    /// Give orders and retain the private memory written after them.
    ///
    /// # Errors
    /// The player's files and the resulting orders must be valid.
    pub fn play(
        &self,
        run: &mut OrderRun,
    ) -> Result<(OrderLog, crate::history::Memory), FormatError> {
        let rng = &mut run.rng;
        let number = self.turn.latest_segment().header.player;
        let player = usize::from(number);
        let (mut state, sightings) = self.load(player)?;
        let mut log = OrderLog::new(0, [0; 11]);
        let mut vacated = Vec::new();
        let mut planet_work = Vec::new();
        if let Control::Computer {
            personality: Some(kind),
            ..
        } = self.control
        {
            if !state.players[player].dead {
                // A missing ship design resets the free bit, not the year
                // in the shared slot. Macinti reads it even when free (20:1fcd).
                for (slot, year) in state.designs[player].iter_mut().zip(run.design_years) {
                    if slot.hull_id < 0 {
                        slot.designed = year;
                    }
                }
                let mut before = state.clone();
                let mut profile = super::personality::Profile::of(kind);
                // 18:2923 sets the budget for this pass even when 18:2a59
                // keeps the field and no research order reaches the host.
                state.players[player].research_pct = profile.research_pct(state.turn);
                profile.from_files = true;
                profile.starbases = self.starbases;
                profile.colony_holes = &before.wormholes;
                // Cyber reads 0x5340 left by the preceding personalities
                // (21:33d0), even though it loads its own galaxy.
                state.ai_armada_potency = run.armada_potency;
                let mut report = if kind == super::AiPersonality::Cyber {
                    super::cyber::turn_with_yearly(
                        &mut state,
                        player,
                        rng,
                        &profile,
                        &mut run.cyber_yearly,
                        sightings.last().copied(),
                        run.slot_zero_hull,
                    )
                } else if kind == super::AiPersonality::TurinDrone {
                    super::turindrone::turn_with_colony_count(
                        &mut state,
                        player,
                        rng,
                        &profile,
                        run.colony_count,
                    )
                } else {
                    super::play_one(&mut state, player, &profile, rng)
                };
                // 14:01c5 replaces cExist when a design is read. A
                // missing record leaves the previous player's count.
                if state.designs[player].get(1).is_some_and(|d| d.hull_id >= 0) {
                    run.colony_count = state.ships_of(player, 1);
                }
                run.armada_potency = state.ai_armada_potency;
                cyber_payloads(&before, &mut state, &sightings, run.fleet_heaps, &report);
                for &word in &report.recalled_here {
                    // 20:1707 calls 7:153e before returning to base.
                    // 7:1590 saves the fleet pointer, 7:15fb DS, and
                    // 7:1543/42 the list offset (20:11f2) and end of
                    // the old-slot array (20:0169). 20:1a0a changes
                    // only the task; the scrap retains all five words.
                    let pointer = before
                        .fleets
                        .iter()
                        .position(|f| f.word() == word)
                        .and_then(|i| fleet_pointer(run.fleet_heaps, i));
                    if let (Some((offset, page)), Ok(list)) = (
                        pointer,
                        u16::try_from(order_heap_offset(self.turn, Some(word))),
                    ) {
                        if let Some(order) = state
                            .fleets
                            .iter_mut()
                            .find(|f| f.word() == word)
                            .and_then(|f| f.waypoints.first_mut())
                            .filter(|w| w.task == stars_formats::task::SCRAP)
                        {
                            order.task_data = [offset, page, 0x118, list, 0xa450]
                                .into_iter()
                                .flat_map(u16::to_le_bytes)
                                .collect();
                        }
                    }
                }
                // 14:1a07 compares the file extension. 34:0520 saves
                // DS, SI:DI (file length), BP and the return offset over
                // the ten bytes left alone at 21:0b44. Writing a previous
                // player's history clears them (14:493d).
                if let Some(length) = run.host_length.take() {
                    if kind == super::AiPersonality::Cyber {
                        for &(id, _) in &report.scouted {
                            if let Some(leg) = state
                                .fleets
                                .iter_mut()
                                .find(|f| f.id == id && f.owner == i16::from(number))
                                .and_then(|f| f.waypoints.get_mut(1))
                                .filter(|w| w.task == stars_formats::task::LAY_MINES)
                            {
                                leg.task_data = 0x118u16
                                    .to_le_bytes()
                                    .into_iter()
                                    .chain(length.to_le_bytes())
                                    .chain(0xa5b2u16.to_le_bytes())
                                    .chain(0x1a0cu16.to_le_bytes())
                                    .collect();
                            }
                        }
                    }
                }
                // 7:0210 searches only recorded planets. Its upper bound
                // survives in the order built at 18:5fca.
                for &(word, id, scratch) in &report.buddy_frames {
                    let mut low = 0;
                    let mut high = sightings.len();
                    while low < high {
                        let mid = (low + high - 1) / 2;
                        match sightings[mid].unsigned_abs().cmp(&id) {
                            std::cmp::Ordering::Less => low = mid + 1,
                            std::cmp::Ordering::Greater => high = mid,
                            std::cmp::Ordering::Equal => break,
                        }
                    }
                    if let Some(leg) = state
                        .fleets
                        .iter_mut()
                        .find(|f| f.word() == word)
                        .and_then(|f| f.waypoints.last_mut())
                    {
                        // 7:0210 starts the lower bound at -1. Its high
                        // bits survive in the buddy order at 18:5faa.
                        if low == 0 && sightings.len() < state.planets.len() {
                            leg.flags |= 0xe0;
                        }
                        leg.task_data = [
                            scratch,
                            u16::try_from(high).unwrap_or(u16::MAX),
                            0xa370,
                            0x33b9,
                            0xa8,
                        ]
                        .into_iter()
                        .flat_map(u16::to_le_bytes)
                        .collect();
                    }
                }
                let top = order_heap_top(self.turn, &before, &report.ship_transfers);
                for (word, leg) in &mut report.return_legs {
                    if let Some(bytes) = before
                        .fleets
                        .iter()
                        .position(|f| f.word() == *word)
                        .and_then(|i| return_data(run.fleet_heaps, i, 0xa354, top))
                    {
                        leg.task_data = bytes;
                    }
                }
                if kind == super::AiPersonality::TurinDrone {
                    // 17:313e copies the drop order into the second waypoint
                    // when the planet is still ahead. Growing this selection
                    // (18:2688) moves it past the queued production lists.
                    let mut extra = 0;
                    let mut capacity = 2;
                    for &(id, _) in &report.dropping {
                        let Some(index) = before
                            .fleets
                            .iter()
                            .position(|f| f.id == id && f.owner == i16::from(number))
                        else {
                            continue;
                        };
                        let position = usize::from(before.fleets[index].waypoints.len() > 1);
                        if let Some(data) =
                            return_data(run.fleet_heaps, index, 0xa42e, top + extra + 18 * position)
                        {
                            for pass in report.fleet_passes.iter_mut().chain([&mut state.fleets]) {
                                if let Some(leg) = pass
                                    .iter_mut()
                                    .find(|f| f.id == id && f.owner == i16::from(number))
                                    .and_then(|f| f.waypoints.get_mut(1))
                                {
                                    leg.task_data.clone_from(&data);
                                }
                            }
                        }
                        if capacity == 2 && position == 1 {
                            let production: usize = report
                                .production
                                .iter()
                                .map(|(_, items)| 2 * (6 + 4 * items.len()))
                                .sum();
                            let selected = before
                                .planets
                                .iter()
                                .rev()
                                .find(|p| p.owner == Some(i16::from(number)) && !p.queue.is_empty())
                                .map_or(0, |p| 14 + 4 * p.queue.len());
                            extra = 6 + capacity * 18 + production + selected;
                            capacity += 1;
                        }
                    }
                }
                vacated = report.vacated;
                planet_work = report.planet_work;
                for (year, slot) in run.design_years.iter_mut().zip(&state.designs[player]) {
                    *year = slot.designed;
                }
                // 14:113c marks the slot free without clearing its hull.
                if let Some(slot) = state.designs[player].first().filter(|d| d.hull_id >= 0) {
                    run.slot_zero_hull = Some(slot.hull_id);
                }
                let me = &state.players[player];
                let previous = &before.players[player].research;
                let research = |field: &crate::research::Research, pct_resources| {
                    LogRecord::research_settings(ResearchOrder {
                        pct_resources,
                        current_field: u8::try_from(field.current_field).unwrap_or(0),
                        next_field: field.next_field.raw(),
                    })
                };
                // 18:2958 logs zero spending with the old fields *before*
                // the plan (18:2a16) or lowest field (18:2a94) is chosen.
                let stop = me
                    .research
                    .levels
                    .iter()
                    .all(|&l| l >= 24)
                    .then(|| research(previous, 0));
                let select = (report.research != super::turindrone::PLAN_DONE
                    || previous.current_field != me.research.current_field)
                    .then(|| research(&me.research, me.research_pct));
                const STACK_POINTER_HIGH: u8 = 0b101;
                let previous_fitting = run.fitting_header;
                let previous_hab = std::mem::take(&mut run.production_hab_header);
                let priced_alchemy = run.macinti_priced_alchemy;
                // At Macinti's stack depth the final planet's alchemy cost
                // saves BP over Cyber's scout deletion (26:21e4 via 21:20f9).
                // A resource deficit returns at 21:1ed7 before that call.
                run.macinti_priced_alchemy =
                    kind == super::AiPersonality::Macinti && report.counted_factories;
                let priced_base_weapons = std::mem::take(&mut run.priced_base_weapons);
                if kind == super::AiPersonality::Macinti {
                    // Macinti's speed pass reaches the same deep word
                    // via the non-fleet distance calculation (11:5a2a).
                    if state
                        .fleets
                        .iter()
                        .filter(|f| f.owner == i16::from(number))
                        .filter_map(|f| f.waypoints.get(1))
                        .any(|w| w.warp > 1 && w.target_class != crate::fleet::grobj::FLEET)
                    {
                        run.cyber_ship_header = 0;
                    }
                    // Same-hull upgrade pricing calls 10:7c5a for occupied
                    // weapon slots. The saved BP at 28:21f1 overlaps the
                    // following Cyber ship header (21:2d85).
                    use crate::components::slot::{BEAM, BOMB, TORPEDO};
                    let designs = &state.designs[player];
                    run.priced_base_weapons = state
                        .planets
                        .iter()
                        .filter(|p| p.owner == Some(i16::from(number)) && p.starbase)
                        .any(|p| {
                            let Some(old) = p
                                .starbase_design
                                .and_then(|s| designs.get(16 + usize::from(s)))
                            else {
                                return false;
                            };
                            p.queue
                                .iter()
                                .filter(|q| q.ship && q.item >= 16)
                                .filter_map(|q| designs.get(usize::from(q.item)))
                                .any(|new| {
                                    old.hull_id == new.hull_id
                                        && old.slots.iter().zip(&new.slots).any(|(a, b)| {
                                            a.count > 0
                                                && b.count > 0
                                                && (matches!(a.category, BEAM | BOMB | TORPEDO)
                                                    || matches!(b.category, BEAM | BOMB | TORPEDO))
                                        })
                                })
                        });
                }
                if let Some(last) = report
                    .planet_order
                    .last()
                    .and_then(|id| state.planets.iter().find(|p| p.id == *id))
                {
                    // 18:3576 costs production on the final planet. The
                    // habitable branch at 9:488c pushes 10,000 over the
                    // header used by Robotoid's direct Privateer fitting.
                    // Rototill enters this pass at 19:2125. The other
                    // personalities place the divisor at a different depth.
                    if kind == super::AiPersonality::Rototill
                        && crate::hab::pct_planet_desirability(last, &me.race) >= 0
                    {
                        run.production_hab_header = (10_000u16 >> 13) as u8;
                    }
                }
                let merged = !report.ship_transfers.is_empty();
                if merged || kind == super::AiPersonality::Cyber {
                    // 7:1676 uses this word during a merge. Cyber's
                    // final production costing reaches it at 34:0df4.
                    run.fitting_header = 0;
                }
                // Direct deletions at 17:39c6, 3a21 and 3a94 reuse the
                // name buffer at 14:0143. A nested replacement (17:3aed)
                // goes through an extra frame instead.
                let turin_direct = if kind == super::AiPersonality::TurinDrone && !merged {
                    stars_formats::design_records(self.turn)?
                        .iter()
                        .rev()
                        .find(|design| design.starbase)
                        .and_then(|design| design.name.as_bytes().get(1))
                        .map_or(0, |byte| byte >> 5)
                } else {
                    0
                };
                // Base fitting precedes both scout retirements. 10:7a96
                // saves DI over Robotoid's header (17:1b52), and 10:7a97
                // saves SI over Cyber's (21:2cce). Both point into the stack.
                let fitted_bases = report.designed.iter().any(|&(slot, _)| slot >= 16);
                let mut scout_after_colony = false;
                let mut before_fitting = Vec::new();
                for (slot, (old, current)) in
                    (0u8..).zip(before.designs[player].iter().zip(&state.designs[player]))
                {
                    if old.hull_id >= 0
                        && !old.obsolete
                        && current.obsolete
                        && !report.retired_before_fitting.contains(&slot)
                        && !report.retired_after_merges.contains(&slot)
                        && !report.failed_refits.iter().any(|&(_, s)| s == slot)
                    {
                        // 19:1407 fits the colony freighter before 19:1449
                        // retires the scout, even if no new scout fits.
                        if kind == super::AiPersonality::Automitron
                            && slot == 0
                            && report.designed.iter().any(|&(s, _)| s == 1)
                        {
                            scout_after_colony = true;
                            continue;
                        }
                        // Cyber fits ships at 21:006e, then merges, then
                        // retires old groups in the checks from 21:01a6.
                        let sink = if kind == super::AiPersonality::Cyber {
                            &mut before_fitting
                        } else {
                            &mut log.records
                        };
                        sink.push(LogRecord::ship_design(&ShipDesignChange {
                            mode: 0,
                            player: number,
                            design_index: slot,
                            // Robotoid's direct retirement at 17:05c6
                            // overlaps the BP saved by 7:1d74.
                            header_high: if kind == super::AiPersonality::Macinti
                                && slot == 2
                                && state.turn < 20
                                && run.factory_frame.is_some()
                            {
                                // The direct retirement at 20:1fb3 reuses the
                                // pointer saved by 28:21f1 during Cyber's
                                // final production costing (21:20c8), or
                                // by 28:21ee via 9:4f1d before a deficit.
                                STACK_POINTER_HIGH
                            } else if kind == super::AiPersonality::Cyber
                                && slot == 0
                                && (fitted_bases || previous_hab != 0 || priced_alchemy)
                            {
                                // Rototill's final capacity calculation also
                                // saves BP at 34:1c38, read at 21:2cce.
                                STACK_POINTER_HIGH
                            } else if kind == super::AiPersonality::Cyber
                                && slot == 0
                                && run
                                    .factory_frame
                                    .as_ref()
                                    .is_some_and(|f| !f.reached_capacity_check)
                            {
                                // With the last queue over budget, 21:1ed7
                                // returns before overwriting 18:3665.
                                0b001
                            } else if merged && kind == super::AiPersonality::Robotoid {
                                STACK_POINTER_HIGH
                            } else {
                                0
                            },
                            design: None,
                        })?);
                    }
                }
                let previous = run.factory_frame.take();
                // 9:48ed is reached only if the queue leaves resources.
                let inherited = if kind == super::AiPersonality::Cyber {
                    previous.as_ref().map_or(0, FactoryFrame::cyber_base_bits)
                } else if kind == super::AiPersonality::Maid {
                    // 14:31b1 leaves -1 at the base header depth (a246).
                    0b111
                } else if kind == super::AiPersonality::Rototill {
                    // 14:0368 saves the design loader's BP over Rototill's
                    // base-order header at 19:15c1. Full foreign designs
                    // load with player -1 and leave SS instead (14:01e1).
                    if stars_formats::player_records(self.turn)?
                        .iter()
                        .rev()
                        .find(|p| p.starbase_design_count > 0)
                        .is_some_and(|p| p.player_number != number)
                        && stars_formats::design_records(self.turn)?
                            .iter()
                            .rev()
                            .find(|d| d.starbase)
                            .is_some_and(|d| d.full_design)
                    {
                        0
                    } else {
                        STACK_POINTER_HIGH
                    }
                } else if kind == super::AiPersonality::Macinti && !report.ship_transfers.is_empty()
                {
                    // 7:1e74 skips the table move for a trailing donor.
                    // Otherwise the move saves BP over the base header;
                    // a subsequent ship fitting replaces it with DS
                    // (18:06bd) before the base designs are logged.
                    let last = report.ship_transfers.last().expect("nonempty transfers");
                    let shifted = before
                        .fleets
                        .iter()
                        .rev()
                        .take_while(|f| f.word() != last.id2)
                        .any(|f| !report.ship_transfers.iter().any(|t| t.id2 == f.word()));
                    if shifted && report.designed.iter().all(|&(slot, _)| slot >= 16) {
                        STACK_POINTER_HIGH
                    } else {
                        0
                    }
                } else {
                    previous
                        .as_ref()
                        .filter(|f| {
                            f.reached_capacity_check
                                && kind == super::AiPersonality::Macinti
                                && log.records.is_empty()
                                && report.designed.iter().all(|&(slot, _)| slot >= 16)
                        })
                        .map_or(0, FactoryFrame::header_bits)
                };
                if kind == super::AiPersonality::Cyber && !report.planet_order.is_empty() {
                    run.factory_frame = Some(FactoryFrame {
                        player_pointer: 0x5a64 + u16::from(number) * 0xc0,
                        reached_capacity_check: report.counted_factories,
                        catalogue_loaded: self.starbases.is_some(),
                    });
                }
                let mut early = 0;
                let mut station_header = if kind == super::AiPersonality::Cyber {
                    if priced_base_weapons {
                        STACK_POINTER_HIGH
                    } else {
                        run.cyber_ship_header
                    }
                } else if kind == super::AiPersonality::Robotoid && !merged {
                    previous_hab
                } else {
                    inherited
                };
                let mut retirement = if matches!(
                    kind,
                    super::AiPersonality::TurinDrone
                        | super::AiPersonality::Automitron
                        | super::AiPersonality::Robotoid
                ) && merged
                {
                    // The merge leaves BP here (32:5308 or 10:795f).
                    // Robotoid's status scan uses it at 18:5dd4 even
                    // when the retired slot is fitted again this turn.
                    STACK_POINTER_HIGH
                } else if kind == super::AiPersonality::TurinDrone {
                    // 10:7a97 saves SI at the direct retirement depth.
                    if fitted_bases {
                        STACK_POINTER_HIGH
                    } else {
                        turin_direct
                    }
                } else {
                    inherited
                };
                // 9:4c10 leaves the player pointer only on the early
                // exit. The capacity path overwrites it at 7:0512.
                // Without the catalogue, omitted fitting draws change
                // the shuffle. Keep the pointer fallback rather than infer
                // an overwrite from a different last planet.
                let mut creation = previous
                    .as_ref()
                    .filter(|f| !f.catalogue_loaded || !f.reached_capacity_check)
                    .map_or(0, FactoryFrame::header_bits);
                let mut scan_header =
                    if merged || (kind == super::AiPersonality::Macinti && previous.is_some()) {
                        STACK_POINTER_HIGH
                    } else {
                        0
                    };
                let mut fitted = [false; 32];
                // 17:3a21 retires the scout before trying the Frigate.
                // A failed fit still writes that deletion at this depth,
                // after any bases, research, status checks and splits.
                let mut failed = report.failed_refits.into_iter().peekable();
                for i in 0..=report.designed.len() {
                    while let Some((_, slot)) = failed.next_if(|&(at, _)| at == i) {
                        log.records.push(LogRecord::ship_design(&ShipDesignChange {
                            mode: 0,
                            player: number,
                            design_index: slot,
                            header_high: retirement,
                            design: None,
                        })?);
                    }
                    let Some(&(slot, _)) = report.designed.get(i) else {
                        break;
                    };
                    // After station fitting, 17:2551 splits old ships.
                    // The damage balance at 18:5cff pushes zero at
                    // 10:6e51 across the header read by 9:5815.
                    if slot < 16
                        && kind == super::AiPersonality::TurinDrone
                        && !report.split.is_empty()
                    {
                        station_header = 0;
                    }
                    let design = report
                        .replaced
                        .iter()
                        .find(|(at, _)| *at == i)
                        .map_or_else(|| &state.designs[player][usize::from(slot)], |(_, d)| d);
                    let repeated = std::mem::replace(&mut fitted[usize::from(slot)], true);
                    if repeated
                        || (!report.retired_before_fitting.contains(&slot)
                            && before.designs[player]
                                .get(usize::from(slot))
                                .is_some_and(|d| !d.obsolete && d.hull_id >= 0))
                    {
                        log.records.push(LogRecord::ship_design(&ShipDesignChange {
                            mode: 0,
                            player: number,
                            design_index: slot,
                            // Replacing an occupied TurinDrone slot uses
                            // the same frame for deletion (18:0725) and
                            // creation (18:0745), unlike direct retirement.
                            header_high: if repeated
                                || (kind == super::AiPersonality::TurinDrone
                                    && slot < 16
                                    && !super::turindrone::direct_retirement(
                                        slot,
                                        before.designs[player][usize::from(slot)].hull_id,
                                    )) {
                                station_header
                            } else if slot == 0
                                && kind == super::AiPersonality::Robotoid
                                && report.designed[..i].iter().any(|&(s, _)| s < 16)
                            {
                                retirement
                            } else if slot == 0
                                && fitted_bases
                                && matches!(
                                    kind,
                                    super::AiPersonality::Robotoid | super::AiPersonality::Cyber
                                )
                            {
                                STACK_POINTER_HIGH
                            } else if slot < 16 {
                                retirement
                            } else {
                                inherited
                            },
                            design: None,
                        })?);
                    }
                    let mut record = save::design_record(design, slot & 15, slot >= 16, 0);
                    // 7:2dca applies Regenerating Shields only at full detail.
                    // The new design still has detail zero at 18:06ab.
                    record.armor = design.armor(false).and_then(|dp| u16::try_from(dp).ok());
                    // The order precedes the host's inclusion pass (14:343d).
                    record.flags1 &= !1;
                    // The creation call has one extra frame (18:01d0).
                    // Automitron reuses 9:4c10, not the deletion's word.
                    let header_high = if (matches!(
                        kind,
                        super::AiPersonality::TurinDrone | super::AiPersonality::Cyber
                    ) && slot < 16)
                        || (kind == super::AiPersonality::Robotoid
                            && slot < 16
                            && design.hull_id != 11)
                    {
                        station_header
                    } else if kind == super::AiPersonality::Robotoid
                        && (11..=13).contains(&slot)
                        && design.hull_id == 11
                        && !merged
                    {
                        previous_hab
                    } else if kind == super::AiPersonality::Automitron && slot < 16 {
                        // 14:357d saves the design buffer pointer at the
                        // depth reused by Macinti's ship creation.
                        run.fitting_header = STACK_POINTER_HIGH;
                        creation
                    } else if kind == super::AiPersonality::Macinti && slot < 16 && !merged {
                        previous_fitting
                    } else {
                        inherited
                    };
                    let change = LogRecord::ship_design(&ShipDesignChange {
                        mode: 1,
                        player: number,
                        design_index: slot,
                        header_high,
                        design: Some(record),
                    })?;
                    // 34:05fa copies the final fort's packed name into
                    // the word read by the status scan at 18:5dd4.
                    if !merged && design.hull_id == 32 {
                        if let Some(byte) = change.data.get(43) {
                            scan_header = byte >> 5;
                        }
                    } else if !merged && kind == super::AiPersonality::Cyber && slot < 16 {
                        // Cyber fits before scanning. The copy at 18:0647
                        // clears the same word at a18e.
                        scan_header = 0;
                    }
                    if kind == super::AiPersonality::TurinDrone && slot < 16 {
                        // 14:351b leaves its far return offset here.
                        // Shallower passes do not overwrite this word.
                        run.fitting_header = 0x3520u16.to_le_bytes()[1] >> 5;
                    } else if matches!(
                        kind,
                        super::AiPersonality::TurinDrone
                            | super::AiPersonality::Robotoid
                            | super::AiPersonality::Cyber
                    ) && design.hull_id == 34
                        && (!merged || kind == super::AiPersonality::Cyber)
                    {
                        // 14:351b packs a station name at a17e for TurinDrone
                        // and a176 for Robotoid. The ship headers read a181
                        // and a17b respectively. Fort names start 28 bytes lower.
                        // Cyber packs at a0e6 and reads a0e9 before merging.
                        // For the others a merge overwrites it at 7:1676.
                        let offset = if kind == super::AiPersonality::Robotoid {
                            5
                        } else {
                            3
                        };
                        if let Some(byte) =
                            stars_formats::strings::encode_packed(&design.name).get(offset)
                        {
                            station_header = byte >> 5;
                        }
                    } else if kind == super::AiPersonality::Automitron && slot == 14 {
                        // 19:13a2 packs the Destroyer name at a0e4. Its
                        // sixth byte reaches Cyber's deeper frame at a0e9.
                        if let Some(byte) =
                            stars_formats::strings::encode_packed(&design.name).get(5)
                        {
                            run.cyber_ship_header = byte >> 5;
                        }
                    } else if kind == super::AiPersonality::Macinti && slot >= 16 {
                        run.fitting_header = 0;
                    }
                    if slot < 16
                        && matches!(
                            kind,
                            super::AiPersonality::TurinDrone
                                | super::AiPersonality::Automitron
                                | super::AiPersonality::Robotoid
                                | super::AiPersonality::Macinti
                        )
                    {
                        // The design copy at 18:0647 overlaps the next
                        // retirement word with bytes 8 and 9 of the name.
                        // A shorter name only overwrites the hull class
                        // through its terminating NUL.
                        let buffer = if design.name.len() < 9 {
                            design.hull().map_or("", |h| h.name)
                        } else {
                            &design.name
                        };
                        retirement = report
                            .name_retries
                            .iter()
                            .find(|&&(at, _)| at == i)
                            .map(|&(_, byte)| byte)
                            .or_else(|| buffer.as_bytes().get(9).copied())
                            .unwrap_or(0)
                            >> 5;
                    }
                    if slot >= 16 && kind == super::AiPersonality::Automitron {
                        // Base fitting saves SI (10:7a97), a stack pointer,
                        // over the deletion word used at 19:13ee. The deeper
                        // creation frame overlaps byte 69 of the design
                        // encoded by 14:342a, after the two-byte log prefix.
                        retirement = STACK_POINTER_HIGH;
                        if let Some(byte) = change.data.get(2 + 69) {
                            creation = byte >> 5;
                        }
                    }
                    log.records.push(change);
                    if scout_after_colony && slot == 1 {
                        log.records.push(LogRecord::ship_design(&ShipDesignChange {
                            mode: 0,
                            player: number,
                            design_index: 0,
                            header_high: retirement,
                            design: None,
                        })?);
                    }
                    if slot >= 16 && kind != super::AiPersonality::Macinti {
                        early = log.records.len();
                    }
                }
                // 18:5dd4 retires the old design before 17:2561 fits ships.
                let scanned = report
                    .retired_before_fitting
                    .into_iter()
                    .map(|slot| {
                        LogRecord::ship_design(&ShipDesignChange {
                            mode: 0,
                            player: number,
                            design_index: slot,
                            header_high: scan_header,
                            design: None,
                        })
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                let after_scan = early + scanned.len() + report.ship_transfers.len();
                log.records.splice(early..early, scanned);
                log.records.splice(early..early, before_fitting);
                // Cyber draws its ships before the merges; the other
                // personalities merge immediately after research.
                let merge_at = if kind == super::AiPersonality::Cyber {
                    log.records.len()
                } else {
                    early
                };
                log.records.splice(
                    merge_at..merge_at,
                    report.ship_transfers.iter().map(LogRecord::ships),
                );
                // Replay deletes an emptied donor and retargets its
                // pursuers (7:1dce). That is not a new waypoint command.
                for transfer in &report.ship_transfers {
                    if let Some(i) = before.fleets.iter().position(|f| f.word() == transfer.id2) {
                        before.delete_fleet(i);
                    }
                }
                for slot in report.retired_after_merges {
                    // Cyber's warship-group loop calls 18:0630 directly
                    // (21:0289), not via the deeper status-scan frame.
                    log.records.push(LogRecord::ship_design(&ShipDesignChange {
                        mode: 0,
                        player: number,
                        design_index: slot,
                        header_high: if (6..=13).contains(&slot) {
                            0
                        } else {
                            scan_header
                        },
                        design: None,
                    })?);
                }
                // 18:5ca3 copies the source route. Log the signed stack
                // transfer before comparing later orders on the new fleet.
                let mut splits = Vec::new();
                for ((source, _), split) in report.split.into_iter().zip(report.split_fleets) {
                    let fleet_id = (u16::from(number) << 9) | source;
                    splits.push(LogRecord::split_fleet(stars_formats::FleetSplit {
                        fleet_id,
                    }));
                    let mut counts = [0; 16];
                    for stack in &split.stacks {
                        counts[usize::from(stack.design)] -= stack.count;
                    }
                    let mut transfer = stars_formats::CargoTransfer {
                        id1: fleet_id,
                        id2: split.word(),
                        grobj1: crate::fleet::grobj::FLEET,
                        grobj2: crate::fleet::grobj::FLEET,
                        items_mask: 0,
                        quantities: Vec::new(),
                        quantity_bytes: Vec::new(),
                    };
                    for (slot, n) in counts.into_iter().enumerate().filter(|(_, n)| *n != 0) {
                        transfer.items_mask |= 1 << slot;
                        transfer.quantities.push(n);
                    }
                    splits.push(LogRecord::ships(&transfer));
                    before.add_fleet(split);
                }
                // 17:2551 splits after status checks and before 17:255e
                // fits ships. Cyber has already fitted before its checks.
                if kind == super::AiPersonality::Cyber {
                    log.records.extend(splits);
                } else {
                    log.records.splice(after_scan..after_scan, splits);
                }
                log.records
                    .splice(early..early, stop.into_iter().chain(select));
                let mut production = Vec::new();
                // 17:2e17 logs each routing change during the ascending
                // planet walk, interleaved with the ship queues.
                let routing_changes: Vec<_> = before
                    .planets
                    .iter()
                    .zip(&state.planets)
                    .filter(|(a, b)| a.no_research != b.no_research)
                    .map(|(_, b)| b)
                    .collect();
                let mut routes = routing_changes.into_iter().peekable();
                for (id, items) in report.production {
                    while let Some(p) = routes.next_if(|p| p.id < id) {
                        production.push(routing(p));
                    }
                    if let Some(planet) = before.planets.iter_mut().find(|p| p.id == id) {
                        planet.queue = items;
                        production.push(queue(planet));
                        // Macinti submits the packet at 20:0a7a and
                        // immediately saves its route at 20:0aa6.
                        if kind == super::AiPersonality::Macinti {
                            if let Some(&(_, dest)) = report.flung.iter().find(|(p, _)| *p == id) {
                                planet.fling_dest = Some(dest);
                                planet.fling_warp = 7;
                                production.push(routing(planet));
                            }
                        }
                    }
                }
                production.extend(routes.map(routing));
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
                let mut fleet_orders = Vec::new();
                let mut previous = &before.fleets;
                let mut cleared = report.cleaned.as_slice();
                for pass in report.fleet_passes.iter().chain([&state.fleets]) {
                    fleet_orders.extend(changes(
                        previous,
                        pass,
                        number,
                        &report.transfers,
                        &report.return_legs,
                        cleared,
                    ));
                    previous = pass;
                    cleared = &[];
                }
                if kind == super::AiPersonality::Cyber {
                    write_fleet_orders(&mut log, fleet_orders);
                    log.records.extend(production);
                } else {
                    log.records.extend(production);
                    write_fleet_orders(&mut log, fleet_orders);
                }
                write_fleet_orders(&mut log, speed_orders);
                for (id, items) in report.new_bases {
                    if let Some(planet) = before.planets.iter_mut().find(|p| p.id == id) {
                        planet.queue = items;
                        write_queue(&mut log, queue(planet));
                    }
                }
                let mut final_queues = Vec::new();
                for (id, previous) in report.before_fill {
                    if let Some(planet) = state.planets.iter_mut().find(|p| p.id == id) {
                        final_queues.push(queue(planet));
                        planet.queue = previous;
                    }
                }
                let mut packets = Vec::new();
                for old in report.before_packets {
                    if let Some(planet) = state.planets.iter_mut().find(|p| p.id == old.id) {
                        if old.fling_dest != planet.fling_dest
                            || old.fling_warp != planet.fling_warp
                        {
                            packets.push(routing(planet));
                        }
                        if old.queue != planet.queue {
                            packets.push(queue(planet));
                        }
                        *planet = old;
                    }
                }
                let mut blocked = Vec::new();
                for (id, previous) in report.blocked {
                    if let Some(planet) = state.planets.iter_mut().find(|p| p.id == id) {
                        blocked.push(queue(planet));
                        planet.queue = previous;
                    }
                }
                // 18:41de rushes defences after the regular station pass.
                // Only adjacent edits to the same queue coalesce.
                let mut rushed = Vec::new();
                for (id, previous) in report.before_defence {
                    if let Some(planet) = state.planets.iter_mut().find(|p| p.id == id) {
                        rushed.push(queue(planet));
                        planet.queue = previous;
                    }
                }
                for id in report.planet_order {
                    let Some(i) = state.planets.iter().position(|p| p.id == id) else {
                        continue;
                    };
                    let old = &before.planets[i];
                    let planet = &state.planets[i];
                    if old.fling_dest != planet.fling_dest || old.fling_warp != planet.fling_warp {
                        log.records.push(routing(planet));
                    }
                    if planet.queue != old.queue {
                        write_queue(&mut log, queue(planet));
                    }
                }
                for record in rushed
                    .into_iter()
                    .chain(blocked)
                    .chain(packets)
                    .chain(final_queues)
                {
                    write_queue(&mut log, record);
                }
            }
        }
        // Random parts of the .X and .H headers (14:5478, called from
        // 9:7da0 and 9:80ec). Both advance the simulation stream.
        rng.random(2000);
        // 14:547d adds GetTickCount. Use the reference clock (noon).
        const NOON_MS: u32 = 12 * 60 * 60 * 1000;
        let salt =
            rng.random(2000).unsigned_abs() + u16::try_from(NOON_MS & 0x7ff).unwrap_or_default();
        let info = self.universe.game()?;
        let base = self.history_offset(
            &mut run.memory_frame,
            info.players.unsigned_abs() as usize,
            info.planets.unsigned_abs() as usize,
            run.fleet_heaps,
            &planet_work,
        );
        let bytes = self.remember(
            &state.players[player],
            number,
            &vacated,
            &mut run.memory_frame,
            base,
        );
        let fleets = u16::try_from(
            state
                .fleets
                .iter()
                .filter(|f| f.owner == i16::from(number) && !f.is_empty())
                .count(),
        )
        .unwrap_or_default();
        Ok((
            log,
            crate::history::Memory {
                bytes,
                salt,
                fleets,
            },
        ))
    }

    /// Offsets within the player's reusable miscellaneous heap. The score
    /// arrays and fleet-pointer table can occupy the next player's unused
    /// history rows (14:1284, 14:1476, 14:14bb). Blocks have a two-byte
    /// size word; freeing one sets its low bit without erasing the payload.
    fn history_offset(
        &self,
        heap: &mut Vec<u8>,
        seats: usize,
        planets: usize,
        fleet_heaps: FleetHeaps,
        planet_work: &[[u8; 16]],
    ) -> usize {
        fn block(heap: &mut Vec<u8>, end: &mut usize, size: usize) -> usize {
            let start = *end + 2;
            *end = start + size.next_multiple_of(2);
            heap.resize(heap.len().max(*end), 0);
            heap[start - 2..start]
                .copy_from_slice(&(u16::try_from(size).unwrap_or(u16::MAX) | 1).to_le_bytes());
            start
        }
        let mut end = 0;
        let mut seen = [false; 32];
        let mut memory = None;
        if let Some(old) = self.history {
            for b in old.segment_blocks(old.latest_segment()) {
                if b.type_id == 45 {
                    if let Some(row) = stars_formats::ScoreRecord::decode(&b.data) {
                        let seen = &mut seen[usize::from(row.player_id)];
                        if !*seen {
                            block(heap, &mut end, 101 * 24);
                            *seen = true;
                        }
                    }
                } else if b.type_id == 41 && memory.is_none() {
                    memory = Some(block(heap, &mut end, 8096));
                }
            }
        }
        let blocks = self.turn.segment_blocks(self.turn.latest_segment());
        let fleets = blocks
            .iter()
            .filter(|b| matches!(b.type_id, 16 | 17))
            .count();
        let pointers = block(heap, &mut end, 4 * fleets.max(1));
        for i in 0..fleets {
            if let Some((off, seg)) = fleet_pointer(fleet_heaps, i) {
                let dest = pointers + 4 * i;
                heap[dest..dest + 2].copy_from_slice(&off.to_le_bytes());
                heap[dest + 2..dest + 4].copy_from_slice(&seg.to_le_bytes());
            }
        }
        let scores = block(heap, &mut end, 24 * seats);
        heap[scores..end].fill(0);
        for b in blocks.iter().filter(|b| b.type_id == 45) {
            if let Some(row) = stars_formats::ScoreRecord::decode(&b.data) {
                let p = usize::from(row.player_id);
                if p < seats {
                    let at = scores + 24 * p;
                    heap[at..at + 24].copy_from_slice(&b.data[..24]);
                    if !seen[p] {
                        block(heap, &mut end, 101 * 24);
                        seen[p] = true;
                    }
                }
            }
        }
        let marks = block(heap, &mut end, 16 * planets);
        heap[marks..end].fill(0);
        for (out, row) in heap[marks..end]
            .as_chunks_mut::<16>()
            .0
            .iter_mut()
            .zip(planet_work)
        {
            *out = *row;
        }
        block(heap, &mut end, 4 * planets);
        memory.unwrap_or_else(|| block(heap, &mut end, 8192))
    }

    fn remember(
        &self,
        me: &crate::Player,
        number: u8,
        vacated: &[(usize, usize, u16)],
        frame: &mut Vec<u8>,
        base: usize,
    ) -> Vec<u8> {
        let mut bytes = self.history.map(crate::history::memory).unwrap_or_default();
        // 17:0084 reuses the buffer. Only the loaded prefix is overwritten;
        // unused slots in a newly added base can retain older fleet words.
        frame.resize(
            frame.len().max(
                base + bytes
                    .len()
                    .max(4 + 64 * 20)
                    .max(2 + me.cyber_words.len() * 2),
            ),
            0,
        );
        let frame = &mut frame[base..];
        frame[..bytes.len()].copy_from_slice(&bytes);
        match self.control {
            Control::Human
            | Control::Computer {
                personality: Some(super::AiPersonality::Macinti),
                ..
            } => return Vec::new(),
            Control::Computer {
                personality: Some(super::AiPersonality::Cyber),
                ..
            } => {
                bytes = vec![0; 2];
                bytes.extend(me.cyber_words.iter().flat_map(|w| w.to_le_bytes()));
            }
            Control::Computer { .. } => {
                if self.turn.latest_segment().header.turn < 20 {
                    return bytes;
                }
                let count = me.starbase_history.len().min(64);
                let len = 4 + 20 * count;
                // 18:2ff7 moves all five dwords of each retained base
                // row, including unused hauler slots, over the lost bases.
                if let Some(old) = bytes.get(4..) {
                    let (mut retained, mut next) = (0, me.starbase_history.iter().peekable());
                    for row in old.as_chunks::<20>().0 {
                        let planet = i16::from_le_bytes([row[0], row[1]]);
                        if next.next_if(|base| base.planet == planet).is_some() {
                            let at = 4 + 20 * retained;
                            frame[at..at + 20].copy_from_slice(row);
                            retained += 1;
                        }
                    }
                }
                bytes = frame[..len].to_vec();
                for &(row, slot, id) in vacated {
                    let offset = 8 + 20 * row + 2 * slot;
                    bytes[offset..offset + 2]
                        .copy_from_slice(&(id | (u16::from(number) << 9)).to_le_bytes());
                }
                bytes[2..4].copy_from_slice(&u16::try_from(count).unwrap_or(0).to_le_bytes());
                for (entry, row) in me
                    .starbase_history
                    .iter()
                    .zip(bytes[4..].as_chunks_mut::<20>().0)
                {
                    row[..2].copy_from_slice(&entry.planet.to_le_bytes());
                    row[2..4].copy_from_slice(
                        &u16::try_from(entry.fleets.len().min(8))
                            .unwrap_or(0)
                            .to_le_bytes(),
                    );
                    for (id, dest) in entry.fleets.iter().zip(row[4..].as_chunks_mut::<2>().0) {
                        dest.copy_from_slice(&(id | (u16::from(number) << 9)).to_le_bytes());
                    }
                }
            }
        }
        let size = u16::try_from(bytes.len()).unwrap_or_default();
        bytes[..2].copy_from_slice(&size.to_le_bytes());
        frame[..bytes.len()].copy_from_slice(&bytes);
        bytes
    }
}

fn routing(planet: &Planet) -> LogRecord {
    let target = |id: Option<i16>| id.map_or(0, |id| id.unsigned_abs() + 1);
    LogRecord::planet_routing(stars_formats::PlanetRoutingOrder {
        planet_id: planet.id.unsigned_abs(),
        no_research: planet.no_research,
        fling_target: target(planet.fling_dest),
        fling_warp: planet.fling_warp,
        route_target: target(planet.route_dest),
        reserved: 0,
    })
}

fn write_fleet_orders(log: &mut OrderLog, records: Vec<LogRecord>) {
    for record in records {
        // 9:5ca1 rewinds an adjacent update, never the insert it follows.
        if record.record_type == stars_formats::LogRecordType::FleetOrderUpdate
            && log.records.last().is_some_and(|last| {
                last.record_type == record.record_type && last.data[..4] == record.data[..4]
            })
        {
            log.records.pop();
        }
        log.records.push(record);
    }
}

fn write_queue(log: &mut OrderLog, record: LogRecord) {
    // 9:5f42 rewinds only an immediately preceding queue for the same planet.
    if log.records.last().is_some_and(|last| {
        last.record_type == record.record_type && last.data.get(..2) == record.data.get(..2)
    }) {
        log.records.pop();
    }
    log.records.push(record);
}

fn queue(planet: &Planet) -> LogRecord {
    let mut record = save::queue_record(planet);
    record.planet_id = Some(planet.id.unsigned_abs());
    LogRecord::production_queue(&record)
}

fn changes(
    before: &[crate::fleet::Fleet],
    after: &[crate::fleet::Fleet],
    player: u8,
    transfers: &[stars_formats::CargoTransfer],
    return_legs: &[(u16, crate::fleet::Waypoint)],
    cleared: &[u16],
) -> Vec<LogRecord> {
    let mut records = Vec::new();
    let owner = i16::from(player);
    for fleet in after.iter().filter(|f| f.owner == owner) {
        let Some(old) = before.iter().find(|f| f.owner == owner && f.id == fleet.id) else {
            continue;
        };
        let fleet_id = fleet.word();
        if old.battle_plan != fleet.battle_plan {
            records.push(LogRecord::fleet_plan(stars_formats::orders::FleetPlan {
                fleet_id,
                plan: fleet.battle_plan,
            }));
        }
        let mut colonists = false;
        for transfer in transfers {
            let end = if transfer.grobj1 == crate::fleet::grobj::FLEET {
                transfer.id1
            } else {
                transfer.id2
            };
            if fleet_id != end {
                continue;
            }
            if transfer.items_mask == 8 {
                colonists = true;
            } else if old.cargo.minerals == fleet.cargo.minerals || old.stacks != fleet.stacks {
                continue;
            }
            records.push(LogRecord::cargo(transfer));
        }
        if let Some(planet) = old.orbiting {
            let delta = fleet.cargo.colonists - old.cargo.colonists;
            if !colonists && delta != 0 && fleet.stacks == old.stacks {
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
        // 18:26ea saves the shortened route before 18:2725 writes
        // the replacement order at the fleet's current position.
        // 17:0e06 submits the cleared route even if this fleet gets
        // a replacement destination before the end of the same pass.
        let retained = if cleared.contains(&fleet.id) {
            1
        } else {
            fleet.waypoints.len()
        };
        if retained < old.waypoints.len() {
            records.push(LogRecord::delete_waypoint(FleetOrderDelete {
                fleet_id,
                order_index: u16::try_from(retained).unwrap_or(u16::MAX),
                delete_extra: old.waypoints.len() == retained + 2,
            }));
        }
        for (waypoint_index, wp) in (0u16..).zip(&fleet.waypoints) {
            let mut prior = old
                .waypoints
                .iter()
                .take(retained)
                .nth(usize::from(waypoint_index));
            if waypoint_index == 1 {
                if let Some((_, leg)) = return_legs.iter().find(|(id, _)| *id == fleet_id) {
                    records.push(waypoint(fleet_id, 1, leg, prior.is_none()));
                    prior = Some(leg);
                }
            }
            if prior == Some(wp) {
                continue;
            }
            records.push(waypoint(fleet_id, waypoint_index, wp, prior.is_none()));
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
    let mut task_data = wp.transport.as_ref().map_or_else(
        || wp.task_data.clone(),
        stars_formats::TransportTask::encode,
    );
    while task_data.last() == Some(&0) {
        task_data.pop();
    }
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
            flags_high: wp.flags >> 5,
            task_data,
        },
        insert,
    )
}
