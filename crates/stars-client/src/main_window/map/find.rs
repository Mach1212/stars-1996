//! What is where on the map, as the original finds it under the pointer.

use stars_core::fleet::Fleet;
use stars_core::movement::Point as Place;

use super::geometry::to_light_years;
use crate::game::Game;
use crate::view::{Command, Object, View};

/// The classes of what can be at a place, a bit each as waypoints store them: a place in space is a
/// waypoint of the commanded fleet here.
pub use stars_core::fleet::grobj::{FLEET, PLANET, POSITION as WAYPOINT, THING};
pub const ANYTHING: u8 = PLANET | FLEET | WAYPOINT | THING;
/// Only what is at the place itself counts, or within 20 pixels of it.
pub const HERE: u8 = 0x80;
pub const NEAR: u8 = 0x40;
const ALONE: u8 = 0x20;

/// How near the pointer has to be to something, in pixels.
pub const REACH: i32 = 20;

/// What was found at a place: the nearest object, and what else is exactly where it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scan {
    pub at: Place,
    /// The class of what was found, or nothing.
    pub class: u8,
    /// The classes of everything at that place.
    pub all: u8,
    pub planet: Option<i16>,
    /// A fleet's place among the game's fleets.
    pub fleet: Option<usize>,
    pub waypoint: Option<usize>,
    /// A thing by its number with its kind and owner.
    pub thing: Option<u16>,
}

impl Scan {
    pub const NOTHING: Self = Self {
        at: Place { x: 0, y: 0 },
        class: 0,
        all: 0,
        planet: None,
        fleet: None,
        waypoint: None,
        thing: None,
    };

    /// What the view calls it.
    #[must_use]
    pub fn object(&self, game: &Game) -> Object {
        let fleet = self.fleet.and_then(|at| game.state.fleets.get(at));
        match (self.class, self.planet, fleet, self.thing) {
            (PLANET, Some(id), _, _) => Object::Planet(id),
            (FLEET, _, Some(fleet), _) => Object::Fleet(fleet.word()),
            (THING, _, _, Some(word)) => Object::Thing(word),
            _ => Object::Space(self.at),
        }
    }

    /// The number a waypoint there has for its target: the planet's, the fleet's or the thing's,
    /// or for a place in space the waypoint's own.
    #[must_use]
    pub fn target(&self, game: &Game) -> Option<u16> {
        let fleet = self.fleet.and_then(|at| game.state.fleets.get(at));
        match self.class {
            PLANET => self.planet.and_then(|id| u16::try_from(id).ok()),
            FLEET => fleet.map(Fleet::word),
            THING => self.thing,
            _ => self.waypoint.and_then(|at| u16::try_from(at).ok()),
        }
    }
}

/// The fleet the player commands, with its waypoints.
#[must_use]
pub fn commanded<'a>(game: &'a Game, view: &View) -> Option<&'a Fleet> {
    match view.command {
        Command::Fleet(word) => game.fleet(word),
        Command::Planet(_) => None,
    }
}

/// Where the commanded planet or fleet is.
#[must_use]
pub fn commanded_place(game: &Game, view: &View) -> Option<Place> {
    match view.command {
        Command::Planet(id) => view.position(game, Object::Planet(id)),
        Command::Fleet(word) => view.position(game, Object::Fleet(word)),
    }
}

struct Search<'a> {
    game: &'a Game,
    view: &'a View,
    from: Place,
    /// The square of how far away the nearest object so far is.
    reach: i64,
    found: Scan,
}

/// How something stands to what was found before it.
enum Rank {
    Nearest,
    /// As near as what was found and of no higher class, or at the very same place.
    Beside,
}

impl Search<'_> {
    fn rank(&mut self, at: Place, higher: u8) -> Option<Rank> {
        let (dx, dy) = (
            i64::from(self.from.x) - i64::from(at.x),
            i64::from(self.from.y) - i64::from(at.y),
        );
        let far = dx * dx + dy * dy;
        if far > self.reach {
            None
        } else if (far == self.reach && self.found.class & higher == 0) || at == self.found.at {
            Some(Rank::Beside)
        } else if far < self.reach {
            self.reach = far;
            Some(Rank::Nearest)
        } else {
            None
        }
    }

    fn planets(&mut self) {
        let places = self.game.universe.planets_resolved();
        for planet in &places {
            let (Ok(x), Ok(id)) = (i16::try_from(planet.x), i16::try_from(planet.id)) else {
                continue;
            };
            let at = Place::new(x, i16::try_from(planet.y).unwrap_or(i16::MAX));
            let (dx, dy) = (
                i64::from(self.from.x) - i64::from(at.x),
                i64::from(self.from.y) - i64::from(at.y),
            );
            let far = dx * dx + dy * dy;
            if far <= self.reach && (far != self.reach || self.reach == 0) {
                self.reach = far;
                self.found = Scan {
                    at,
                    class: PLANET,
                    all: PLANET,
                    planet: Some(id),
                    ..self.found
                };
            }
        }
    }

    fn fleets(&mut self) {
        let me = self.game.owner();
        let fleets = &self.game.state.fleets;
        for (i, fleet) in fleets.iter().enumerate() {
            let Some(rank) = self.rank(fleet.position, PLANET) else {
                continue;
            };
            let found = &mut self.found;
            if matches!(rank, Rank::Beside) {
                // One of the player's own takes the place of somebody else's, and nothing else does.
                let before = found.fleet.filter(|_| found.all & FLEET != 0);
                let kept = before.and_then(|at| fleets.get(at));
                if kept.is_some_and(|kept| kept.owner == me || fleet.owner != me) {
                    continue;
                }
                found.fleet = Some(i);
                found.all |= FLEET;
                if found.class != 0 {
                    continue;
                }
            }
            *found = Scan {
                at: fleet.position,
                class: FLEET,
                all: FLEET,
                planet: None,
                fleet: Some(i),
                ..*found
            };
        }
    }

    fn things(&mut self) {
        for (word, at) in self.game.things() {
            let Some(rank) = self.rank(at, PLANET | FLEET) else {
                continue;
            };
            let found = &mut self.found;
            if matches!(rank, Rank::Beside) {
                if found.all & THING != 0 {
                    continue;
                }
                found.thing = Some(word);
                found.all |= THING;
                if found.class != 0 {
                    continue;
                }
            }
            *found = Scan {
                at,
                class: THING,
                all: THING,
                planet: None,
                fleet: None,
                thing: Some(word),
                ..*found
            };
        }
    }

    fn waypoints(&mut self) {
        let Some(fleet) = commanded(self.game, self.view) else {
            return;
        };
        // Of several stops at one place the last counts, unless an earlier one is selected there.
        let selected = self.view.position(self.game, self.view.selected);
        let chosen = fleet.waypoints.get(self.view.waypoint);
        let kept = chosen.filter(|stop| Some(stop.position) == selected);
        let kept = kept.map(|_| self.view.waypoint);
        for (i, waypoint) in fleet.waypoints.iter().enumerate().rev() {
            let Some(rank) = self.rank(waypoint.position, PLANET | FLEET | THING) else {
                continue;
            };
            let found = &mut self.found;
            if matches!(rank, Rank::Beside) {
                if found.all & WAYPOINT != 0 && Some(i) != kept {
                    continue;
                }
                found.waypoint = Some(i);
                found.all |= WAYPOINT;
                if found.class != 0 {
                    continue;
                }
            }
            *found = Scan {
                at: waypoint.position,
                class: WAYPOINT,
                all: WAYPOINT,
                planet: None,
                fleet: None,
                thing: None,
                waypoint: Some(i),
            };
        }
    }
}

/// The object of some classes nearest to a place, with everything else that is where it is.
#[must_use]
pub fn nearest(game: &Game, view: &View, from: Place, classes: u8) -> Scan {
    let reach = if classes & NEAR != 0 {
        let reach = i64::from(to_light_years(view.zoom, REACH));
        reach * reach
    } else if classes & HERE != 0 {
        0
    } else {
        1_000_000_000
    };
    let mut search = Search {
        game,
        view,
        from,
        reach,
        found: Scan::NOTHING,
    };
    if classes & PLANET != 0 {
        search.planets();
    }
    if classes & FLEET != 0 {
        search.fleets();
    }
    if classes & THING != 0 {
        search.things();
    }
    if classes & WAYPOINT != 0 {
        search.waypoints();
    }
    let mut found = search.found;
    if classes & ALONE == 0 && found.class != 0 {
        let others = (classes & ANYTHING) ^ ANYTHING | HERE | ALONE;
        let beside = nearest(game, view, found.at, others);
        found.planet = beside.planet.or(found.planet);
        found.fleet = beside.fleet.or(found.fleet);
        found.waypoint = beside.waypoint.or(found.waypoint);
        found.thing = beside.thing.or(found.thing);
        found.all |= beside.all;
    }
    found
}

/// What the view has selected, with everything else at its place.
#[must_use]
pub fn selected(game: &Game, view: &View) -> Option<Scan> {
    let at = view.position(game, view.selected)?;
    let mut scan = nearest(game, view, at, ANYTHING | HERE);
    match view.selected {
        Object::Planet(id) => (scan.class, scan.planet) = (PLANET, Some(id)),
        Object::Fleet(word) => {
            let fleets = &game.state.fleets;
            scan.fleet = fleets.iter().position(|f| f.word() == word);
            scan.class = FLEET;
        }
        Object::Thing(word) => (scan.class, scan.thing) = (THING, Some(word)),
        Object::Space(_) => scan.class = WAYPOINT,
    }
    scan.at = at;
    Some(scan)
}
