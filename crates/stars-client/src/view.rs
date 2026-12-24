//! What the player is looking at in the main window.

use stars_core::browser::Place;
use stars_core::movement::Point;

use crate::game::Game;
use crate::world::Settings;

/// The names under which `STARS.INI` keeps what the map shows: the mode with a bit for everything
/// that is on, the designs and classes of ships that are let through, whose minefields show, how well
/// scanners are taken to work, the zoom as a digit from 1, and whether the toolbar shows.
const MODE: &str = "ScanModeV25";
const DESIGNS: &str = "ScanFilterV25";
const CLASSES: &str = "ScanEFilterV25";
const MINEFIELDS: &str = "ScanMines";
const COVERAGE: &str = "ScanRadar";
const ZOOM: &str = "ScanZoom";
const TOOLBAR: &str = "Toolbar";
const LAYOUT: &str = "Layout";
/// The most kT the mineral bars show, which is 5000 unless it is one the original can show.
const MINERAL_SCALE: &str = "MineralScale";
const SCALE: i32 = 5000;
/// The bits of the mode above its lowest four, which are the mode itself.
const ADD_WAYPOINTS: u16 = 0x10;
const SHOW_COVERAGE: u16 = 0x20;
const SHOW_MINEFIELDS: u16 = 0x40;
const FLEET_PATHS: u16 = 0x80;
const IDLE_FLEETS: u16 = 0x100;
const FILTER_DESIGNS: u16 = 0x200;
const PLANET_NAMES: u16 = 0x400;
const FILTER_CLASSES: u16 = 0x800;
const SHIP_COUNTS: u16 = 0x1000;
const PLAYER_COLORS: u16 = 0x2000;

/// Whose orders the panes at the left show: one of the player's own planets or fleets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Planet(i16),
    /// By [`stars_core::fleet::Fleet::word`].
    Fleet(u16),
}

/// Something on the map.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Object {
    Planet(i16),
    /// By [`stars_core::fleet::Fleet::word`].
    Fleet(u16),
    /// A minefield, packet, wormhole or trader, by its number with its kind and owner.
    Thing(u16),
    /// A place where nothing is.
    Space(Point),
}

/// What the map shows of the planets, in the order of the toolbar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MapMode {
    #[default]
    Normal,
    SurfaceMinerals,
    Concentrations,
    Value,
    Population,
    NoPlayers,
}

impl MapMode {
    pub const ALL: [Self; 6] = [
        Self::Normal,
        Self::SurfaceMinerals,
        Self::Concentrations,
        Self::Value,
        Self::Population,
        Self::NoPlayers,
    ];
}

/// How the panes of the main window are divided.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Layout {
    /// The map on all of the right.
    Large,
    /// The map above the summary of what is selected.
    #[default]
    Medium,
    /// As the medium one, with narrower tiles.
    Small,
}

/// What the next press on a planet of the map sets for the commanded planet, instead of selecting it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Aim {
    /// Where its mass driver throws packets.
    MassDriver,
    /// Where ships built there are sent.
    Route,
}

/// A dialog of the main window that a report asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wanted {
    /// The production queue of the commanded planet.
    Production,
    /// The cargo of the commanded fleet and of the planet it is at, or else of space.
    Cargo,
    /// The recording of a battle, by its place among those of the year.
    Recording(usize),
}

/// The percentages the map can be shown at.
pub const ZOOMS: [i32; 9] = [25, 38, 50, 75, 100, 125, 150, 200, 400];

#[derive(Debug, Clone, PartialEq)]
pub struct View {
    pub command: Command,
    /// The waypoint of the commanded fleet that its orders are shown of.
    pub waypoint: usize,
    /// What is selected on the map.
    pub selected: Object,
    /// What the buttons of the commanded planet's tiles wait for the map to tell.
    pub aim: Option<Aim>,
    /// What a report asks the main window to open.
    pub wanted: Option<Wanted>,
    pub mode: MapMode,
    /// An index into [`ZOOMS`].
    pub zoom: usize,
    /// The point in the middle of the map.
    pub center: Point,
    /// A place the map is asked to show, moving no further than it has to. The map takes it.
    pub reveal: Option<Point>,
    pub add_waypoints: bool,
    pub coverage: bool,
    /// How well scanners are taken to work, in percent.
    pub coverage_percent: i32,
    pub fleet_paths: bool,
    pub planet_names: bool,
    pub ship_counts: bool,
    pub idle_fleets: bool,
    /// Whether only fleets with some of [`Self::designs`] are shown of the player's own.
    pub filter_designs: bool,
    /// A bit for each of the player's ship designs.
    pub designs: u16,
    /// The same for others' ships, by class.
    pub filter_classes: bool,
    pub classes: u8,
    /// Whose minefields are shown: a bit each for the player's, friends', neutrals' and enemies'.
    pub minefields: u8,
    pub player_colors: bool,
    pub toolbar: bool,
    pub layout: Layout,
    /// Which message is shown, or nothing before the first.
    pub message: Option<usize>,
    /// Whether filtered messages are shown too.
    pub filtered_messages: bool,
    /// The most kT the mineral bars show.
    pub mineral_scale: i32,
    /// Where the Technology Browser is among the parts, while it is open.
    pub browser: Option<Place>,
}

/// The arrangement of the panes the player left, and whether the toolbar shows.
#[must_use]
pub fn arrangement(settings: &Settings) -> (Layout, bool) {
    let layout = match settings.get::<i32>(LAYOUT).unwrap_or(1) {
        ..=0 => Layout::Large,
        1 => Layout::Medium,
        _ => Layout::Small,
    };
    (layout, settings.get::<u16>(TOOLBAR).unwrap_or(1) != 0)
}

impl View {
    /// What is shown when a game is opened: the player's home, or whatever they still have.
    #[must_use]
    pub fn new(game: &Game) -> Self {
        let home = game.player().home.and_then(|id| game.planet(id));
        let home = home.filter(|p| game.is_mine(p));
        let planet = home.or_else(|| game.own_planets().next());
        let command = match (planet, game.own_fleets().next()) {
            (Some(planet), _) => Command::Planet(planet.id),
            (None, Some(fleet)) => Command::Fleet(fleet.word()),
            (None, None) => Command::Planet(-1),
        };
        let selected = match command {
            Command::Planet(id) => Object::Planet(id),
            Command::Fleet(word) => Object::Fleet(word),
        };
        let mut view = Self {
            command,
            waypoint: 0,
            selected,
            aim: None,
            wanted: None,
            mode: MapMode::default(),
            zoom: 4,
            center: Point::new(1400, 1400),
            reveal: None,
            add_waypoints: false,
            coverage: true,
            coverage_percent: 100,
            fleet_paths: true,
            planet_names: false,
            ship_counts: false,
            idle_fleets: false,
            filter_designs: false,
            designs: u16::MAX,
            filter_classes: false,
            classes: u8::MAX,
            minefields: 0xf,
            player_colors: false,
            toolbar: true,
            layout: Layout::default(),
            message: crate::main_window::first_message(game),
            filtered_messages: false,
            mineral_scale: SCALE,
            browser: None,
        };
        if let Some(at) = view.position(game, selected) {
            view.center = at;
        }
        view
    }

    /// Where something is on the map.
    #[must_use]
    pub fn position(&self, game: &Game, object: Object) -> Option<Point> {
        game.position_of(object)
    }

    /// Takes up what the player had the map show the last time.
    pub fn recall(&mut self, settings: &Settings) {
        let number = |name: &str, otherwise: u16| settings.get(name).unwrap_or(otherwise);
        let mut mode = number(MODE, SHOW_COVERAGE | SHOW_MINEFIELDS | FLEET_PATHS);
        self.designs = number(DESIGNS, 0);
        // A mode there is none of puts everything back, the chosen designs too.
        if usize::from(mode & 0xc00f) >= MapMode::ALL.len() {
            (mode, self.designs) = (0, 0);
        }
        self.mode = MapMode::ALL[usize::from(mode & 0xf)];
        let on = |bit: u16| mode & bit != 0;
        self.add_waypoints = on(ADD_WAYPOINTS);
        self.coverage = on(SHOW_COVERAGE);
        self.fleet_paths = on(FLEET_PATHS);
        self.idle_fleets = on(IDLE_FLEETS);
        self.filter_designs = on(FILTER_DESIGNS);
        self.planet_names = on(PLANET_NAMES);
        self.filter_classes = on(FILTER_CLASSES);
        self.ship_counts = on(SHIP_COUNTS);
        self.player_colors = on(PLAYER_COLORS);
        self.classes = number(CLASSES, 0).to_le_bytes()[0];
        let fields = number(MINEFIELDS, 0xf).to_le_bytes()[0] & 0xf;
        self.minefields = if on(SHOW_MINEFIELDS) { fields } else { 0 };
        let coverage: i32 = settings.get(COVERAGE).unwrap_or(100);
        self.coverage_percent = if (0..=100).contains(&coverage) {
            coverage
        } else {
            100
        };
        self.zoom = match number(ZOOM, 4) {
            zoom @ 1..=9 => usize::from(zoom) - 1,
            _ => 4,
        };
        let scale: i32 = settings.get(MINERAL_SCALE).unwrap_or(SCALE);
        self.mineral_scale = if (100..=30000).contains(&scale) {
            scale
        } else {
            SCALE
        };
        (self.layout, self.toolbar) = arrangement(settings);
    }

    /// Keeps what the map shows for the next time.
    pub fn remember(&self, settings: &mut Settings) {
        let mode = MapMode::ALL.iter().position(|mode| *mode == self.mode);
        let bits = [
            (self.add_waypoints, ADD_WAYPOINTS),
            (self.coverage, SHOW_COVERAGE),
            (self.minefields != 0, SHOW_MINEFIELDS),
            (self.fleet_paths, FLEET_PATHS),
            (self.idle_fleets, IDLE_FLEETS),
            (self.filter_designs, FILTER_DESIGNS),
            (self.planet_names, PLANET_NAMES),
            (self.filter_classes, FILTER_CLASSES),
            (self.ship_counts, SHIP_COUNTS),
            (self.player_colors, PLAYER_COLORS),
        ];
        let on = bits.iter().filter(|(on, _)| *on);
        let mode = on.fold(
            u16::try_from(mode.unwrap_or(0)).unwrap_or(0),
            |mode, bit| mode | bit.1,
        );
        settings.set(MODE, mode);
        settings.set(DESIGNS, self.designs);
        settings.set(CLASSES, self.classes);
        settings.set(MINEFIELDS, self.minefields);
        settings.set(COVERAGE, self.coverage_percent);
        settings.set(ZOOM, self.zoom + 1);
        settings.set(TOOLBAR, u8::from(self.toolbar));
        settings.set(MINERAL_SCALE, self.mineral_scale);
        settings.set(LAYOUT, self.layout as u8);
    }

    /// Shows things as another view did, whatever is commanded and selected.
    pub fn look_like(&mut self, other: &Self) {
        let look = other.clone();
        *self = Self {
            command: self.command,
            waypoint: self.waypoint,
            selected: self.selected,
            aim: self.aim,
            wanted: self.wanted,
            center: self.center,
            reveal: self.reveal,
            message: self.message,
            filtered_messages: self.filtered_messages,
            ..look
        };
    }

    /// Takes command of one of the player's planets or fleets, and selects it on the map.
    pub fn take_command(&mut self, command: Command) {
        // Waypoints are no longer added once a planet is commanded instead of a fleet.
        if let (Command::Fleet(_), Command::Planet(_)) = (self.command, command) {
            self.add_waypoints = false;
        }
        self.command = command;
        self.waypoint = 0;
        self.aim = None;
        self.selected = match command {
            Command::Planet(id) => Object::Planet(id),
            Command::Fleet(word) => Object::Fleet(word),
        };
    }
}
