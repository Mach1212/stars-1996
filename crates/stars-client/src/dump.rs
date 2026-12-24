//! The text files of the universe, the planets and the fleets, as the original writes them.

use stars_core::fleet::Fleet;
use stars_core::planet::Detail;
use stars_core::stargate::{gate_of, RANGE};
use stars_core::Planet;

use crate::art::Art;
use crate::game::Game;
use crate::reports::{coverage_text, destination, eta, queue_top, ships_of, task_name};
use crate::win::message::{Buttons, MessageBox};
use crate::win::Answer;
use crate::world::{Wish, World};

/// What the alerts say when a file has been written.
const MAP_WRITTEN: u16 = 0x4c7;
const PLANETS_WRITTEN: u16 = 0x4c9;
const FLEETS_WRITTEN: u16 = 0x4cb;
/// The headers of the planet and fleet files, with `*` for a tab; the third part of each is only
/// in the per-player kind.
const PLANET_HEADERS: [u16; 3] = [0x4cd, 0x4ce, 0x4cf];
const FLEET_HEADERS: [u16; 3] = [0x4d0, 0x4d1, 0x4d2];
/// The setting that asks for the per-player kind of file.
const PER_PLAYER: &str = "NewReports";
const CRLF: &[u8] = b"\r\n";

/// The game file's name without its extension, which names the files written.
fn base(world: &World) -> String {
    let name = world.session.as_ref().map_or("", |s| s.name.as_str());
    name.rsplit_once('.')
        .map_or(name, |(base, _)| base)
        .to_string()
}

fn per_player(world: &World) -> bool {
    world.settings.get::<i32>(PER_PLAYER).unwrap_or(0) != 0
}

/// Gives the player the file and tells them so.
fn offer(world: &mut World, name: String, bytes: Vec<u8>, said: u16) -> Answer {
    let text = world.text(said).replacen("%s", &name, 1);
    world.wishes.push(Wish::Download {
        name,
        kind: "text/plain",
        bytes,
    });
    MessageBox::answer(text, Buttons::Ok)
}

/// Universe Definition: the planets' numbers, places and names.
pub fn universe(world: &mut World) -> Answer {
    let Some(session) = &world.session else {
        return Answer::Nothing;
    };
    let mut out = b"#\tX\tY\tName\r".to_vec();
    for (i, planet) in session.game.universe.planets_resolved().iter().enumerate() {
        let name = stars_formats::planet_name(planet.name_index).unwrap_or("");
        let line = format!("{}\t{}\t{}\t{name}\r\n", i + 1, planet.x, planet.y);
        out.extend_from_slice(line.as_bytes());
    }
    let name = format!("{}.map", base(world));
    let said = world.text(MAP_WRITTEN).replacen("%s", &base(world), 1);
    world.wishes.push(Wish::Download {
        name,
        kind: "text/plain",
        bytes: out,
    });
    MessageBox::answer(said, Buttons::Ok)
}

fn header(art: &Art, ids: [u16; 3], per_player: bool) -> Vec<u8> {
    let parts = if per_player { 3 } else { 2 };
    let mut out: Vec<u8> = ids[..parts]
        .iter()
        .flat_map(|id| art.string(*id).replace('*', "\t").into_bytes())
        .collect();
    out.extend_from_slice(CRLF);
    out
}

/// Planet Information.
pub fn planets(world: &mut World) -> Answer {
    let Some(session) = &world.session else {
        return Answer::Nothing;
    };
    let per_player = per_player(world);
    let game = &session.game;
    let mut out = header(&world.art, PLANET_HEADERS, per_player);
    let mut known: Vec<&Planet> = game.planets().collect();
    known.sort_by_key(|p| p.id);
    for planet in known {
        out.extend_from_slice(planet_line(game, &world.art, planet, per_player).as_bytes());
        out.extend_from_slice(CRLF);
    }
    let name = if per_player {
        format!("{}.p{}", base(world), game.me + 1)
    } else {
        format!("{}.pla", base(world))
    };
    offer(world, name, out, PLANETS_WRITTEN)
}

/// Gravity, temperature and radiation as the game writes them.
fn env_text(which: usize, value: i8) -> String {
    let value = i32::from(value);
    match which {
        1 => format!("{}\u{ba}C", value * 4 - 200),
        2 => format!("{value}mR"),
        _ => {
            let off = (value - 50).abs();
            let mut hundredths = if off <= 25 {
                off * 4 + 100
            } else {
                (off - 25) * 24 + 200
            };
            if value < 50 {
                hundredths = 10000 / hundredths;
            }
            format!("{}.{:02}g", hundredths / 100, hundredths % 100)
        }
    }
}

fn planet_line(game: &Game, art: &Art, planet: &Planet, per_player: bool) -> String {
    let player = game.player();
    let race = &player.race;
    let tech = player.research.levels;
    let designs = game.designs();
    let full = planet.detail == Detail::Full && game.is_mine(planet);
    let scanned = planet.detail >= Detail::Scanned;
    let mut cells: Vec<String> = vec![game.planet_name(planet.id).to_string()];
    let owner = planet.owner.and_then(|o| usize::try_from(o).ok());
    cells.push(owner.map_or_else(String::new, |o| game.race_name(o, false)));
    let starbase = planet
        .starbase
        .then_some(planet.starbase_design)
        .flatten()
        .and_then(|slot| {
            let slot = slot.checked_add(stars_core::startup::FIRST_STARBASE_SLOT)?;
            game.design_name(owner?, slot)
        });
    cells.push(starbase.unwrap_or("").to_string());
    let last = game.seen.get(&planet.id).copied().unwrap_or(0);
    cells.push((game.state.turn.unsigned_abs().saturating_sub(last)).to_string());
    cells.push(if full {
        (i64::from(planet.pop) * 100).to_string()
    } else if owner.is_some() && scanned {
        planet.pop_guess.unwrap_or(0).to_string()
    } else {
        String::new()
    });
    let value = stars_core::hab::pct_planet_desirability(planet, race);
    cells.push(if scanned {
        format!("{value}%")
    } else {
        String::new()
    });
    cells.push(if full {
        queue_top(game, planet, art)
    } else {
        String::new()
    });
    if full {
        cells.push(planet.mines.to_string());
        cells.push(planet.factories.to_string());
        cells.push(coverage_text(game, planet));
    } else {
        cells.push(String::new());
        cells.push(String::new());
        let guess = planet.defense_guess.filter(|g| per_player && *g != 0);
        cells.push(guess.map_or_else(String::new, |g| format!("{}%", i32::from(g) * 6 + 3)));
    }
    let mined = stars_core::mining::minerals_mined(planet, race, None, None);
    for i in 0..3 {
        cells.push(if full {
            planet.surface_min[i].to_string()
        } else {
            String::new()
        });
    }
    for mined in mined {
        cells.push(if full {
            mined.to_string()
        } else {
            String::new()
        });
    }
    for i in 0..3 {
        cells.push(if scanned {
            planet.min_conc[i].to_string()
        } else {
            String::new()
        });
    }
    let hull = stars_core::production::starbase_hull(planet, designs);
    let energy = i16::from(tech[0]);
    let resources =
        stars_core::resources::resources_at_planet_with_starbase(planet, race, energy, hull);
    cells.push(if full {
        resources.map_or(0, i32::from).to_string()
    } else {
        String::new()
    });
    if per_player {
        if scanned {
            for (i, value) in planet.env.iter().enumerate() {
                cells.push(env_text(i, *value));
            }
            let orig = planet.env_orig.unwrap_or(planet.env);
            for (i, value) in orig.iter().enumerate() {
                cells.push(env_text(i, *value));
            }
            let reach = stars_core::terraform::optimal_env(planet, race, tech);
            let best = stars_core::ai::colonise::pct_planet_opt_value(planet, race, reach);
            cells.push(format!("{best}%"));
        } else {
            cells.extend(std::iter::repeat_n(String::new(), 7));
        }
        if full {
            let most = stars_core::hab::calc_planet_max_pop_with_starbase(planet, race, hull);
            let most = i64::from(most.unwrap_or(0));
            let capacity = if most > 0 {
                ((i64::from(planet.pop) * 100 + most / 2) / most).min(999)
            } else {
                0
            };
            cells.push(capacity.to_string());
            let range =
                stars_core::scanning::planet_scanner_range_for_tech(planet, race, &tech, hull);
            cells.push(range.normal.to_string());
            cells.push(range.penetrating.to_string());
            let fling = planet.fling_dest.map(|id| game.planet_name(id).to_string());
            cells.push(fling.clone().unwrap_or_default());
            cells.push(
                if fling.is_some() {
                    planet.fling_warp
                } else {
                    0
                }
                .to_string(),
            );
            let route = planet.route_dest.map(|id| game.planet_name(id).to_string());
            cells.push(route.unwrap_or_default());
            match gate_of(planet, designs) {
                Some(gate) => {
                    cells.push(RANGE.get(gate).copied().unwrap_or(-1).to_string());
                    let mass = stars_core::components::SPECIALS_SB
                        .get(gate)
                        .map_or(0, |s| s.ability);
                    cells.push(mass.to_string());
                }
                None => {
                    cells.push("0".to_string());
                    cells.push("0".to_string());
                }
            }
            let damage = if planet.starbase {
                planet.starbase_damage
            } else {
                0
            };
            cells.push(damage.to_string());
        }
    }
    cells.join("\t")
}

/// Fleet Information.
pub fn fleets(world: &mut World) -> Answer {
    let Some(session) = &world.session else {
        return Answer::Nothing;
    };
    let per_player = per_player(world);
    let game = &session.game;
    let mut out = header(&world.art, FLEET_HEADERS, per_player);
    for fleet in &game.state.fleets {
        out.extend_from_slice(fleet_line(game, &world.art, fleet, per_player).as_bytes());
        out.extend_from_slice(CRLF);
    }
    let name = if per_player {
        format!("{}.f{}", base(world), game.me + 1)
    } else {
        format!("{}.fle", base(world))
    };
    offer(world, name, out, FLEETS_WRITTEN)
}

/// A fleet's name with its owner's race before it, whoever owns it.
fn named_fleet(game: &Game, fleet: &Fleet, art: &Art) -> String {
    let name = game.fleet_name(fleet.word(), art);
    if fleet.owner == game.owner() {
        format!("{} {name}", game.race_name(game.me, false))
    } else {
        name
    }
}

fn fleet_line(game: &Game, art: &Art, fleet: &Fleet, per_player: bool) -> String {
    let own = fleet.owner == game.owner();
    let owner = usize::try_from(fleet.owner).unwrap_or(0);
    let mut cells = vec![
        named_fleet(game, fleet, art),
        fleet.position.x.to_string(),
        fleet.position.y.to_string(),
    ];
    let orbiting = fleet.orbiting.and_then(|id| i16::try_from(id).ok());
    cells.push(orbiting.map_or("", |id| game.planet_name(id)).to_string());
    cells.push(if own {
        destination(game, fleet, art).0
    } else if per_player {
        fleet
            .heading
            .map_or_else(String::new, |h| format!("{}.{}", h.dx, h.dy))
    } else {
        String::new()
    });
    let plan = own
        .then(|| {
            game.player()
                .battle_plans
                .get(usize::from(fleet.battle_plan))
        })
        .flatten();
    cells.push(plan.map_or("", |p| p.name.as_str()).to_string());
    cells.push(fleet.ships().to_string());
    for held in fleet.cargo.minerals {
        cells.push(held.to_string());
    }
    cells.push(fleet.cargo.colonists.to_string());
    cells.push(fleet.cargo.fuel.to_string());
    if per_player {
        let designs = game.state.designs.get(owner).map_or(&[][..], Vec::as_slice);
        cells.push((owner + 1).to_string());
        cells.push(if fleet.waypoints.len() > 1 {
            eta(game, fleet, art).0
        } else {
            "0".to_string()
        });
        let warp = match fleet.waypoints.get(1) {
            Some(next) => next.warp,
            None if !own => fleet.heading.map_or(0, |h| h.warp),
            None => 0,
        };
        cells.push(warp.to_string());
        cells.push(fleet.mass(designs).to_string());
        let race = game
            .state
            .players
            .get(owner)
            .map_or(&game.player().race, |p| &p.race);
        cells.push(fleet.cloak_pct(designs, race).to_string());
        let (normal, penetrating) = fleet_scanner(fleet, designs, race);
        cells.push(normal.to_string());
        cells.push(penetrating.to_string());
        cells.push(if own {
            task_name(fleet, art).0
        } else {
            String::new()
        });
        let mines = stars_core::mining::remote_mines(designs, &fleet.stacks);
        cells.push(mines.to_string());
        cells.push(stars_core::minefield::fleet_sweep(fleet, designs).to_string());
        let laid: i32 = (0..3)
            .map(|kind| stars_core::minefield::mines_laid(fleet, designs, kind))
            .sum();
        cells.push(laid.to_string());
        let stacks: Vec<(&stars_core::ShipDesign, i32)> = fleet
            .stacks
            .iter()
            .filter_map(|s| Some((designs.get(usize::from(s.design))?, s.count)))
            .collect();
        cells.push(stars_core::terraform::orbital_adjusters(&stacks).to_string());
        use stars_core::design::ShipClass;
        let of = |class| ships_of(game, fleet, class).to_string();
        cells.push(of(None));
        for class in [
            ShipClass::Scout,
            ShipClass::Warship,
            ShipClass::Utility,
            ShipClass::Bomber,
        ] {
            cells.push(of(Some(class)));
        }
    }
    cells.join("\t")
}

/// The farthest a fleet's scanners reach, and the farthest they see through a planet.
fn fleet_scanner(
    fleet: &Fleet,
    designs: &[stars_core::ShipDesign],
    race: &stars_core::Race,
) -> (i32, i32) {
    let nas = race.has_lrt(stars_core::race::lrt::NO_ADV_SCANNER);
    let (mut normal, mut penetrating) = (Vec::new(), Vec::new());
    for stack in fleet.stacks.iter().filter(|s| s.count > 0) {
        let Some(design) = designs.get(usize::from(stack.design)) else {
            continue;
        };
        let range = design.scanner_range_for(None, nas);
        normal.push(range.normal);
        penetrating.push(range.penetrating);
    }
    (
        stars_core::scanning::combine_ranges(&normal),
        stars_core::scanning::combine_ranges(&penetrating),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_environment_is_written_as_the_game_writes_it() {
        assert_eq!(env_text(0, 50), "1.00g");
        assert_eq!(env_text(0, 75), "2.00g");
        assert_eq!(env_text(0, 25), "0.50g");
        assert_eq!(env_text(0, 100), "8.00g");
        assert_eq!(env_text(0, 0), "0.12g");
        assert_eq!(env_text(1, 0), "-200\u{ba}C");
        assert_eq!(env_text(1, 77), "108\u{ba}C");
        assert_eq!(env_text(2, 69), "69mR");
    }
}
