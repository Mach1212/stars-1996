//! Generates one turn and compares every record of the files with the ones the original wrote.
//!
//! ```text
//! compare_turn <folder before> <folder after> <base name> <seed>
//! ```
//!
//! That is the host file, and with `PLAYER_FILES` set the players' too.
//!
//! The folder after is the folder before with the original's turn generated in it, by
//! `tools/reference/oracle.c` with the same seed.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use stars_core::rng::Rng;
use stars_core::{generate_turn_with_orders, replay, GameState};
use stars_formats::block::Block;
use stars_formats::{task, StarsFile, Universe};

type Failure = Box<dyn std::error::Error>;

/// The file of the game with this extension, whatever the case of its name.
fn find(folder: &Path, base: &str, extension: &str) -> Result<Option<PathBuf>, Failure> {
    let wanted = format!("{base}.{extension}");
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        if entry
            .file_name()
            .to_string_lossy()
            .eq_ignore_ascii_case(&wanted)
        {
            return Ok(Some(entry.path()));
        }
    }
    Ok(None)
}

fn read(folder: &Path, base: &str, extension: &str) -> Result<Vec<u8>, Failure> {
    let path = find(folder, base, extension)?
        .ok_or_else(|| format!("no {base}.{extension} in {}", folder.display()))?;
    Ok(std::fs::read(path)?)
}

fn generate(folder: &Path, base: &str, seed: u32) -> Result<GameState, Failure> {
    let (mut state, _) = GameState::from_file(&StarsFile::decode(&read(folder, base, "hst")?)?);
    state.apply_universe(&Universe::decode(&read(folder, base, "xy")?)?);

    let mut logs = Vec::new();
    for player in 0..state.players.len() {
        if let Some(path) = find(folder, base, &format!("x{}", player + 1))? {
            logs.push((
                player,
                stars_formats::order_log(&StarsFile::decode(&std::fs::read(path)?)?),
            ));
        }
    }
    let (orders, _) = replay::replay_logs(&mut state, &logs);
    let report = generate_turn_with_orders(&mut state, &orders, &mut Rng::randomize(seed));
    if let Ok(path) = std::env::var("PORT_TRACE") {
        let lines = stars_core::rng::DRAWS.with_borrow(|draws| {
            draws
                .iter()
                .map(|(limit, at)| format!("{limit} {}:{}\n", at.file(), at.line()))
                .collect::<String>()
        });
        std::fs::write(path, lines)?;
    }
    for battle in &report.battles {
        println!(
            "battle at {:?} of players {:?}",
            battle.record.planet, battle.record.player_mask
        );
    }
    Ok(state)
}

fn blocks(bytes: &[u8]) -> Result<Vec<Block>, Failure> {
    let file = StarsFile::decode(bytes)?;
    Ok(file.segment_blocks(file.latest_segment()).to_vec())
}

/// The lines of a debug printout, each after the names of the fields it is in.
fn fields(value: &impl std::fmt::Debug) -> Vec<String> {
    let mut within: Vec<String> = Vec::new();
    let mut lines = Vec::new();
    for line in format!("{value:#?}").lines() {
        let depth = (line.len() - line.trim_start().len()) / 4;
        within.truncate(depth);
        let path = within.concat();
        let line = line.trim();
        let name = line.split_once(": ").map_or("", |(name, _)| name);
        within.resize(depth, String::new());
        within.push(if name.is_empty() {
            String::new()
        } else {
            format!("{name}.")
        });
        lines.push(format!("{path}{line}"));
    }
    lines
}

/// The lines of two debug printouts that differ, ours before the original's.
fn show_fields(
    name: &str,
    ours: Option<&impl std::fmt::Debug>,
    theirs: Option<&impl std::fmt::Debug>,
) {
    let (a, b) = match (ours.map(fields), theirs.map(fields)) {
        (Some(a), Some(b)) => (a, b),
        (Some(a), None) => return println!("{name} only ours {}", a.join(" ")),
        (None, Some(b)) => return println!("{name} only the original's {}", b.join(" ")),
        (None, None) => return,
    };
    if a == b {
        return;
    }
    println!("{name}");
    if a.len() == b.len() {
        for (x, y) in a.iter().zip(&b).filter(|(x, y)| x != y) {
            println!("    {x} | {y}");
        }
        return;
    }
    let same = |pairs: &mut dyn Iterator<Item = (&String, &String)>| {
        pairs.take_while(|(x, y)| x == y).count()
    };
    let head = same(&mut a.iter().zip(&b));
    let tail = same(&mut a[head..].iter().rev().zip(b[head..].iter().rev()));
    println!("    ours     {}", a[head..a.len() - tail].join(" "));
    println!("    original {}", b[head..b.len() - tail].join(" "));
}

/// Compares two host files as games rather than as bytes.
fn show_games(ours: &[u8], theirs: &[u8]) -> Result<(), Failure> {
    let (a, _) = GameState::from_file(&StarsFile::decode(ours)?);
    let (b, _) = GameState::from_file(&StarsFile::decode(theirs)?);
    for id in a
        .planets
        .iter()
        .chain(&b.planets)
        .map(|p| p.id)
        .collect::<BTreeSet<_>>()
    {
        let of = |state: &GameState| state.planets.iter().find(|p| p.id == id).cloned();
        show_fields(&format!("planet {id}"), of(&a).as_ref(), of(&b).as_ref());
    }
    for (owner, id) in a
        .fleets
        .iter()
        .chain(&b.fleets)
        .map(|f| (f.owner, f.id))
        .collect::<BTreeSet<_>>()
    {
        let of = |state: &GameState| {
            state
                .fleets
                .iter()
                .find(|f| (f.owner, f.id) == (owner, id))
                .cloned()
        };
        show_fields(
            &format!("fleet {} of player {owner}", id & 0x1ff),
            of(&a).as_ref(),
            of(&b).as_ref(),
        );
    }
    for i in 0..a.players.len().max(b.players.len()) {
        show_fields(&format!("player {i}"), a.players.get(i), b.players.get(i));
    }
    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// The record at the head of a file.
const HEADER: u8 = 8;

/// The record of somebody else's fleet.
const FLEET_SEEN: u8 = 17;

/// Clears two marks out of the record of somebody else's fleet that the original
/// keeps with the heading while it generates a year, and no client looks at:
/// that its ships were moved about, and that somebody is after it.
fn forget_marks(fleet: &mut [u8]) {
    let marks = fleet.len() - 6;
    fleet[marks] &= !0x60;
}

/// The records of a waypoint, with its task's settings and without.
const WAYPOINT_TASK: u8 = 19;
const WAYPOINT: u8 = 20;

/// Clears what the original never set in the record of a waypoint, and wrote as
/// it found it in memory: two bits no version uses, and the settings of tasks
/// that have none.
fn forget_leftovers(waypoint: &mut [u8]) {
    const WITH_SETTINGS: [u8; 4] = [
        task::TRANSPORT,
        task::LAY_MINES,
        task::PATROL,
        task::TRANSFER,
    ];
    waypoint[7] &= 0x3f;
    if !WITH_SETTINGS.contains(&(waypoint[6] & 0x0f)) {
        waypoint[8..].fill(0);
    }
}

/// Clears the salt, which the original also takes from the clock, out of a file's
/// header.
fn forget_salt(header: &mut [u8]) {
    header[12] &= 0x1f;
    header[13] = 0;
}

/// Compares two files record by record, those of a kind with each other, and
/// says for each kind how many are the same. Every line starts with `name`.
fn compare(name: &str, ours: &[u8], theirs: &[u8]) -> Result<bool, Failure> {
    let (ours, theirs) = (blocks(ours)?, blocks(theirs)?);
    let kinds = |blocks: &[Block]| blocks.iter().map(|b| b.type_id).collect::<Vec<_>>();
    let order = [kinds(&ours), kinds(&theirs)];

    let mut same_everywhere = true;
    for kind in order.concat().into_iter().collect::<BTreeSet<_>>() {
        let of_kind = |blocks: &[Block]| {
            let of_kind = blocks.iter().filter(|b| b.type_id == kind);
            let mut data = of_kind.map(|b| b.data.clone()).collect::<Vec<_>>();
            match kind {
                HEADER => data.iter_mut().for_each(|header| forget_salt(header)),
                FLEET_SEEN => data.iter_mut().for_each(|fleet| forget_marks(fleet)),
                WAYPOINT_TASK | WAYPOINT => data.iter_mut().for_each(|w| forget_leftovers(w)),
                _ => {}
            }
            data
        };
        let (a, b) = (of_kind(&ours), of_kind(&theirs));
        let same = a.iter().zip(&b).filter(|(x, y)| x == y).count();
        println!(
            "{name}block {kind:2}: ours {:4}, original {:4}, identical {same:4}",
            a.len(),
            b.len()
        );
        if same == a.len() && same == b.len() {
            continue;
        }
        same_everywhere = false;
        for (x, y) in a.iter().zip(&b).filter(|(x, y)| x != y).take(3) {
            println!("     ours     {}\n     original {}", hex(x), hex(y));
        }
    }
    if same_everywhere && order[0] != order[1] {
        println!("{name}the records are in another order");
        same_everywhere = false;
    }
    Ok(same_everywhere)
}

fn main() -> Result<ExitCode, Failure> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [before, after, base, seed] = args.as_slice() else {
        eprintln!("usage: compare_turn <folder before> <folder after> <base name> <seed>");
        return Ok(ExitCode::from(2));
    };
    let after = Path::new(after);
    let state = generate(Path::new(before), base, seed.parse()?)?;
    let ours = stars_core::save::host_file(&state)?;
    let theirs = read(after, base, "hst")?;
    if let Some(path) = std::env::var_os("PORT_HOST") {
        std::fs::write(path, &ours)?;
    }
    if std::env::var_os("SHOW_FIELDS").is_some() {
        show_games(&ours, &theirs)?;
    }
    let mut same_everywhere = compare("", &ours, &theirs)?;
    if std::env::var_os("PLAYER_FILES").is_some() {
        for player in 0..state.players.len() {
            let extension = format!("m{}", player + 1);
            let ours = stars_core::save::player_file(&state, player)?;
            let theirs = read(after, base, &extension)?;
            same_everywhere &= compare(&format!("{extension} "), &ours, &theirs)?;
        }
    }
    Ok(if same_everywhere {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}
