//! The Planet Summary Report: the player's own planets.

use stars_core::parts::Builder;
use stars_core::production::{eta, item, EtaMark};
use stars_core::startup::FIRST_STARBASE_SLOT;
use stars_core::{Planet, ShipDesign};

use super::columns::{
    with_commas, Align, At, Cell, Key, AT_MOST, MINERAL_INK, NOTHING, OVER, POOR, SELECTED,
};
use crate::art::Art;
use crate::game::Game;
use crate::gfx::{Color, Font};
use crate::view::{Command, View};
use crate::win::look::TEXT;

/// The column of the defenses.
pub const DEFENSES: usize = 8;

/// The widest figures of the Value and Resources columns, which their first figure ends at.
const FULL_VALUE: u16 = 0x458;
const FULL_RESOURCES: u16 = 0x45a;
const QUEUE_EMPTY: u16 = 0x32b;
const UP_TO: u16 = 0x509;
const AS_NEEDED: u16 = 0x323;
/// The ink of a starbase that holds cargo, of one that does not, of a mass driver and of a stargate.
const DOCK: Color = Color::YELLOW;
const FORT: Color = Color::DARK_BLUE;
const DRIVER: Color = Color::PURPLE;
const GATE: Color = Color::DARK_GREEN;

/// The ids of the planets listed, in the order of their numbers.
pub fn rows(game: &Game) -> Vec<u32> {
    game.own_planets()
        .filter(|p| p.detail.is_full())
        .filter_map(|p| u32::try_from(p.id).ok())
        .collect()
}

fn planet(game: &Game, row: u32) -> Option<&Planet> {
    game.planet(i16::try_from(row).ok()?)
}

fn starbase<'a>(game: &'a Game, planet: &Planet) -> Option<&'a ShipDesign> {
    let slot = usize::from(FIRST_STARBASE_SLOT) + usize::from(planet.starbase_design?);
    planet
        .starbase
        .then(|| game.designs().get(slot))
        .flatten()
        .filter(|d| d.hull_id >= 0)
}

fn tech(game: &Game) -> [u8; 6] {
    game.player().research.levels
}

fn max_pop(game: &Game, planet: &Planet) -> i32 {
    let hull = stars_core::production::starbase_hull(planet, game.designs());
    let race = &game.player().race;
    stars_core::hab::calc_planet_max_pop_with_starbase(planet, race, hull).unwrap_or(0)
}

/// How full the planet is, in percent of what it can hold, at most 999.
fn capacity(game: &Game, planet: &Planet) -> i64 {
    let max = i64::from(max_pop(game, planet));
    if max <= 0 {
        return 0;
    }
    ((i64::from(planet.pop) * 100 + max / 2) / max).min(999)
}

fn value(game: &Game, planet: &Planet) -> i16 {
    stars_core::hab::pct_planet_desirability(planet, &game.player().race)
}

/// What the planet would be worth terraformed as far as the player can.
fn best_value(game: &Game, planet: &Planet) -> i16 {
    let race = &game.player().race;
    let reach = stars_core::terraform::optimal_env(planet, race, tech(game));
    stars_core::ai::colonise::pct_planet_opt_value(planet, race, reach)
}

/// The share of the planet's people bombs would not reach. In the original what bombs do reach is
/// a `float` already, which decides the last digit.
fn coverage(game: &Game, planet: &Planet) -> f32 {
    let (survive, _) = stars_core::bombing::pct_survive(planet, &game.player().race, tech(game));
    #[allow(clippy::cast_possible_truncation)]
    let survive = survive as f32;
    1.0 - survive
}

/// The coverage written in hundredths of a percent, the way the original writes a `float`: the
/// whole percent, a point, and what is left in ten-thousandths without leading zeros.
pub fn coverage_text(game: &Game, planet: &Planet) -> String {
    coverage_written(coverage(game, planet))
}

fn coverage_written(coverage: f32) -> String {
    let hundredths = f64::from(coverage) * 100.0;
    #[allow(clippy::cast_possible_truncation)]
    let whole = hundredths as i32;
    #[allow(clippy::cast_possible_truncation)]
    let rest = ((f64::from(coverage) - f64::from(whole) / 100.0) * 10000.0) as i32;
    format!("{whole}.{rest}%")
}

fn mined(game: &Game, planet: &Planet) -> [i32; 3] {
    stars_core::mining::minerals_mined(planet, &game.player().race, None, None)
}

fn resources(game: &Game, planet: &Planet) -> i32 {
    let player = game.player();
    let energy = i16::from(player.research.levels[0]);
    let hull = stars_core::production::starbase_hull(planet, game.designs());
    stars_core::resources::resources_at_planet_with_starbase(planet, &player.race, energy, hull)
        .map_or(0, i32::from)
}

/// What is left of the planet's resources once research has had its share.
fn spare_resources(game: &Game, planet: &Planet) -> i32 {
    let all = resources(game, planet);
    if planet.no_research {
        return all;
    }
    all - all * i32::from(game.player().research_pct) / 100
}

/// A figure against what the planet can staff: red over it, green at it.
fn staffed(value: i64, most: i64) -> Color {
    if value > most {
        OVER
    } else if value == most {
        AT_MOST
    } else {
        TEXT
    }
}

/// The first line of the queue that will be built, as the production list writes it: the mark of
/// when, the count in five places and the name; or the empty queue's line.
pub fn queue_top(game: &Game, planet: &Planet, art: &Art) -> String {
    (0..planet.queue.len())
        .find_map(|i| queue_line(game, planet, i, false))
        .unwrap_or_else(|| art.string(QUEUE_EMPTY).to_string())
}

/// One line of the production list, or nothing for an item that is never built when `show_never`
/// is off.
pub fn queue_line(game: &Game, planet: &Planet, index: usize, show_never: bool) -> Option<String> {
    let entry = planet.queue.get(index)?;
    let who = Builder::player(game.player()).in_tutorial(game.state.tutorial);
    let when = eta(
        planet,
        &who,
        game.player().research_pct,
        game.designs(),
        index,
    );
    let mark = match when.mark(entry.item, entry.ship) {
        EtaMark::Idle if !show_never => return None,
        EtaMark::Idle => '&',
        EtaMark::Ordinary => ' ',
        EtaMark::AllNextYear => '*',
        EtaMark::FirstNextYear => '#',
        EtaMark::Never => '!',
    };
    let name = if entry.ship {
        let slot = u8::try_from(entry.item).unwrap_or(u8::MAX);
        game.design_name(game.me, slot).unwrap_or("").to_string()
    } else {
        stars_core::production::item_name(entry.item).to_string()
    };
    let mut line: Vec<u8> = format!("{mark}{:5}{name}", entry.count).into_bytes();
    if !entry.ship {
        if entry.item <= item::AUTO_PACKET {
            line[1] += 2;
            if entry.item == item::AUTO_ALCHEMY {
                line[5] = b'*';
            }
        }
        if matches!(
            entry.item,
            item::AUTO_MIN_TERRAFORM | item::AUTO_MAX_TERRAFORM | item::TERRAFORM
        ) {
            line[1] += 1;
        }
    }
    Some(String::from_utf8_lossy(&line).into_owned())
}

/// The Production cell: the top line of the queue, its name at the left in the ink of when it is
/// built, and its count at the right.
fn production(game: &Game, planet: &Planet, art: &Art) -> Cell {
    let line = queue_top(game, planet, art);
    let bytes = line.as_bytes();
    let (Some(mark), Some(flags)) = (bytes.first(), bytes.get(1)) else {
        return Cell::default();
    };
    let color = match mark {
        b' ' => TEXT,
        b'*' => AT_MOST,
        b'#' => Color::DARK_BLUE,
        b'&' => Color::GRAY,
        _ => OVER,
    };
    let flags = flags.wrapping_sub(b' ');
    let name: String = line.chars().skip(6).collect();
    let mut cell = Cell::left(name, color);
    cell.texts[0].italic = flags & 2 != 0;
    let mut count = String::new();
    if flags & 2 != 0 {
        if bytes.get(5) == Some(&b'*') {
            return cell.and(At::Right(0), Align::Right, art.string(AS_NEEDED), color);
        }
        count.push_str(art.string(UP_TO));
    }
    let figure: String = line.chars().skip(2).take(4).collect();
    count.push_str(figure.trim_start());
    if flags & 1 != 0 {
        count.push('%');
    }
    cell.and(At::Right(0), Align::Right, count, color)
}

/// What a cell of the report shows.
pub fn cell(game: &Game, art: &Art, view: &View, row: u32, column: usize) -> Cell {
    let Some(planet) = planet(game, row) else {
        return Cell::default();
    };
    let digit = Font::Arial8Bold.width("8");
    let name_or_nothing = |id: Option<i16>| {
        id.map_or_else(
            || NOTHING.to_string(),
            |id| game.planet_name(id).to_string(),
        )
    };
    match column {
        0 => {
            let selected = view.command == Command::Planet(planet.id);
            let ink = if selected { SELECTED } else { TEXT };
            let mut cell = Cell::left(game.planet_name(planet.id), ink);
            if let Some(base) = starbase(game, planet) {
                let holds = base.hull().is_some_and(|h| h.cargo_max != 0);
                cell.bars.push(if holds { DOCK } else { FORT });
                if stars_core::production::mass_driver_warp(planet, game.designs()) > 0 {
                    cell.bars.push(DRIVER);
                }
                if stars_core::stargate::gate_of(planet, game.designs()).is_some() {
                    cell.bars.push(GATE);
                }
            }
            cell
        }
        1 => Cell::left(
            starbase(game, planet).map_or(NOTHING, |d| d.name.as_str()),
            TEXT,
        ),
        2 => {
            let over = max_pop(game, planet) < planet.pop;
            let ink = if over { OVER } else { TEXT };
            Cell::right(with_commas(i64::from(planet.pop) * 100), ink)
        }
        3 => Cell::right(format!("{}%", capacity(game, planet)), TEXT),
        4 => {
            let (now, best) = (value(game, planet), best_value(game, planet));
            let mut ink = TEXT;
            if now <= 10 {
                ink = if now >= 0 { POOR } else { OVER };
            }
            let full = Font::Arial8Bold.width(art.string(FULL_VALUE));
            let cell = Cell::text(At::Left(full), Align::Right, format!("{now}%"), ink);
            if best <= now {
                return cell;
            }
            if best > 0 {
                ink = if best > 10 { TEXT } else { POOR };
            }
            cell.and(At::Right(0), Align::Right, format!("({best}%)"), ink)
        }
        5 => production(game, planet, art),
        6 => {
            let race = &game.player().race;
            let most = stars_core::resources::max_operable_mines(planet, race, false);
            let (have, most) = (i64::from(planet.mines), i64::from(most));
            Cell::right(with_commas(have), staffed(have, most))
        }
        7 => {
            let race = &game.player().race;
            let most = stars_core::resources::max_operable_factories(planet, race, false);
            let (have, most) = (i64::from(planet.factories), i64::from(most));
            Cell::right(with_commas(have), staffed(have, most))
        }
        DEFENSES => {
            let race = &game.player().race;
            let most = stars_core::resources::max_operable_defenses(planet, race, false);
            let (have, most) = (i64::from(planet.defenses), i64::from(most));
            let text = if have > 0 {
                coverage_text(game, planet)
            } else {
                "---".to_string()
            };
            Cell::right(text, staffed(have, most))
        }
        9 => {
            let values = planet.surface_min.map(i64::from);
            Cell::counts(digit * 4, digit * 5, &inked(values))
        }
        10 => {
            let values = mined(game, planet).map(i64::from);
            Cell::counts(digit * 3, digit * 4, &inked(values))
        }
        11 => {
            let values = planet.min_conc.map(i64::from);
            Cell::counts(digit * 3, digit * 4, &inked(values))
        }
        12 => {
            let full = Font::Arial8Bold.width(art.string(FULL_RESOURCES));
            let spare = format!("{} /", spare_resources(game, planet));
            Cell::text(At::Left(full), Align::Right, spare, TEXT).and(
                At::Right(0),
                Align::Right,
                resources(game, planet).to_string(),
                TEXT,
            )
        }
        13 => Cell::left(name_or_nothing(planet.fling_dest), TEXT),
        14 => Cell::left(name_or_nothing(planet.route_dest), TEXT),
        _ => Cell::default(),
    }
}

fn inked(values: [i64; 3]) -> [(i64, Color); 3] {
    [
        (values[0], MINERAL_INK[0]),
        (values[1], MINERAL_INK[1]),
        (values[2], MINERAL_INK[2]),
    ]
}

/// The sum over the minerals a sort by `mineral` looks at: one of them, or all three.
fn over_minerals(values: [i64; 3], mineral: usize) -> i64 {
    if mineral >= 3 {
        values.iter().sum()
    } else {
        values[mineral]
    }
}

/// What a row sorts by in a column.
pub fn key(game: &Game, art: &Art, row: u32, column: usize, mineral: usize) -> Key {
    let Some(planet) = planet(game, row) else {
        return Key::None;
    };
    let name = |id: Option<i16>| id.map_or(Key::None, |id| Key::Text(game.planet_name(id).into()));
    match column {
        0 => Key::Text(game.planet_name(planet.id).to_string()),
        1 => starbase(game, planet).map_or(Key::None, |d| Key::Text(d.name.clone())),
        2 => Key::Number(i64::from(planet.pop)),
        3 => Key::Number(capacity(game, planet)),
        4 => Key::Number(i64::from(value(game, planet))),
        5 => Key::Text(queue_top(game, planet, art).chars().skip(6).collect()),
        6 => Key::Number(i64::from(planet.mines)),
        7 => Key::Number(i64::from(planet.factories)),
        DEFENSES => {
            let coverage = if planet.defenses > 0 {
                coverage(game, planet)
            } else {
                0.0
            };
            Key::Number(i64::from(coverage.to_bits()))
        }
        9 => Key::Number(over_minerals(planet.surface_min.map(i64::from), mineral)),
        10 => Key::Number(over_minerals(mined(game, planet).map(i64::from), mineral)),
        11 => Key::Number(over_minerals(planet.min_conc.map(i64::from), mineral)),
        12 => Key::Number(i64::from(resources(game, planet))),
        13 => name(planet.fling_dest),
        14 => name(planet.route_dest),
        _ => Key::None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coverage_is_written_in_hundredths_without_a_leading_zero() {
        assert_eq!(coverage_written(0.0956), "9.56%");
        assert_eq!(coverage_written(0.6358), "63.58%");
        assert_eq!(coverage_written(0.0905), "9.4%");
        assert_eq!(coverage_written(0.0), "0.0%");
    }
}
