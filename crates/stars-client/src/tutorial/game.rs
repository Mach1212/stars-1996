//! The program's files of the tutorial's years, that Redo Turn and Complete Turn fall back on.

use stars_formats::{order_log, LogRecord, StarsFile};

use crate::art::Art;
use crate::files::{open_file, Opened};
use crate::world::World;

/// The tutorial's turn is kept under this name.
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

/// Opens the turn again at the start of a year, from the program's file of it.
pub fn restart(world: &mut World, year: &Year) -> Result<(), String> {
    let start = year
        .start
        .clone()
        .ok_or("the program has no file of this year")?;
    world.files.write(NAME, start);
    match open_file(world, NAME, true) {
        Ok(Opened::Turn) => Ok(()),
        Ok(_) => Err("the tutorial's turn asks for something".to_string()),
        Err(message) => Err(message),
    }
}
