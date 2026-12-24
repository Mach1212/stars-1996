//! What a message says: the original's wording, with what its `\` codes stand for put in.

use stars_core::message::Message;
use stars_core::parts::part;
use stars_core::startup::FIRST_STARBASE_SLOT;

use crate::game::Game;
use crate::names::{environment_value, ENVIRONMENT, MINEFIELDS};
use crate::world::World;

/// The kinds of cargo, and what follows a quantity of each.
const CARGO: [&str; 6] = [
    "Ironium",
    "Boranium",
    "Germanium",
    "Colonists",
    "Fuel",
    "Resources",
];
const UNITS: [&str; 6] = ["kT", "kT", "kT", "00", "mg", "% "];
const CHANGES: [&str; 2] = ["decreased", "increased"];
/// The first of the six fields of research, and of the kinds of things in space.
const FIELDS: u16 = 0x54;
const THINGS: u16 = 0x4d3;
const FLEET: u16 = 0x4d9;
/// How long a design's name can be in the name of a fleet.
const LONGEST: usize = 28;

/// The arguments of a message, taken one after the other. One that is missing counts as zero.
struct Arguments<'a>(std::slice::Iter<'a, i16>);

impl Arguments<'_> {
    fn next(&mut self) -> i16 {
        self.0.next().copied().unwrap_or(0)
    }

    fn peek(&self) -> i16 {
        self.0.as_slice().first().copied().unwrap_or(0)
    }

    /// A number in two arguments, the lower half first.
    fn long(&mut self) -> i32 {
        let low = i32::from(self.next().cast_unsigned());
        low | i32::from(self.next()) << 16
    }
}

/// The text of one of the year's messages.
#[must_use]
pub fn wording(world: &World, game: &Game, message: &Message) -> String {
    fill(
        world,
        game,
        world.art.pack().message(message.id),
        &message.params,
    )
}

/// A text of the original with its codes replaced by what the arguments say.
#[must_use]
pub fn fill(world: &World, game: &Game, pattern: &str, arguments: &[i16]) -> String {
    let mut arguments = Arguments(arguments.iter());
    let mut text = String::new();
    // The kind of cargo last named, which says what a quantity is counted in.
    let mut cargo = None;
    let mut letters = pattern.chars();
    while let Some(letter) = letters.next() {
        if letter != '\\' {
            text.push(letter);
            continue;
        }
        let Some(code) = letters.next() else { break };
        match code {
            'e' => text.push_str(named(&ENVIRONMENT, arguments.next())),
            'E' => {
                let [value, variable] = arguments.next().to_le_bytes();
                text.push_str(&environment_value(variable.into(), value.into()));
            }
            'I' => text.push_str(named(&CHANGES, arguments.next())),
            'i' => text.push_str(&arguments.next().to_string()),
            'u' => text.push_str(&arguments.next().cast_unsigned().to_string()),
            'L' | 'l' => text.push_str(&race(game, arguments.next(), code == 'L')),
            'Z' => text.push_str(&races(world, game, arguments.next().cast_unsigned())),
            'S' => {
                let from = usize::try_from(arguments.next()).unwrap_or(0);
                if from != game.me {
                    text.push_str(&format!(" of {} origin", game.race_name(from, false)));
                }
            }
            'm' => {
                let kind = arguments.next();
                cargo = Some(kind);
                text.push_str(named(&CARGO, kind));
            }
            'M' => text.push_str(named(&MINEFIELDS, arguments.next())),
            'P' => text.push_str(&percent(arguments.next())),
            'p' => text.push_str(game.planet_name(arguments.next() & 0x7fff)),
            'X' => {
                arguments.next();
            }
            'F' => text.push_str(&lost_fleet(world, game, arguments.next().cast_unsigned())),
            's' => text.push_str(&fleet(world, game, arguments.next())),
            'j' => text.push_str(world.text(FIELDS.wrapping_add_signed(arguments.next()))),
            'k' => {
                let category = arguments.next().cast_unsigned();
                let item = usize::try_from(arguments.next()).unwrap_or(usize::MAX);
                text.push_str(part(category, item).map_or("", |part| part.name));
            }
            'g' => text.push_str(&thing(world, game, arguments.next())),
            'G' => text.push_str(world.text(THINGS.wrapping_add_signed(arguments.next()))),
            'n' => text.push_str(&place(world, game, &mut arguments)),
            'o' => text.push_str(&fleet_or_planet(world, game, arguments.next())),
            'O' => {
                let owner = usize::from(arguments.next().cast_unsigned() >> 9 & 0xf);
                text.push_str(&game.race_name(owner, false));
            }
            'U' | 'V' | 'v' => {
                text.push_str(&arguments.long().to_string());
                if code == 'V' {
                    cargo = Some(arguments.peek());
                }
                if code != 'v' {
                    let unit = cargo.and_then(|kind| UNITS.get(usize::try_from(kind).ok()?));
                    text.push_str(unit.unwrap_or(&""));
                }
            }
            'z' => text.push_str(&design(game, arguments.next())),
            other => text.push(other),
        }
    }
    text
}

fn named<'a>(names: &[&'a str], which: i16) -> &'a str {
    let name = usize::try_from(which).ok().and_then(|at| names.get(at));
    name.copied().unwrap_or("")
}

/// A race as an argument asks for it: its number, whether all of its people are meant, whether "the"
/// goes before it, and the verb that follows.
fn race(game: &Game, argument: i16, capital: bool) -> String {
    let player = usize::from(argument.cast_unsigned() & 0xf);
    let (plural, the) = (argument & 0x10 != 0, argument & 0x20 != 0);
    let verb = usize::from(argument.cast_unsigned() >> 6 & 3);
    let name = game.race_name(player, plural);
    let named = game.state.players.get(player);
    if named.is_none_or(|player| player.name.is_empty()) {
        return format!("{name}{}", ["", " has", " is", ""][verb]);
    }
    let article = match (the, capital) {
        (false, _) => "",
        (true, true) => "The ",
        (true, false) => "the ",
    };
    format!("{article}{name}{}", ["", " have", " are", ""][verb])
}

/// The races a bit each stands for: one by its name, several as a list.
fn races(world: &World, game: &Game, mask: u16) -> String {
    let among = (0..game.state.players.len().min(16)).filter(|player| mask & 1 << player != 0);
    let names: Vec<String> = among
        .map(|player| race(game, 0x30 | player as i16, false))
        .collect();
    match names.split_last() {
        None => String::new(),
        Some((only, [])) => only.clone(),
        Some((last, others)) => format!("{}{}{last}", others.join(", "), world.text(AND)),
    }
}

const AND: u16 = 0x253;

/// A share in hundredths of a percent. Below ten percent the original writes what is left of a
/// percent after the point as it is, without a zero before a single digit.
fn percent(hundredths: i16) -> String {
    let whole = hundredths / 100;
    if whole >= 10 {
        format!("{whole}%")
    } else {
        format!("{whole}.{}%", hundredths - whole * 100)
    }
}

fn fleet(world: &World, game: &Game, word: i16) -> String {
    game.fleet_name(word.cast_unsigned(), &world.art)
}

fn thing(world: &World, game: &Game, word: i16) -> String {
    game.thing_name(word.cast_unsigned(), &world.art)
}

fn fleet_or_planet(world: &World, game: &Game, word: i16) -> String {
    if word < 0 {
        fleet(world, game, word)
    } else {
        game.planet_name(word).to_string()
    }
}

/// A place: a thing after -2, a planet or a fleet after -1, and otherwise where it is in space.
fn place(world: &World, game: &Game, arguments: &mut Arguments) -> String {
    match arguments.next() {
        -2 => thing(world, game, arguments.next()),
        -1 => fleet_or_planet(world, game, arguments.next()),
        x => format!("Space ({x}, {})", arguments.next()),
    }
}

/// A fleet of the player's that is gone, named by what is left of it in one word: its number, the
/// design most of its ships were of, and whether there were others.
fn lost_fleet(world: &World, game: &Game, word: u16) -> String {
    let slot = (word >> 9 & 0xf) as u8;
    let design = game.design_name(game.me, slot).map(|name| {
        let name: String = name.chars().take(LONGEST).collect();
        if word & 0x2000 == 0 {
            name
        } else {
            format!("{name}+")
        }
    });
    let design = design.unwrap_or_else(|| world.text(FLEET).to_string());
    format!("{design} #{}", (word & 0x1ff) + 1)
}

/// A design by its owner and its place among the owner's, starbases after the ships, with "the"
/// and the owner's race before it when that is somebody else.
fn design(game: &Game, word: i16) -> String {
    let word = word.cast_unsigned();
    let (owner, slot) = (word >> 5, (word & 0x1f) as u8);
    let slot = if slot >= 16 {
        slot - 16 + FIRST_STARBASE_SLOT
    } else {
        slot
    };
    let name = game.design_name(owner.into(), slot).unwrap_or("");
    if usize::from(owner) == game.me {
        name.to_string()
    } else {
        let whose = race(game, (0x20 | owner & 0xf).cast_signed(), false);
        format!("{whose} {name}")
    }
}
