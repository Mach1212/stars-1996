//! A planet's face: what it is worth, who lives there, its environment and its minerals.

use stars_core::ai::colonise::pct_planet_opt_value;
use stars_core::hab::pct_planet_desirability;
use stars_core::mining::{minerals_mined, remote_mines};
use stars_core::planet::Detail;
use stars_core::terraform::{optimal_env, terraform_targets, Intent};
use stars_core::Planet;
use stars_formats::resources::Name;
use stars_formats::task;

use super::fill;
use crate::game::Game;
use crate::gfx::{Canvas, Color, Font, Point, Rect};
use crate::names::{environment_value, ENVIRONMENT, MINERALS};
use crate::win::look::{FACE, HILITE, SHADOW, TEXT};
use crate::world::{Session, World};

const VALUE: u16 = 0x21f;
const VALUE_SHORT: u16 = 0x21e;
const POPULATION: u16 = 0x21d;
const POPULATION_SHORT: u16 = 0x21c;
const UNINHABITED: u16 = 0x220;
/// How many people somebody else's planet seems to have: a sign, and the number in hundreds.
const GUESS: u16 = 0x21b;
const NO_GUESS: u16 = 0x4e1;
const CURRENT: u16 = 0x225;
const CURRENT_SHORT: u16 = 0x1b8;
const YEARS: u16 = 0x222;
const YEARS_SHORT: u16 = 0x221;
/// The widest reading there is room for at the right of the bars.
const WIDEST_READING: u16 = 0x223;
const OLD: &str = " old";
const UNIT: &str = "kT";
const SHORT_ENVIRONMENT: [&str; 3] = ["Grav", "Temp", "Rad"];
/// The sheet of small marks cut out of one color, and the one of a starbase in it.
const MARKS_SHEET: u16 = 199;
const STARBASE: Rect = Rect::at(0, 12, 13, 16);
const UNKNOWN: &str = "UnknownPlanetBmp";

const LINE: i32 = Font::Arial8.height();
const BOLD: Font = Font::Arial8Bold;
const PLAIN: Font = Font::Arial8;
/// The font of the numbers below the minerals.
const SCALE: Font = Font::Small;

/// Gravity, temperature and radiation: the range a race lives in, and the marks on it.
const RANGES: [Color; 3] = [Color::DARK_BLUE, Color::DARK_RED, Color::DARK_GREEN];
const MARKS: [Color; 3] = [Color::BLUE, Color::RED, Color::GREEN];
/// The minerals: their names, what lies on the surface, and what a year's mining adds to it.
const NAMES: [Color; 3] = [Color::BLUE, Color::DARK_GREEN, Color::YELLOW];
const ON_SURFACE: [Color; 3] = [Color::BLUE, Color::GREEN, Color::YELLOW];
const MINED: [Color; 3] = [Color::DARK_BLUE, Color::DARK_GREEN, Color::DARK_YELLOW];
const GOOD: Color = Color::DARK_GREEN;
const BAD: Color = Color::RED;
const FAIR: Color = Color::DARK_YELLOW;
/// A report older than this many years is written in red.
const STALE: i32 = 5;

/// `a * b / c`, rounded to the nearest whole as Windows does it.
fn scaled(a: i32, b: i32, c: i32) -> i32 {
    (a * b + c / 2).div_euclid(c)
}

/// Where the parts of a planet's face are in the pane.
#[derive(Debug, Clone, Copy)]
pub struct Layout {
    pub body: Rect,
    /// The left and right edges of the bars.
    pub left: i32,
    pub right: i32,
    /// How high one bar is.
    pub row: i32,
    /// Whether the pane is too narrow for whole words.
    pub short: bool,
}

impl Layout {
    #[must_use]
    pub fn new(body: Rect, world: &World) -> Self {
        let readings = PLAIN.width(world.text(WIDEST_READING)) + 6;
        let labels = BOLD.width(ENVIRONMENT[1]) + 6;
        let short = labels * 4 > body.right;
        let labels = if short {
            BOLD.width(SHORT_ENVIRONMENT[1]) + 6
        } else {
            labels
        };
        Self {
            body,
            left: body.left + labels,
            right: body.right - readings,
            row: ((body.height() - LINE * 4 - 2) / 6 + 1) & !1,
            short,
        }
    }

    /// The top of the box with gravity, temperature and radiation.
    #[must_use]
    pub const fn environment(&self) -> i32 {
        self.body.top + 2 * LINE
    }

    /// The top of the box with the minerals.
    #[must_use]
    pub const fn minerals(&self) -> i32 {
        self.environment() + 3 * self.row + LINE / 2
    }
}

/// How much of each mineral a year's mining brings up: the planet's own mines, or the player's
/// fleets that mine a planet nobody owns from orbit.
#[must_use]
pub fn mined(game: &Game, planet: &Planet) -> [i32; 3] {
    let race = &game.player().race;
    if game.is_mine(planet) {
        return minerals_mined(planet, race, None, None);
    }
    let mut sum = [0; 3];
    if planet.owner.is_some() {
        return sum;
    }
    let here = u16::try_from(planet.id).ok();
    let miners = game.own_fleets().filter(|fleet| {
        let mines = fleet.waypoints.first().map(|first| first.task);
        fleet.orbiting == here && mines == Some(task::REMOTE_MINING)
    });
    for fleet in miners {
        let mines = remote_mines(game.designs(), &fleet.stacks);
        if mines > 0 {
            let more = minerals_mined(planet, race, Some(mines), None);
            sum.iter_mut()
                .zip(more)
                .for_each(|(sum, more)| *sum += more);
        }
    }
    sum
}

/// What the player's technology can bring gravity, temperature and radiation to, where it can
/// change them at all.
#[must_use]
pub fn reach(game: &Game, planet: &Planet) -> [Option<i8>; 3] {
    let player = game.player();
    terraform_targets(planet, &player.race, player.research.levels, Intent::Help)
}

fn with_commas(number: i64) -> String {
    let digits = number.to_string();
    let mut text = String::new();
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text
}

/// How far apart the numbers below the minerals are, for a scale that ends at `most`.
fn scale_step(most: i32, room: i32) -> i32 {
    let widest = SCALE.width(&most.to_string());
    let count = (room / (widest / 2 + widest)).max(1);
    let step = most / count;
    let round = |to: i32, by: i32| (step + to - 1) / to * by;
    let step = match most {
        ..500 => round(50, 10),
        500..1000 => round(50, 50),
        1000..2500 => round(100, 100),
        2500..7500 => round(250, 250),
        7500..15000 => round(500, 500),
        _ => round(1000, 1000),
    };
    step.max(1)
}

pub fn draw_unknown(canvas: &mut Canvas, body: Rect, world: &World) {
    let image = world.art.image(&Name::Text(UNKNOWN.to_string()));
    let left = (body.width() - 64) / 2 + body.left;
    let top = (body.height() - 64) / 2 + body.top;
    let paper = |color: Color| if color == Color::WHITE { FACE } else { color };
    canvas.image_with(&image, image.area(), Rect::at(left, top, 64, 64), paper);
}

pub fn draw(canvas: &mut Canvas, body: Rect, world: &World, session: &Session, planet: &Planet) {
    let layout = Layout::new(body, world);
    let top = body.top + 2;
    if planet.starbase {
        let to = Rect::at(
            body.right - 22,
            top + 2,
            STARBASE.width(),
            STARBASE.height(),
        );
        let sheet = world.art.image(&Name::Id(MARKS_SHEET));
        let mark = (*sheet).clone().without(Color::WHITE);
        canvas.image_with(&mark, STARBASE, to, |_| Color::YELLOW);
    }
    draw_value(canvas, &layout, world, session, planet);
    draw_people(canvas, &layout, world, session, planet);
    draw_age(canvas, &layout, world, session, planet);
    draw_environment(canvas, &layout, session, planet);
    draw_minerals(canvas, &layout, session, planet);
}

fn is_scanned(planet: &Planet) -> bool {
    planet.detail >= Detail::Scanned
}

fn draw_value(
    canvas: &mut Canvas,
    layout: &Layout,
    world: &World,
    session: &Session,
    planet: &Planet,
) {
    if !is_scanned(planet) {
        return;
    }
    let player = session.game.player();
    let (left, top) = (layout.left, layout.body.top + 2);
    let label = world.text(if layout.short { VALUE_SHORT } else { VALUE });
    let mut x = left + canvas.text(left, top, label, BOLD, TEXT);
    let value = pct_planet_desirability(planet, &player.race);
    let color = if value >= 0 { GOOD } else { BAD };
    x += canvas.text(x, top, &format!("{value}%"), BOLD, color);
    let reached = optimal_env(planet, &player.race, player.research.levels);
    let best = pct_planet_opt_value(planet, &player.race, reached);
    if !layout.short && best > value {
        let color = match best {
            11.. => GOOD,
            1..=10 => FAIR,
            _ => color,
        };
        canvas.text(x, top, &format!(" ({best}%)"), BOLD, color);
    }
}

/// Who lives on the planet, at the right: how many, and below that whose they are when they are
/// not the player's.
fn draw_people(
    canvas: &mut Canvas,
    layout: &Layout,
    world: &World,
    session: &Session,
    planet: &Planet,
) {
    let game = &session.game;
    let (right, top) = (layout.right, layout.body.top + 2);
    let label = world.text(if layout.short {
        POPULATION_SHORT
    } else {
        POPULATION
    });
    let Some(owner) = planet.owner else {
        canvas.text_right(right, top, world.text(UNINHABITED), BOLD, TEXT);
        return;
    };
    if planet.detail == Detail::Full {
        let people = with_commas(i64::from(planet.pop) * 100);
        canvas.text_right(right, top, &format!("{label}{people}"), BOLD, TEXT);
        return;
    }
    if is_scanned(planet) {
        let hundreds = planet.pop_guess.unwrap_or(0) / 100;
        let people = match hundreds {
            0 => world.text(NO_GUESS).to_string(),
            hundreds => fill(world.text(GUESS), &["\u{b1}", &hundreds.to_string()]),
        };
        canvas.text_right(right, top, &format!("{label}{people}"), BOLD, TEXT);
    }
    let whose = game.race_name(usize::try_from(owner).unwrap_or(0), true);
    canvas.text_right(right, top + LINE - 2, &whose, BOLD, BAD);
}

fn draw_age(
    canvas: &mut Canvas,
    layout: &Layout,
    world: &World,
    session: &Session,
    planet: &Planet,
) {
    let game = &session.game;
    let seen = game.seen.get(&planet.id).copied().unwrap_or(0);
    let age = i32::from(game.state.turn) - i32::from(seen);
    let text = match (age, layout.short) {
        (0, false) => world.text(CURRENT).to_string(),
        (0, true) => world.text(CURRENT_SHORT).to_string(),
        (age, true) => fill(world.text(YEARS_SHORT), &[&age.to_string()]),
        (age, false) => {
            let years = fill(world.text(YEARS), &[&age.to_string()]);
            format!("{years}{}{OLD}", if age > 1 { "s" } else { "" })
        }
    };
    let color = if age > STALE { BAD } else { TEXT };
    let top = layout.body.top + LINE;
    canvas.text(layout.left, top, &text, BOLD, color);
}

/// A box sunk into the pane and filled with black, `height` high within its edges.
fn sunk_box(canvas: &mut Canvas, layout: &Layout, top: i32, height: i32) {
    let (left, right) = (layout.left, layout.right);
    canvas.fill(Rect::at(left, top, right - left, 1), SHADOW);
    canvas.fill(
        Rect::at(left + 1, top + 1, right - left - 2, height - 1),
        Color::BLACK,
    );
    canvas.fill(Rect::at(left, top, 1, height), SHADOW);
    canvas.fill(Rect::at(right - 1, top + 1, 1, height), HILITE);
    canvas.fill(Rect::at(left, top + height, right - left, 1), HILITE);
}

fn draw_environment(canvas: &mut Canvas, layout: &Layout, session: &Session, planet: &Planet) {
    let (left, right, row) = (layout.left, layout.right, layout.row);
    let top = layout.environment();
    sunk_box(canvas, layout, top, 3 * row);
    for line in 1..3 {
        canvas.fill(
            Rect::at(left + 2, top + line * row, right - left - 4, 1),
            SHADOW,
        );
    }
    let game = &session.game;
    let race = &game.player().race;
    let reach = reach(game, planet);
    let width = right - left - 4;
    let across = |value: i8| left + 2 + scaled(i32::from(value), width, 100);
    let names = if layout.short {
        SHORT_ENVIRONMENT
    } else {
        ENVIRONMENT
    };
    for (variable, y) in (0..3).zip((top..).step_by(usize::try_from(row).unwrap_or(1))) {
        let text_top = y + (row - LINE) / 2;
        canvas.text_right(left - 2, text_top, names[variable], BOLD, TEXT);
        if !race.is_immune(variable) {
            let (low, high) = (race.env_min[variable], race.env_max[variable]);
            let wide = scaled(i32::from(high) - i32::from(low), width, 100);
            canvas.fill(
                Rect::at(across(low), y + 2, wide, row - 3),
                RANGES[variable],
            );
        }
        if !is_scanned(planet) {
            continue;
        }
        let now = planet.env[variable];
        let reading = environment_value(variable, i32::from(now));
        canvas.text(right + 2, text_top, &reading, PLAIN, TEXT);
        let ink = MARKS[variable];
        let first = planet.env_orig.unwrap_or(planet.env)[variable];
        let arm = (row / 4 - 1).max(2);
        let cross = Point::new(across(first), y + row / 2);
        canvas.fill(Rect::at(cross.x - arm, cross.y, 2 * arm + 1, 1), ink);
        canvas.fill(Rect::at(cross.x, cross.y - arm, 1, 2 * arm + 1), ink);
        let middle = draw_diamond(canvas, across(now), y + 3, y + row - 3, ink);
        if reach.iter().any(Option::is_some) {
            let to = reach[variable].unwrap_or(now);
            let (from, to) = (across(now.min(to)), across(now.max(to)));
            canvas.fill(Rect::at(from, middle, to - from + 1, 1), ink);
        }
    }
}

/// The outline of a diamond with its top at a place, down to `bottom`. Says where its middle is.
fn draw_diamond(canvas: &mut Canvas, x: i32, top: i32, bottom: i32, ink: Color) -> i32 {
    let (mut x, mut top, mut bottom, mut wide) = (x, top, bottom, 1);
    loop {
        canvas.fill(Rect::at(x, top, 1, 1), ink);
        canvas.fill(Rect::at(x + wide - 1, top, 1, 1), ink);
        top += 1;
        if top > bottom {
            return top - 1;
        }
        canvas.fill(Rect::at(x, bottom, 1, 1), ink);
        canvas.fill(Rect::at(x + wide - 1, bottom, 1, 1), ink);
        (x, bottom, wide) = (x - 1, bottom - 1, wide + 2);
    }
}

/// A diamond filled with one color, its top at a place.
fn fill_diamond(canvas: &mut Canvas, x: i32, top: i32, bottom: i32, ink: Color) {
    let (mut x, mut top, mut bottom, mut wide) = (x, top, bottom, 1);
    loop {
        canvas.fill(Rect::at(x, top, wide, 1), ink);
        top += 1;
        if top > bottom {
            return;
        }
        canvas.fill(Rect::at(x, bottom, wide, 1), ink);
        (x, bottom, wide) = (x - 1, bottom - 1, wide + 2);
    }
}

fn draw_minerals(canvas: &mut Canvas, layout: &Layout, session: &Session, planet: &Planet) {
    let (left, right, row) = (layout.left, layout.right, layout.row);
    let top = layout.minerals();
    sunk_box(canvas, layout, top, 3 * row + 2);
    let most = session.view.mineral_scale.max(1);
    let room = right - left - 3;
    let across = |amount: i32| i64::from(room) * i64::from(amount.clamp(0, most)) / i64::from(most);
    let across = |amount: i32| i32::try_from(across(amount)).unwrap_or(0);
    let step = scale_step(most, room);
    let below = top + 3 * row + 4;
    for number in (0..=most / step).map(|at| at * step) {
        let x = left + across(number);
        canvas.fill(Rect::at(x, top + 2, 1, 3 * row - 1), HILITE);
        let text = number.to_string();
        canvas.text(x - SCALE.width(&text) / 2, below, &text, SCALE, TEXT);
    }
    canvas.text_right(left - 4, below, UNIT, SCALE, TEXT);
    let mined = mined(&session.game, planet);
    let text_top = (row - LINE) / 2 + 2;
    for (mineral, y) in (0..3).zip((top..).step_by(usize::try_from(row).unwrap_or(1))) {
        let name = MINERALS[mineral];
        let name = if layout.short { &name[..4] } else { name };
        canvas.text_right(left - 2, y + text_top, name, BOLD, NAMES[mineral]);
        let surface = planet.surface_min[mineral];
        let after = surface.saturating_add(mined[mineral]);
        let bar = |amount: i32| Rect::new(left + 1, y + 4, left + across(amount) + 1, y + row - 1);
        canvas.fill(bar(after), MINED[mineral]);
        if after > most {
            canvas.text(right, y + text_top, "+", BOLD, TEXT);
        }
        canvas.fill(bar(surface), ON_SURFACE[mineral]);
        if is_scanned(planet) {
            let found = i32::from(planet.min_conc[mineral]).min(100);
            let x = left + 1 + scaled(found, room - 8, 100);
            fill_diamond(canvas, x, y + 4, y + row - 2, ON_SURFACE[mineral]);
            fill_diamond(canvas, x + 1, y + 4, y + row - 2, MINED[mineral]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_get_commas_between_their_thousands() {
        assert_eq!(with_commas(841_900), "841,900");
        assert_eq!(with_commas(800), "800");
        assert_eq!(with_commas(1_000_000), "1,000,000");
    }

    #[test]
    fn the_scale_has_round_steps() {
        assert_eq!(scale_step(5000, 497), 500);
        assert_eq!(scale_step(100, 497), 10);
        assert_eq!(scale_step(30000, 497), 3000);
    }
}
