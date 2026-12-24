//! A player's observations, kept between turns in a `.h` file.

use stars_formats::{
    Block, DesignRecord, FileHeader, FileType, FormatError, PlanetRecord, PlayerRecord, Result,
    StarsFile, Universe,
};
use std::collections::BTreeMap;

/// The computer's private type-41 data after it has given its orders.
#[derive(Default)]
pub struct Memory {
    pub(crate) bytes: Vec<u8>,
    pub(crate) salt: u16,
    pub(crate) fleets: u16,
}

pub(crate) fn memory(file: &StarsFile) -> Vec<u8> {
    file.segment_blocks(file.latest_segment())
        .iter()
        .filter(|b| b.type_id == 41)
        .flat_map(|b| b.data.iter().copied())
        .collect()
}

/// Write a history from one player's files. A human has no computer memory.
///
/// # Errors
/// The files must belong to the same player and game and be readable.
pub fn write(xy: &[u8], turn: &[u8], old: Option<&[u8]>, ai: Option<&Memory>) -> Result<Vec<u8>> {
    let universe = Universe::decode(xy)?;
    let turn = StarsFile::decode(turn)?;
    let history = old.map(StarsFile::decode).transpose()?;
    build(&universe, &turn, history.as_ref(), ai)
}

/// Whether a history is of the player and game of a turn, and not of a later year.
#[must_use]
pub fn belongs(history: &StarsFile, turn: &StarsFile) -> bool {
    let [old, now] = [history, turn].map(|file| &file.latest_segment().header);
    old.file_type == FileType::History
        && (old.player, old.game_id) == (now.player, now.game_id)
        && old.turn <= now.turn
}

/// Like [`write`], with the files already decoded.
///
/// # Errors
/// Returns the same errors as [`write`].
pub fn build(
    universe: &Universe,
    turn: &StarsFile,
    old: Option<&StarsFile>,
    ai: Option<&Memory>,
) -> Result<Vec<u8>> {
    let h = &turn.latest_segment().header;
    if h.file_type != FileType::Turn
        || h.game_id != universe.game()?.id
        || h.player >= 16
        || old.is_some_and(|old| !belongs(old, turn))
    {
        return Err(FormatError::Malformed(
            "history and turn do not belong together".into(),
        ));
    }
    let mut worlds = BTreeMap::<u16, PlanetRecord>::new();
    let mut players = BTreeMap::<u8, PlayerRecord>::new();
    let mut designs = BTreeMap::<(bool, u8, u8), DesignRecord>::new();
    let mut scores = BTreeMap::new();
    let mut filter = stars_formats::MessageFilter::new();
    let mut fleets = 0;
    for file in old.into_iter().chain([turn]) {
        let segment = file.latest_segment();
        let blocks = file.segment_blocks(segment);
        let current = segment.header.file_type == FileType::Turn;
        for mut world in stars_formats::planet_records_in(blocks) {
            if current {
                if let Some(past) = worlds.get(&world.id).filter(|p| p.detail > world.detail) {
                    world.detail = past.detail;
                    world.concentration = past.concentration;
                    world.min_level = past.min_level;
                    world.environment = past.environment;
                    world.original_environment = past.original_environment;
                    world.terraformed = past.terraformed;
                    world.pop_guess = past.pop_guess;
                    world.defense_guess = past.defense_guess;
                }
                world.trailing = h.turn.to_le_bytes().to_vec();
                world.first_year = worlds
                    .get(&world.id)
                    .is_none_or(|past| past.first_year && past.trailing == world.trailing);
            } else if world.owner == Some(h.player) {
                world.owner = None;
                world.has_starbase = false;
            }
            world.block_type = 14;
            world.detail = world.detail.min(3);
            world.has_surface_minerals = false;
            world.has_installations = false;
            world.artifact = false;
            world.routing = world.route_dest.is_some();
            worlds.insert(world.id, world);
        }
        let records = stars_formats::player_records_in(blocks)?;
        let mut ships = records
            .iter()
            .flat_map(|p| std::iter::repeat_n(p.player_number, usize::from(p.ship_design_count)));
        let mut bases = records.iter().flat_map(|p| {
            std::iter::repeat_n(p.player_number, usize::from(p.starbase_design_count))
        });
        for block in blocks {
            match block.type_id {
                26 => {
                    let mut d = DesignRecord::from_payload(&block.data)?;
                    if !d.full_design {
                        d.mass =
                            crate::components::hull(i16::from(d.hull_id)).map(|h| h.empty_mass);
                    }
                    let owner = if d.starbase {
                        bases.next()
                    } else {
                        ships.next()
                    };
                    if let Some(id) = owner.filter(|&id| id != h.player) {
                        let key = (d.starbase, id, d.design_number);
                        if !designs.get(&key).is_some_and(|old| {
                            old.full_design && !d.full_design && old.hull_id == d.hull_id
                        }) {
                            designs.insert(key, d);
                        }
                    }
                }
                33 => {
                    filter = stars_formats::MessageFilter::decode(&block.data);
                }
                45 => {
                    if let Some(mut row) = stars_formats::ScoreRecord::decode(&block.data) {
                        let year = row.turn().unwrap_or(h.turn);
                        if year >= h.turn.saturating_sub(100) {
                            row.history = true;
                            row.rank = year;
                            scores.insert((row.player_id, year), row);
                        }
                    }
                }
                _ => {}
            }
        }
        for mut record in records {
            if record.player_number == h.player {
                fleets = record.fleets;
            } else {
                // Opening a player record keeps only the three persistent
                // status flags (14:04ff). A technology learned this turn
                // is not an observation carried into the history.
                if let Some(flags) = record.fixed.get_mut(0x54..0x56) {
                    flags[0] &= 7;
                    flags[1] = 0;
                }
                if !current {
                    record.fleets = 0;
                }
                players.insert(record.player_number, record);
            }
        }
    }
    let mut header = u16::try_from(worlds.len())
        .unwrap_or(u16::MAX)
        .to_le_bytes()
        .to_vec();
    header.extend(ai.map_or(fleets, |m| m.fleets).to_le_bytes());
    let mut body = vec![Block::new(32, header)?];
    for p in worlds.values() {
        body.push(Block::new(14, p.encode())?);
    }
    body.push(Block::new(33, filter.history_bytes())?);
    for (id, mut record) in players {
        record.planets = u16::try_from(worlds.values().filter(|p| p.owner == Some(id)).count())
            .unwrap_or_default();
        let count = |bases| {
            u8::try_from(
                designs
                    .keys()
                    .filter(|&&(base, owner, _)| base == bases && owner == id)
                    .count(),
            )
            .unwrap_or(0)
        };
        record.ship_design_count = count(false);
        record.starbase_design_count = count(true);
        body.push(Block::new(6, record.encode()?)?);
    }
    for d in designs.values() {
        body.push(Block::new(26, d.encode()?)?);
    }
    for row in scores.values() {
        body.push(Block::new(45, row.encode())?);
    }
    if let Some(memory) = ai {
        for chunk in memory.bytes.chunks(1023) {
            body.push(Block::new(41, chunk.to_vec())?);
        }
    }
    let mut header = FileHeader::new(
        h.game_id,
        FileType::History,
        h.player,
        h.turn,
        ai.map_or(h.salt, |m| m.salt),
    );
    header.flag_done = ai.is_some();
    header.generation = h.generation;
    StarsFile::build(&header, &body, Vec::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_keeps_the_fleet_count_and_splits_long_memory() {
        let dir =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/incoming/turn1");
        if !dir.exists() {
            return;
        }
        let read = |name| std::fs::read(dir.join(name)).unwrap();
        let xy = read("Game.xy");
        let turn = read("Game.m1");
        let old = read("Game.h1");
        let human = write(&xy, &turn, Some(&old), None).unwrap();
        let file = StarsFile::decode(&human).unwrap();
        assert!(!file.header.flag_done);
        assert_eq!(
            stars_formats::history::history_header(&file)
                .unwrap()
                .planet_extra,
            6
        );
        assert_eq!(
            file.blocks
                .iter()
                .find(|b| b.type_id == 33)
                .unwrap()
                .data
                .len(),
            49
        );
        assert!(memory(&file).is_empty());
        let ai = Memory {
            bytes: (0..=255).cycle().take(1026).collect(),
            fleets: 5,
            salt: 0,
        };
        let file = StarsFile::decode(&write(&xy, &turn, Some(&old), Some(&ai)).unwrap()).unwrap();
        assert_eq!(
            file.blocks
                .iter()
                .filter(|b| b.type_id == 41)
                .map(|b| b.data.len())
                .collect::<Vec<_>>(),
            [1023, 3]
        );
        assert_eq!(memory(&file), ai.bytes);
        assert!(file.header.flag_done);
    }

    #[test]
    fn the_history_belongs_to_the_generation_of_the_opened_turn() {
        let dir =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/incoming/turn1");
        if !dir.exists() {
            return;
        }
        let read = |name| std::fs::read(dir.join(name)).unwrap();
        let xy = Universe::decode(&read("Game.xy")).unwrap();
        let mut turn = StarsFile::decode(&read("Game.m1")).unwrap();
        turn.segments.last_mut().unwrap().header.generation = 5;
        let bytes = build(&xy, &turn, None, None).unwrap();
        assert_eq!(StarsFile::decode(&bytes).unwrap().header.generation, 5);
    }
}
