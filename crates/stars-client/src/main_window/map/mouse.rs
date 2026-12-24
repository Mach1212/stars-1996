//! What the mouse does on the map: selecting what is under it, taking command of what is the player's
//! own, and going through everything of theirs at a place.

use stars_core::fleet::Fleet;
use stars_core::movement::Point as Place;

use super::find::{self, nearest, Scan, ANYTHING, FLEET, PLANET};
use super::MapPane;
use crate::game::Game;
use crate::gfx::{Point, Size};
use crate::input::{Button, Input};
use crate::view::{Command, View};
use crate::win::Answer;
use crate::world::{Session, World};

/// The pointer of the map, by its name in the original.
const POINTER: &str = "ScannerCur";

/// The next of the player's own where the commanded one is: the fleets after it, then the planet,
/// then the first fleet again.
fn next_here(game: &Game, view: &View, scan: &mut Scan) -> bool {
    let (me, fleets) = (game.owner(), &game.state.fleets);
    let place = find::commanded_place(game, view);
    let (after, orbited) = match view.command {
        Command::Planet(id) => (0, Some(id)),
        Command::Fleet(word) => {
            let Some(at) = fleets.iter().position(|fleet| fleet.word() == word) else {
                return false;
            };
            let orbited = fleets[at].orbiting.and_then(|id| i16::try_from(id).ok());
            (at + 1, orbited)
        }
    };
    let mine = |fleet: &&Fleet| fleet.owner == me;
    let here = |fleet: &Fleet| Some(fleet.position) == place && fleet.owner == me;
    if let Some(next) = fleets.iter().skip(after).position(here) {
        (scan.class, scan.fleet) = (FLEET, Some(after + next));
        return true;
    }
    let own = |id: &i16| game.planet(*id).is_some_and(|planet| game.is_mine(planet));
    if let Some(id) = orbited.filter(own) {
        (scan.class, scan.planet) = (PLANET, Some(id));
        return true;
    }
    let mut first = fleets.iter().enumerate().filter(|(_, fleet)| mine(fleet));
    let first = first.find(|(_, fleet)| fleet.position == scan.at);
    match first {
        Some((at, fleet)) if view.command != Command::Fleet(fleet.word()) => {
            (scan.class, scan.fleet) = (FLEET, Some(at));
            true
        }
        _ => false,
    }
}

impl MapPane {
    /// Scrolls no further than it takes to show a place away from the map's edges.
    fn reveal(&mut self, at: Place, map: Size, view: &mut View) {
        self.frame.reveal(at, map);
        self.scrolled(map, view);
    }

    /// Selects what was found. A planet there is what is selected, unless something else at its
    /// place was asked for by name; a stop of the commanded fleet there becomes the chosen one, and
    /// the map goes where it is.
    pub(super) fn select(&mut self, session: &mut Session, mut scan: Scan, named: bool, map: Size) {
        if scan.all & PLANET != 0 && !named {
            scan.class = PLANET;
        }
        let (game, view) = (&session.game, &mut session.view);
        view.selected = scan.object(game);
        if let Some(stop) = scan.waypoint.filter(|stop| *stop != view.waypoint) {
            view.waypoint = stop;
            self.reveal(scan.at, map, view);
        }
    }

    /// Takes command of the player's own planet or fleet that was found.
    fn command(&mut self, session: &mut Session, mut scan: Scan, map: Size) {
        let game = &session.game;
        let fleet = scan.fleet.and_then(|at| game.state.fleets.get(at));
        let planet = scan.planet.and_then(|id| game.planet(id));
        let command = match scan.class {
            PLANET => planet.filter(|planet| game.is_mine(planet)),
            _ => None,
        };
        let command = command.map(|planet| Command::Planet(planet.id));
        let own = fleet.filter(|fleet| scan.class == FLEET && fleet.owner == game.owner());
        let Some(command) = command.or(own.map(|fleet| Command::Fleet(fleet.word()))) else {
            return;
        };
        if scan.class == FLEET {
            scan.waypoint = None;
        }
        session.view.take_command(command);
        // A fleet in orbit is commanded, and its planet is what stays selected.
        self.select(session, scan, false, map);
    }

    /// What a press does on the place that was selected already: it takes command of what is
    /// there, and goes through everything of the player's own where the commanded one is.
    fn again(&mut self, session: &mut Session, mut scan: Scan, map: Size) {
        if scan.class != FLEET && scan.class != PLANET {
            return;
        }
        let (game, view) = (&session.game, &session.view);
        if Some(scan.at) == find::commanded_place(game, view) {
            if !next_here(game, view, &mut scan) {
                return;
            }
        } else if scan.class == PLANET {
            let Some(planet) = scan.planet.and_then(|id| game.planet(id)) else {
                return;
            };
            if !game.is_mine(planet) {
                if scan.all & FLEET == 0 {
                    return;
                }
                scan.class = FLEET;
            }
        }
        self.command(session, scan, map);
    }

    pub(super) fn press(&mut self, button: Button, input: &Input, world: &mut World) -> Answer {
        let Some(parts) = self.parts() else {
            return Answer::Nothing;
        };
        let map = Size::new(parts.map.width(), parts.map.height());
        let meant = button == Button::Left && parts.map.contains(input.at);
        let Some(session) = world.session.as_mut().filter(|_| meant) else {
            return Answer::Nothing;
        };
        let at = self.frame.in_universe(input.at);
        let (game, view) = (&session.game, &session.view);
        let scan = nearest(game, view, at, ANYTHING);
        let again = Some(scan.at) == view.position(game, view.selected);
        self.select(session, scan, false, map);
        if again {
            self.again(session, scan, map);
        }
        Answer::Nothing
    }

    pub(super) fn pointer_at(&self, at: Point) -> Option<&'static str> {
        let parts = self.parts().filter(|parts| parts.map.contains(at));
        parts.map(|_| POINTER)
    }
}
