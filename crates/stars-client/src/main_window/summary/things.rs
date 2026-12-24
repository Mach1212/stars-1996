//! Where the planets and the things in space are, and which of them are at a place.

use stars_core::minefield::Minefield;
use stars_core::movement::Point;
use stars_core::packet::Packet;
use stars_core::wormhole::{MysteryTrader, Wormhole};

use crate::game::Game;
use crate::view::Object;

/// The kinds of things in space, which are part of the number of each.
pub const MINEFIELD: u16 = 0;
pub const PACKET: u16 = 1;
pub const WORMHOLE: u16 = 2;
pub const TRADER: u16 = 3;

/// A thing's number with its kind and its owner.
#[must_use]
pub fn thing_word(kind: u16, owner: i16, id: u16) -> u16 {
    kind << 13 | (u16::try_from(owner).unwrap_or(0) & 0xf) << 9 | id & 0x1ff
}

/// Something in space that is neither a planet nor a fleet.
#[derive(Debug, Clone, Copy)]
pub enum Thing<'a> {
    Field(&'a Minefield),
    /// A packet of minerals, or what is left of ships when it lies still.
    Packet(&'a Packet),
    Wormhole(&'a Wormhole),
    Trader(&'a MysteryTrader),
}

impl Game {
    /// A minefield, packet, wormhole or trader by its number with its kind and owner.
    #[must_use]
    pub fn thing(&self, word: u16) -> Option<Thing<'_>> {
        let state = &self.state;
        let (owner, id) = (i16::try_from(word >> 9 & 0xf).ok()?, word & 0x1ff);
        match word >> 13 {
            MINEFIELD => {
                let mut fields = state.minefields.iter();
                fields
                    .find(|f| f.id == id && f.owner == owner)
                    .map(Thing::Field)
            }
            PACKET => {
                let mut packets = state.packets.iter();
                packets
                    .find(|p| p.id == id && p.owner == owner)
                    .map(Thing::Packet)
            }
            WORMHOLE => state
                .wormholes
                .iter()
                .find(|w| w.id == id)
                .map(Thing::Wormhole),
            TRADER => state.traders.iter().find(|t| t.id == id).map(Thing::Trader),
            _ => None,
        }
    }

    /// Where a planet is, whether the player knows anything of it or not.
    #[must_use]
    pub fn planet_position(&self, id: i16) -> Option<Point> {
        let index = usize::try_from(id).ok()?;
        let planet = self.universe.planets_resolved().into_iter().nth(index)?;
        Some(Point::new(
            i16::try_from(planet.x).ok()?,
            i16::try_from(planet.y).ok()?,
        ))
    }

    /// The planet at a place.
    #[must_use]
    pub fn planet_at(&self, at: Point) -> Option<i16> {
        let planets = self.universe.planets_resolved();
        let place = (i64::from(at.x), i64::from(at.y));
        let here = |p: &stars_formats::Planet| (i64::from(p.x), i64::from(p.y)) == place;
        let found = planets.iter().position(here);
        found.and_then(|index| i16::try_from(index).ok())
    }

    /// Where a minefield, packet, wormhole or trader is, by its number with its kind and owner.
    #[must_use]
    pub fn thing_position(&self, word: u16) -> Option<Point> {
        self.things()
            .find(|(thing, _)| *thing == word)
            .map(|(_, at)| at)
    }

    /// Every thing in space the player knows of, in the order of the original's list, and where it is.
    pub fn things(&self) -> impl Iterator<Item = (u16, Point)> + '_ {
        let state = &self.state;
        let fields = state.minefields.iter();
        let fields = fields.map(|f| (thing_word(MINEFIELD, f.owner, f.id), f.position));
        let packets = state.packets.iter();
        let packets = packets.map(|p| (thing_word(PACKET, p.owner, p.id), p.position));
        let holes = state.wormholes.iter();
        let holes = holes.map(|w| (thing_word(WORMHOLE, 0, w.id), w.position));
        let traders = state.traders.iter();
        let traders = traders.map(|t| (thing_word(TRADER, 0, t.id), t.position));
        fields.chain(packets).chain(holes).chain(traders)
    }

    /// Where something on the map is.
    #[must_use]
    pub fn position_of(&self, object: Object) -> Option<Point> {
        match object {
            Object::Planet(id) => self.planet_position(id),
            Object::Fleet(word) => Some(self.fleet(word)?.position),
            Object::Thing(word) => self.thing_position(word),
            Object::Space(at) => Some(at),
        }
    }
}
