//! The program's files of the tutorial's years: each year of the tutorial is the program's own
//! file of it, which Turn > Generate writes in place of a year the host would make, and which Redo
//! Turn and Complete Turn go back to.

use stars_formats::{order_log, FileType, LogRecord, StarsFile};

use crate::art::Art;
use crate::files::{open_file, Opened};
use crate::world::World;

/// The tutorial's turn is kept under this name.
pub const NAME: &str = "tutorial.m1";
/// The host's file, which comes with the last year.
const HOST: &str = "tutorial.hst";
/// The type of the block that every file starts with.
const FILE_HEADER: u16 = 8;

/// A year of the tutorial as the program carries it: the player's file at the year's start, and the
/// orders that complete the year's tasks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Year {
    pub turn: u16,
    pub start: Vec<u8>,
    pub orders: Vec<LogRecord>,
    /// The host's file of the year, which only the last has.
    pub host: Option<Vec<u8>>,
}

/// The years the pack holds, in order.
///
/// # Errors
/// When the pack lacks the program's files, or one is damaged.
pub fn years(art: &Art) -> Result<Vec<Year>, String> {
    let [orders, early, late] = art.pack().tutorial_files().map_err(|e| e.to_string())?;
    let decode = |piece| StarsFile::decode(piece).map_err(|e| e.to_string());
    let mut years: Vec<Year> = Vec::new();
    for piece in files(early).into_iter().chain(files(late)) {
        let header = decode(piece)?.latest_segment().header.clone();
        match years.last_mut() {
            Some(last) if header.file_type == FileType::Host => last.host = Some(piece.to_vec()),
            _ => years.push(Year {
                turn: header.turn,
                start: piece.to_vec(),
                orders: Vec::new(),
                host: None,
            }),
        }
    }
    for piece in files(orders) {
        let file = decode(piece)?;
        let turn = file.latest_segment().header.turn;
        if let Some(year) = years.iter_mut().find(|year| year.turn == turn) {
            year.orders = order_log(&file).records;
        }
    }
    Ok(years)
}

/// The files laid end to end in a resource: how many there are, then the blocks of each up to the
/// header of the next. One more header stands behind the last.
fn files(resource: &[u8]) -> Vec<&[u8]> {
    let Some((count, blocks)) = resource.split_first() else {
        return Vec::new();
    };
    let (mut starts, mut at) = (Vec::new(), 0);
    while let (true, Some(&[low, high])) = (
        starts.len() <= usize::from(*count),
        blocks.get(at..at + 2).and_then(|head| head.first_chunk()),
    ) {
        let head = u16::from_le_bytes([low, high]);
        if head >> 10 == FILE_HEADER {
            starts.push(at);
        }
        at += 2 + usize::from(head & 0x3ff);
    }
    let ends = starts.iter().skip(1);
    starts
        .iter()
        .zip(ends)
        .map(|(a, b)| &blocks[*a..*b])
        .collect()
}

/// Opens the turn at the start of a year, from the program's file of it. The map goes on showing what
/// it did.
///
/// # Errors
/// When the file cannot be opened.
pub fn restart(world: &mut World, year: &Year) -> Result<(), String> {
    let before = world.session.as_ref().map(|session| session.view.clone());
    world.files.write(NAME, year.start.clone());
    if let Some(host) = &year.host {
        world.files.write(HOST, host.clone());
    }
    match open_file(world, NAME, true) {
        Ok(Opened::Turn) => {}
        Ok(_) => return Err("the tutorial's turn asks for something".to_string()),
        Err(message) => return Err(message),
    }
    if let (Some(session), Some(before)) = (&mut world.session, before) {
        session.view.look_like(&before);
    }
    Ok(())
}

/// Turn > Generate while the tutorial runs, once the turn is saved (`FWriteTutorialMFile`): the next
/// year is the program's own file of it, opened with the tutor shown afresh. `Ok(false)` leaves the
/// year to the host, when none is carried any more.
///
/// # Errors
/// When the year cannot be opened.
pub fn next_year(world: &mut World) -> Result<bool, String> {
    let turn = world.session.as_ref().map(|s| s.game.state.turn + 1);
    let years = world.tutorial.run.iter().flat_map(|run| &run.years);
    let mut next = years.filter(|year| i16::try_from(year.turn).ok() == turn);
    let Some(year) = next.next().cloned() else {
        return Ok(false);
    };
    restart(world, &year)?;
    if let Some(run) = &mut world.tutorial.run {
        run.wants_window = true;
    }
    Ok(true)
}
