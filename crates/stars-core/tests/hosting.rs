//! Hosting from whole files, as a server does it.

use stars_core::ai::{AiPersonality, Control};
use stars_core::host::{check_orders, new_game, next_year, read_race, HostError, Resources};
use stars_core::newgame::{stock_race, NewGame, NewPlayer};
use stars_core::race::{Prt, Race};
use stars_core::rng::Rng;
use stars_core::save::race_file;
use stars_core::GameState;
use stars_formats::{
    FileHeader, FileType, LogRecord, LogRecordType, OrderLog, PasswordChange, StarsFile,
};

const SEED: u32 = 1996;

#[test]
fn the_opening_scan_precedes_super_stealth_cloaking() {
    let random = &stars_core::presets::ALL[6];
    let setup = NewGame {
        size: stars_core::Size::Tiny,
        start_distance: stars_core::StartDistance::Close,
        random_events: false,
        public_scores: true,
        players: vec![
            NewPlayer {
                name: random.name.into(),
                plural_name: random.plural.into(),
                ..NewPlayer::human(random.race.clone())
            };
            6
        ],
        random_names: (0..24).map(|i| format!("Name{i}")).collect(),
        ..NewGame::default()
    };
    let files = new_game(
        &setup,
        &[Some(random.emblem); 6],
        184_047_046,
        &Resources::default(),
    )
    .unwrap();
    let opening = StarsFile::decode(&files.turns[2]).unwrap();
    let (mut state, _) = GameState::from_file(&StarsFile::decode(&files.host).unwrap());
    state.apply_universe(&stars_formats::Universe::decode(&files.universe).unwrap());
    assert_eq!(state.players[0].race.prt(), Some(Prt::Ss));
    assert_eq!(state.players[2].race.prt(), Some(Prt::Joat));
    let index = state.fleets.iter().position(|f| f.owner == 0).unwrap();
    let target = &state.fleets[index];
    assert!(stars_formats::fleet_records(&opening)
        .iter()
        .any(|f| f.owner == 0 && f.id == target.id && f.mass == Some(0)));
    assert_eq!(stars_core::visibility::view(&state, 2).fleet(index), None);
}

#[test]
fn tutorial_keeps_the_template_emblem_and_skips_wizard_storage() {
    let Some(path) = std::env::var_os("STARS_EXE") else {
        return;
    };
    let pack = stars_formats::resources::pack::Pack::from_original(
        &std::fs::read(path).unwrap(),
        Vec::new(),
    )
    .unwrap();
    let (setup, seed) = stars_core::newgame::tutorial();
    let files = new_game(&setup, &[], seed, &Resources::from_pack(&pack).unwrap()).unwrap();
    let host = StarsFile::decode(&files.host).unwrap();
    let (state, _) = GameState::from_file(&host);
    assert_eq!(state.players[0].logo, stars_core::presets::ALL[0].emblem);
    let orders = stars_formats::waypoint_records(&host);
    assert_eq!(orders.len(), 10);
    assert!(orders.iter().all(|order| order.flags() == 0x10));
}

#[test]
fn equal_x_planets_are_thinned_in_the_original_order() {
    use stars_core::{Density, Size, StartDistance};
    let setup = NewGame {
        size: Size::Tiny,
        density: Density::Normal,
        start_distance: StartDistance::Moderate,
        id: 12345,
        ..NewGame::default()
    };
    let files = new_game(&setup, &[Some(1)], 12345, &Resources::default()).unwrap();
    let xy = stars_formats::Universe::decode(&files.universe).unwrap();
    let planet = &xy.planets_resolved()[18];
    assert_eq!((planet.x, planet.y, planet.name_index), (1183, 1048, 290));
    assert_eq!(xy.game().unwrap().start_distance, 1);
}

#[test]
fn random_opponents_draw_strength_before_kind() {
    let mut rng = Rng::randomize(SEED);
    let opponent = stars_core::opponents::choose(None, None, &mut rng).unwrap();
    let mut expected = Rng::randomize(SEED);
    let level = usize::try_from(expected.random(4)).unwrap();
    let kind = usize::try_from(expected.random(6)).unwrap();
    assert_eq!((opponent.level, opponent.personality), (level, kind));
}

fn game() -> NewGame {
    let computer = Control::Computer {
        personality: Some(AiPersonality::Robotoid),
        skill_bits: 1,
    };
    NewGame {
        players: vec![
            NewPlayer::human(stock_race(Prt::Joat)),
            NewPlayer::human(stock_race(Prt::He)),
            NewPlayer {
                control: computer,
                ..NewPlayer::human(stock_race(Prt::Joat))
            },
        ],
        ..NewGame::default()
    }
}

/// A `.x` file with these records for one player's `.m` file.
fn orders(turn: &[u8], records: Vec<LogRecord>) -> Vec<u8> {
    let turn = StarsFile::decode(turn).unwrap();
    let of = &turn.latest_segment().header;
    let mut log = OrderLog::new(0, [0; 11]);
    log.records = records;
    let header = FileHeader::new(of.game_id, FileType::Orders, of.player, of.turn, 0);
    log.to_file(&header).unwrap()
}

#[test]
fn a_pack_supplies_the_host_without_the_executable() {
    use stars_formats::resources::pack::Pack;
    let Some(path) = std::env::var_os("STARS_EXE") else {
        return;
    };
    let pack = Pack::from_original(&std::fs::read(path).unwrap(), Vec::new()).unwrap();
    let loaded = Pack::from_bytes(&pack.to_bytes()).unwrap();
    let resources = Resources::from_pack(&loaded).unwrap();
    let mut setup = game();
    setup.players.push(setup.players[2].clone());
    let files = new_game(&setup, &[], SEED, &resources).unwrap();
    let (state, _) = GameState::from_file(&StarsFile::decode(&files.host).unwrap());
    let names = loaded.race_names().unwrap();
    let mut rng = Rng::randomize(SEED);
    let name = &names[usize::try_from(rng.random(24)).unwrap()];
    assert_eq!(&state.players[2].name, name);
    assert!(state.players[2].plural_name.is_empty());
    assert_ne!(state.players[2].name, state.players[3].name);
    let (next, _) = next_year(&files, &[], &[], SEED, &resources, false).unwrap();
    let (after, _) = GameState::from_file(&StarsFile::decode(&next.host).unwrap());
    assert!(
        after.designs[2].iter().filter(|d| d.is_starbase()).count()
            > state.designs[2].iter().filter(|d| d.is_starbase()).count()
    );
}

#[test]
fn initial_computer_marker_scan_stops_at_the_second_human() {
    let mut setup = game();
    setup.players.insert(1, setup.players[2].clone());
    let files = new_game(&setup, &[], SEED, &Resources::default()).unwrap();
    let (state, _) = GameState::from_file(&StarsFile::decode(&files.host).unwrap());
    assert_ne!(state.players[1].password, u32::MAX);
    assert_ne!(state.players[1].password, 0);
    assert_eq!(state.players[3].password, u32::MAX);
}

#[test]
fn turns_are_under_the_password_of_the_race_until_an_order_changes_it() {
    let mut setup = game();
    setup.players[0].password = 5;
    let resources = Resources::default();
    let files = new_game(&setup, &[], SEED, &resources).unwrap();
    let passwords = |turns: &[Vec<u8>]| {
        [0, 1].map(|player| {
            let turn = StarsFile::decode(&turns[player]).unwrap();
            GameState::from_file(&turn).0.players[player].password
        })
    };
    assert_eq!(passwords(&files.turns), [5, 0]);
    let change = LogRecord::change_password(PasswordChange { salt: 6 });
    let orders = [Some(orders(&files.turns[0], vec![change])), None, None];
    let (next, _) = next_year(&files, &orders, &[], SEED, &resources, false).unwrap();
    assert_eq!(passwords(&next.turns), [6, 0]);
}

#[test]
fn years_go_by() {
    let resources = Resources::default();
    let mut files = new_game(&game(), &[Some(7), None, None], SEED, &resources).unwrap();
    assert_eq!(files.turns.len(), 3);
    // No computer has submitted orders yet.
    assert!(matches!(files.histories.as_slice(), [None, None, None]));
    let base_picture = |files: &stars_core::host::GameFiles| {
        let (state, _) = GameState::from_file(&StarsFile::decode(&files.host).unwrap());
        state.designs[0]
            .iter()
            .find(|d| d.is_starbase())
            .unwrap()
            .picture
    };
    assert_eq!(base_picture(&files), 8);
    for year in 1..=5 {
        let (next, standing) = next_year(
            &files,
            &[None, None, None],
            &[None; 3],
            SEED,
            &resources,
            false,
        )
        .unwrap();
        assert_eq!(base_picture(&next), 136);
        let h = StarsFile::decode(next.histories[2].as_ref().unwrap()).unwrap();
        assert_eq!((h.header.player, h.header.turn), (2, year - 1));
        assert_eq!((standing.turn, standing.dead.len()), (year, 0));
        files = next;
    }
    let (state, _) = GameState::from_file(&StarsFile::decode(&files.host).unwrap());
    assert_eq!(state.players[0].logo, 7);
    let planets = |owner| {
        state
            .planets
            .iter()
            .filter(|p| p.owner == Some(owner))
            .count()
    };
    assert_eq!((planets(0), planets(1)), (1, 1));
}

/// Who sends nothing finds each year behind those not played yet, in one file, until there are
/// orders for the last of them.
#[test]
fn years_not_played_stay_in_the_file() {
    let resources = Resources::default();
    let mut files = new_game(&game(), &[], SEED, &resources).unwrap();
    let year = |files: &_, sent: &[_]| {
        let made = next_year(files, sent, &[], SEED, &resources, false);
        made.unwrap().0
    };
    let turns = |file: &[u8]| {
        let file = StarsFile::decode(file).unwrap();
        let years = file.segments.iter().map(|year| &year.header);
        years.map(|h| (h.turn, h.flag_multi)).collect::<Vec<_>>()
    };
    let first = files.turns[0].clone();
    for _ in 0..2 {
        let mine = orders(&files.turns[1], Vec::new());
        files = year(&files, &[None, Some(mine)]);
    }
    let missed = &files.turns[0];
    assert_eq!(turns(missed), [(0, true), (1, false), (2, false)]);
    assert_eq!(
        missed[18..first.len()],
        first[18..],
        "the first is only marked"
    );
    assert_eq!(turns(&files.turns[1]), [(2, false)]);
    assert_eq!(
        turns(&files.turns[2]),
        [(2, false)],
        "a computer always sends"
    );
    let mine = orders(&files.turns[0], Vec::new());
    assert_eq!(turns(&year(&files, &[Some(mine)]).turns[0]), [(3, false)]);
}

#[test]
fn a_computer_player_takes_over() {
    let resources = Resources::default();
    let files = new_game(&game(), &[], SEED, &resources).unwrap();
    let computer = Control::Computer {
        personality: Some(AiPersonality::Cyber),
        skill_bits: 2,
    };
    let (next, _) = next_year(
        &files,
        &[None, None, None],
        &[None, Some(computer)],
        SEED,
        &resources,
        false,
    )
    .unwrap();
    assert!(matches!(
        next.histories.as_slice(),
        [None, Some(_), Some(_)]
    ));
    let h = StarsFile::decode(next.histories[1].as_ref().unwrap()).unwrap();
    assert!(h.blocks.iter().any(|b| b.type_id == 41));
    let (state, _) = GameState::from_file(&StarsFile::decode(&next.host).unwrap());
    assert_eq!(state.players[1].control, computer);
    assert_eq!(state.players[0].control, Control::Human);
}

#[test]
fn orders_have_to_be_for_the_turn() {
    let resources = Resources::default();
    let files = new_game(&game(), &[], SEED, &resources).unwrap();
    let mine = orders(&files.turns[0], Vec::new());
    assert!(check_orders(&files.turns[0], &mine).is_ok());
    let theirs = check_orders(&files.turns[1], &mine);
    assert!(matches!(theirs, Err(HostError::OtherTurn)));
    let (next, _) = next_year(&files, &[Some(mine.clone())], &[], SEED, &resources, false).unwrap();
    let late = check_orders(&next.turns[0], &mine);
    assert!(matches!(late, Err(HostError::OtherTurn)));
}

/// The original plays such a file as well, and leaves its orders out.
#[test]
fn a_computers_file_of_another_year_does_not_stop_the_game() {
    let resources = Resources::default();
    let first = new_game(&game(), &[Some(7), None, None], SEED, &resources).unwrap();
    let year = |files| {
        let controls = [None; 3];
        let made = next_year(files, &[], &controls, SEED, &resources, false);
        made.unwrap()
    };
    let (mut second, _) = year(&first);
    second.turns[2].clone_from(&first.turns[2]);
    let (_, standing) = year(&second);
    assert_eq!(standing.turn, 2);
}

#[test]
fn a_race_may_not_cost_too_much() {
    let mut race = stock_race(Prt::Joat);
    let read = |race: &Race| read_race(&race_file(race, "Human", "Humans", 3).unwrap());
    let (player, emblem) = read(&race).unwrap();
    assert_eq!((&player.race, emblem), (&race, 3));
    race.pct_ideal_growth = 20;
    race.env_max = [-1; 3];
    assert!(matches!(read(&race), Err(HostError::TooGood(_))));
    assert!(read_race(b"no race").is_err());
}

/// Whatever a player sends, the year is made.
#[test]
fn nonsense_does_not_stop_a_year() {
    let resources = Resources::default();
    let files = new_game(&game(), &[], SEED, &resources).unwrap();
    let mut rng = Rng::randomize(SEED);
    let mut roll = |n: i16| usize::try_from(rng.random(n)).unwrap();
    for round in 0..150 {
        let records = (0..40).map(|_| {
            let kind = [
                1, 2, 3, 4, 5, 10, 11, 23, 24, 25, 27, 29, 30, 33, 34, 35, 36, 37, 38, 40, 42, 43,
                44, 46,
            ];
            let kind = LogRecordType::from_id(kind[roll(24)]);
            let small = roll(3) > 0;
            let data = (0..roll(30)).map(|_| if small { roll(4) } else { roll(256) });
            LogRecord {
                record_type: kind,
                data: data.map(|n| u8::try_from(n).unwrap()).collect(),
            }
        });
        let sent = orders(&files.turns[0], records.collect());
        let year = next_year(&files, &[Some(sent)], &[], SEED, &resources, false);
        assert!(year.is_ok(), "round {round}: {year:?}");
    }
}
