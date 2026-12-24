//! What things are called.

use stars_core::fleet::Fleet;
use stars_core::startup::FIRST_STARBASE_SLOT;

use crate::art::Art;
use crate::game::Game;
use crate::view::Object;

pub const MINERALS: [&str; 3] = ["Ironium", "Boranium", "Germanium"];
pub const MINEFIELDS: [&str; 3] = ["Standard", "Heavy", "Speed Bump"];
pub const ENVIRONMENT: [&str; 3] = ["Gravity", "Temperature", "Radiation"];

/// A reading of gravity, temperature or radiation as the original writes it, from its 0 to 100.
#[must_use]
pub fn environment_value(variable: usize, value: i32) -> String {
    match variable {
        0 => {
            let off = (value - 50).abs();
            let above = if off <= 25 {
                off * 4 + 100
            } else {
                (off - 25) * 24 + 200
            };
            // Below the middle it is one g divided by what it is as far above it.
            let hundredths = if value < 50 { 10000 / above } else { above };
            format!("{}.{:02}g", hundredths / 100, hundredths % 100)
        }
        1 => format!("{}\u{ba}C", value * 4 - 200),
        _ => format!("{value}mR"),
    }
}

/// All of a race's people: the plural name it was given, or its name with an `s`.
#[must_use]
pub fn plural_of(name: &str, plural: &str) -> String {
    if !plural.trim().is_empty() {
        return plural.trim_end().to_string();
    }
    let mut name = name.trim_end().to_string();
    if !(name.ends_with('s') || name.ends_with("se")) {
        name.push('s');
    }
    name
}

const DEEP_SPACE: u16 = 0x351;
const FLEET: u16 = 0x4d9;
/// How long a design's name can be in the name of a fleet.
const LONGEST: usize = 28;
/// The hulls of ships that only carry fuel.
const TANKERS: [i16; 2] = [25, 26];

impl Game {
    /// A player's race: one of its people, or all of them, with nothing before it.
    #[must_use]
    pub fn race_name(&self, player: usize, plural: bool) -> String {
        let named = self
            .state
            .players
            .get(player)
            .filter(|p| !p.name.is_empty());
        let Some(named) = named else {
            let end = if plural { "" } else { "'s" };
            return format!("Player {}{end}", player + 1);
        };
        if plural {
            return plural_of(&named.name, &named.plural_name);
        }
        named.name.trim_end().to_string()
    }

    /// The design most of a fleet's ships are of, and of how many designs they are.
    #[must_use]
    pub fn main_design(&self, fleet: &Fleet) -> (Option<u8>, usize) {
        let owner = usize::try_from(fleet.owner).unwrap_or(0);
        let ships = fleet.stacks.iter().filter(|s| s.count > 0);
        let (mut main, mut most) = (None, 0);
        for stack in ships.clone() {
            if stack.count > most {
                main = Some(stack.design);
                let tanker = TANKERS.contains(&self.hull(owner, stack.design));
                most = stack.count - i32::from(tanker);
            }
        }
        (main, ships.count())
    }

    /// The hull of a design, the player's own or one they have seen, or -1.
    #[must_use]
    pub fn hull(&self, owner: usize, slot: u8) -> i16 {
        let slot = usize::from(slot);
        let own = self.state.designs.get(owner).and_then(|d| d.get(slot));
        let own = own.map(|d| d.hull_id).filter(|hull| *hull >= 0);
        let seen = self
            .designs_seen
            .get(&(owner, slot))
            .map(|d| i16::from(d.hull_id));
        // The hulls of starbases follow those of ships.
        let base = slot >= usize::from(FIRST_STARBASE_SLOT);
        let seen = seen.map(|hull| if base && hull < 32 { hull + 32 } else { hull });
        own.or(seen).unwrap_or(-1)
    }

    #[must_use]
    pub fn design_name(&self, owner: usize, slot: u8) -> Option<&str> {
        let slot = usize::from(slot);
        let own = self.state.designs.get(owner).and_then(|d| d.get(slot));
        let own = own.filter(|d| d.hull_id >= 0).map(|d| d.name.as_str());
        own.or_else(|| Some(self.designs_seen.get(&(owner, slot))?.name.as_str()))
    }

    /// A design as lists of ships call it. Those of another player that share a name are told apart
    /// by a Roman number, in the order of their places.
    #[must_use]
    pub fn design_label(&self, owner: usize, slot: u8) -> String {
        let name = self.design_name(owner, slot).unwrap_or_default();
        let ships = (0..FIRST_STARBASE_SLOT).filter(|other| *other != slot);
        let same = ships.filter(|other| self.design_name(owner, *other) == Some(name));
        let (others, before) = same.fold((0, 0), |(others, before), other| {
            (others + 1, before + usize::from(other < slot))
        });
        if owner == self.me || others == 0 {
            return name.to_string();
        }
        let tens = "X".repeat((before + 1) / 10);
        const ONES: [&str; 10] = ["", "I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX"];
        format!("{name} ({tens}{})", ONES[(before + 1) % 10])
    }

    /// A fleet by [`Fleet::word`], with its owner's race before it when that is somebody else.
    #[must_use]
    pub fn fleet_name(&self, word: u16, art: &Art) -> String {
        let word = word & 0x7fff;
        let owner = usize::from(word >> 9 & 0xf);
        let whose = if owner == self.me {
            String::new()
        } else {
            format!("{} ", self.race_name(owner, false))
        };
        let fleet = self.fleet(word);
        if let Some(name) = fleet.and_then(|f| f.name.as_ref()) {
            return format!("{whose}{name}");
        }
        let main = fleet.map(|f| self.main_design(f));
        let design = main.and_then(|(design, count)| {
            let name = self.design_name(owner, design?)?;
            let name: String = name.chars().take(LONGEST).collect();
            Some(if count > 1 { format!("{name}+") } else { name })
        });
        let design = design.unwrap_or_else(|| art.string(FLEET).to_string());
        format!("{whose}{design} #{}", (word & 0x1ff) + 1)
    }

    #[must_use]
    pub fn planet_name(&self, id: i16) -> &str {
        let id = usize::try_from(id).ok();
        let position = id.and_then(|id| self.universe.planets.get(id));
        let name = position.and_then(|p| stars_formats::planet_name(p.name_index));
        name.unwrap_or("")
    }

    /// Where something is: the planet, fleet or thing that is there, or the place in space.
    #[must_use]
    pub fn place_name(&self, object: Object, art: &Art) -> String {
        match object {
            Object::Planet(id) => self.planet_name(id).to_string(),
            Object::Fleet(word) => self.fleet_name(word, art),
            Object::Thing(word) => self.thing_name(word, art),
            Object::Space(at) if (at.x, at.y) == (-1, -1) => art.string(DEEP_SPACE).to_string(),
            Object::Space(at) => format!("Space ({}, {})", at.x, at.y),
        }
    }

    /// A minefield, packet, wormhole or trader, by its number with its kind and owner.
    #[must_use]
    pub fn thing_name(&self, word: u16, art: &Art) -> String {
        const PACKET: u16 = 1;
        const WORMHOLE: u16 = 2;
        const TRADER: u16 = 3;
        const SALVAGE: u16 = 0x385;
        const WORMHOLE_NAME: u16 = 0x4d5;
        const TRADER_NAME: u16 = 0x4d6;
        let (kind, owner) = (word >> 13, usize::from(word >> 9 & 0xf));
        let whose = if owner == self.me {
            String::new()
        } else {
            format!("{} ", self.race_name(owner, false))
        };
        let number = word & 0x1ff;
        let of_owner = |of: i16| usize::try_from(of).is_ok_and(|of| of == owner);
        match kind {
            0 => {
                let mut fields = self.state.minefields.iter();
                let field = fields.find(|f| f.id == number && of_owner(f.owner));
                field.map_or_else(String::new, |f| {
                    format!(
                        "{whose}{} Mine Field",
                        MINEFIELDS[usize::from(f.kind).min(2)]
                    )
                })
            }
            PACKET => {
                let mut packets = self.state.packets.iter();
                let packet = packets.find(|p| p.id == number && of_owner(p.owner));
                packet.map_or_else(String::new, |p| {
                    if p.warp == 0 {
                        art.string(SALVAGE).to_string()
                    } else {
                        format!("{whose}Mineral Packet")
                    }
                })
            }
            WORMHOLE => art.string(WORMHOLE_NAME).to_string(),
            TRADER => art.string(TRADER_NAME).to_string(),
            _ => String::new(),
        }
    }
}
