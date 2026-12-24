//! What a fleet or a planet finds where it is, to trade with.

use stars_core::movement::Point;
use stars_core::orders::packet_word;

use crate::game::Game;
use crate::view::{Command, Object};

/// Deep space as the other side of a transfer: what is put there is thrown away.
pub const DEEP_SPACE: Object = Object::Space(Point { x: -1, y: -1 });

const WORMHOLE: u16 = 2 << 13;
const TRADER: u16 = 3 << 13;

/// What is at a place, in the order the original's menus name it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Here {
    pub planet: Option<i16>,
    /// By [`stars_core::fleet::Fleet::word`], in the order of their owners and numbers.
    pub fleets: Vec<u16>,
    /// Minefields, packets and salvage, wormholes and traders, by number with kind and owner.
    pub things: Vec<u16>,
    /// How many of [`Self::things`] are minefields, which come first.
    minefields: usize,
    /// How many are packets and salvage, which come next.
    packets: usize,
}

impl Here {
    #[must_use]
    pub fn at(game: &Game, at: Point) -> Self {
        let state = &game.state;
        let planet = game.planets().find(|p| p.position == Some(at));
        let fleets = state.fleets.iter().filter(|f| f.position == at);
        let owner = |owner: i16| u16::try_from(owner).unwrap_or(0) << 9;
        let minefields = state.minefields.iter().filter(|m| m.position == at);
        let packets = state.packets.iter().filter(|p| p.position == at);
        let wormholes = state.wormholes.iter().filter(|w| w.position == at);
        let traders = state.traders.iter().filter(|t| t.position == at);
        let mut things: Vec<u16> = minefields.map(|m| owner(m.owner) | m.id).collect();
        let minefields = things.len();
        things.extend(packets.map(|p| packet_word(p.owner, p.id)));
        let packets = things.len() - minefields;
        things.extend(wormholes.map(|w| WORMHOLE | w.id));
        things.extend(traders.map(|t| TRADER | t.id));
        Self {
            planet: planet.map(|p| p.id),
            fleets: fleets.map(stars_core::fleet::Fleet::word).collect(),
            things,
            minefields,
            packets,
        }
    }

    /// The packets and salvage among the things.
    #[must_use]
    pub fn packets(&self) -> &[u16] {
        &self.things[self.minefields..self.minefields + self.packets]
    }

    /// The lines of a menu of what is here, with nothing for a line between its parts: the planet,
    /// the fleets and the things.
    #[must_use]
    pub fn lines(&self) -> Vec<Option<Object>> {
        let mut lines: Vec<_> = self
            .planet
            .map(Object::Planet)
            .map(Some)
            .into_iter()
            .collect();
        for part in [
            self.fleets
                .iter()
                .map(|f| Object::Fleet(*f))
                .collect::<Vec<_>>(),
            self.things.iter().map(|t| Object::Thing(*t)).collect(),
        ] {
            if !part.is_empty() && !lines.is_empty() {
                lines.push(None);
            }
            lines.extend(part.into_iter().map(Some));
        }
        lines
    }
}

/// Whom the list of a tile offers to the fleet or planet in command: the fleets there, then the
/// packets and salvage.
#[must_use]
pub fn company(game: &Game, command: Command) -> Vec<Object> {
    let (at, fleets): (_, Vec<u16>) = match command {
        Command::Planet(id) => {
            let orbit = u16::try_from(id).ok();
            let around = game.state.fleets.iter().filter(|f| f.orbiting == orbit);
            let at = game.planet(id).and_then(|p| p.position);
            (at, around.map(stars_core::fleet::Fleet::word).collect())
        }
        Command::Fleet(word) => {
            let at = game.fleet(word).map(|f| f.position);
            let here = at.map(|at| Here::at(game, at).fleets).unwrap_or_default();
            (
                at,
                here.into_iter().filter(|other| *other != word).collect(),
            )
        }
    };
    let packets = at.map(|at| Here::at(game, at).packets().to_vec());
    let fleets = fleets.into_iter().map(Object::Fleet);
    fleets
        .chain(packets.unwrap_or_default().into_iter().map(Object::Thing))
        .collect()
}

/// What the place of a fleet offers it: the planet, or deep space as long as no packet or salvage
/// is there.
#[must_use]
pub fn ground(game: &Game, fleet: u16) -> Option<Object> {
    let fleet = game.fleet(fleet)?;
    if let Some(planet) = fleet.orbiting {
        return i16::try_from(planet).ok().map(Object::Planet);
    }
    Here::at(game, fleet.position)
        .packets()
        .is_empty()
        .then_some(DEEP_SPACE)
}
