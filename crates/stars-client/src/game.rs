//! The game a player has open: what their files say, and the orders they have given since.

use std::collections::BTreeMap;

use stars_core::fleet::Fleet;
use stars_core::replay::replay;
use stars_core::turn::TurnOrders;
use stars_core::{GameState, Planet, Player, ShipDesign};
use stars_formats::{
    battle_records_in_with, order_log, ActionLayout, BattleRecord, CargoTransfer, DesignRecord,
    FileHeader, FileType, FormatError, GameInfo, LogRecord, LogRecordType, OrderLog, PlayerMessage,
    Result, StarsFile, Universe,
};

/// The files of a player's turn.
#[derive(Debug, Clone, Copy, Default)]
pub struct TurnFiles<'a> {
    /// The `.xy`.
    pub universe: &'a [u8],
    /// The `.m` of the player.
    pub turn: &'a [u8],
    /// The `.h`, with what they knew before.
    pub history: Option<&'a [u8]>,
    /// The `.x` with the orders already given this year.
    pub orders: Option<&'a [u8]>,
}

pub struct Game {
    /// What the player knows of the game, their orders carried out.
    pub state: GameState,
    /// Which player this is.
    pub me: usize,
    pub info: GameInfo,
    pub universe: Universe,
    pub battles: Vec<BattleRecord>,
    /// Designs of others, as far as they were seen: whose, and in which slot.
    pub designs_seen: BTreeMap<(usize, usize), DesignRecord>,
    /// How heavy the fleets of others look, by [`Fleet::word`].
    pub masses: BTreeMap<u16, u32>,
    /// The turn each planet was last seen in.
    pub seen: BTreeMap<i16, u16>,
    pub log: Vec<LogRecord>,
    /// What the player has written to others this year.
    pub letters: Vec<PlayerMessage>,
    /// Whether there are orders that are not in a file yet.
    pub changed: bool,
    pub submitted: bool,
}

impl Game {
    /// # Errors
    /// When a file is damaged or not what it should be.
    pub fn open(files: &TurnFiles) -> Result<Self> {
        let universe = Universe::decode(files.universe)?;
        let info = universe.game()?;
        let turn = StarsFile::decode(files.turn)?;
        let header = turn.latest_segment().header.clone();
        let other = |what: &str| FormatError::Malformed(what.to_string());
        if header.file_type != FileType::Turn {
            return Err(other("this is not a player's turn"));
        }
        if header.game_id != info.id {
            return Err(other("this turn is of another game than the universe"));
        }
        let (mut state, report) = GameState::from_file(&turn);
        let now = header.turn;
        let layout = ActionLayout::for_version(header.version_major, header.version_minor);
        let battles = battle_records_in_with(turn.segment_blocks(turn.latest_segment()), layout);
        let planets = state.planets.iter().chain(&state.known_planets);
        let mut game = Self {
            me: usize::from(header.player),
            seen: planets.map(|p| (p.id, now)).collect(),
            designs_seen: BTreeMap::new(),
            masses: report.masses_seen.into_iter().collect(),
            state: GameState::new(0),
            info,
            universe,
            battles,
            log: Vec::new(),
            letters: Vec::new(),
            changed: false,
            submitted: false,
        };
        let history = files.history.map(StarsFile::decode).transpose()?;
        let mut seen = Vec::new();
        if let Some(history) = &history {
            seen = game.recall(&mut state, history);
        }
        let told: Vec<_> = history.iter().chain([&turn]).collect();
        name_players(
            &mut state,
            usize::try_from(game.info.players).unwrap_or(0),
            &told,
        );
        state.read_scores(&turn);
        state.apply_universe(&game.universe);
        state.known_planets.sort_by_key(|p| p.id);
        game.state = state;
        for (owner, slot, record) in seen.into_iter().chain(report.designs_seen) {
            game.see_design(owner, slot, record);
        }
        if let Some(orders) = files.orders {
            let orders = StarsFile::decode(orders)?;
            let of = &orders.latest_segment().header;
            // Orders of another year, or of a year generated anew, are left alone.
            if of.turn == now && of.generation == header.generation {
                game.resume(&orders);
            }
        }
        Ok(game)
    }

    /// Adds what the player knew before this turn, and gives back the designs of others it only
    /// saw from afar.
    fn recall(
        &mut self,
        state: &mut GameState,
        history: &StarsFile,
    ) -> Vec<(usize, usize, DesignRecord)> {
        let (old, report) = GameState::from_file(history);
        state.read_scores(history);
        for (owner, designs) in old
            .designs
            .iter()
            .enumerate()
            .filter(|(o, _)| *o != self.me)
        {
            for (slot, design) in designs.iter().enumerate().filter(|(_, d)| d.hull_id >= 0) {
                let known = state.designs.get(owner).and_then(|d| d.get(slot));
                if known.is_some_and(|d| d.hull_id >= 0) {
                    continue;
                }
                if state.designs.len() <= owner {
                    state.designs.resize_with(owner + 1, Vec::new);
                }
                if state.designs[owner].len() <= slot {
                    state.designs[owner].resize_with(slot + 1, ShipDesign::none);
                }
                state.designs[owner][slot] = design.clone();
            }
        }
        if let Some(player) = old.players.get(self.me) {
            if let Some(me) = state.players.get_mut(self.me) {
                me.message_filter = player.message_filter;
            }
        }
        let blocks = history.segment_blocks(history.latest_segment());
        for record in stars_formats::planet_records_in(blocks) {
            let Some(mut planet) = stars_core::load::partial_planet_from_record(&record) else {
                continue;
            };
            let mine = i16::try_from(self.me).ok();
            if planet.owner == mine {
                planet.owner = None;
            }
            let newer = state.known_planets.iter_mut().find(|p| p.id == planet.id);
            if let Some(newer) = newer {
                // What is only seen from afar this year keeps what was found out before.
                if newer.detail < planet.detail {
                    newer.detail = planet.detail;
                    newer.env = planet.env;
                    newer.env_orig = planet.env_orig;
                    newer.min_conc = planet.min_conc;
                }
            } else if state.planets.iter().all(|p| p.id != planet.id) {
                let last = record.trailing.first_chunk::<2>();
                let last = last.map_or(0, |bytes| u16::from_le_bytes(*bytes));
                self.seen.insert(planet.id, last);
                state.known_planets.push(planet);
            }
        }
        report.designs_seen
    }

    /// Keeps what a record says of another's design: a full design known already stays unless the
    /// record shows the slot holds another design now.
    fn see_design(&mut self, owner: usize, slot: usize, record: DesignRecord) {
        let full = self
            .state
            .designs
            .get_mut(owner)
            .and_then(|d| d.get_mut(slot))
            .filter(|d| d.hull_id >= 0);
        if let Some(full) = full {
            let same = full.hull_id == i16::from(record.hull_id) && full.picture == record.pic;
            if same && !record.full_design {
                return;
            }
            *full = ShipDesign::none();
        }
        self.designs_seen.insert((owner, slot), record);
    }

    /// Takes up the orders given before the turn was put away.
    fn resume(&mut self, orders: &StarsFile) {
        for record in order_log(orders).records {
            if let Some(letter) = record.as_player_message() {
                self.letters.push(letter);
            } else {
                self.give(record);
            }
        }
        self.changed = false;
        self.submitted = orders.latest_segment().header.flag_done;
    }

    /// Carries out an order as the host will, and keeps it for the host. Says whether it could be.
    pub fn give(&mut self, order: LogRecord) -> bool {
        let mut single = OrderLog::new(0, [0; 11]);
        single.records.push(order.clone());
        let mut left_open = TurnOrders::default();
        let report = replay(&mut self.state, self.me, &single, &mut left_open);
        if report.applied() == 0 {
            return false;
        }
        self.keep(order);
        (self.changed, self.submitted) = (true, false);
        true
    }

    /// Adds an order to the log, in place of the one before if it says the same thing anew.
    fn keep(&mut self, order: LogRecord) {
        use LogRecordType::{FleetOrderUpdate, PlanetProdQueue, Relations};
        let Some(last) = self.log.last() else {
            self.log.push(order);
            return;
        };
        let start = |record: &LogRecord, bytes: usize| record.data.get(..bytes).map(<[u8]>::to_vec);
        let same_kind = last.record_type == order.record_type;
        let anew = same_kind
            && match order.record_type {
                Relations => true,
                PlanetProdQueue => start(last, 2) == start(&order, 2),
                FleetOrderUpdate => start(last, 4) == start(&order, 4),
                _ => false,
            };
        if anew {
            self.log.pop();
        } else if let Some(sum) = both_transfers(last, &order) {
            self.log.pop();
            self.log.extend(sum);
            return;
        }
        self.log.push(order);
    }

    /// The `.x` file with the orders so far.
    ///
    /// # Errors
    /// When there are more than a file takes.
    pub fn orders_file(&self, submitted: bool) -> Result<Vec<u8>> {
        let mut log = OrderLog::new(0, [0; 11]);
        log.records.clone_from(&self.log);
        let letters = self.letters.iter().map(LogRecord::player_message);
        log.records.extend(letters);
        let player = u8::try_from(self.me).unwrap_or(0);
        let turn = self.state.turn.unsigned_abs();
        let header = FileHeader {
            flag_done: submitted,
            generation: self.state.generation,
            ..FileHeader::new(self.info.id, FileType::Orders, player, turn, 0)
        };
        log.to_file(&header)
    }

    #[must_use]
    pub fn player(&self) -> &Player {
        &self.state.players[self.me]
    }

    /// The player's own number, as an owner has it.
    #[must_use]
    pub fn owner(&self) -> i16 {
        i16::try_from(self.me).unwrap_or(0)
    }

    #[must_use]
    pub fn year(&self) -> i32 {
        self.state.year()
    }

    /// The player's ship designs, and starbases from
    /// [`stars_core::startup::FIRST_STARBASE_SLOT`].
    #[must_use]
    pub fn designs(&self) -> &[ShipDesign] {
        self.state.designs.get(self.me).map_or(&[], Vec::as_slice)
    }

    /// Every planet the player knows anything of.
    pub fn planets(&self) -> impl Iterator<Item = &Planet> {
        self.state.planets.iter().chain(&self.state.known_planets)
    }

    #[must_use]
    pub fn planet(&self, id: i16) -> Option<&Planet> {
        self.planets().find(|p| p.id == id)
    }

    /// The player's own planets, in the order of their numbers.
    pub fn own_planets(&self) -> impl Iterator<Item = &Planet> {
        let me = Some(self.owner());
        self.state.planets.iter().filter(move |p| p.owner == me)
    }

    /// A fleet by [`Fleet::word`].
    #[must_use]
    pub fn fleet(&self, word: u16) -> Option<&Fleet> {
        self.state.fleets.iter().find(|f| f.word() == word)
    }

    /// The player's own fleets, in the order of their numbers.
    pub fn own_fleets(&self) -> impl Iterator<Item = &Fleet> {
        let me = self.owner();
        self.state.fleets.iter().filter(move |f| f.owner == me)
    }

    #[must_use]
    pub fn is_mine(&self, planet: &Planet) -> bool {
        planet.owner == Some(self.owner())
    }
}

/// Gives the players the names the files tell, the latest last, and none to one nobody told of.
fn name_players(state: &mut GameState, count: usize, files: &[&StarsFile]) {
    let blank = || Player::new(stars_core::Race::humanoid());
    state
        .players
        .resize_with(count.max(state.players.len()), blank);
    for player in &mut state.players {
        player.name.clear();
        player.plural_name.clear();
    }
    for file in files {
        let blocks = file.segment_blocks(file.latest_segment());
        for record in stars_formats::player_records_in(blocks).unwrap_or_default() {
            if let Some(player) = state.players.get_mut(usize::from(record.player_number)) {
                player.name = record.singular_name;
                player.plural_name = record.plural_name;
                player.logo = record.logo;
            }
        }
    }
}

/// Two transfers between the same two, one after the other, as one, or as none when they cancel out.
fn both_transfers(first: &LogRecord, second: &LogRecord) -> Option<Option<LogRecord>> {
    use LogRecordType::{CargoXfer16, CargoXfer32, CargoXfer8};
    let cargo = |r: &LogRecord| match r.record_type {
        CargoXfer8 | CargoXfer16 | CargoXfer32 => r.as_cargo_transfer(),
        _ => None,
    };
    let (first, second) = (cargo(first)?, cargo(second)?);
    let ends = |t: &CargoTransfer| (t.id1, t.id2, t.grobj1, t.grobj2);
    if ends(&first) != ends(&second) {
        return None;
    }
    let mut sums = [0i32; 5];
    for transfer in [&first, &second] {
        let kinds = (0..sums.len()).filter(|kind| transfer.items_mask & (1 << kind) != 0);
        for (kind, quantity) in kinds.zip(&transfer.quantities) {
            sums[kind] += quantity;
        }
    }
    let moved = (0..sums.len()).filter(|kind| sums[*kind] != 0);
    let items_mask = moved.clone().fold(0, |mask, kind| mask | 1 << kind);
    if items_mask == 0 {
        return Some(None);
    }
    let sum = CargoTransfer {
        items_mask,
        quantities: moved.map(|kind| sums[kind]).collect(),
        quantity_bytes: Vec::new(),
        ..first
    };
    Some(Some(LogRecord::cargo(&sum)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use stars_formats::{Relations, ResearchOrder};

    fn folder() -> Option<std::path::PathBuf> {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/incoming/turn1");
        let folder = std::path::PathBuf::from(folder);
        folder.exists().then_some(folder)
    }

    fn open(folder: &std::path::Path, orders: Option<&[u8]>) -> Game {
        let read = |name: &str| std::fs::read(folder.join(name)).unwrap();
        let files = TurnFiles {
            universe: &read("Game.xy"),
            turn: &read("Game.m1"),
            history: Some(&read("Game.h1")),
            orders,
        };
        Game::open(&files).unwrap()
    }

    #[test]
    fn orders_are_carried_out_and_found_again() {
        let Some(folder) = folder() else { return };
        let mut game = open(&folder, None);
        let research = |percent| {
            LogRecord::research_settings(ResearchOrder {
                pct_resources: percent,
                current_field: 2,
                next_field: 3,
            })
        };
        assert!(game.give(research(40)));
        let toward = vec![0; game.state.players.len()];
        for regard in [1, 2] {
            let mut toward = toward.clone();
            toward[1] = regard;
            assert!(game.give(LogRecord::relations(&Relations { toward })));
        }
        assert_eq!(game.log.len(), 2, "the second opinion replaces the first");
        assert!(game.changed);

        let orders = game.orders_file(true).unwrap();
        let again = open(&folder, Some(&orders));
        assert_eq!(again.player().research_pct, 40);
        assert_eq!(again.player().relations[1], 2);
        assert_eq!(again.log, game.log);
        assert!(again.submitted && !again.changed);
    }

    #[test]
    fn transfers_between_the_same_two_add_up() {
        let transfer = |quantities: &[i32], items_mask| {
            LogRecord::cargo(&CargoTransfer {
                id1: 3,
                id2: 7,
                grobj1: 2,
                grobj2: 1,
                items_mask,
                quantities: quantities.to_vec(),
                quantity_bytes: Vec::new(),
            })
        };
        let sum = both_transfers(&transfer(&[100, 5], 0b11), &transfer(&[60, -5], 0b11));
        assert_eq!(sum, Some(Some(transfer(&[160], 0b1))));
        let sum = both_transfers(&transfer(&[9], 0b1), &transfer(&[-9], 0b1));
        assert_eq!(sum, Some(None));
    }
}
