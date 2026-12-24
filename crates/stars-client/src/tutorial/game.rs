//! The tutorial's sample game: a fresh world as `CreateTutorWorld` makes it, and the pack's files of
//! each year that Redo Turn and Complete Turn fall back on.

use stars_core::newgame;
use stars_core::rng::Rng;
use stars_formats::{order_log, LogRecord, StarsFile};

use crate::art::Art;
use crate::game::{Game, TurnFiles};

/// What the title of the main window calls the game.
pub const NAME: &str = "tutorial.m1";
/// Every file of the program's resources starts with these bytes.
const FILE_MAGIC: [u8; 6] = [0x10, 0x20, 0x4a, 0x33, 0x4a, 0x33];

/// A year of the tutorial as the program carries it: the player's file at the year's start, and the
/// orders that complete the year's tasks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Year {
    pub turn: u16,
    pub start: Option<Vec<u8>>,
    pub orders: Vec<LogRecord>,
}

/// The game, generated as the original generates it.
pub fn fresh() -> Result<Game, String> {
    let (config, seed) = newgame::tutorial();
    let mut rng = Rng::randomize(seed);
    let created = newgame::generate(&config, &mut rng).map_err(|e| e.to_string())?;
    let universe = created.universe.encode().map_err(|e| e.to_string())?;
    let turn = stars_core::save::player_file(&created.state, 0).map_err(|e| e.to_string())?;
    Game::open(&TurnFiles {
        universe: &universe,
        turn: &turn,
        history: None,
        orders: None,
    })
    .map_err(|e| e.to_string())
}

/// The years the pack holds, in order.
pub fn years(art: &Art) -> Result<Vec<Year>, String> {
    let [orders, early, late] = art.pack().tutorial_files().map_err(|e| e.to_string())?;
    let mut years: Vec<Year> = Vec::new();
    for piece in pieces(early).into_iter().chain(pieces(late)) {
        let Ok(file) = StarsFile::decode(piece) else {
            continue;
        };
        let turn = file.latest_segment().header.turn;
        years.push(Year {
            turn,
            start: Some(piece.to_vec()),
            orders: Vec::new(),
        });
    }
    for piece in pieces(orders) {
        let Ok(file) = StarsFile::decode(piece) else {
            continue;
        };
        let turn = file.latest_segment().header.turn;
        let records = order_log(&file).records;
        match years.iter_mut().find(|y| y.turn == turn) {
            Some(year) => year.orders = records,
            None => years.push(Year {
                turn,
                start: None,
                orders: records,
            }),
        }
    }
    years.sort_by_key(|y| y.turn);
    Ok(years)
}

/// The files laid end to end in a resource, after its count byte.
fn pieces(resource: &[u8]) -> Vec<&[u8]> {
    let starts: Vec<usize> = (1..resource.len().saturating_sub(FILE_MAGIC.len()))
        .filter(|at| resource[*at..*at + FILE_MAGIC.len()] == FILE_MAGIC)
        .collect();
    let ends = starts.iter().skip(1).copied().chain([resource.len()]);
    starts
        .iter()
        .zip(ends)
        .map(|(from, to)| &resource[*from..to])
        .collect()
}

/// The game at the start of a year, from the pack's file of it, over the universe of the game open.
pub fn restart(game: &Game, year: &Year) -> Result<Game, String> {
    let start = year
        .start
        .as_ref()
        .ok_or("the program has no file of this year")?;
    let universe = game.universe.encode().map_err(|e| e.to_string())?;
    Game::open(&TurnFiles {
        universe: &universe,
        turn: start,
        history: None,
        orders: None,
    })
    .map_err(|e| e.to_string())
}
