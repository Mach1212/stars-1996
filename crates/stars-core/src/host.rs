//! Hosting a game: making its files, and the files of the next year out of them and the players' orders.
//!
//! Everything goes in and comes out as the bytes of whole files, and what players send is checked:
//! nothing in it can be trusted.

use stars_formats::{
    order_log, FileType, FormatError, OrderLog, PlayerRecord, StarsFile, Universe,
};

use crate::advantage::advantage_points;
use crate::ai::Control;
use crate::load::race_from_record;
use crate::newgame::{self, NewGame, NewPlayer};
use crate::rng::Rng;
use crate::save::{host_file, player_file};
use crate::{ai, generate_turn_with_orders, replay, GameState};

/// The parts of the original used by the host. A default instance is for
/// simulations without an installed resource pack.
#[derive(Debug, Default)]
pub struct Resources {
    starbases: Option<ai::starbases::Catalogue>,
    random_names: Vec<String>,
    computer_names: Vec<String>,
}

impl Resources {
    /// # Errors
    /// Rebuild older packs that lack the host's name and fitting tables.
    pub fn from_pack(pack: &stars_formats::resources::pack::Pack) -> Result<Self> {
        let mut random_names = pack.race_names()?;
        let computer_names = random_names.split_off(newgame::RANDOM_RACE_NAMES);
        Ok(Self {
            starbases: Some(ai::starbases::Catalogue::from_pack(pack)?),
            random_names,
            computer_names,
        })
    }
}

/// The files of a game in one year.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameFiles {
    /// The `.xy`.
    pub universe: Vec<u8>,
    /// The `.hst`.
    pub host: Vec<u8>,
    /// The `.m` of each player.
    pub turns: Vec<Vec<u8>>,
    /// The observations and memory from each computer's last orders.
    pub histories: Vec<Option<Vec<u8>>>,
}

/// How a game stands after its files were made.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Standing {
    /// Years since 2400.
    pub turn: u16,
    /// Players of whom nothing is left.
    pub dead: Vec<usize>,
    /// Players who have won just now.
    pub winners: Vec<usize>,
}

#[derive(Debug, thiserror::Error)]
pub enum HostError {
    #[error("{0}")]
    File(#[from] FormatError),
    #[error("{0}")]
    NewGame(#[from] newgame::NewGameError),
    #[error("this is not a race")]
    NotARace,
    #[error("the race costs {0} advantage points more than a race has")]
    TooGood(u16),
    #[error("these orders are not for this turn")]
    OtherTurn,
}

type Result<T, E = HostError> = std::result::Result<T, E>;

/// A race from the bytes of a `.r` file, as a player of a new game.
///
/// # Errors
/// When it is no race file, or the race costs more than a race may.
pub fn read_race(file: &[u8]) -> Result<(NewPlayer, u8)> {
    let file = StarsFile::decode(file)?;
    if file.header.file_type != FileType::Race {
        return Err(HostError::NotARace);
    }
    let block = file.blocks.iter().find(|block| block.type_id == 6);
    let record = PlayerRecord::from_payload(&block.ok_or(HostError::NotARace)?.data)?;
    let race = race_from_record(record.race.as_ref().ok_or(HostError::NotARace)?);
    let points = advantage_points(&race);
    if points < 0 {
        return Err(HostError::TooGood(points.unsigned_abs()));
    }
    let player = NewPlayer {
        race,
        control: Control::Human,
        name: record.singular_name,
        plural_name: record.plural_name,
    };
    Ok((player, record.logo))
}

/// Makes a game. `emblems` are of the players in order, as far as they have chosen one.
///
/// # Errors
/// When there are too few or too many players, or a file cannot be written.
pub fn new_game(
    new: &NewGame,
    emblems: &[Option<u8>],
    seed: u32,
    resources: &Resources,
) -> Result<GameFiles> {
    let mut rng = Rng::randomize(seed);
    let mut setup = new.clone();
    if !resources.random_names.is_empty() {
        setup.random_names.clone_from(&resources.random_names);
    }
    for player in &mut setup.players {
        let Control::Computer { personality, .. } = &mut player.control else {
            continue;
        };
        if personality.is_none() {
            *personality = ai::AiPersonality::from_mode(rng.random(6).unsigned_abs() << 13);
        }
        if let Some(name) =
            personality.and_then(|p| resources.computer_names.get(usize::from(p.mode())))
        {
            player.name = name.strip_suffix('s').unwrap_or(name).to_owned();
            player.plural_name.clone_from(name);
        }
    }
    for i in 1..setup.players.len() {
        if setup.random_names.is_empty()
            || !setup.players[..i]
                .iter()
                .any(|p| p.name == setup.players[i].name)
        {
            continue;
        }
        let start = usize::from(rng.random(24).unsigned_abs());
        if let Some(name) = setup
            .random_names
            .iter()
            .cycle()
            .skip(start)
            .take(setup.random_names.len())
            .find(|name| !setup.players.iter().any(|p| &p.name == *name))
        {
            setup.players[i].name.clone_from(name);
            setup.players[i].plural_name = format!("{name}s");
        }
    }
    let created = newgame::generate(&setup, &mut rng)?;
    let mut state = created.state;
    for (player, emblem) in state.players.iter_mut().zip(emblems) {
        player.logo = emblem.unwrap_or(player.logo);
    }
    let mut game = files(&state, created.universe.encode()?)?;
    for (i, p) in state.players.iter().enumerate() {
        if p.control.is_computer() {
            game.histories[i] = Some(crate::history::write(
                &game.universe,
                &game.turns[i],
                None,
                None,
            )?);
        }
    }
    Ok(game)
}

fn files(state: &GameState, universe: Vec<u8>) -> Result<GameFiles> {
    let turns = (0..state.players.len()).map(|player| player_file(state, player));
    Ok(GameFiles {
        universe,
        host: host_file(state)?,
        turns: turns.collect::<Result<_, _>>()?,
        histories: vec![None; state.players.len()],
    })
}

/// Whether a player's `.x` file belongs to their `.m` file.
///
/// # Errors
/// When it does not, or cannot be read.
pub fn check_orders(turn: &[u8], orders: &[u8]) -> Result<OrderLog> {
    let turn = StarsFile::decode(turn)?;
    let turn = &turn.latest_segment().header;
    let orders = StarsFile::decode(orders)?;
    let header = &orders.latest_segment().header;
    let same =
        (header.game_id, header.turn, header.player) == (turn.game_id, turn.turn, turn.player);
    if header.file_type != FileType::Orders || !same {
        return Err(HostError::OtherTurn);
    }
    Ok(order_log(&orders))
}

/// Generates a year.
///
/// `orders` are the players' `.x` files. `controls` says for each player who gives the orders now, for
/// those that a computer player takes over. `tutorial` is whether the tutorial runs
/// ([`GameState::tutorial`]): the host of the original is the same program, and prices factories as
/// the tutorial does while it runs.
///
/// # Errors
/// When a file of the game cannot be read or written. Orders that are not good are left out.
pub fn next_year(
    before: &GameFiles,
    orders: &[Option<Vec<u8>>],
    controls: &[Option<Control>],
    seed: u32,
    resources: &Resources,
    tutorial: bool,
) -> Result<(GameFiles, Standing)> {
    let (mut state, _) = GameState::from_file(&StarsFile::decode(&before.host)?);
    state.tutorial = tutorial;
    let universe = Universe::decode(&before.universe)?;
    state.apply_universe(&universe);
    let mut run = ai::orders::OrderRun::with_host_fleets(seed, state.fleets.len());
    let mut logs = Vec::new();
    let mut histories = vec![None; state.players.len()];
    for (player, control) in state.players.iter_mut().zip(controls) {
        player.control = control.unwrap_or(player.control);
    }
    for (i, player) in state.players.iter().enumerate() {
        let bytes = before.turns.get(i).ok_or(HostError::OtherTurn)?;
        if player.control.is_computer() {
            let turn = StarsFile::decode(bytes)?;
            let header = &turn.latest_segment().header;
            if usize::from(header.player) != i
                || header.turn != state.turn.unsigned_abs()
                || header.game_id != state.seed
            {
                return Err(HostError::OtherTurn);
            }
            let history = before
                .histories
                .get(i)
                .and_then(Option::as_deref)
                .map(StarsFile::decode)
                .transpose()?;
            let files = ai::orders::PlayerFiles {
                universe: &universe,
                turn: &turn,
                history: history.as_ref(),
                starbases: resources.starbases.as_ref(),
                control: player.control,
            };
            let (log, memory) = files.play(&mut run)?;
            histories[i] = Some(crate::history::build(
                &universe,
                &turn,
                history.as_ref(),
                Some(&memory),
            )?);
            logs.push((i, log));
        } else if let Some(log) = orders
            .get(i)
            .and_then(Option::as_deref)
            .and_then(|x| check_orders(bytes, x).ok())
        {
            logs.push((i, log));
        }
    }
    // The host opens the game again for generation, with its own seed.
    let mut rng = Rng::randomize(seed);
    let (orders, _) = replay::replay_logs(&mut state, &logs);
    let over = state.game_over;
    let report = generate_turn_with_orders(&mut state, &orders, &mut rng);
    let (dead, alive): (Vec<_>, Vec<_>) =
        (0..state.players.len()).partition(|player| state.players[*player].dead);
    let winners = match (state.game_over && !over, report.winners.is_empty()) {
        (false, _) => Vec::new(),
        (true, true) => alive,
        (true, false) => report.winners,
    };
    let standing = Standing {
        turn: state.turn.unsigned_abs(),
        dead,
        winners,
    };
    let mut next = files(&state, before.universe.clone())?;
    next.histories = histories;
    Ok((next, standing))
}
