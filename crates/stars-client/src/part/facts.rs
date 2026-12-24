//! What a part of each kind does, written into the framed box of its panel, and which note
//! stands at the panel's foot: mostly the trait of a race that the part takes.

use stars_core::components::{
    slot, ARMORS, BEAMS, BOMBS, ENGINES, HULLS, MINE_LAYERS, MINING, PLANETARY, SCANNERS, SHIELDS,
    SPECIALS_E, SPECIALS_SB, STARBASE_HULLS, TERRAFORMING, TORPEDOES,
};
use stars_core::parts::Part;
use stars_core::stargate;

use super::{graphs, BOLD, LINE, PLAIN};
use crate::gfx::{Canvas, Color, Font, Rect};
use crate::names::ENVIRONMENT;
use crate::win::look::TEXT;
use crate::win::text::{fill, lines};
use crate::world::World;

const SMALL: Font = Font::Small;

/// The labels before a part's figures.
const WARP: u16 = 0x344;
const SHIELD_STRENGTH: u16 = 0x345;
const ARMOR_STRENGTH: u16 = 0x346;
const POWER: u16 = 0x347;
const RANGE: u16 = 0x348;
const ACCURACY: u16 = 0x349;
/// A hull's four lines begin with its fuel; a starbase has the last two of them.
const FUEL_CAPACITY: u16 = 0x048;
const HULL_ARMOR: u16 = 0x04a;
const INITIATIVE: u16 = 0x04b;
const DOCK_CAPACITY: u16 = 0x4e2;
const SAFE_MASS: u16 = 0x441;
const SAFE_RANGE: u16 = 0x442;
/// A mine layer's five lines begin with how many mines it lays.
const MINES_LAID: u16 = 0x2c6;

/// What the figures are written with.
const UNLIMITED: u16 = 0x2dc;
const LIGHT_YEARS: u16 = 0x318;
const WARP_NUMBER: u16 = 0x359;
const TENTHS_OF_PERCENT: u16 = 0x37f;
const PER_ENGINE: u16 = 0x381;
const WITH_SCOOPS: u16 = 0x380;

/// What the parts say of themselves.
mod says {
    pub const SEES_FLEETS: u16 = 0x031;
    pub const SEES_FLEETS_ONLY_HERE: u16 = 0x032;
    pub const SCANS_IN_ORBIT: u16 = 0x033;
    pub const SCANS_FROM_AFAR: u16 = 0x034;
    pub const SCANS_AND_HIDES: u16 = 0x035;
    pub const STEALS_FROM_FLEETS: u16 = 0x036;
    pub const STEALS_FROM_ALL: u16 = 0x037;
    pub const SHIELD_HIDES: u16 = 0x03c;
    pub const ARMOR_HIDES: u16 = 0x03d;
    pub const ARMOR_SHIELDS: u16 = 0x03e;
    pub const SHIELD_ARMORS: u16 = 0x03f;
    pub const SHELL_DOES_MORE: u16 = 0x040;
    pub const POLY_SHELL_DOES_MORE: u16 = 0x395;
    pub const MUNITION_DOES_MORE: u16 = 0x396;
    pub const MUNITION_BOMBS: u16 = 0x397;
    pub const HITS_ONLY_SHIELDS: u16 = 0x4e5;
    pub const HITS_ALL_IN_RANGE: u16 = 0x4e6;
    pub const SWEEPS_MINES: u16 = 0x4e7;
    pub const UNTERRAFORMS: u16 = 0x15d;
    pub const KILLS_NOBODY: u16 = 0x1bb;
    pub const KILLS_A_SHARE: u16 = 0x1bc;
    pub const KILLS_AT_LEAST: u16 = 0x1bd;
    pub const SPARES_BUILDINGS: u16 = 0x1be;
    pub const BREAKS_BUILDINGS: u16 = 0x1bf;
    pub const SMART_BOMBS: u16 = 0x504;
    pub const CLOAKS_UNARMED: u16 = 0x0d7;
    pub const CLOAKS_BY: u16 = 0x0d8;
    pub const POD_CLOAKS_AND_JAMS: u16 = 0x0d9;
    pub const SLOWS_SHIPS: u16 = 0x38a;
    pub const SEES_THE_CLOAKED: u16 = 0x38b;
    pub const MAKES_FUEL_ABOARD: u16 = 0x38c;
    pub const STRENGTHENS_BEAMS: u16 = 0x38d;
    pub const DEFLECTS_TORPEDOES: u16 = 0x38f;
    pub const AIMS_TORPEDOES: u16 = 0x390;
    pub const HOLDS_FUEL: u16 = 0x0d0;
    pub const HOLDS_CARGO: u16 = 0x0d1;
    pub const HOLDS_AND_CLOAKS: u16 = 0x0d2;
    pub const COLONIZES: u16 = 0x0d3;
    pub const BUILDS_A_FORT: u16 = 0x0d4;
    pub const JUMPS_TO_GATES: u16 = 0x0d5;
    pub const DEFLECTS_BEAMS: u16 = 0x0d6;
    pub const SPEEDS_BATTLE: u16 = 0x186;
    pub const MINES_UP_TO: u16 = 0x0db;
    pub const FROM_EMPTY_PLANETS: u16 = 0x0dc;
    pub const MINER_CLOAKS_AND_JAMS: u16 = 0x0dd;
    pub const TERRAFORMS_FROM_ORBIT: u16 = 0x15c;
    pub const CHANGES_ALL_THREE: u16 = 0x15e;
    pub const CHANGES_ONE: u16 = 0x15f;
    pub const GIVES_NEW_BIRTH: u16 = 0x398;
    pub const JUMPS_FLEETS: u16 = 0x2d0;
    pub const FLINGS_PACKETS: u16 = 0x2d1;
    pub const GATES_FURTHER_AND_HEAVIER: u16 = 0x443;
    pub const GATES_FURTHER: u16 = 0x444;
    pub const GATES_HEAVIER: u16 = 0x445;
    pub const RECEIVER_NEEDS_A_DRIVER: u16 = 0x446;
    pub const RECEIVER_NEEDS_AS_GOOD: u16 = 0x447;
    pub const HAS_A_DOCK: u16 = 0x2ce;
    pub const HAS_NO_DOCK: u16 = 0x2cf;
    pub const MAKES_FUEL: u16 = 0x4a6;
    pub const LAYS_TWICE_THE_MINES: u16 = 0x4a7;
    pub const NUMBERS_WITH_SCOOPS: u16 = 0x2cb;
}

/// The notes at the foot.
mod note {
    pub const STARGATE_NEEDS_TRAVELER: u16 = 0x02e;
    pub const DRIVER_NEEDS_PACKET_PHYSICS: u16 = 0x02f;
    pub const SCANNER_FOR_JACK_OF_ALL_TRADES: u16 = 0x030;
    pub const SCANNER_NEEDS_STEALTH: u16 = 0x038;
    pub const CLOAK_NEEDS_STEALTH: u16 = 0x039;
    pub const ARMOR_OR_SHIELD_NEEDS_STEALTH: u16 = 0x03a;
    pub const SHIELD_NEEDS_INNER_STRENGTH: u16 = 0x03b;
    pub const BOMB_NOT_FOR_INNER_STRENGTH: u16 = 0x041;
    pub const GATES_NOT_FOR_HYPER_EXPANSION: u16 = 0x042;
    pub const ROBOT_NEEDS_ADVANCED_MINING: u16 = 0x14a;
    pub const HULL_NEEDS_ADVANCED_MINING: u16 = 0x14b;
    pub const ROBOT_NOT_WITH_BASIC_MINING: u16 = 0x14c;
    pub const MINE_NEEDS_DEMOLITION: u16 = 0x14d;
    pub const MINE_NEEDS_DEMOLITION_OR_STRENGTH: u16 = 0x14e;
    pub const HULL_NEEDS_HYPER_EXPANSION: u16 = 0x14f;
    pub const HULL_NOT_WITH_BASIC_MINING: u16 = 0x150;
    pub const PART_NEEDS_INNER_STRENGTH: u16 = 0x151;
    pub const PART_NEEDS_WAR_MONGER: u16 = 0x152;
    pub const HULL_NEEDS_WAR_MONGER: u16 = 0x153;
    pub const HULL_NEEDS_STEALTH: u16 = 0x154;
    pub const HULL_NEEDS_INNER_STRENGTH: u16 = 0x155;
    pub const HULL_NEEDS_ALTERNATE_REALITY: u16 = 0x156;
    pub const DEFENSE_NOT_FOR_WAR_MONGER: u16 = 0x157;
    pub const NEEDS_TOTAL_TERRAFORMING: u16 = 0x158;
    pub const NOT_FOR_ALTERNATE_REALITY: u16 = 0x159;
    pub const PART_NEEDS_ALTERNATE_REALITY: u16 = 0x15a;
    pub const PART_NEEDS_CLAIM_ADJUSTER: u16 = 0x15b;
    pub const SCANNER_NOT_WITHOUT_ADVANCED: u16 = 0x160;
    pub const HULL_NEEDS_DEMOLITION: u16 = 0x161;
    pub const BASE_NEEDS_IMPROVED_STARBASES: u16 = 0x2cd;
    pub const DEVICE_NEEDS_INNER_STRENGTH: u16 = 0x386;
    pub const DEVICE_NEEDS_DEMOLITION: u16 = 0x387;
    pub const DEVICE_NEEDS_TRAVELER: u16 = 0x388;
    pub const DEVICE_NEEDS_HYPER_EXPANSION: u16 = 0x389;
    pub const JAMMER_NEEDS_INNER_STRENGTH: u16 = 0x38e;
    pub const PART_OF_UNKNOWN_ORIGIN: u16 = 0x391;
    pub const HULL_OF_UNKNOWN_ORIGIN: u16 = 0x392;
    pub const PROCESS_OF_UNKNOWN_ORIGIN: u16 = 0x393;
    pub const ARMOR_NEEDS_INNER_STRENGTH: u16 = 0x4c5;
    pub const PLANETARY_NOT_FOR_ALTERNATE_REALITY: u16 = 0x4e0;
    pub const MINE_NOT_FOR_WAR_MONGER: u16 = 0x505;
    pub const MISSILES_HIT_TWICE: u16 = 0x51a;
}

/// The parts that have something of their own to say, by their numbers among their kind.
mod hull {
    pub const SUPER_FREIGHTER: usize = 3;
    pub const SCOUT: usize = 4;
    pub const DESTROYER: usize = 6;
    pub const BATTLE_CRUISER: usize = 8;
    pub const DREADNOUGHT: usize = 10;
    pub const ROGUE: usize = 12;
    pub const MINI_COLONY_SHIP: usize = 14;
    pub const STEALTH_BOMBER: usize = 18;
    pub const MIDGET_MINER: usize = 20;
    pub const MINER: usize = 22;
    pub const MAXI_MINER: usize = 23;
    pub const ULTRA_MINER: usize = 24;
    pub const FUEL_TRANSPORT: usize = 25;
    pub const SUPER_FUEL_XPORT: usize = 26;
    pub const MINI_MINE_LAYER: usize = 27;
    pub const SUPER_MINE_LAYER: usize = 28;
    pub const MINI_MORPH: usize = 30;
    pub const META_MORPH: usize = 31;
}

mod shield {
    pub const CROBY_SHARMOR: usize = 3;
    pub const SHADOW_SHIELD: usize = 4;
    pub const LANGSTON_SHELL: usize = 6;
}

mod armor {
    pub const FIELDED_KELARIUM: usize = 6;
    pub const DEPLETED_NEUTRONIUM: usize = 7;
    pub const MEGA_POLY_SHELL: usize = 9;
}

mod electrical {
    pub const TRANSPORT_CLOAKING: usize = 0;
    pub const STEALTH_CLOAK: usize = 1;
    pub const SUPER_STEALTH_CLOAK: usize = 2;
    pub const ULTRA_STEALTH_CLOAK: usize = 3;
    pub const MULTI_FUNCTION_POD: usize = 4;
    pub const BATTLE_COMPUTER: usize = 5;
    pub const BATTLE_NEXUS: usize = 7;
    pub const JAMMER_10: usize = 8;
    pub const JAMMER_20: usize = 9;
    pub const JAMMER_30: usize = 10;
    pub const JAMMER_50: usize = 11;
    pub const ENERGY_CAPACITOR: usize = 12;
    pub const FLUX_CAPACITOR: usize = 13;
    pub const ENERGY_DAMPENER: usize = 14;
    pub const TACHYON_DETECTOR: usize = 15;
    pub const ANTI_MATTER_GENERATOR: usize = 16;
}

mod mechanical {
    pub const COLONIZATION_MODULE: usize = 0;
    pub const ORBITAL_CONSTRUCTION_MODULE: usize = 1;
    pub const CARGO_POD: usize = 2;
    pub const SUPER_CARGO_POD: usize = 3;
    pub const MULTI_CARGO_POD: usize = 4;
    pub const FUEL_TANK: usize = 5;
    pub const SUPER_FUEL_TANK: usize = 6;
    pub const MANEUVERING_JET: usize = 7;
    pub const OVERTHRUSTER: usize = 8;
    pub const JUMP_GATE: usize = 9;
    pub const BEAM_DEFLECTOR: usize = 10;
}

/// The stargates come first, then the mass drivers.
mod orbital {
    pub const STARGATE_100_250: usize = 0;
    pub const STARGATE_ANY_300: usize = 1;
    pub const STARGATE_150_600: usize = 2;
    pub const STARGATE_300_500: usize = 3;
    pub const STARGATE_ANY_ANY: usize = 6;
    pub const MASS_DRIVER_5: usize = 7;
    pub const MASS_DRIVER_7: usize = 9;
    pub const ULTRA_DRIVER_10: usize = 12;
}

/// What a beam weapon can do besides hitting one ship (`grfAbilities`).
const SAPPER: i16 = 1;
const GATLING: i16 = 2;
/// A scanner that takes Super Stealth (`grfAbilities`); lesser numbers say how far it sees
/// planets.
const STEALTHY: i16 = 4;
/// How many mines a year the gatling beam sweeps for each point of its power.
const SWEEPS_PER_POWER: i32 = 16;

/// Writes `text` across `area` from its top, in lines of the font's own height, and says how
/// high they came (`DrawText`).
pub(super) fn paragraph(
    canvas: &mut Canvas,
    area: Rect,
    text: &str,
    font: Font,
    color: Color,
) -> i32 {
    let mut y = area.top;
    for line in lines(text, font, area.width()) {
        canvas.text(area.left, y, &line, font, color);
        y += font.height();
    }
    y - area.top
}

/// The box the facts are written into. Its top moves down as paragraphs are written.
struct Page<'a> {
    canvas: &'a mut Canvas,
    world: &'a World,
    area: Rect,
}

/// Writes what a part does into `area`, and says which note goes at the foot of its panel.
pub(super) fn draw(canvas: &mut Canvas, world: &World, part: &Part, area: Rect) -> Option<u16> {
    let item = part.item;
    if part.category == slot::ENGINE {
        return graphs::fuel(canvas, world, ENGINES.get(item)?, item, area);
    }
    let area = area.grow(-4, -4);
    let mut page = Page {
        canvas,
        world,
        area,
    };
    match part.category {
        slot::SCANNER => page.scanner(item),
        slot::HULL => page.hull(item),
        slot::SB_HULL => page.starbase_hull(item),
        slot::SHIELD => page.shield(item),
        slot::ARMOR => page.armor(item),
        slot::BEAM => page.beam(item),
        slot::TORPEDO => page.torpedo(item),
        slot::BOMB => page.bomb(item),
        slot::SPECIAL_E => page.electrical(item),
        slot::SPECIAL_M => page.mechanical(item),
        slot::SPECIAL_SB => page.orbital(item),
        slot::MINES => page.mine_layer(item),
        slot::MINING => page.mining_robot(item),
        slot::TERRA => page.terraforming(item),
        slot::PLANETARY => page.planetary(item),
        _ => None,
    }
}

impl<'a> Page<'a> {
    fn text(&self, id: u16) -> &'a str {
        self.world.text(id)
    }

    /// A label that ends at `x`, and what it says from there on.
    fn row(&mut self, x: i32, y: i32, label: u16, value: &str) {
        self.canvas.text_right(x, y, self.text(label), BOLD, TEXT);
        self.canvas.text(x, y, value, PLAIN, TEXT);
    }

    /// A label at the left, and what it says right after it.
    fn lead(&mut self, y: i32, label: u16, value: &str) {
        let left = self.area.left;
        let width = self.canvas.text(left, y, self.text(label), BOLD, TEXT);
        self.canvas.text(left + width, y, value, PLAIN, TEXT);
    }

    /// Lines of a label and a figure each, the labels ending a quarter into the box, with half a
    /// line of room below them.
    fn figures(&mut self, rows: &[(u16, i16)]) {
        let x = self.area.width() / 4 + self.area.left;
        for (label, value) in rows {
            self.row(x, self.area.top, *label, &value.to_string());
            self.area.top += LINE;
        }
        self.area.top += LINE / 2;
    }

    /// Writes across the box from `y` down, each line a line of Arial 8 below the one before
    /// whatever the font, and says where the last line is (`WrapTextOut`).
    fn wrapped(&mut self, y: i32, text: &str, font: Font, color: Color) -> i32 {
        let mut last = y;
        for (at, line) in (0..).zip(lines(text, font, self.area.width())) {
            last = y + at * LINE;
            self.canvas.text(self.area.left, last, &line, font, color);
        }
        last
    }

    fn plain(&mut self, y: i32, text: &str) -> i32 {
        self.wrapped(y, text, PLAIN, TEXT)
    }

    /// Writes from the top of the box and moves the top below what was written.
    fn paragraph(&mut self, text: &str, font: Font) {
        self.area.top += paragraph(self.canvas, self.area, text, font, TEXT);
    }

    fn scanner(&mut self, item: usize) -> Option<u16> {
        const PICK_POCKET: usize = 5;
        const ROBBER_BARON: usize = 14;
        let scanner = SCANNERS.get(item)?;
        let fleets = match scanner.range {
            0 => self.text(says::SEES_FLEETS_ONLY_HERE).to_string(),
            range => fill(self.text(says::SEES_FLEETS), &[&range]),
        };
        self.paragraph(&fleets, PLAIN);
        self.area.top += LINE / 2;
        let (planets, note) = match scanner.abilities {
            0 => (self.text(says::SCANS_IN_ORBIT).to_string(), None),
            STEALTHY => {
                let text = match item {
                    PICK_POCKET => says::STEALS_FROM_FLEETS,
                    ROBBER_BARON => says::STEALS_FROM_ALL,
                    _ => says::SCANS_AND_HIDES,
                };
                (
                    self.text(text).to_string(),
                    note::SCANNER_NEEDS_STEALTH.into(),
                )
            }
            reach => {
                let far = match reach {
                    1 => 50,
                    2 => 100,
                    _ => 200,
                };
                let text = fill(self.text(says::SCANS_FROM_AFAR), &[&far]);
                (text, note::SCANNER_NOT_WITHOUT_ADVANCED.into())
            }
        };
        self.paragraph(&planets, PLAIN);
        note
    }

    fn hull(&mut self, item: usize) -> Option<u16> {
        let hull = HULLS.get(item)?;
        let x = self.area.width() / 2 + self.area.left;
        let values = [
            format!("{}mg", hull.fuel_max),
            format!("{}kT", hull.cargo_max),
            hull.armor.to_string(),
            hull.initiative.to_string(),
        ];
        for (label, value) in (FUEL_CAPACITY..).zip(&values) {
            self.row(x, self.area.top, label, value);
            self.area.top += 3 * LINE / 2;
        }
        // Ships beside a fuel transport mend that many percent faster.
        let more = match item {
            hull::FUEL_TRANSPORT => Some(fill(self.text(says::MAKES_FUEL), &[&5])),
            hull::SUPER_FUEL_XPORT => Some(fill(self.text(says::MAKES_FUEL), &[&10])),
            hull::MINI_MINE_LAYER | hull::SUPER_MINE_LAYER => {
                Some(self.text(says::LAYS_TWICE_THE_MINES).to_string())
            }
            _ => None,
        };
        if let Some(more) = more {
            self.plain(self.area.top, &more);
        }
        hull_note(item)
    }

    fn starbase_hull(&mut self, item: usize) -> Option<u16> {
        const SPACE_DOCK: usize = 1;
        const ULTRA_STATION: usize = 3;
        const DEATH_STAR: usize = 4;
        let hull = STARBASE_HULLS.get(item)?;
        let top = self.area.top;
        let x = self.area.width() / 2 + self.area.left;
        if hull.cargo_max == 0 {
            self.plain(top, self.text(says::HAS_NO_DOCK));
        } else {
            self.plain(top, self.text(says::HAS_A_DOCK));
            let dock = if hull.unlimited_cargo() {
                self.text(UNLIMITED).to_string()
            } else {
                format!("{}kT", hull.cargo_max)
            };
            self.row(x, top + 3 * LINE, DOCK_CAPACITY, &dock);
        }
        let rows = [
            (HULL_ARMOR, hull.armor.to_string()),
            (INITIATIVE, hull.initiative.to_string()),
        ];
        for (y, (label, value)) in (top + 3 * LINE + 3 * LINE / 2..)
            .step_by(3 * LINE.unsigned_abs() as usize / 2)
            .zip(&rows)
        {
            self.row(x, y, *label, value);
        }
        match item {
            SPACE_DOCK | ULTRA_STATION => Some(note::BASE_NEEDS_IMPROVED_STARBASES),
            DEATH_STAR => Some(note::HULL_NEEDS_ALTERNATE_REALITY),
            _ => None,
        }
    }

    /// The strength of a shield or an armor, and what else it does.
    fn strength(&mut self, label: u16, points: i16, more: Option<u16>) {
        self.lead(self.area.top, label, &points.to_string());
        if let Some(more) = more {
            self.area.top += LINE + 4;
            self.paragraph(self.text(more), PLAIN);
        }
    }

    fn shield(&mut self, item: usize) -> Option<u16> {
        let (more, note) = match item {
            shield::CROBY_SHARMOR => (says::SHIELD_ARMORS, note::SHIELD_NEEDS_INNER_STRENGTH),
            shield::SHADOW_SHIELD => (says::SHIELD_HIDES, note::ARMOR_OR_SHIELD_NEEDS_STEALTH),
            shield::LANGSTON_SHELL => (says::SHELL_DOES_MORE, note::PART_OF_UNKNOWN_ORIGIN),
            _ => {
                self.strength(SHIELD_STRENGTH, SHIELDS.get(item)?.dp, None);
                return None;
            }
        };
        self.strength(SHIELD_STRENGTH, SHIELDS.get(item)?.dp, Some(more));
        Some(note)
    }

    fn armor(&mut self, item: usize) -> Option<u16> {
        let (more, note) = match item {
            armor::FIELDED_KELARIUM => (says::ARMOR_SHIELDS, note::ARMOR_NEEDS_INNER_STRENGTH),
            armor::DEPLETED_NEUTRONIUM => (says::ARMOR_HIDES, note::ARMOR_OR_SHIELD_NEEDS_STEALTH),
            armor::MEGA_POLY_SHELL => (says::POLY_SHELL_DOES_MORE, note::PART_OF_UNKNOWN_ORIGIN),
            _ => {
                self.strength(ARMOR_STRENGTH, ARMORS.get(item)?.dp, None);
                return None;
            }
        };
        self.strength(ARMOR_STRENGTH, ARMORS.get(item)?.dp, Some(more));
        Some(note)
    }

    fn beam(&mut self, item: usize) -> Option<u16> {
        const MINI_GUN: usize = 2;
        const GATLING_NEUTRINO_CANNON: usize = 14;
        const BLUNDERBUSS: usize = 16;
        const MULTI_CONTAINED_MUNITION: usize = 18;
        let beam = BEAMS.get(item)?;
        self.figures(&[
            (POWER, beam.dp),
            (RANGE, beam.range_max),
            (INITIATIVE, beam.initiative),
        ]);
        if beam.abilities & SAPPER != 0 {
            self.paragraph(self.text(says::HITS_ONLY_SHIELDS), SMALL);
        }
        if beam.abilities & GATLING != 0 {
            self.paragraph(self.text(says::HITS_ALL_IN_RANGE), SMALL);
            let swept = i32::from(beam.dp) * SWEEPS_PER_POWER;
            self.paragraph(&fill(self.text(says::SWEEPS_MINES), &[&swept]), SMALL);
        }
        if item == MULTI_CONTAINED_MUNITION {
            self.paragraph(self.text(says::MUNITION_DOES_MORE), SMALL);
            self.paragraph(self.text(says::MUNITION_BOMBS), SMALL);
        }
        match item {
            MINI_GUN => Some(note::PART_NEEDS_INNER_STRENGTH),
            GATLING_NEUTRINO_CANNON | BLUNDERBUSS => Some(note::PART_NEEDS_WAR_MONGER),
            MULTI_CONTAINED_MUNITION => Some(note::PART_OF_UNKNOWN_ORIGIN),
            _ => None,
        }
    }

    fn torpedo(&mut self, item: usize) -> Option<u16> {
        const ANTI_MATTER_TORPEDO: usize = 7;
        const FIRST_MISSILE: usize = 8;
        let torpedo = TORPEDOES.get(item)?;
        self.figures(&[
            (POWER, torpedo.dp),
            (RANGE, torpedo.range_max),
            (INITIATIVE, torpedo.initiative),
            (ACCURACY, torpedo.hit_chance),
        ]);
        match item {
            ANTI_MATTER_TORPEDO => Some(note::PART_OF_UNKNOWN_ORIGIN),
            FIRST_MISSILE.. => Some(note::MISSILES_HIT_TWICE),
            _ => None,
        }
    }

    fn bomb(&mut self, item: usize) -> Option<u16> {
        const LAST_PLAIN: usize = 4;
        const HUSH_A_BOOM: usize = 8;
        const RETRO_BOMB: usize = 9;
        const FIRST_SMART: usize = 10;
        /// What a plain bomb kills at the least where nothing defends.
        const AT_LEAST: i32 = 300;
        let bomb = BOMBS.get(item)?;
        let killed = i32::from(bomb.colonist_damage);
        let kills = match item {
            RETRO_BOMB => self.text(says::UNTERRAFORMS).to_string(),
            _ if killed == 0 => self.text(says::KILLS_NOBODY).to_string(),
            _ => {
                let share = fill(
                    self.text(says::KILLS_A_SHARE),
                    &[&(killed / 10), &(killed % 10)],
                );
                let more = match item {
                    ..=LAST_PLAIN => fill(self.text(says::KILLS_AT_LEAST), &[&AT_LEAST]),
                    FIRST_SMART.. => self.text(says::SMART_BOMBS).to_string(),
                    _ => String::new(),
                };
                share + &more
            }
        };
        let last = self.plain(self.area.top, &kills);
        if item == RETRO_BOMB {
            return Some(note::PART_NEEDS_CLAIM_ADJUSTER);
        }
        let breaks = match bomb.building_damage {
            0 => self.text(says::SPARES_BUILDINGS).to_string(),
            broken => fill(self.text(says::BREAKS_BUILDINGS), &[&broken]),
        };
        self.plain(last + LINE / 2 + LINE, &breaks);
        match item {
            FIRST_SMART.. => Some(note::BOMB_NOT_FOR_INNER_STRENGTH),
            HUSH_A_BOOM => Some(note::PART_OF_UNKNOWN_ORIGIN),
            _ => None,
        }
    }

    fn electrical(&mut self, item: usize) -> Option<u16> {
        use electrical::*;
        let rating = i32::from(SPECIALS_E.get(item)?.ability);
        let one = |id: u16, number: i32| fill(self.text(id), &[&number]);
        let whole = |id: u16| self.text(id).to_string();
        // A cloak hides by so many percent, and a capacitor strengthens beams by so many.
        let (text, note) = match item {
            TRANSPORT_CLOAKING => (whole(says::CLOAKS_UNARMED), Some(note::CLOAK_NEEDS_STEALTH)),
            STEALTH_CLOAK => (one(says::CLOAKS_BY, 35), None),
            SUPER_STEALTH_CLOAK => (one(says::CLOAKS_BY, 55), None),
            ULTRA_STEALTH_CLOAK => (one(says::CLOAKS_BY, 85), Some(note::CLOAK_NEEDS_STEALTH)),
            MULTI_FUNCTION_POD => (
                whole(says::POD_CLOAKS_AND_JAMS),
                Some(note::PART_OF_UNKNOWN_ORIGIN),
            ),
            BATTLE_COMPUTER..=BATTLE_NEXUS => {
                // Each better computer shoots one step of initiative sooner.
                let sooner = i32::try_from(item + 1 - BATTLE_COMPUTER).unwrap_or(1);
                let text = fill(self.text(says::AIMS_TORPEDOES), &[&rating, &sooner]);
                (text, None)
            }
            JAMMER_10 | JAMMER_50 => (
                one(says::DEFLECTS_TORPEDOES, rating),
                Some(note::JAMMER_NEEDS_INNER_STRENGTH),
            ),
            JAMMER_20 | JAMMER_30 => (one(says::DEFLECTS_TORPEDOES, rating), None),
            ENERGY_CAPACITOR => (one(says::STRENGTHENS_BEAMS, 10), None),
            FLUX_CAPACITOR => (
                one(says::STRENGTHENS_BEAMS, 20),
                Some(note::DEVICE_NEEDS_HYPER_EXPANSION),
            ),
            ENERGY_DAMPENER => (
                whole(says::SLOWS_SHIPS),
                Some(note::DEVICE_NEEDS_DEMOLITION),
            ),
            TACHYON_DETECTOR => (
                whole(says::SEES_THE_CLOAKED),
                Some(note::DEVICE_NEEDS_INNER_STRENGTH),
            ),
            ANTI_MATTER_GENERATOR => (
                whole(says::MAKES_FUEL_ABOARD),
                Some(note::DEVICE_NEEDS_TRAVELER),
            ),
            _ => return None,
        };
        self.plain(self.area.top, &text);
        note
    }

    fn mechanical(&mut self, item: usize) -> Option<u16> {
        use mechanical::*;
        let one = |id: u16, number: i32| fill(self.text(id), &[&number]);
        let whole = |id: u16| self.text(id).to_string();
        // Pods hold so many kT or mg, and a jet adds one square of movement in so many.
        let (text, note) = match item {
            COLONIZATION_MODULE => (
                whole(says::COLONIZES),
                Some(note::NOT_FOR_ALTERNATE_REALITY),
            ),
            ORBITAL_CONSTRUCTION_MODULE => (
                whole(says::BUILDS_A_FORT),
                Some(note::PART_NEEDS_ALTERNATE_REALITY),
            ),
            CARGO_POD => (one(says::HOLDS_CARGO, 50), None),
            SUPER_CARGO_POD => (one(says::HOLDS_CARGO, 100), None),
            MULTI_CARGO_POD => (
                whole(says::HOLDS_AND_CLOAKS),
                Some(note::PART_OF_UNKNOWN_ORIGIN),
            ),
            FUEL_TANK => (one(says::HOLDS_FUEL, 250), None),
            SUPER_FUEL_TANK => (one(says::HOLDS_FUEL, 500), None),
            MANEUVERING_JET => (one(says::SPEEDS_BATTLE, 4), None),
            OVERTHRUSTER => (one(says::SPEEDS_BATTLE, 2), None),
            JUMP_GATE => (
                whole(says::JUMPS_TO_GATES),
                Some(note::PART_OF_UNKNOWN_ORIGIN),
            ),
            BEAM_DEFLECTOR => (whole(says::DEFLECTS_BEAMS), None),
            _ => return None,
        };
        self.plain(self.area.top, &text);
        note
    }

    fn orbital(&mut self, item: usize) -> Option<u16> {
        use orbital::*;
        let part = SPECIALS_SB.get(item)?;
        let gate = stargate::RANGE.get(item).copied();
        let does = match gate {
            Some(_) => says::JUMPS_FLEETS,
            None => says::FLINGS_PACKETS,
        };
        let mut y = self.plain(self.area.top, self.text(does)) + 3 * LINE / 2;
        let warning = if let Some(range) = gate {
            let (mass, range) = (i32::from(part.ability), i32::from(range));
            let limit = |limit: i32, text: String| match limit {
                -1 => self.text(UNLIMITED).to_string(),
                _ => text,
            };
            let masses = limit(mass, format!("{mass}kT"));
            let ranges = limit(range, fill(self.text(LIGHT_YEARS), &[&range]));
            self.lead(y, SAFE_MASS, &masses);
            y += LINE;
            self.lead(y, SAFE_RANGE, &ranges);
            let (heavier, further) = (5 * mass, 5 * range);
            match (mass, range) {
                (-1, -1) => None,
                (-1, _) => Some(fill(self.text(says::GATES_FURTHER), &[&further])),
                (_, -1) => Some(fill(self.text(says::GATES_HEAVIER), &[&heavier])),
                _ => {
                    let text = self.text(says::GATES_FURTHER_AND_HEAVIER);
                    Some(fill(text, &[&heavier, &further]))
                }
            }
        } else {
            self.lead(y, WARP, &part.ability.to_string());
            y += LINE;
            let text = match item {
                MASS_DRIVER_5 => says::RECEIVER_NEEDS_A_DRIVER,
                _ => says::RECEIVER_NEEDS_AS_GOOD,
            };
            Some(self.text(text).to_string())
        };
        if let Some(warning) = warning {
            self.wrapped(y + LINE + 4, &warning, SMALL, Color::DARK_RED);
        }
        match item {
            STARGATE_100_250 | STARGATE_150_600 | STARGATE_300_500 => {
                Some(note::GATES_NOT_FOR_HYPER_EXPANSION)
            }
            STARGATE_ANY_300..=STARGATE_ANY_ANY => Some(note::STARGATE_NEEDS_TRAVELER),
            MASS_DRIVER_7 | ULTRA_DRIVER_10 => None,
            _ => Some(note::DRIVER_NEEDS_PACKET_PHYSICS),
        }
    }

    fn mine_layer(&mut self, item: usize) -> Option<u16> {
        const MINE_DISPENSER_50: usize = 1;
        const SPEED_TRAP_20: usize = 7;
        let layer = MINE_LAYERS.get(item)?;
        // The speed a field lets pass, the chance of a hit for each warp above it in tenths of a
        // percent, and what a hit does to each ship and to the fleet at the least; a ship with
        // ram scoops takes the second number.
        let (warp, chance, ship, fleet) = match item {
            ..=3 => (4, 3, (100, 125), (500, 600)),
            4..=6 => (6, 10, (500, 600), (2000, 2500)),
            _ => (5, 35, (0, 0), (0, 0)),
        };
        let values = [
            (10 * i32::from(layer.ability)).to_string(),
            fill(self.text(WARP_NUMBER), &[&warp]),
            fill(
                self.text(TENTHS_OF_PERCENT),
                &[&(chance / 10), &(chance % 10)],
            ),
            fill(self.text(PER_ENGINE), &[&ship.0, &ship.1]),
            fill(self.text(WITH_SCOOPS), &[&fleet.0, &fleet.1]),
        ];
        let x = self.area.left + BOLD.width(self.text(MINES_LAID + 4));
        for (label, value) in (MINES_LAID..).zip(&values) {
            self.canvas
                .text_right(x, self.area.top, self.text(label), BOLD, TEXT);
            self.canvas.text(x + 4, self.area.top, value, PLAIN, TEXT);
            self.area.top += LINE;
        }
        self.paragraph(self.text(says::NUMBERS_WITH_SCOOPS), SMALL);
        Some(match item {
            MINE_DISPENSER_50 => note::MINE_NOT_FOR_WAR_MONGER,
            SPEED_TRAP_20 => note::MINE_NEEDS_DEMOLITION_OR_STRENGTH,
            _ => note::MINE_NEEDS_DEMOLITION,
        })
    }

    fn mining_robot(&mut self, item: usize) -> Option<u16> {
        const ROBO_MIDGET_MINER: usize = 0;
        const ROBO_ULTRA_MINER: usize = 5;
        const ALIEN_MINER: usize = 6;
        const ORBITAL_ADJUSTER: usize = 7;
        let robot = MINING.get(item)?;
        if item == ORBITAL_ADJUSTER {
            self.plain(self.area.top, self.text(says::TERRAFORMS_FROM_ORBIT));
            return Some(note::PART_NEEDS_CLAIM_ADJUSTER);
        }
        let (up_to, from) = (says::MINES_UP_TO, says::FROM_EMPTY_PLANETS);
        let mut text = format!("{}{}{}", self.text(up_to), robot.ability, self.text(from));
        let note = match item {
            ROBO_MIDGET_MINER | ROBO_ULTRA_MINER => Some(note::ROBOT_NEEDS_ADVANCED_MINING),
            2..=4 => Some(note::ROBOT_NOT_WITH_BASIC_MINING),
            ALIEN_MINER => {
                text.push_str(self.text(says::MINER_CLOAKS_AND_JAMS));
                Some(note::PART_OF_UNKNOWN_ORIGIN)
            }
            _ => None,
        };
        self.plain(self.area.top, &text);
        note
    }

    fn terraforming(&mut self, item: usize) -> Option<u16> {
        /// The first eight change all three values of a planet; then four each change one.
        const TOTAL: usize = 8;
        let reach = TERRAFORMING.get(item)?.ability;
        let (text, note) = if item < TOTAL {
            let text = fill(self.text(says::CHANGES_ALL_THREE), &[&reach]);
            (text, Some(note::NEEDS_TOTAL_TERRAFORMING))
        } else {
            let what = ENVIRONMENT.get((item - TOTAL) / 4)?;
            (fill(self.text(says::CHANGES_ONE), &[what, &reach]), None)
        };
        self.plain(self.area.top, &text);
        note
    }

    fn planetary(&mut self, item: usize) -> Option<u16> {
        const LAST_SCANNER: usize = 8;
        const FIRST_DEFENSE: usize = 9;
        const MISSILE_BATTERY: usize = 10;
        const LAST_DEFENSE: usize = 13;
        const GENESIS_DEVICE: usize = 14;
        let rating = i32::from(PLANETARY.get(item)?.ability);
        let top = self.area.top;
        match item {
            ..=LAST_SCANNER => {
                let fleets = fill(self.text(says::SEES_FLEETS), &[&rating.abs()]);
                let last = self.plain(top, &fleets);
                if rating >= 0 {
                    return Some(note::PLANETARY_NOT_FOR_ALTERNATE_REALITY);
                }
                let planets = fill(self.text(says::SCANS_FROM_AFAR), &[&(-rating >> 1)]);
                self.plain(last + 3 * LINE / 2, &planets);
                Some(note::SCANNER_NOT_WITHOUT_ADVANCED)
            }
            FIRST_DEFENSE..=LAST_DEFENSE => {
                graphs::coverage(self.canvas, self.world, self.area, rating);
                Some(match item {
                    ..=MISSILE_BATTERY => note::PLANETARY_NOT_FOR_ALTERNATE_REALITY,
                    _ => note::DEFENSE_NOT_FOR_WAR_MONGER,
                })
            }
            GENESIS_DEVICE => {
                self.plain(top, self.text(says::GIVES_NEW_BIRTH));
                Some(note::PROCESS_OF_UNKNOWN_ORIGIN)
            }
            _ => None,
        }
    }
}

/// The note of a ship's hull: the trait it takes, mostly.
fn hull_note(item: usize) -> Option<u16> {
    use hull::*;
    Some(match item {
        SUPER_FREIGHTER | FUEL_TRANSPORT => note::HULL_NEEDS_INNER_STRENGTH,
        SCOUT..=DESTROYER => note::SCANNER_FOR_JACK_OF_ALL_TRADES,
        BATTLE_CRUISER | DREADNOUGHT => note::HULL_NEEDS_WAR_MONGER,
        ROGUE | STEALTH_BOMBER => note::HULL_NEEDS_STEALTH,
        MINI_COLONY_SHIP | META_MORPH => note::HULL_NEEDS_HYPER_EXPANSION,
        MIDGET_MINER | MINER | ULTRA_MINER => note::HULL_NEEDS_ADVANCED_MINING,
        MAXI_MINER => note::HULL_NOT_WITH_BASIC_MINING,
        MINI_MINE_LAYER | SUPER_MINE_LAYER => note::HULL_NEEDS_DEMOLITION,
        MINI_MORPH => note::HULL_OF_UNKNOWN_ORIGIN,
        _ => return None,
    })
}
