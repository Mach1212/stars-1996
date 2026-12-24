//! The folder the game's files are kept in, and what the game does with its files: opens them,
//! makes a game's, saves a turn's and generates the next year's.

use std::collections::BTreeMap;

use stars_core::ai::{AiPersonality, Control};
use stars_core::host::{self, GameFiles, Resources, Standing};
use stars_core::newgame::{self, NewPlayer, StartDistance};
use stars_core::rng::Rng;
use stars_core::{opponents, presets, save, GameState};
use stars_formats::{
    game_flag, player_records_in, FileType, PlayerRecord, ProductionTemplate, StarsFile,
};

use crate::desktop::Desktop;
use crate::dialogs::host::HostDialog;
use crate::game::{Game, TurnFiles};
use crate::new_game::{
    seed, Setup, Slot, EXPANSION_PLAYER, RANDOM_KIND, RANDOM_RACE, RANDOM_STRENGTH,
};
use crate::race_wizard::{RaceWizard, Subject};
use crate::win::message::MessageBox;
use crate::win::{Answer, Window};
use crate::world::{Origin, World};

/// The settings the files of the last turns are kept under, the last first.
const RECENT: [&str; 9] = [
    "File1", "File2", "File3", "File4", "File5", "File6", "File7", "File8", "File9",
];
/// What the original's paths begin with: the one folder there is.
const FOLDER: &str = "S:\\";
/// `Can't open file \w.`
const CANT_OPEN: u16 = 0x004;
/// `The tutorial has been run before. Would you like destroy that game and start at the begining?`
pub const TUTORIAL_AGAIN: u16 = 0x1e4;
const TUTORIAL_BASE: &str = "tutorial";
/// `Note: %d years of data read.`
const YEARS_READ: u16 = 0x211;

/// Named files of bytes. Names are kept and compared in lower case, as DOS knew no other.
pub trait Files {
    fn list(&self) -> Vec<String>;

    fn read(&self, name: &str) -> Option<Vec<u8>>;

    fn write(&mut self, name: &str, bytes: Vec<u8>);

    fn remove(&mut self, name: &str);

    /// The names of the files written or removed since this was last asked.
    fn changed(&mut self) -> Vec<String>;
}

/// Files kept in memory. The browser fills it from its storage and writes back what [`Files::changed`]
/// names.
#[derive(Debug, Default)]
pub struct MemoryFiles {
    files: BTreeMap<String, Vec<u8>>,
    changed: Vec<String>,
}

impl MemoryFiles {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    fn key(name: &str) -> String {
        name.to_ascii_lowercase()
    }

    fn note(&mut self, key: &str) {
        if !self.changed.iter().any(|known| known == key) {
            self.changed.push(key.to_string());
        }
    }
}

impl Files for MemoryFiles {
    fn list(&self) -> Vec<String> {
        self.files.keys().cloned().collect()
    }

    fn read(&self, name: &str) -> Option<Vec<u8>> {
        self.files.get(&Self::key(name)).cloned()
    }

    fn write(&mut self, name: &str, bytes: Vec<u8>) {
        let key = Self::key(name);
        self.note(&key);
        self.files.insert(key, bytes);
    }

    fn remove(&mut self, name: &str) {
        let key = Self::key(name);
        if self.files.remove(&key).is_some() {
            self.note(&key);
        }
    }

    fn changed(&mut self) -> Vec<String> {
        std::mem::take(&mut self.changed)
    }
}

/// The base of a game's file name and its extension, both in lower case: `game.m1` is `game`
/// and `m1`.
#[must_use]
pub fn split(name: &str) -> (String, String) {
    let lower = name.to_ascii_lowercase();
    match lower.rsplit_once('.') {
        Some((base, extension)) => (base.to_string(), extension.to_string()),
        None => (lower, String::new()),
    }
}

/// Whether a name fits a DOS pattern such as `*.m*`, or one of several parted by `;`.
#[must_use]
pub fn matches(name: &str, patterns: &str) -> bool {
    let name = name.to_ascii_lowercase();
    patterns
        .split(';')
        .any(|pattern| fits(&name, &pattern.trim().to_ascii_lowercase()))
}

fn fits(name: &str, pattern: &str) -> bool {
    let (name, pattern) = (name.as_bytes(), pattern.as_bytes());
    let mut stars = Vec::new();
    let (mut n, mut p) = (0, 0);
    loop {
        if p < pattern.len() && pattern[p] == b'*' {
            stars.push((p, n));
            p += 1;
        } else if n < name.len()
            && p < pattern.len()
            && (pattern[p] == b'?' || pattern[p] == name[n])
        {
            n += 1;
            p += 1;
        } else if n == name.len() && only_dot_and_stars(&pattern[p..]) {
            return true;
        } else if let Some((star, from)) = stars.pop() {
            if from >= name.len() {
                return false;
            }
            stars.push((star, from + 1));
            (p, n) = (star + 1, from + 1);
        } else {
            return false;
        }
    }
}

/// A name without an extension fits a pattern whose rest is a dot and anything.
fn only_dot_and_stars(rest: &[u8]) -> bool {
    match rest.split_first() {
        None => true,
        Some((b'.', after)) => after.iter().all(|c| *c == b'*'),
        Some(_) => false,
    }
}

/// The name in the folder of the file a path of the original's leads to.
fn name_of(path: &str) -> &str {
    path.strip_prefix(FOLDER).unwrap_or(path)
}

/// Where the original has the files of a game.
#[must_use]
pub fn path_of(base: &str) -> String {
    format!("{FOLDER}{}", base.to_ascii_uppercase())
}

#[must_use]
pub fn file_exists(world: &World, path: &str) -> bool {
    world.files.read(name_of(path)).is_some()
}

/// What the original says of a file it cannot open.
#[must_use]
pub fn cant_open(world: &World, path: &str) -> String {
    world.text(CANT_OPEN).replacen("\\w", path, 1)
}

/// The files of the last turns, as the File menu lists them.
#[must_use]
pub fn recent_files(world: &World) -> Vec<String> {
    let files = RECENT.iter().map_while(|key| world.settings.get(key));
    files.filter(|name: &String| !name.is_empty()).collect()
}

/// Puts the file of a turn before the other recent ones, under its path. The tutorial's has none, as
/// the program names it itself.
fn remember_file(world: &mut World, name: &str) {
    let path = match name.rsplit_once('.') {
        Some((base, extension)) if !base.eq_ignore_ascii_case(TUTORIAL_BASE) => {
            format!("{}.{extension}", path_of(base))
        }
        _ => name.to_string(),
    };
    let mut files = recent_files(world);
    if files
        .first()
        .is_some_and(|first| first.eq_ignore_ascii_case(&path))
    {
        return;
    }
    files.retain(|file| !file.eq_ignore_ascii_case(&path));
    files.insert(0, path);
    for (key, file) in RECENT.iter().zip(files) {
        world.settings.set(key, file);
    }
}

/// Whether a file is a race's, which opens beside a game.
#[must_use]
pub fn is_race(file: &str) -> bool {
    split(file).1.starts_with('r')
}

/// What opening a file came to.
pub enum Opened {
    /// A turn is open in the world.
    Turn,
    /// A window to show instead: the host dialog of a host file, or the wizard of a race file.
    Window(Box<dyn Window>),
    /// The file is under a password that folds to this; it opens once that was typed.
    Locked(u32),
}

/// Opens a file of the folder as the original opens it: a player's turn, a host file, or a race.
/// It may be named by its path, as the recent ones are.
///
/// # Errors
/// With what to tell the player when the file cannot be opened.
pub fn open_file(world: &mut World, path: &str) -> Result<Opened, String> {
    let name = name_of(path);
    let (base, extension) = split(name);
    let cant_open = || cant_open(world, path);
    let bytes = world.files.read(name).ok_or_else(cant_open)?;
    let salt = lock_of(&bytes);
    if world.is_locked(salt) {
        return Ok(Opened::Locked(salt));
    }
    match extension.as_str() {
        "hst" => {
            let dialog = HostDialog::new(world, &base)?;
            Ok(Opened::Window(Box::new(Desktop::under(dialog))))
        }
        _ if is_race(name) => {
            let subject = Subject::from_file(name, &bytes)?;
            let wizard = RaceWizard::new(world, subject, false, crate::gfx::Point::default());
            Ok(Opened::Window(Box::new(wizard)))
        }
        extension => {
            let player: usize = extension
                .strip_prefix('m')
                .and_then(|n| n.parse().ok())
                .ok_or_else(cant_open)?;
            open_turn(world, &base, player, name)?;
            Ok(Opened::Turn)
        }
    }
}

/// What the original says once it has opened a turn whose file held more than one year: those the
/// player sent no orders for are told of with the last.
#[must_use]
pub fn years_read(world: &World) -> Option<Answer> {
    let game = &world.session.as_ref()?.game;
    let several = game.years > 1 && !game.player().control.is_computer();
    let text = world.text(YEARS_READ);
    several.then(|| MessageBox::inform(text.replacen("%d", &game.years.to_string(), 1)))
}

/// The password a file is under, as the original checks it when loading one: the player's own, the
/// race's, or the host's. 0 stands for none.
fn lock_of(bytes: &[u8]) -> u32 {
    let Ok(file) = StarsFile::decode(bytes) else {
        return 0;
    };
    let segment = file.latest_segment();
    let blocks = file.segment_blocks(segment);
    let player = segment.header.player;
    let of_record = |found: &dyn Fn(&PlayerRecord) -> bool| {
        let records = player_records_in(blocks).unwrap_or_default();
        let record = records.into_iter().find(found);
        record.and_then(|record| record.password).unwrap_or(0)
    };
    match segment.header.file_type {
        FileType::Host => GameState::from_file(&file).0.host_password,
        FileType::Turn => of_record(&|record| record.player_number == player),
        FileType::Race => of_record(&|_| true),
        _ => 0,
    }
}

/// Gives the host file of the game called `base` a new password, or none for 0.
///
/// # Errors
/// When the host file is missing or damaged.
pub fn set_host_password(world: &mut World, base: &str, salt: u32) -> Result<(), String> {
    let name = format!("{base}.hst");
    let bytes = world.files.read(&name);
    let bytes = bytes.ok_or_else(|| cant_open(world, &name))?;
    let file = StarsFile::decode(&bytes).map_err(|e| e.to_string())?;
    let (mut state, _) = GameState::from_file(&file);
    state.host_password = salt;
    let written = save::host_file(&state).map_err(|e| e.to_string())?;
    world.files.write(&name, written);
    Ok(())
}

/// Opens the turn of player `player`, counted from 1, of the game whose files are called `base`.
fn open_turn(world: &mut World, base: &str, player: usize, name: &str) -> Result<(), String> {
    let read = |extension: &str| world.files.read(&format!("{base}.{extension}"));
    let cant_open = |file: &str| cant_open(world, file);
    let universe = read("xy").ok_or_else(|| cant_open(&format!("{base}.xy")))?;
    let turn = read(&format!("m{player}")).ok_or_else(|| cant_open(name))?;
    let history = read(&format!("h{player}"));
    // Orders of another year or game are left where they are, as the original leaves them.
    let orders = read(&format!("x{player}")).filter(|x| host::check_orders(&turn, x).is_ok());
    let game = Game::open(&TurnFiles {
        universe: &universe,
        turn: &turn,
        history: history.as_deref(),
        orders: orders.as_deref(),
    })
    .map_err(|e| e.to_string())?;
    let tutorial_game = game.state.tutorial_game;
    let computer = game.player().control.is_computer();
    world.start(name.to_ascii_lowercase(), game);
    if !computer {
        remember_file(world, name);
    }
    // The tutorial's game, opened by its player, starts the tutorial unless it runs already.
    if tutorial_game && player == 1 && !world.tutorial.is_running() {
        crate::tutorial::start(world)?;
    }
    Ok(())
}

/// Whether the open turn is of a game with one person in it, who hosts it too.
#[must_use]
pub fn is_single_player(world: &World) -> bool {
    let Some(session) = &world.session else {
        return false;
    };
    session.origin == Origin::Files && session.game.info.flags & game_flag::SINGLE_PLAYER != 0
}

/// The base of the open turn's files, when it came from files.
#[must_use]
pub fn open_base(world: &World) -> Option<String> {
    let session = world.session.as_ref()?;
    (session.origin == Origin::Files).then(|| split(&session.name).0)
}

/// Writes the orders of the open turn, submitted or not, and what the player knows, to the folder.
///
/// # Errors
/// When the files cannot be made.
pub fn save_turn(world: &mut World, submit: bool) -> Result<(), String> {
    let Some(base) = open_base(world) else {
        return Ok(());
    };
    let Some(session) = &mut world.session else {
        return Ok(());
    };
    let game = &mut session.game;
    let history = game.history_file().map_err(|e| e.to_string())?;
    let orders = game.save_orders(submit).map_err(|e| e.to_string())?;
    let player = game.me + 1;
    world.files.write(&format!("{base}.x{player}"), orders);
    world.files.write(&format!("{base}.h{player}"), history);
    Ok(())
}

/// The files of a game in the folder.
fn game_files(world: &World, base: &str) -> Result<GameFiles, String> {
    let read = |extension: &str| world.files.read(&format!("{base}.{extension}"));
    let cant_open = |file: &str| cant_open(world, file);
    let host = read("hst").ok_or_else(|| cant_open(&format!("{base}.hst")))?;
    let universe = read("xy").ok_or_else(|| cant_open(&format!("{base}.xy")))?;
    let decoded = StarsFile::decode(&host).map_err(|e| e.to_string())?;
    let players = player_records_in(decoded.segment_blocks(decoded.latest_segment()))
        .map_err(|e| e.to_string())?
        .len();
    let turns = (1..=players)
        .map(|player| {
            read(&format!("m{player}")).ok_or_else(|| cant_open(&format!("{base}.m{player}")))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let histories = (1..=players)
        .map(|player| read(&format!("h{player}")))
        .collect();
    Ok(GameFiles {
        universe,
        host,
        turns,
        histories,
    })
}

/// What the host needs of the original: names and the computer players' starbase plans.
fn resources(world: &World) -> Result<Resources, String> {
    Resources::from_pack(world.art.pack()).map_err(|e| e.to_string())
}

/// Who gave each player's orders, as far as the folder has them, and who has turned in.
#[must_use]
pub fn orders_in(world: &World, base: &str, turns: &[Vec<u8>]) -> Vec<Option<Vec<u8>>> {
    turns
        .iter()
        .enumerate()
        .map(|(player, turn)| {
            let orders = world.files.read(&format!("{base}.x{}", player + 1))?;
            host::check_orders(turn, &orders).ok().map(|_| orders)
        })
        .collect()
}

/// Generates the next year of the game called `base` in the folder, and writes its files.
///
/// # Errors
/// When a file of the game is missing or damaged.
pub fn next_year(
    world: &mut World,
    base: &str,
    controls: &[Option<Control>],
) -> Result<Standing, String> {
    let before = game_files(world, base)?;
    let orders = orders_in(world, base, &before.turns);
    let tutorial = world.tutorial.is_running();
    let (after, standing) = host::next_year(
        &before,
        &orders,
        controls,
        seed(world),
        &resources(world)?,
        tutorial,
    )
    .map_err(|e| e.to_string())?;
    write_game(world, base, &after);
    Ok(standing)
}

/// Writes a new game's files, and removes what players of an earlier one of that name left.
fn write_new_game(world: &mut World, base: &str, files: &GameFiles) {
    for player in 1..=16 {
        for kind in ['h', 'x'] {
            world.files.remove(&format!("{base}.{kind}{player}"));
        }
    }
    write_game(world, base, files);
}

fn write_game(world: &mut World, base: &str, files: &GameFiles) {
    world
        .files
        .write(&format!("{base}.xy"), files.universe.clone());
    world
        .files
        .write(&format!("{base}.hst"), files.host.clone());
    for (player, turn) in files.turns.iter().enumerate() {
        world
            .files
            .write(&format!("{base}.m{}", player + 1), turn.clone());
    }
    let histories = files.histories.iter().enumerate();
    for (player, history) in histories.filter_map(|(p, h)| Some((p, h.as_ref()?))) {
        world
            .files
            .write(&format!("{base}.h{}", player + 1), history.clone());
    }
}

/// Makes the game a setup describes, under the name of a `.xy` file, in place of the open one. The
/// file to go on with: the turn of the one person who plays it, or the host file when several do.
///
/// # Errors
/// When a seat's race file is no good, or the game cannot be made.
pub fn create_game(world: &mut World, setup: &Setup, file: &str) -> Result<String, String> {
    let (base, _) = split(file);
    let mut rng = setup
        .after_deal
        .clone()
        .unwrap_or_else(|| Rng::randomize(seed(world)));
    let mut emblems = Vec::new();
    let mut players = Vec::new();
    for slot in &setup.slots[..setup.players()] {
        let (player, emblem) = seat(*slot, &setup.customs, &mut rng)?;
        players.push(player);
        emblems.push(emblem);
    }
    let people = players.iter().filter(|p| !p.control.is_computer()).count();
    let new = newgame::NewGame {
        name: setup.name.clone(),
        id: seed(world),
        size: setup.size,
        density: setup.density,
        start_distance: StartDistance::ALL[setup.positions.min(3)],
        clumping: setup.flags.clumping,
        random_events: !setup.flags.no_random_events,
        slow_tech: setup.flags.slow_tech,
        unlimited_minerals: setup.flags.max_minerals,
        public_scores: setup.flags.public_scores,
        computer_alliances: setup.flags.computer_alliances,
        accelerated: setup.flags.accelerated_bbs,
        tutorial_game: false,
        players,
        random_names: Vec::new(),
        victory: Some(setup.victory),
    };
    let files = host::new_game_with_rng(&new, &emblems, &mut rng, &resources(world)?)
        .map_err(|e| e.to_string())?;
    write_new_game(world, &base, &files);
    world.close();
    if people == 1 {
        let me = new.players.iter().position(|p| !p.control.is_computer());
        return Ok(format!("{base}.m{}", me.unwrap_or(0) + 1));
    }
    Ok(format!("{base}.hst"))
}

/// The player a seat holds, and the emblem they chose if any.
fn seat(
    slot: Slot,
    customs: &[crate::new_game::CustomRace],
    rng: &mut Rng,
) -> Result<(NewPlayer, Option<u8>), String> {
    let preset_player = |index: usize| {
        let preset = &presets::ALL[index];
        NewPlayer {
            race: preset.race.clone(),
            control: Control::Human,
            name: preset.name.to_string(),
            plural_name: preset.plural.to_string(),
            password: 0,
        }
    };
    Ok(match slot {
        Slot::Nobody => return Err("an empty seat".to_string()),
        Slot::Preset(EXPANSION_PLAYER) => {
            let index = usize::try_from(rng.random(7)).unwrap_or(0);
            let mut player = preset_player(index);
            player.control = Control::Computer {
                personality: Some(AiPersonality::Maid),
                skill_bits: 0,
            };
            (player, None)
        }
        Slot::Preset(index) => {
            let index = index.min(RANDOM_RACE);
            (preset_player(index), Some(presets::ALL[index].emblem))
        }
        Slot::Custom(index) => {
            let race = customs.get(index).ok_or("a race that is gone")?;
            let (player, emblem) = host::read_race(&race.bytes).map_err(|e| e.to_string())?;
            (player, Some(emblem))
        }
        Slot::Computer { kind, strength } => {
            let opponent = opponents::choose(
                (kind != RANDOM_KIND).then_some(kind),
                (strength != RANDOM_STRENGTH).then_some(strength),
                rng,
            )
            .ok_or("no such computer player")?;
            (opponent.as_player(), None)
        }
    })
}

/// Whether the tutorial's files are in the folder already.
#[must_use]
pub fn tutorial_exists(world: &World) -> bool {
    world.files.read(&format!("{TUTORIAL_BASE}.xy")).is_some()
}

/// Makes the tutorial's game afresh and opens its first turn, which starts the tutorial.
///
/// # Errors
/// When the game cannot be made.
pub fn begin_tutorial(world: &mut World) -> Result<(), String> {
    let (config, seed) = newgame::tutorial();
    let files =
        host::new_game(&config, &[], seed, &resources(world)?).map_err(|e| e.to_string())?;
    write_new_game(world, TUTORIAL_BASE, &files);
    let template = ProductionTemplate::ini_key(crate::tutorial::TEMPLATE);
    world.settings.set(&template, "");
    open_turn(world, TUTORIAL_BASE, 1, &format!("{TUTORIAL_BASE}.m1"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::art::Art;
    use stars_formats::resources::pack::Pack;

    #[test]
    fn files_are_found_whatever_their_case_and_changes_are_told_once() {
        let mut files = MemoryFiles::new();
        files.write("GAME.XY", vec![1]);
        files.write("game.m1", vec![2]);
        files.write("game.xy", vec![3]);
        assert_eq!(files.read("Game.xy"), Some(vec![3]));
        assert_eq!(files.list(), ["game.m1", "game.xy"]);
        assert_eq!(files.changed(), ["game.xy", "game.m1"]);
        assert!(files.changed().is_empty());
        files.remove("GAME.M1");
        files.remove("game.m2");
        assert_eq!(files.changed(), ["game.m1"]);
        assert_eq!(files.list(), ["game.xy"]);
    }

    #[test]
    fn the_last_turn_comes_first_among_the_recent_files_and_the_tutorial_keeps_its_name() {
        let mut world = World::new(Art::new(Pack::default()));
        for name in ["solo.m1", "GAME.M4", "tutorial.m1", "solo.m1"] {
            remember_file(&mut world, name);
        }
        assert_eq!(
            recent_files(&world),
            ["S:\\SOLO.m1", "tutorial.m1", "S:\\GAME.M4"]
        );
        assert!(!file_exists(&world, "S:\\SOLO.M1"));
        world.files.write("solo.m1", vec![1]);
        assert!(file_exists(&world, "S:\\SOLO.M1"));
    }

    #[test]
    fn patterns_match_as_dos_matched_them() {
        assert!(matches("GAME.M12", "*.m*;*.hst;*.r*"));
        assert!(matches("game.hst", "*.m*;*.hst;*.r*"));
        assert!(!matches("game.xy", "*.m*;*.hst;*.r*"));
        assert!(matches("stars.r1", "*.r?"));
        assert!(matches("game.xy", "*.*"));
        assert!(matches("readme", "*.*"));
        assert!(!matches("game.x1", "game.m?"));
        assert_eq!(split("Game.M1"), ("game".to_string(), "m1".to_string()));
    }

    #[test]
    fn a_saved_turn_keeps_how_old_its_reports_are() {
        let folder = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../fixtures/games/no-random-events/2415"
        );
        let read = |name: &str| std::fs::read(format!("{folder}/{name}")).ok();
        let (Some(universe), Some(turn), Some(history)) =
            (read("Game.xy"), read("Game.m1"), read("Game.h1"))
        else {
            return;
        };
        let open = |history: &[u8]| {
            Game::open(&TurnFiles {
                universe: &universe,
                turn: &turn,
                history: Some(history),
                orders: None,
            })
            .unwrap()
        };
        let game = open(&history);
        let seen = game.seen.clone();
        assert!(seen
            .values()
            .any(|year| *year < game.state.turn.unsigned_abs()));
        let mut world = World::new(crate::art::Art::new(
            stars_formats::resources::pack::Pack::default(),
        ));
        world.start("Game.m1".to_string(), game);
        save_turn(&mut world, false).unwrap();
        let saved = world.files.read("game.h1").unwrap();
        assert_eq!(open(&saved).seen, seen);
    }
}
