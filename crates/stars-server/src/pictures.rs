//! Pictures of the game for the homepage. The original's art is not part of this project, so they are
//! drawn from the copy of whoever runs the server, each time it starts.

use stars_client::art::Art;
use stars_client::battle::BattleWindow;
use stars_client::game::{Game, TurnFiles};
use stars_client::gfx::{Canvas, Point, Rect, SCREEN};
use stars_client::headless::Headless;
use stars_client::input::{Button, Key, Mods};
use stars_client::main_window::MainWindow;
use stars_client::multiplayer::MultiplayerWindow;
use stars_client::online::Line;
use stars_client::title::TitleScreen;
use stars_client::world::World;
use stars_core::host::{self, GameFiles, HostError, Resources};
use stars_core::newgame::{Density, NewGame, Size, StartDistance};
use stars_core::opponents;
use stars_formats::resources::pack::Pack;
use stars_protocol::{
    Access, Bond, Computer, Friend, Lobby, Me, Pace, Person, Seat, Setup, Sitter, Stage, Universe,
};

/// How many pixels wide the screen is for pictures with small letters.
const LARGE: u32 = 2048;
/// The game that is shown is always the same one, played by the computer.
const SEED: u32 = 4;
const YEARS: u32 = 54;
const PLAYERS: usize = 5;
const EXPERT: usize = 3;
/// When a ship of the battle is being hit, in milliseconds of its replay.
const HIT: f64 = 40_000.0;

#[derive(Debug, thiserror::Error)]
pub enum PictureError {
    #[error("the game to show: {0}")]
    Host(#[from] HostError),
    #[error("the turn to show: {0}")]
    Turn(#[from] stars_formats::FormatError),
    #[error("{0} is not there to be shown")]
    Missing(&'static str),
    #[error("writing a picture: {0}")]
    Png(#[from] png::EncodingError),
}

type Result<T, E = PictureError> = std::result::Result<T, E>;

/// The pictures by their names, as PNG.
pub fn draw(pack: &Pack, resources: &Resources) -> Result<Vec<(&'static str, Vec<u8>)>> {
    let mut title = Headless::new(world(pack), Box::new(TitleScreen::new()));
    let logo = png(title.draw(), Rect::new(80, 8, 960, 288))?;
    let emblem = png(title.draw(), Rect::new(220, 272, 580, 632))?;
    title.resize(LARGE);
    title.key(Key::Char('n'), alt());
    title.click(Point::new(592, 300), Button::Left, Mods::default());
    title.key(Key::Char('n'), alt());
    let race = window(&mut title)?;

    let files = played(resources)?;
    let map = png(client(pack, &files)?.draw(), Rect::new(0, 0, 1024, 768))?;

    let mut client = client(pack, &files)?;
    client.key(Key::F(4), Mods::default());
    client.click(Point::new(233, 199), Button::Left, Mods::default());
    let designer = window(&mut client)?;
    client.key(Key::Escape, Mods::default());

    let replay = BattleWindow::new(&client.world, 0).ok_or(PictureError::Missing("a battle"))?;
    client.open(Box::new(replay));
    client.click(Point::new(334, 733), Button::Left, Mods::default());
    client.wait(HIT);
    let battle = window(&mut client)?;

    title = Headless::new(world(pack), Box::new(TitleScreen::new()));
    title.resize(LARGE);
    title.world.online.lobby = Some(lobby());
    title.world.online.line = Line::Open;
    title.open(Box::new(MultiplayerWindow::new(&title.world)));
    let multiplayer = window(&mut title)?;

    Ok(vec![
        ("logo", logo),
        ("emblem", emblem),
        ("map", map),
        ("designer", designer),
        ("battle", battle),
        ("race", race),
        ("multiplayer", multiplayer),
    ])
}

fn alt() -> Mods {
    Mods {
        alt: true,
        ..Mods::default()
    }
}

fn world(pack: &Pack) -> World {
    World::new(Art::new(pack.clone()))
}

fn played(resources: &Resources) -> Result<GameFiles> {
    let players = (0..PLAYERS).filter_map(|kind| opponents::opponent(kind, EXPERT));
    let new = NewGame {
        name: "A Barefoot Jaywalk".into(),
        id: SEED,
        size: Size::ALL[1],
        density: Density::ALL[2],
        start_distance: StartDistance::ALL[1],
        players: players.map(opponents::Opponent::as_player).collect(),
        ..NewGame::default()
    };
    let mut files = host::new_game(&new, &[None; PLAYERS], SEED, resources)?;
    let (orders, controls) = (vec![None; PLAYERS], [None; PLAYERS]);
    for year in 1..=YEARS {
        (files, _) = host::next_year(&files, &orders, &controls, SEED + year, resources, false)?;
    }
    Ok(files)
}

fn client(pack: &Pack, files: &GameFiles) -> Result<Headless> {
    let mut world = world(pack);
    let game = Game::open(&TurnFiles {
        universe: &files.universe,
        turn: &files.turns[0],
        history: files.histories[0].as_deref(),
        orders: None,
    })?;
    world.start("jaywalk.m1".into(), game);
    let window = Box::new(MainWindow::new(&world));
    let mut client = Headless::new(world, window);
    client.resize(LARGE);
    Ok(client)
}

/// Made-up people and games.
fn lobby() -> Lobby {
    let person = |name: &str, online| Person {
        id: name.to_lowercase(),
        name: name.to_string(),
        online,
    };
    let taken = |name: &str, done| Seat {
        sitter: Sitter::Person(person(name, name != "Rigel")),
        done,
        dead: false,
    };
    let computer = |kind| Seat {
        sitter: Sitter::Computer(Computer {
            kind: Some(kind),
            strength: 2,
        }),
        done: true,
        dead: false,
    };
    let free = Seat {
        sitter: Sitter::Free,
        done: false,
        dead: false,
    };
    let playing = |year| Stage::Playing {
        year,
        due: None,
        busy: false,
    };
    let game = |name: &str, seats: Vec<Seat>, stage, minutes| stars_protocol::Game {
        id: name.to_string(),
        setup: Setup {
            name: name.to_string(),
            note: String::new(),
            access: Access::Public,
            pace: Pace { minutes },
            seats: seats.len(),
            universe: Universe::default(),
        },
        maker: person("Vega", true),
        seats,
        stage,
        code: None,
        invited: Vec::new(),
        made: 0,
    };
    let day = Some(24 * 60);
    let friend = |name, online, bond| Friend {
        person: person(name, online),
        bond,
    };
    let jaywalk = vec![taken("Vega", true), taken("Rigel", false), computer(0)];
    let night = vec![taken("Mira", true), taken("Altair", true), computer(4)];
    Lobby {
        me: Me {
            id: "vega".into(),
            name: "Vega".into(),
            ..Me::default()
        },
        friends: vec![
            friend("Altair", true, Bond::Friends),
            friend("Mira", true, Bond::Friends),
            friend("Rigel", false, Bond::Friends),
        ],
        games: vec![game("A Barefoot Jaywalk", jaywalk, playing(54), day)],
        invitations: Vec::new(),
        public: vec![
            game(
                "Slow Boat to Rigel",
                vec![taken("Deneb", false), free.clone(), free.clone()],
                Stage::Forming,
                day,
            ),
            game(
                "Blitz on Sunday",
                vec![taken("Bellatrix", false), free],
                Stage::Forming,
                Some(15),
            ),
        ],
        of_friends: vec![game("Night Shift", night, playing(12), None)],
    }
}

/// The window on top, by itself.
fn window(client: &mut Headless) -> Result<Vec<u8>> {
    let area = client.window().ok_or(PictureError::Missing("a window"))?;
    png(client.draw(), area)
}

/// A part of the screen, which is given in the original's pixels.
pub fn png(canvas: &Canvas, area: Rect) -> Result<Vec<u8>> {
    let scale = canvas.size().width / SCREEN.width;
    let at = |pixels: i32| (pixels * scale).unsigned_abs();
    let index = |pixels: u32| pixels as usize * 4;
    let row = index(canvas.size().width.unsigned_abs());
    let (from, to) = (index(at(area.left)), index(at(area.right)));
    let mut colors = Vec::new();
    for line in canvas
        .pixels()
        .chunks_exact(row)
        .take(at(area.bottom) as usize)
        .skip(at(area.top) as usize)
    {
        // The screen is opaque.
        for pixel in line[from..to].as_chunks::<4>().0 {
            colors.extend_from_slice(&pixel[..3]);
        }
    }
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, at(area.width()), at(area.height()));
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::High);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&colors)?;
    writer.finish()?;
    Ok(bytes)
}
