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

/// The files of a game in one year.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameFiles {
    /// The `.xy`.
    pub universe: Vec<u8>,
    /// The `.hst`.
    pub host: Vec<u8>,
    /// The `.m` of each player.
    pub turns: Vec<Vec<u8>>,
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
pub fn new_game(new: &NewGame, emblems: &[Option<u8>], seed: u32) -> Result<GameFiles> {
    let created = newgame::generate(new, &mut Rng::randomize(seed))?;
    let mut state = created.state;
    for (player, emblem) in state.players.iter_mut().zip(emblems) {
        player.logo = emblem.unwrap_or(player.logo);
    }
    files(&state, created.universe.encode()?)
}

fn files(state: &GameState, universe: Vec<u8>) -> Result<GameFiles> {
    let turns = (0..state.players.len()).map(|player| player_file(state, player));
    Ok(GameFiles {
        universe,
        host: host_file(state)?,
        turns: turns.collect::<Result<_, _>>()?,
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
/// those that a computer player takes over.
///
/// # Errors
/// When a file of the game cannot be read or written. Orders that are not good are left out.
pub fn next_year(
    before: &GameFiles,
    orders: &[Option<Vec<u8>>],
    controls: &[Option<Control>],
    seed: u32,
) -> Result<(GameFiles, Standing)> {
    let (mut state, _) = GameState::from_file(&StarsFile::decode(&before.host)?);
    state.apply_universe(&Universe::decode(&before.universe)?);
    for (player, control) in state.players.iter_mut().zip(controls) {
        player.control = control.unwrap_or(player.control);
    }
    let mut rng = Rng::randomize(seed);
    ai::play_turns(&mut state, &mut rng);
    let logs: Vec<_> = orders
        .iter()
        .zip(&before.turns)
        .enumerate()
        .filter(|(player, _)| {
            state
                .players
                .get(*player)
                .is_some_and(|p| !p.control.is_computer())
        })
        .filter_map(|(player, (orders, turn))| {
            Some((player, check_orders(turn, orders.as_ref()?).ok()?))
        })
        .collect();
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
    Ok((files(&state, before.universe.clone())?, standing))
}
