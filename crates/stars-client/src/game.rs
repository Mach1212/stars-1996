//! The game a player has open: what their files say, and the orders they have given since.

use std::collections::BTreeMap;

use stars_core::fleet::Fleet;
use stars_core::history;
use stars_core::replay::replay;
use stars_core::turn::TurnOrders;
use stars_core::{GameState, Planet, Player, ShipDesign};
use stars_formats::{
    battle_records_in_with, order_log, ActionLayout, BattleRecord, DefaultQueue, DesignRecord,
    FileHeader, FileType, FormatError, GameInfo, LogRecord, LogRecordType, OrderLog, PlanetRecord,
    PlayerMessage, Result, StarsFile, Universe,
};

/// The kinds of things, as the highest bits of their numbers tell.
pub mod thing {
    pub const MINEFIELD: u16 = 0;
    pub const PACKET: u16 = 1;
    pub const WORMHOLE: u16 = 2;
    pub const TRADER: u16 = 3;
}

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
    /// How many of the orders in the log came from a file. The original never puts a new order in
    /// the place of one of those.
    resumed: usize,
    /// What the player has written to others this year.
    pub letters: Vec<PlayerMessage>,
    /// What the player has new planets build in all their games. The host is told with the orders
    /// when it has something else.
    pub default_queue: Option<DefaultQueue>,
    /// Whether there are orders that are not in a file yet.
    pub changed: bool,
    pub submitted: bool,
    /// How many years the turn's file told of: more than one when the player sent no orders for some.
    pub years: usize,
    history: StarsFile,
}

impl Game {
    /// # Errors
    /// When a file is damaged or not what it should be.
    pub fn open(files: &TurnFiles) -> Result<Self> {
        let universe = Universe::decode(files.universe)?;
        let info = universe.game()?;
        let turn = StarsFile::decode(files.turn)?;
        let years = history::years(&turn);
        let header = years[years.len() - 1].header.clone();
        let other = |what: &str| FormatError::Malformed(what.to_string());
        if header.file_type != FileType::Turn {
            return Err(other("this is not a player's turn"));
        }
        if header.game_id != info.id {
            return Err(other("this turn is of another game than the universe"));
        }
        // One left over from another game is as good as none.
        let old = files.history.and_then(|old| StarsFile::decode(old).ok());
        let mut old = old.filter(|old| history::belongs(old, &turn));
        let mut before = None;
        for year in years {
            let mut game = Self::of_year(&universe, &year, old.as_ref())?;
            if let Some(before) = before {
                game.follow(before);
            }
            old = Some(game.history.clone());
            before = Some(game);
        }
        let mut game = before.ok_or_else(|| other("this turn is empty"))?;
        game.add_notes();
        if let Some(orders) = files.orders {
            let orders = StarsFile::decode(orders)?;
            let of = &orders.latest_segment().header;
            // Orders of another year, or of a year generated anew, are left alone.
            if of.turn == header.turn && of.generation == header.generation {
                game.resume(&orders);
            }
        }
        Ok(game)
    }

    /// One year of a turn file. `old` is what the player knew before it.
    fn of_year(universe: &Universe, turn: &StarsFile, old: Option<&StarsFile>) -> Result<Self> {
        let header = &turn.header;
        let (mut state, report) = GameState::from_file(turn);
        let now = header.turn;
        let layout = ActionLayout::for_version(header.version_major, header.version_minor);
        let battles = battle_records_in_with(&turn.blocks, layout);
        let planets = state.planets.iter().chain(&state.known_planets);
        let history = history::build(universe, turn, old, None)?;
        let mut game = Self {
            history: StarsFile::decode(&history)?,
            me: usize::from(header.player),
            seen: planets.map(|p| (p.id, now)).collect(),
            designs_seen: BTreeMap::new(),
            masses: report.masses_seen.into_iter().collect(),
            state: GameState::new(0),
            info: universe.game()?,
            universe: universe.clone(),
            battles,
            log: Vec::new(),
            resumed: 0,
            letters: Vec::new(),
            default_queue: None,
            changed: false,
            submitted: false,
            years: 1,
        };
        game.recall(&mut state);
        name_players(
            &mut state,
            usize::try_from(game.info.players).unwrap_or(0),
            &[&game.history, turn],
        );
        state.read_scores(turn);
        state.apply_universe(&game.universe);
        state.known_planets.sort_by_key(|p| p.id);
        game.state = state;
        let found = game.found_planets(turn, old);
        game.state.messages.extend(found);
        Ok(game)
    }

    /// Takes over the messages, letters and recordings of the year before.
    fn follow(&mut self, before: Self) {
        fn prepend<T>(now: &mut Vec<T>, mut before: Vec<T>) {
            before.append(now);
            *now = before;
        }
        self.years += before.years;
        prepend(&mut self.battles, before.battles);
        let (now, old) = (&mut self.state, before.state);
        prepend(&mut now.messages, old.messages);
        prepend(&mut now.player_messages, old.player_messages);
    }

    /// Adds what the player knew before this turn.
    fn recall(&mut self, state: &mut GameState) {
        let history = &self.history;
        let (old, report) = GameState::from_file(history);
        state.read_scores(history);
        for (owner, slot, record) in report.designs_seen {
            self.designs_seen.insert((owner, slot), record);
        }
        // Others' designs once seen inside stay known inside.
        for (owner, designs) in old
            .designs
            .iter()
            .enumerate()
            .filter(|(o, _)| *o != self.me)
        {
            for (slot, design) in designs.iter().enumerate().filter(|(_, d)| d.hull_id >= 0) {
                if state.designs.len() <= owner {
                    state.designs.resize_with(owner + 1, Vec::new);
                }
                let known = &mut state.designs[owner];
                if known.len() <= slot {
                    known.resize_with(slot + 1, ShipDesign::none);
                }
                if known[slot].hull_id < 0 {
                    known[slot] = design.clone();
                }
            }
        }
        if let Some(me) = state.players.get_mut(self.me) {
            me.message_filter = stars_formats::message_filter(history).unwrap_or_default();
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
                    newer.surface_min = planet.surface_min;
                }
            } else if state.planets.iter().all(|p| p.id != planet.id) {
                let last = record.trailing.first_chunk::<2>();
                let last = last.map_or(0, |bytes| u16::from_le_bytes(*bytes));
                self.seen.insert(planet.id, last);
                state.known_planets.push(planet);
            }
        }
    }

    /// Save the player's observations and current filter, without AI memory.
    ///
    /// # Errors
    /// If a record cannot be encoded.
    pub fn history_file(&self) -> Result<Vec<u8>> {
        let segment = self.history.latest_segment();
        let mut body: Vec<_> = self
            .history
            .segment_blocks(segment)
            .iter()
            .filter(|b| !matches!(b.type_id, 0 | 8))
            .cloned()
            .collect();
        for block in &mut body {
            match block.type_id {
                stars_formats::MESSAGE_FILTER_BLOCK => {
                    block.data = self.player().message_filter.history_bytes();
                }
                // A planet has the mark of a route as the orders so far have it.
                14 => {
                    if let Some(mut world) = PlanetRecord::decode(&block.data, 14) {
                        let mut mine = self.own_planets();
                        let planet = mine.find(|p| p.id.unsigned_abs() == world.id);
                        world.routing = planet.is_some_and(|p| p.route_dest.is_some());
                        block.data = world.encode();
                    }
                }
                _ => {}
            }
        }
        StarsFile::build(&segment.header, &body, Vec::new())
    }

    /// Takes up the orders given before the turn was put away.
    fn resume(&mut self, orders: &StarsFile) {
        for record in order_log(orders).records {
            if let Some(letter) = record.as_player_message() {
                self.letters.push(letter);
            } else if self.carry_out(&record) {
                self.log.push(record);
            }
        }
        self.resumed = self.log.len();
        self.changed = false;
        self.submitted = orders.latest_segment().header.flag_done;
    }

    /// Carries out an order as the host will, and keeps it for the host. Says whether it could be.
    pub fn give(&mut self, order: LogRecord) -> bool {
        if !self.carry_out(&order) {
            return false;
        }
        self.keep(order);
        (self.changed, self.submitted) = (true, false);
        true
    }

    fn carry_out(&mut self, order: &LogRecord) -> bool {
        // The turn stays under its password, with what the host has new planets build. Only the host
        // changes those, for the next one.
        use LogRecordType::{ChangePassword, PlayerZpq1};
        if matches!(order.record_type, ChangePassword | PlayerZpq1) {
            return true;
        }
        let mut single = OrderLog::new(0, [0; 11]);
        single.records.push(order.clone());
        let mut left_open = TurnOrders::default();
        let report = replay(&mut self.state, self.me, &single, &mut left_open);
        report.applied() != 0
    }

    /// Adds an order to the log, in place of the one before if it says the same thing anew.
    fn keep(&mut self, order: LogRecord) {
        use LogRecordType::{FleetOrderUpdate, PlanetProdQueue, Relations};
        let Some(last) = self.log.last().filter(|_| self.log.len() > self.resumed) else {
            self.log.push(order);
            return;
        };
        let start = |record: &LogRecord, bytes: usize| record.data.get(..bytes).map(<[u8]>::to_vec);
        let same_kind = last.record_type == order.record_type;
        let anew = same_kind
            && match order.record_type {
                Relations => true,
                // A record of the planet alone clears its queue, and is written after the one before.
                PlanetProdQueue => order.data.len() > 2 && start(last, 2) == start(&order, 2),
                FleetOrderUpdate => start(last, 4) == start(&order, 4),
                _ => false,
            };
        if anew {
            self.log.pop();
        }
        self.log.push(order);
    }

    /// Saves the orders: the `.x` file with them. Each time, the original adds what the player's new
    /// planets build to the orders, as long as the host has something else.
    ///
    /// # Errors
    /// When there are more than a file takes.
    pub fn save_orders(&mut self, submitted: bool) -> Result<Vec<u8>> {
        // The original leaves the computer's players what they build.
        let human = self.player().control == stars_core::ai::Control::Human;
        let wanted = self.default_queue.as_ref().filter(|_| human);
        let wanted = wanted.map(DefaultQueue::encode);
        let has = self.player().default_queue.encode();
        if let Some(queue) = wanted.filter(|queue| *queue != has) {
            let record = LogRecord::raw(LogRecordType::PlayerZpq1, queue);
            self.log.push(record);
        }
        let file = self.orders_file(submitted)?;
        (self.changed, self.submitted) = (false, submitted);
        Ok(file)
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

#[cfg(test)]
mod tests {
    use super::*;
    use stars_formats::{PasswordChange, PlanetRoutingOrder, Relations, ResearchOrder};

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
    fn a_history_of_another_game_is_left_alone() {
        use stars_core::host::{new_game, Resources};
        use stars_core::newgame::{stock_race, NewGame, NewPlayer};
        let made = |id| {
            let new = NewGame {
                id,
                players: vec![NewPlayer::human(stock_race(stars_core::Prt::Joat)); 2],
                ..NewGame::default()
            };
            new_game(&new, &[], id, &Resources::default()).unwrap()
        };
        let (old, new) = (made(1), made(2));
        let history = history::write(&old.universe, &old.turns[0], None, None).unwrap();
        let known = |history: Option<&[u8]>| {
            let game = Game::open(&TurnFiles {
                universe: &new.universe,
                turn: &new.turns[0],
                history,
                orders: None,
            });
            game.unwrap().history_file().unwrap()
        };
        assert_eq!(known(Some(&history)), known(None));
        assert_eq!(known(Some(b"rubbish")), known(None));
    }

    /// The file of a player who sent no orders for a year is read as if the year had been played.
    #[test]
    fn a_file_of_several_years_tells_of_all_of_them() {
        use stars_core::host::{new_game, next_year, Resources};
        use stars_core::newgame::{stock_race, NewGame, NewPlayer};
        let new = NewGame {
            id: 3,
            players: vec![NewPlayer::human(stock_race(stars_core::Prt::Joat)); 2],
            ..NewGame::default()
        };
        let resources = Resources::default();
        let first = new_game(&new, &[], 3, &resources).unwrap();
        let after = next_year(&first, &[], &[], 3, &resources, false).unwrap().0;
        let open = |turn: &[u8], history: Option<&[u8]>| {
            let game = Game::open(&TurnFiles {
                universe: &first.universe,
                turn,
                history,
                orders: None,
            });
            game.unwrap()
        };
        let both = open(&after.turns[0], None);
        let played = open(&first.turns[0], None);
        let last = StarsFile::decode(&after.turns[0]).unwrap().split().pop();
        let last = last.unwrap().encode().unwrap();
        let next = open(&last, Some(&played.history_file().unwrap()));
        assert_eq!((both.years, next.years), (2, 1));
        let told = [&played, &next].map(|game| &game.state.messages[..]);
        assert!(!told[0].is_empty());
        assert_eq!(both.state.messages, told.concat());
        assert_eq!(both.state.planets, next.state.planets);
        // Its orders are of the last year, and of the generation of the first.
        let orders = StarsFile::decode(&both.orders_file(true).unwrap()).unwrap();
        let of = &StarsFile::decode(&first.turns[0]).unwrap().header;
        assert_eq!(
            (orders.header.turn, orders.header.generation),
            (1, of.generation)
        );
    }

    #[test]
    fn history_recalls_the_filter_without_a_player_record_for_me() {
        let Some(folder) = folder() else { return };
        let mut game = open(&folder, None);
        game.state.players[game.me].message_filter.set(380, true);
        let history = game.history_file().unwrap();
        let read = |name| std::fs::read(folder.join(name)).unwrap();
        let again = Game::open(&TurnFiles {
            universe: &read("Game.xy"),
            turn: &read("Game.m1"),
            history: Some(&history),
            orders: None,
        })
        .unwrap();
        assert!(again.player().message_filter.hidden(380));
        assert_eq!(again.seen, game.seen);
        assert_eq!(again.state.timeline, game.state.timeline);
    }

    #[test]
    fn history_knows_of_a_route_as_soon_as_it_is_set() {
        let Some(folder) = folder() else { return };
        let mut game = open(&folder, None);
        let home = game.own_planets().next().unwrap().id;
        for (to, routed) in [(1, true), (0, false)] {
            let route = PlanetRoutingOrder {
                planet_id: home.unsigned_abs(),
                no_research: false,
                fling_target: 0,
                fling_warp: 0,
                route_target: to,
                reserved: 0,
            };
            assert!(game.give(LogRecord::planet_routing(route)));
            let history = StarsFile::decode(&game.history_file().unwrap()).unwrap();
            let worlds = stars_formats::planet_records(&history);
            let world = worlds.iter().find(|w| w.id == home.unsigned_abs());
            assert_eq!(world.unwrap().routing, routed);
        }
    }

    #[test]
    fn a_cleared_queue_is_kept_beside_the_one_before_it() {
        let Some(folder) = folder() else { return };
        let mut game = open(&folder, None);
        let planet = game.own_planets().next().unwrap().id.to_le_bytes();
        let factories = |count: u8| [&planet[..], &[count, 0x1c, 2, 0]].concat();
        let (one, two, none) = (factories(1), factories(2), planet.to_vec());
        for data in [&one, &two, &none] {
            let order = LogRecord::raw(LogRecordType::PlanetProdQueue, data.clone());
            assert!(game.give(order));
        }
        let log: Vec<_> = game.log.iter().map(|record| &record.data).collect();
        assert_eq!(log, [&two, &none]);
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
    fn every_save_says_anew_what_new_planets_build() {
        let Some(folder) = folder() else { return };
        let mut game = open(&folder, None);
        let queue = DefaultQueue {
            no_research: true,
            ..DefaultQueue::default()
        };
        game.default_queue = Some(queue.clone());
        game.save_orders(false).unwrap();
        let orders = game.save_orders(false).unwrap();
        let kinds: Vec<_> = game.log.iter().map(|record| record.record_type).collect();
        assert_eq!(kinds, [LogRecordType::PlayerZpq1; 2]);

        // Only the host takes it up, so that a turn opened anew says it once more.
        let mut again = open(&folder, Some(&orders));
        assert_eq!(again.player().default_queue, game.player().default_queue);
        again.default_queue = Some(queue);
        again.save_orders(false).unwrap();
        assert_eq!(again.log.len(), 3);
    }

    #[test]
    fn a_new_password_waits_for_the_host() {
        let Some(folder) = folder() else { return };
        let mut game = open(&folder, None);
        let now = game.player().password;
        for salt in [5, 6] {
            assert!(game.give(LogRecord::change_password(PasswordChange { salt })));
        }
        assert_eq!(game.player().password, now);
        let again = open(&folder, Some(&game.orders_file(false).unwrap()));
        let kept = again.log.iter().filter_map(LogRecord::as_password_change);
        assert_eq!(kept.map(|change| change.salt).collect::<Vec<_>>(), [5, 6]);
        assert_eq!(again.player().password, now);
    }
}
