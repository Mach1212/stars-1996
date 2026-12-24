//! The notes that show while a button of the mouse is held on something in a tile.

use stars_core::hab::{calc_planet_max_pop_with_starbase, pct_planet_desirability};
use stars_core::mining::minerals_mined;
use stars_core::population::chg_pop_from_planet_with_starbase;
use stars_core::production::starbase_hull;
use stars_core::resources::{max_factories, max_mines, max_operable_factories, max_operable_mines};
use stars_core::Planet;

use super::controls::{BOLD, LINE, PLAIN};
use super::status::{resources, NONE};
use super::ui::{Ctx, Info};
use crate::game::Game;
use crate::gfx::{Canvas, Font, Point, Size};
use crate::names::MINERALS;
use crate::win::look::{HILITE, TEXT};
use crate::win::popup::{Left, Popup};
use crate::win::text::fill;
use crate::win::Answer;
use crate::world::World;

const ON_SURFACE: u16 = 0x25f;
const CONCENTRATION: u16 = 0x25e;
const WIDEST_MINERAL: u16 = 0x258;
const MINING_RATE: u16 = 0x260;
const HOMEWORLD: u16 = 0x50f;
const HOMEWORLD_LEAST: u16 = 0x510;
const AMOUNT: u16 = 0x36b;
const YOU_HAVE: u16 = 0xc9;
const NO_FACTORIES: u16 = 0x4dc;
const NO_MINES: u16 = 0x4dd;
const RESOURCE_INFO: u16 = 0x22d;
const GENERATES: u16 = 0xe9;
const ORGANIC_SCANNER: u16 = 0x4df;
const TARGET_HINT: u16 = 0x189;
const YOUR_POPULATION: u16 = 0x23e;
const IS: u16 = 0x249;
const KILLS: u16 = 0x243;
const OF: u16 = 0x248;
const EACH_TURN: u16 = 0x244;
const SUPPORTS: u16 = 0x246;
const OF_COLONISTS: u16 = 0x23a;
const GROWS: u16 = 0x20d;
const NO_GROWTH: u16 = 0x20e;
const ZIP_TITLE: u16 = 0x261;
const ZIP_LINES: [u16; 4] = [0x239, 0x238, 0x237, 0x236];
/// The names of the built-in orders and what they do: QuikLoad, QuikDrop, WaitLoad and Clear.
const ZIP_ORDERS: [(u16, u16); 4] = [
    (0x232, 0x233),
    (0x234, 0x235),
    (0x230, 0x231),
    (0x22e, 0x22f),
];
/// How wide a note is that wraps its text.
const WRAPPED: i32 = 200;
const HINT: i32 = 180;
const MARGIN: i32 = 4;
/// The homeworld's minerals never fall below this.
const LEAST_AT_HOME: u8 = 30;

struct Piece {
    at: Point,
    text: String,
    font: Font,
}

/// Writes a note piece by piece, the way the original measures and draws it in one routine.
struct Note {
    pieces: Vec<Piece>,
    x: i32,
    y: i32,
    widest: i32,
    left: Left,
}

impl Note {
    fn new(y: i32) -> Self {
        Self {
            pieces: Vec::new(),
            x: MARGIN,
            y,
            widest: MARGIN,
            left: [None; 2],
        }
    }

    fn at(&mut self, x: i32, y: i32, text: &str, font: Font) {
        self.pieces.push(Piece {
            at: Point::new(x, y),
            text: text.to_string(),
            font,
        });
    }

    fn centered(&mut self, middle: i32, y: i32, text: &str, font: Font) {
        self.at(middle - font.width(text) / 2, y, text, font);
    }

    /// Goes on in the line.
    fn put(&mut self, text: &str, font: Font) {
        self.at(self.x, self.y, text, font);
        self.x += font.width(text);
    }

    fn plain(&mut self, text: &str) {
        self.put(text, PLAIN);
    }

    fn bold(&mut self, text: &str) {
        self.put(text, BOLD);
    }

    fn new_line(&mut self, lines: i32) {
        self.widest = self.widest.max(self.x);
        self.x = MARGIN;
        self.y += lines;
    }

    /// Goes on in the line and breaks it between words where it gets wider than `width`.
    fn wrap(&mut self, text: &str, font: Font, width: i32) {
        let mut rest = text;
        loop {
            let room = width - (self.x - MARGIN);
            let fits = |part: &str| font.width(part.trim_end_matches(' ')) <= room;
            let mut end = rest.len();
            while !fits(&rest[..end]) && end > 0 {
                let words = rest[..end].trim_end_matches(' ');
                end = words.rfind(' ').map_or(0, |space| space + 1);
            }
            let whole = end == rest.len();
            if end == 0 && self.x != MARGIN {
                self.new_line(LINE);
                continue;
            }
            let part = if end == 0 { rest } else { &rest[..end] };
            let part = if whole || end == 0 {
                part
            } else {
                part.trim_end_matches(' ')
            };
            self.put(part, font);
            self.widest = self.widest.max(self.x);
            if whole || end == 0 {
                return;
            }
            rest = rest[end..].trim_start_matches(' ');
            self.new_line(LINE);
        }
    }

    fn open(self, pointer: Point, size: Size) -> Answer {
        let size = Size::new(size.width + 2, size.height + 2);
        Popup::leaving(
            self.left,
            pointer,
            size,
            HILITE,
            move |canvas: &mut Canvas, _| {
                for piece in &self.pieces {
                    canvas.text(piece.at.x, piece.at.y, &piece.text, piece.font, TEXT);
                }
            },
        )
    }

    /// Opens a note as high as what was written into it and a line more, with a title over the
    /// middle of it less its margins.
    fn open_wrapped(mut self, pointer: Point, title: Option<&str>) -> Answer {
        self.widest = self.widest.max(self.x);
        let size = Size::new(self.widest + MARGIN, self.y + LINE + 2);
        if let Some(title) = title {
            self.centered((size.width - 2 * MARGIN) / 2, 2, title, BOLD);
        }
        self.open(pointer, size)
    }
}

fn mineral(ctx: &Ctx, planet: &Planet, kind: usize, pointer: Point) -> Answer {
    let width = PLAIN.width(ctx.text(WIDEST_MINERAL)) + 8;
    let mut note = Note::new(MARGIN);
    note.left = [Some(planet.homeworld), Some(false)];
    note.centered((width - 2) / 2, MARGIN, MINERALS[kind], BOLD);
    let column = PLAIN.width(ctx.text(CONCENTRATION)) + MARGIN;
    let race = &ctx.game.player().race;
    let mined = minerals_mined(planet, race, None, None)[kind];
    let concentration = planet.min_conc[kind];
    let mut found = concentration.to_string();
    if planet.homeworld {
        let least = concentration < LEAST_AT_HOME;
        found += ctx.text(if least { HOMEWORLD_LEAST } else { HOMEWORLD });
    }
    let rows = [
        (
            ON_SURFACE,
            fill(ctx.text(AMOUNT), &[&planet.surface_min[kind]]),
        ),
        (CONCENTRATION, found),
        (MINING_RATE, format!("{mined}kT/yr")),
    ];
    for (row, (name, value)) in (1..).zip(rows) {
        let y = MARGIN + row * LINE;
        let name = ctx.text(name);
        note.at(column - PLAIN.width(name), y, name, PLAIN);
        note.at(column, y, &value, PLAIN);
    }
    note.open(pointer, Size::new(width - 2, 4 * LINE + 8 - 2))
}

/// How many mines or factories one of the player's planets has, may have and can staff.
#[must_use]
pub fn industry(
    world: &World,
    game: &Game,
    planet: &Planet,
    factories: bool,
    pointer: Point,
) -> Answer {
    let (one, many) = if factories {
        ("Factory", "Factories")
    } else {
        ("Mine", "Mines")
    };
    let width = WRAPPED - 8;
    let title = format!("{one} Info");
    let mut note = Note::new(2 + LINE + 4);
    let race = &game.player().race;
    let (have, most, worked) = if factories {
        (
            planet.factories,
            max_factories(planet, race),
            max_operable_factories(planet, race, false),
        )
    } else {
        (
            planet.mines,
            max_mines(planet, race),
            max_operable_mines(planet, race, false),
        )
    };
    note.left = [Some(have != 0), Some(worked != 0)];
    if race.is_ar() {
        let text = world.text(if factories { NO_FACTORIES } else { NO_MINES });
        note.wrap(text, PLAIN, width);
        return note.open_wrapped(pointer, Some(&title));
    }
    let count = |count: i16| format!("{count} {}", if count == 1 { one } else { many });
    let said = [
        count(have),
        game.planet_name(planet.id).to_string(),
        count(most),
        worked.to_string(),
    ];
    for (step, said) in (0..).zip(said) {
        note.wrap(world.text(YOU_HAVE + step), PLAIN, width);
        note.wrap(&said, BOLD, width);
    }
    note.wrap(world.text(YOU_HAVE + 4), PLAIN, width);
    note.open_wrapped(pointer, Some(&title))
}

/// What one of the player's planets makes in a year, and what research leaves of it.
#[must_use]
pub fn resource(world: &World, game: &Game, planet: &Planet, pointer: Point) -> Answer {
    let width = WRAPPED - 8;
    let mut note = Note::new(2 + LINE + 4);
    let (made, left) = resources(game, planet);
    note.left = [Some(left != 0), None];
    let research = match made - left {
        0 => world.text(NONE).to_string(),
        research => research.to_string(),
    };
    note.wrap(game.planet_name(planet.id), BOLD, width);
    note.wrap(world.text(GENERATES), PLAIN, width);
    note.wrap(&made.to_string(), BOLD, width);
    note.wrap(world.text(GENERATES + 1), PLAIN, width);
    note.wrap(&research, BOLD, width);
    note.wrap(world.text(GENERATES + 2), PLAIN, width);
    if made != left {
        note.wrap(world.text(GENERATES + 3), PLAIN, width);
        note.wrap(&left.to_string(), BOLD, width);
        note.wrap(world.text(GENERATES + 4), PLAIN, width);
        if game.player().race.is_ar() {
            note.wrap(world.text(GENERATES + 5), PLAIN, width);
        }
    }
    note.open_wrapped(pointer, Some(world.text(RESOURCE_INFO)))
}

/// The people of one of the player's own planets: how many it holds and how they will fare.
fn population(ctx: &Ctx, planet: &Planet, pointer: Point) -> Answer {
    let race = &ctx.game.player().race;
    let name = ctx.game.planet_name(planet.id);
    let hundreds = |count: i32| match count {
        0 => "0".to_string(),
        count => format!("{count}00"),
    };
    let mut note = Note::new(MARGIN);
    note.plain(ctx.text(YOUR_POPULATION));
    note.bold(name);
    note.plain(ctx.text(IS));
    note.bold(&hundreds(planet.pop));
    note.plain(".");
    note.new_line(LINE);
    let hull = starbase_hull(planet, ctx.game.designs());
    let most = calc_planet_max_pop_with_starbase(planet, race, hull).unwrap_or(0);
    let value = pct_planet_desirability(planet, race);
    if value < 0 {
        note.bold(name);
        note.plain(ctx.text(KILLS));
        note.bold(&format!("{}.{}%", -value / 10, -value % 10));
        note.plain(ctx.text(OF));
        note.new_line(LINE);
        note.plain(ctx.text(EACH_TURN));
        note.new_line(LINE);
    } else if most > 0 {
        note.bold(name);
        note.plain(ctx.text(SUPPORTS));
        note.new_line(LINE);
        note.bold(&hundreds(most));
        note.plain(ctx.text(OF_COLONISTS));
        note.new_line(LINE);
    }
    if value >= 0 && planet.pop < most {
        let width = note.widest;
        note.wrap(ctx.text(YOUR_POPULATION), PLAIN, width);
        note.wrap(name, BOLD, width);
        let growth = chg_pop_from_planet_with_starbase(planet, race, hull);
        let growth = growth.map_or(0, |change| change.delta);
        let grows = if value == 0 || growth <= 0 {
            ctx.text(NO_GROWTH).to_string()
        } else {
            fill(ctx.text(GROWS), &[&growth, &(planet.pop + growth)])
        };
        note.wrap(&grows, PLAIN, width);
        note.new_line(LINE);
    }
    let size = Size::new(note.widest + MARGIN, note.y + MARGIN);
    note.open(pointer, size)
}

fn hint(text: &str, pointer: Point) -> Answer {
    let mut note = Note::new(2);
    note.wrap(text, PLAIN, HINT - 8);
    note.open_wrapped(pointer, None)
}

fn zip_orders(ctx: &Ctx, pointer: Point) -> Answer {
    let mut note = Note::new(MARGIN + LINE);
    for line in ZIP_LINES {
        note.plain(ctx.text(line));
        note.new_line(LINE);
    }
    note.y += LINE;
    for (row, (name, does)) in ZIP_ORDERS.into_iter().enumerate() {
        note.bold(ctx.text(name));
        note.plain(ctx.text(does));
        note.new_line(if row == 3 { LINE } else { LINE + LINE / 2 });
    }
    let size = Size::new(note.widest + MARGIN, note.y + MARGIN);
    note.centered(size.width / 2 + 1, MARGIN, ctx.text(ZIP_TITLE), BOLD);
    note.open(pointer, size)
}

/// Opens the note about something on a tile, at the pointer on the screen.
#[must_use]
pub fn open(ctx: &Ctx, info: Info, pointer: Point) -> Answer {
    let planet = ctx.planet();
    match (info, planet) {
        (Info::Mineral(kind), Some(planet)) => mineral(ctx, planet, kind, pointer),
        (Info::Mines, Some(planet)) => industry(ctx.world, ctx.game, planet, false, pointer),
        (Info::Factories, Some(planet)) => industry(ctx.world, ctx.game, planet, true, pointer),
        (Info::Resources, Some(planet)) => resource(ctx.world, ctx.game, planet, pointer),
        (Info::Population, Some(planet)) => population(ctx, planet, pointer),
        (Info::Scanner, Some(_)) if ctx.game.player().race.is_ar() => {
            hint(ctx.text(ORGANIC_SCANNER), pointer)
        }
        (Info::Target, _) => hint(ctx.text(TARGET_HINT), pointer),
        (Info::ZipOrders, _) => zip_orders(ctx, pointer),
        _ => Answer::Nothing,
    }
}
