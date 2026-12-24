//! What the mouse does on the map: selecting what is under it, taking command of what is the player's
//! own, going through everything of theirs at a place, and giving the commanded fleet waypoints.

use stars_core::fleet::Fleet;
use stars_core::movement::Point as Place;
use stars_formats::task;

use super::find::{self, nearest, Scan, ANYTHING, FLEET, PLANET, WAYPOINT};
use super::geometry::to_light_years;
use super::MapPane;
use crate::game::Game;
use crate::gfx::{Point, Size};
use crate::input::{Button, Input};
use crate::main_window::command::orders;
use crate::main_window::command::waypoints::known_empty;
use crate::view::{Command, View};
use crate::win::message::{Buttons, MessageBox};
use crate::win::Answer;
use crate::world::{Session, World};

/// The most stops a fleet's orders hold, with the place it is at.
const MOST_STOPS: usize = 87;
const TOO_MANY: u16 = 0x507;
/// The task's own number for laying mines until other orders come.
const WITHOUT_END: [u8; 2] = [5, 0];
/// The pointers of the map, by their names in the original.
const POINTER: &str = "ScannerCur";
const ADDING: &str = "ScannerAdd";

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

    /// Gives the commanded fleet a stop after the chosen one: at what was found if that is within
    /// reach of the press, and else at the place in space. It takes its orders from the stop before.
    fn add_stop(&mut self, world: &mut World, at: Place, mut scan: Scan, map: Size) -> Answer {
        let Some(session) = &mut world.session else {
            return Answer::Nothing;
        };
        let (game, view) = (&mut session.game, &mut session.view);
        let (Command::Fleet(word), Some(fleet)) = (view.command, find::commanded(game, view))
        else {
            return Answer::Nothing;
        };
        if fleet.waypoints.len() >= MOST_STOPS {
            let text = world.art.string(TOO_MANY);
            let text = text.replace("%d", &(MOST_STOPS - 1).to_string());
            return MessageBox::answer(text, Buttons::Ok);
        }
        let Some(chosen) = fleet.waypoints.get(view.waypoint) else {
            return Answer::Nothing;
        };
        let index = view.waypoint + 1;
        let reach = to_light_years(view.zoom, find::REACH);
        let (dx, dy) = (
            i32::from(at.x) - i32::from(scan.at.x),
            i32::from(at.y) - i32::from(scan.at.y),
        );
        if dx * dx + dy * dy > reach * reach {
            scan = Scan {
                at,
                class: WAYPOINT,
                all: WAYPOINT,
                waypoint: Some(index),
                ..Scan::NOTHING
            };
        }
        let next = fleet.waypoints.get(index);
        if scan.at == chosen.position || next.is_some_and(|next| next.position == scan.at) {
            return Answer::Nothing;
        }
        let mut stop = chosen.clone();
        stop.position = scan.at;
        (stop.target_class, stop.target) = (scan.class, scan.target(game));
        let mines_for_good =
            chosen.task == task::LAY_MINES && chosen.task_data.get(..2) == Some(&WITHOUT_END[..]);
        let mut flown = fleet.clone();
        flown.waypoints.insert(index, stop);
        flown.waypoints[index].warp = game.state.best_warp(&flown, index, &known_empty(game));
        orders::set_waypoints(game, word, &flown.waypoints);
        // A fleet that goes on cannot lay mines where it was until other orders come.
        if mines_for_good {
            orders::change_waypoint(game, word, index - 1, |stop| {
                (stop.task, stop.transport) = (task::NONE, None);
                stop.task_data.clear();
            });
        }
        (scan.class, scan.waypoint) = (WAYPOINT, Some(index));
        scan.all |= WAYPOINT;
        self.select(session, scan, false, map);
        Answer::Nothing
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
        let fleet = matches!(view.command, Command::Fleet(_));
        if fleet && (input.mods.shift || view.add_waypoints) {
            return self.add_stop(world, at, scan, map);
        }
        let again = Some(scan.at) == view.position(game, view.selected);
        self.select(session, scan, false, map);
        if again {
            self.again(session, scan, map);
        }
        Answer::Nothing
    }

    pub(super) fn pointer_at(&self, at: Point, session: &Session) -> Option<&'static str> {
        self.parts().filter(|parts| parts.map.contains(at))?;
        let view = &session.view;
        let adding = match view.command {
            Command::Fleet(_) => self.mods.shift || view.add_waypoints,
            Command::Planet(_) => false,
        };
        Some(if adding { ADDING } else { POINTER })
    }
}
