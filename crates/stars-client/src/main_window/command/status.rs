//! Status: the planet's people, what they make, and its scanner and defenses.

use stars_core::bombing::{best_defence_part, pct_survive};
use stars_core::components::best_planetary_scanner;
use stars_core::production::starbase_hull;
use stars_core::resources::{max_operable_defenses, resources_at_planet_with_starbase};
use stars_core::scanning::planet_scanner_range_for_tech;
use stars_core::Planet;

use super::controls::{BOLD, LINE};
use super::minerals::{NOT_APPLICABLE, OF};
use super::tile;
use super::ui::{Ctx, Info, Ui, Zone};
use crate::game::Game;
use crate::gfx::Rect;
use crate::win::text::{fill, with_commas};

pub const TITLE: u16 = 0x378;
const POPULATION: u16 = 0x314;
const RESOURCES: u16 = 0x313;
const SCANNER_TYPE: u16 = 0x315;
const SCANNER_RANGE: u16 = 0x316;
const DEFENSES: u16 = 0x31a;
const DEFENSE_TYPE: u16 = 0x31b;
const COVERAGE: u16 = 0x31c;
pub const NONE: u16 = 0x25d;
const ORGANIC: u16 = 0x4de;
const BOTH_RANGES: u16 = 0x317;
const LIGHT_YEARS: u16 = 0x318;
const SHORT_LIGHT_YEARS: u16 = 0x319;

/// The share of bombs that the defenses stop, as the original writes it: the whole percents, a
/// point, and what is left in hundredths of a percent without a zero before them, so that 69.01
/// reads "69.1%". The share is kept as a single-precision number and cut off, not rounded.
#[must_use]
pub fn coverage_text(survive: f64) -> String {
    #[allow(clippy::cast_possible_truncation)]
    let stopped = f64::from(1.0 - survive as f32);
    #[allow(clippy::cast_possible_truncation)]
    let whole = (stopped * 100.0) as i32;
    #[allow(clippy::cast_possible_truncation)]
    let rest = ((stopped - f64::from(whole) / 100.0) * 10_000.0) as i32;
    format!("{whole}.{rest}%")
}

/// What a planet makes in a year, and how much of it is left after research has had its share.
#[must_use]
pub fn resources(game: &Game, planet: &Planet) -> (i32, i32) {
    let player = game.player();
    let energy = i16::from(player.research.levels[0]);
    let hull = starbase_hull(planet, game.designs());
    let made = resources_at_planet_with_starbase(planet, &player.race, energy, hull);
    let made = i32::from(made.unwrap_or(0));
    let research = if planet.no_research {
        0
    } else {
        (made * i32::from(player.research_pct) + 50) / 100
    };
    (made, made - research)
}

pub fn show(ui: &mut Ui, tile: Rect, ctx: &Ctx, planet: &Planet) {
    let body = tile::body(tile);
    let (left, right) = (body.left + 4, body.right - 4);
    let player = ctx.game.player();
    let (race, levels) = (&player.race, player.research.levels);
    let names = [
        POPULATION,
        RESOURCES,
        SCANNER_TYPE,
        SCANNER_RANGE,
        DEFENSES,
        DEFENSE_TYPE,
        COVERAGE,
    ];
    let widest = names.iter().map(|name| BOLD.width(ctx.text(*name))).max();
    let room = right - left - widest.unwrap_or(0);
    let none = || ctx.text(NONE).to_string();
    let no = || {
        ctx.text(if race.is_ar() { NOT_APPLICABLE } else { NONE })
            .to_string()
    };

    let (made, left_over) = resources(ctx.game, planet);
    let hull = starbase_hull(planet, ctx.game.designs());
    let range = planet_scanner_range_for_tech(planet, race, &levels, hull);
    let scanner = if race.is_ar() {
        ctx.text(ORGANIC).to_string()
    } else {
        let best = best_planetary_scanner(race, &levels).filter(|_| planet.scanner.is_some());
        best.map_or_else(none, |scanner| scanner.name.to_string())
    };
    let reach = if range.normal <= 0 {
        none()
    } else if range.penetrating > 0 {
        fill(ctx.text(BOTH_RANGES), &[&range.penetrating, &range.normal])
    } else if range.normal < 100 {
        fill(ctx.text(LIGHT_YEARS), &[&range.normal])
    } else {
        fill(ctx.text(SHORT_LIGHT_YEARS), &[&range.normal])
    };
    let defenses = if race.is_ar() {
        ctx.text(NOT_APPLICABLE).to_string()
    } else {
        let most = max_operable_defenses(planet, race);
        fill(ctx.text(OF), &[&planet.defenses, &most])
    };
    let part = best_defence_part(race, levels).filter(|_| planet.defenses > 0);
    let coverage = part.map_or_else(no, |_| coverage_text(pct_survive(planet, race, levels).0));
    let rows = [
        (
            POPULATION,
            with_commas(planet.colonists()),
            Info::Population,
        ),
        (
            RESOURCES,
            fill(ctx.text(OF), &[&left_over, &made]),
            Info::Resources,
        ),
        (SCANNER_TYPE, scanner, Info::Scanner),
        (SCANNER_RANGE, reach, Info::Scanner),
        (DEFENSES, defenses, Info::Defense),
        (
            DEFENSE_TYPE,
            part.map_or_else(no, |part| part.name.to_string()),
            Info::Defense,
        ),
        (COVERAGE, coverage, Info::Defense),
    ];
    let has_scanner = race.is_ar() || planet.scanner.is_some();
    let mut y = body.top;
    for (row, (name, value, info)) in rows.into_iter().enumerate() {
        if row == 2 || row == 4 {
            ui.rule(tile, y);
            y += 1;
        }
        let told = match info {
            Info::Scanner => has_scanner,
            Info::Defense => planet.defenses > 0,
            _ => true,
        };
        if told {
            ui.zone(Rect::new(left, y, right, y + LINE), Zone::Info(info));
        }
        ui.label(left, y, ctx.text(name));
        ui.figure(right, y, &value, room);
        y += LINE;
    }
}

#[cfg(test)]
mod tests {
    use super::coverage_text;

    #[test]
    fn coverage_drops_the_zero_after_the_point_and_is_cut_off() {
        assert_eq!(coverage_text(0.99_f64.powi(10)), "9.56%");
        assert_eq!(coverage_text(0.98_f64.powi(58)), "69.1%");
        assert_eq!(coverage_text(0.3), "69.99%");
    }
}
