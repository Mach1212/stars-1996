//! The notes that show while a button of the mouse is held on something of the summary.

use stars_core::hab::{calc_planet_max_pop_with_starbase, pct_planet_desirability};
use stars_core::mining::minerals_mined;
use stars_core::planet::Detail;
use stars_core::population::chg_pop_from_planet_with_starbase;
use stars_core::production::starbase_hull;
use stars_core::{Fleet, Planet};

use super::super::messages::{fill, the_race};
use super::planet::reach;
use crate::game::Game;
use crate::gfx::{Canvas, Color, Font, Point, Rect, Size};
use crate::names::{environment_value, ENVIRONMENT, MINERALS};
use crate::win::look::{HILITE, TEXT};
use crate::win::popup::{Left, Popup};
use crate::win::Answer;
use crate::world::World;

const ON_SURFACE: u16 = 0x25f;
const CONCENTRATION: u16 = 0x25e;
const WIDEST_MINERAL: u16 = 0x258;
const MINING_RATE: u16 = 0x260;
const HOMEWORLD: u16 = 0x50f;
const HOMEWORLD_LEAST: u16 = 0x510;
const UNKNOWN: u16 = 0x24e;
const PLAYER: u16 = 0x25c;
const SHIP_NAME: u16 = 0x255;
const DAMAGE: u16 = 0x336;
const WIDEST_DAMAGE: u16 = 0x4fc;
const NO_SHIPS: u16 = 0x25d;
const IS_NOW: u16 = 0x24d;
const IMMUNE: u16 = 0x24f;
const TO_EFFECTS: u16 = 0x250;
const PREFER: u16 = 0x251;
const BETWEEN: u16 = 0x252;
const AND: u16 = 0x253;
const CAN_MODIFY: u16 = 0x254;
const MODIFY: u16 = 0x24c;
const ON: u16 = 0x24b;
const WITHIN: u16 = 0x247;
const TO: u16 = 0x24a;
const IF_TERRAFORMED: u16 = 0x162;
const WOULD_IMPROVE: u16 = 0x163;
const OUTSIDE_RANGE: u16 = 0x164;
const FROM_IDEAL: u16 = 0x165;
const YOUR_PEOPLE: u16 = 0x23e;
const YOUR_PEOPLE_GROW: u16 = 0x20c;
const IS: u16 = 0x249;
const THEIR_PEOPLE: u16 = 0x23f;
const ABOUT: u16 = 0x240;
const NOT_KNOWN: u16 = 0x241;
const NOBODY: u16 = 0x242;
const KILLS: u16 = 0x243;
const OF: u16 = 0x248;
const OF_YOURS: u16 = 0x244;
const OF_SETTLERS: u16 = 0x245;
const SUPPORTS: u16 = 0x246;
const OF_COLONISTS: u16 = 0x23a;
const IF_COLONIZED: u16 = 0x23d;
const IT_WOULD: u16 = 0x23c;
const SUPPORT: u16 = 0x23b;
const GROWS: u16 = 0x20d;
const NO_GROWTH: u16 = 0x20e;
const NO_DEFENSES: u16 = 0x1df;
const DEFENSES: u16 = 0x1e0;
/// The longest a player's number gets.
const WIDEST_PLAYER: &str = "Player #16";

const LINE: i32 = Font::Arial8.height();
const PLAIN: Font = Font::Arial8;
const BOLD: Font = Font::Arial8Bold;
const MARGIN: i32 = 4;
/// The homeworld's minerals never fall below this.
const LEAST_AT_HOME: u8 = 30;
const HURT: Color = Color::RED;

struct Piece {
    at: Point,
    text: String,
    font: Font,
    color: Color,
}

/// Writes a note piece by piece, the way the original measures and draws it in one routine.
struct Note {
    pieces: Vec<Piece>,
    rules: Vec<Rect>,
    x: i32,
    y: i32,
    widest: i32,
    left: Left,
}

impl Note {
    fn new() -> Self {
        Self {
            pieces: Vec::new(),
            rules: Vec::new(),
            x: MARGIN,
            y: MARGIN,
            widest: MARGIN,
            left: [None; 2],
        }
    }

    fn at(&mut self, x: i32, y: i32, text: &str, font: Font, color: Color) {
        self.pieces.push(Piece {
            at: Point::new(x, y),
            text: text.to_string(),
            font,
            color,
        });
    }

    fn centered(&mut self, middle: i32, y: i32, text: &str, font: Font) {
        self.at(middle - font.width(text) / 2, y, text, font, TEXT);
    }

    fn right(&mut self, x: i32, y: i32, text: &str, font: Font, color: Color) {
        self.at(x - font.width(text), y, text, font, color);
    }

    /// Goes on in the line.
    fn put(&mut self, text: &str, font: Font) {
        self.at(self.x, self.y, text, font, TEXT);
        self.x += font.width(text);
    }

    fn plain(&mut self, text: &str) {
        self.put(text, PLAIN);
    }

    fn bold(&mut self, text: &str) {
        self.put(text, BOLD);
    }

    fn new_line(&mut self) {
        self.widest = self.widest.max(self.x);
        self.x = MARGIN;
        self.y += LINE;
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
            if end == 0 && self.x != MARGIN {
                self.x = MARGIN;
                self.y += LINE;
                continue;
            }
            let end = if end == 0 { rest.len() } else { end };
            self.put(&rest[..end], font);
            if end == rest.len() {
                return;
            }
            rest = &rest[end..];
            self.x = MARGIN;
            self.y += LINE;
        }
    }

    /// Opens the note with what is inside its border this large.
    fn open(self, pointer: Point, inside: Size) -> Answer {
        let size = Size::new(inside.width + 2, inside.height + 2);
        Popup::leaving(
            self.left,
            pointer,
            size,
            HILITE,
            move |canvas: &mut Canvas, _| {
                for rule in &self.rules {
                    canvas.fill(*rule, TEXT);
                }
                for piece in &self.pieces {
                    canvas.text(piece.at.x, piece.at.y, &piece.text, piece.font, piece.color);
                }
            },
        )
    }

    /// Opens the note as large as what was written into it.
    fn open_fitted(mut self, pointer: Point) -> Answer {
        self.widest = self.widest.max(self.x);
        let inside = Size::new(self.widest + MARGIN, self.y + MARGIN);
        self.open(pointer, inside)
    }
}

/// A count of people as it is written: in hundreds, or a plain nought.
fn hundreds(count: i64) -> String {
    match count {
        0 => "0".to_string(),
        count => format!("{count}00"),
    }
}

/// How much of a mineral a planet has and gives, as far as the player knows.
pub fn mineral(world: &World, game: &Game, planet: &Planet, kind: usize, pointer: Point) -> Answer {
    // The original clears the numbers its notes share to "not known" before it fills them in.
    let left = if planet.detail < Detail::Scanned {
        [Some(true); 2]
    } else {
        [Some(planet.homeworld), Some(false)]
    };
    mineral_note(world, game, planet, kind, (planet.homeworld, left), pointer)
}

/// The same from a row of the report on the player's planets. The original's report leaves out
/// saying whether the planet is a homeworld, so that the note marks one by what the note shown
/// last left where that is said, whatever the planet is.
pub fn mineral_in_report(
    world: &World,
    game: &Game,
    planet: &Planet,
    kind: usize,
    pointer: Point,
) -> Answer {
    let marked = world.note_left != [false; 2];
    mineral_note(world, game, planet, kind, (marked, [None; 2]), pointer)
}

/// `home` is whether the concentration is marked as that of a homeworld, and what the note leaves
/// in the numbers the notes share.
fn mineral_note(
    world: &World,
    game: &Game,
    planet: &Planet,
    kind: usize,
    home: (bool, Left),
    pointer: Point,
) -> Answer {
    let unknown = world.text(UNKNOWN);
    let own = planet.detail == Detail::Full;
    let width = PLAIN.width(world.text(WIDEST_MINERAL)) + 8;
    let mut note = Note::new();
    note.left = home.1;
    note.centered((width - 2) / 2, MARGIN, MINERALS[kind], BOLD);
    let column = PLAIN.width(world.text(CONCENTRATION)) + MARGIN;
    let concentration = planet.min_conc[kind];
    let found = if planet.detail < Detail::Scanned || concentration == 0 {
        unknown.to_string()
    } else if home.0 {
        let least = concentration < LEAST_AT_HOME;
        let home = world.text(if least { HOMEWORLD_LEAST } else { HOMEWORLD });
        format!("{concentration}{home}")
    } else {
        concentration.to_string()
    };
    let surface = if own {
        format!("{}kT", planet.surface_min[kind])
    } else {
        unknown.to_string()
    };
    let mined = minerals_mined(planet, &game.player().race, None, None)[kind];
    let mut rows = vec![(ON_SURFACE, surface), (CONCENTRATION, found)];
    if own {
        rows.push((MINING_RATE, format!("{mined}kT/yr")));
    }
    let height = (1 + i32::try_from(rows.len()).unwrap_or(0)) * LINE + 8;
    for ((name, value), y) in rows.iter().zip((MARGIN + LINE..).step_by(LINE as usize)) {
        note.right(column, y, world.text(*name), PLAIN, TEXT);
        note.at(column, y, value, PLAIN, TEXT);
    }
    note.open(pointer, Size::new(width - 2, height - 2))
}

/// Whose something is: the race, and which player that is.
pub fn owner(world: &World, game: &Game, player: usize, pointer: Point) -> Answer {
    let name = the_race(game, player);
    let number = fill(world.text(PLAYER), &[&(player + 1).to_string()]);
    let width = BOLD.width(&name).max(BOLD.width(WIDEST_PLAYER)) + 8;
    let mut note = Note::new();
    let middle = (width - 2) / 2;
    note.centered(middle, MARGIN, &name, BOLD);
    note.centered(middle, MARGIN + LINE, &number, BOLD);
    note.open(pointer, Size::new(width - 2, 2 * LINE + 8 - 2))
}

/// A number as the Romans wrote it.
fn roman(mut number: usize) -> String {
    const MARKS: [(usize, &str); 9] = [
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];
    let mut text = String::new();
    for (worth, mark) in MARKS {
        while number >= worth {
            text.push_str(mark);
            number -= worth;
        }
    }
    text
}

/// A design's name in a list of ships. Those of another player that share a name are told apart by
/// a number after it.
fn design_name(game: &Game, owner: usize, slot: u8) -> String {
    let name = game.design_name(owner, slot).unwrap_or("").to_string();
    if owner == game.me {
        return name;
    }
    let same = |other: &u8| *other != slot && game.design_name(owner, *other) == Some(&name);
    let twins: Vec<u8> = (0..16).filter(same).collect();
    if twins.is_empty() {
        return name;
    }
    let before = twins.iter().filter(|other| **other < slot).count();
    format!("{name} ({})", roman(before + 1))
}

/// The ships of a fleet by their designs, with how many of each are hurt and how badly when the
/// fleet is the player's own.
pub fn ships(world: &World, game: &Game, fleet: &Fleet, pointer: Point) -> Answer {
    let owner = usize::try_from(fleet.owner).unwrap_or(0);
    let mine = owner == game.me;
    let stacks: Vec<_> = fleet
        .stacks
        .iter()
        .filter(|stack| stack.count > 0)
        .collect();
    let title = world.text(SHIP_NAME);
    if stacks.is_empty() {
        let mut note = Note::new();
        note.left = [Some(mine), Some(false)];
        note.at(MARGIN, MARGIN, world.text(NO_SHIPS), BOLD, TEXT);
        return note.open(pointer, Size::new(BOLD.width(title) + 16 - 2, LINE + 8 - 2));
    }
    let names: Vec<String> = stacks
        .iter()
        .map(|stack| design_name(game, owner, stack.design))
        .collect();
    let names_wide = names.iter().map(|name| PLAIN.width(name)).max();
    let names_wide = names_wide.unwrap_or(0).max(BOLD.width(title));
    let counts_wide = stacks
        .iter()
        .map(|stack| PLAIN.width(&stack.count.to_string()));
    let hurt = mine && stacks.iter().any(|stack| stack.damage_pct != 0);
    let damage_wide = if hurt {
        PLAIN.width(world.text(WIDEST_DAMAGE)) + 4
    } else {
        0
    };
    let inside = names_wide + counts_wide.max().unwrap_or(0) + 16 + damage_wide - 2;
    let mut note = Note::new();
    // Whether damage is told of, and how wide its column is.
    note.left = [Some(mine), Some(hurt)];
    note.at(MARGIN, MARGIN, title, BOLD, TEXT);
    note.right(inside - 4 - damage_wide, MARGIN, "#", BOLD, TEXT);
    if hurt {
        note.right(inside - 4, MARGIN, world.text(DAMAGE), BOLD, TEXT);
        note.rules.push(Rect::at(4, LINE + 2, inside - 8, 1));
    }
    let rows = (MARGIN + LINE..).step_by(LINE as usize);
    for ((stack, name), y) in stacks.iter().zip(&names).zip(rows) {
        let damaged = mine && (stack.damaged_pct != 0 || stack.damage_pct != 0);
        let color = if damaged { HURT } else { TEXT };
        note.at(MARGIN, y, name, PLAIN, color);
        note.right(
            inside - 4 - damage_wide,
            y,
            &stack.count.to_string(),
            PLAIN,
            color,
        );
        if damaged {
            let ships = (stack.damaged_pct * stack.count / 100).max(1);
            let percent = (stack.damage_pct / 5).max(1);
            note.right(inside - 4, y, &format!("{ships}@{percent}%"), PLAIN, color);
        }
    }
    let height = LINE + 8 + LINE * i32::try_from(stacks.len()).unwrap_or(0);
    note.open(pointer, Size::new(inside, height - 2))
}

/// Who lives on a planet, and how the player's own people would fare there.
pub fn planet(world: &World, game: &Game, planet: &Planet, pointer: Point) -> Answer {
    let race = &game.player().race;
    let name = game.planet_name(planet.id);
    let mine = game.is_mine(planet);
    let scanned = planet.detail >= Detail::Scanned;
    let mut note = Note::new();
    match planet.owner {
        Some(_) if mine => {
            note.plain(world.text(YOUR_PEOPLE));
            note.bold(name);
            note.plain(world.text(IS));
            note.bold(&hundreds(i64::from(planet.pop)));
            note.plain(".");
        }
        Some(_) => {
            note.plain(world.text(THEIR_PEOPLE));
            note.bold(name);
            if scanned {
                note.plain(world.text(ABOUT));
                note.bold(&hundreds(i64::from(planet.pop_guess.unwrap_or(0) / 100)));
            } else {
                note.plain(world.text(NOT_KNOWN));
            }
            note.plain(".");
        }
        None => {
            note.bold(name);
            note.plain(world.text(NOBODY));
        }
    }
    note.new_line();
    if !scanned {
        return note.open_fitted(pointer);
    }
    let hull = starbase_hull(planet, game.designs());
    let most = calc_planet_max_pop_with_starbase(planet, race, hull).unwrap_or(0);
    let most = if race.is_ar() && !mine { 0 } else { most };
    let value = pct_planet_desirability(planet, race);
    if value < 0 {
        note.bold(name);
        note.plain(world.text(KILLS));
        note.bold(&format!("{}.{}%", -value / 10, -value % 10));
        note.plain(world.text(OF));
        note.new_line();
        note.plain(world.text(if mine { OF_YOURS } else { OF_SETTLERS }));
        note.new_line();
    } else if most > 0 {
        if mine {
            note.bold(name);
            note.plain(world.text(SUPPORTS));
            note.new_line();
        } else {
            note.plain(world.text(IF_COLONIZED));
            note.bold(name);
            note.plain(world.text(IT_WOULD));
            note.new_line();
            note.plain(world.text(SUPPORT));
        }
        note.bold(&hundreds(i64::from(most)));
        note.plain(world.text(OF_COLONISTS));
        note.new_line();
    }
    let width = note.widest;
    if mine && value >= 0 && planet.pop < most {
        note.wrap(world.text(YOUR_PEOPLE_GROW), PLAIN, width);
        note.wrap(name, BOLD, width);
        let growth = chg_pop_from_planet_with_starbase(planet, race, hull);
        let growth = growth.map_or(0, |change| change.delta);
        let grows = if value == 0 || growth <= 0 {
            world.text(NO_GROWTH).to_string()
        } else {
            let after = planet.pop + growth;
            fill(
                world.text(GROWS),
                &[&growth.to_string(), &after.to_string()],
            )
        };
        note.wrap(&grows, PLAIN, width);
        note.new_line();
    } else if !mine && planet.owner.is_some() {
        note.wrap(name, BOLD, width);
        let defenses = match planet.defense_guess.unwrap_or(0) {
            0 => world.text(NO_DEFENSES).to_string(),
            guess => fill(
                world.text(DEFENSES),
                &[&(u32::from(guess) * 6 + 3).to_string()],
            ),
        };
        note.wrap(&defenses, PLAIN, width);
        note.new_line();
    }
    note.open_fitted(pointer)
}

/// What gravity, temperature or radiation is on a planet, what the player's race wants of it, and
/// what their technology could make of it.
pub fn environment(
    world: &World,
    game: &Game,
    planet: &Planet,
    variable: usize,
    pointer: Point,
) -> Answer {
    let race = &game.player().race;
    let scanned = planet.detail >= Detail::Scanned;
    let name = ENVIRONMENT[variable];
    let reading = |value: i8| environment_value(variable, i32::from(value));
    let now = planet.env[variable];
    let immune = race.is_immune(variable);
    let ideal = race.env_center[variable];
    let goal = reach(game, planet)[variable].filter(|goal| scanned && *goal != now);
    let mut note = Note::new();
    // What the planet has, and the least it can be made to have: "not known" is no nought.
    note.left = [
        Some(!scanned || now != 0),
        Some(goal.is_none_or(|goal| now.min(goal) != 0)),
    ];
    note.bold(name);
    note.plain(world.text(IS_NOW));
    note.bold(&if scanned {
        reading(now)
    } else {
        world.text(UNKNOWN).to_string()
    });
    note.plain(".");
    note.new_line();
    if immune {
        note.plain(world.text(IMMUNE));
        note.new_line();
        note.plain(world.text(TO_EFFECTS));
        note.plain(name);
    } else {
        note.plain(world.text(PREFER));
        note.new_line();
        note.plain(name);
        note.plain(world.text(BETWEEN));
        note.bold(&reading(race.env_min[variable]));
        note.plain(world.text(AND));
        note.bold(&reading(race.env_max[variable]));
    }
    note.plain(".");
    note.new_line();
    if let Some(goal) = goal {
        note.plain(world.text(CAN_MODIFY));
        note.new_line();
        note.plain(world.text(MODIFY));
        note.plain(name);
        note.plain(world.text(ON));
        note.bold(game.planet_name(planet.id));
        note.new_line();
        note.plain(world.text(WITHIN));
        note.bold(&reading(now.min(goal)));
        note.plain(world.text(TO));
        note.bold(&reading(now.max(goal)));
        note.plain(".");
        note.new_line();
    }
    let width = note.widest - MARGIN;
    if let Some(goal) = goal.filter(|_| !immune && now != ideal) {
        let before = pct_planet_desirability(planet, race);
        let mut changed = planet.clone();
        changed.env[variable] = goal;
        let after = pct_planet_desirability(&changed, race);
        if before < after {
            note.wrap(world.text(IF_TERRAFORMED), PLAIN, width);
            note.wrap(name, BOLD, width);
            note.wrap(world.text(TO), PLAIN, width);
            note.wrap(&reading(goal), BOLD, width);
            note.wrap(world.text(WOULD_IMPROVE), PLAIN, width);
            note.wrap(&format!("{after}%.  "), BOLD, width);
        }
    }
    if scanned && !immune && now != ideal {
        let (low, high) = (race.env_min[variable], race.env_max[variable]);
        let (text, off) = if now < low {
            (OUTSIDE_RANGE, i32::from(low) - i32::from(now))
        } else if now > high {
            (OUTSIDE_RANGE, i32::from(now) - i32::from(high))
        } else {
            (FROM_IDEAL, (i32::from(now) - i32::from(ideal)).abs())
        };
        note.wrap(&fill(world.text(text), &[&off.to_string()]), PLAIN, width);
    }
    if note.x > MARGIN {
        note.y += LINE;
    }
    note.open_fitted(pointer)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_breaks_its_lines_between_words() {
        let mut note = Note::new();
        let width = PLAIN.width("one two");
        note.wrap("one two three", PLAIN, width);
        let texts: Vec<&str> = note
            .pieces
            .iter()
            .map(|piece| piece.text.as_str())
            .collect();
        assert_eq!(texts, ["one two ", "three"]);
        assert_eq!(note.y, MARGIN + LINE);
    }

    #[test]
    fn twins_are_numbered_as_the_romans_did() {
        assert_eq!(roman(1), "I");
        assert_eq!(roman(4), "IV");
        assert_eq!(roman(14), "XIV");
    }
}
