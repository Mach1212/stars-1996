//! What the mouse does on the map: selecting, taking command, the menu of what is at a place, giving
//! and dragging waypoints, measuring, and aiming a planet's mass driver or its route.

use stars_core::fleet::Fleet;
use stars_core::movement::Point as Place;
use stars_core::production::mass_driver_warp;
use stars_formats::task;

use super::find::{self, nearest, Scan, ANYTHING, FLEET, HERE, NEAR, PLANET, THING, WAYPOINT};
use super::geometry::to_light_years;
use super::{note, MapPane};
use crate::game::Game;
use crate::gfx::{Point, Rect, Size};
use crate::input::{Button, Event, Input, Mods};
use crate::main_window::command::orders;
use crate::main_window::command::waypoints::known_empty;
use crate::view::{Aim, Command, View};
use crate::win::menu::Item;
use crate::win::message::MessageBox;
use crate::win::popup::PopupMenu;
use crate::win::{Answer, Reply};
use crate::world::{Session, Wish, World};

/// The most stops a fleet's orders hold, with the place it is at.
const MOST_STOPS: usize = 87;
const TOO_MANY: u16 = 0x507;
const DELETE_STOP: u16 = 0x61;
/// How many lines the menu of a place has at most, and how many before the things there.
const MOST_LINES: usize = 100;
const MOST_FLEETS: usize = 98;
/// How far from where it starts a distance is first measured, in light years.
const SLACK: i16 = 3;
/// The task's own number for laying mines until other orders come.
const WITHOUT_END: [u8; 2] = [5, 0];
/// The pointers of the map, by their names in the original.
const POINTER: &str = "ScannerCur";
const ADDING: &str = "ScannerAdd";
const OPEN_HAND: &str = "OpenGrabCur";
const CLOSED_HAND: &str = "CloseGrabCur";

/// Where the mouse would put what it holds: on what was found, or at a place in space.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Target {
    pub scan: Scan,
    pub at: Place,
}

/// What the mouse holds on the map until its button is let go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Hold {
    /// A stop of the commanded fleet. It stays where it is until the pointer has left the stops.
    Stop {
        at: Point,
        over: Option<Target>,
        /// What was pressed on, and whether that was selected before: a stop that is let go where it
        /// was is a click.
        pressed: (Scan, bool),
    },
    /// A distance is measured from a place. Nothing shows before the pointer has gone some way.
    Tape { from: Place, over: Option<Target> },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Offer {
    Planet,
    /// A fleet's place among the game's fleets.
    Fleet(usize),
    Thing(u16),
    Rule,
}

/// What a window that the map opened is to tell.
pub(super) enum Asked {
    /// Which of everything at a place is meant.
    Menu(Scan, Vec<Offer>),
    /// Whether the stop that was dropped on a neighbor is to go, and whether the one before it is
    /// chosen then.
    Delete { back: bool },
}

/// Whether the nearest thing within reach of a place is a stop of the commanded fleet that can be
/// taken: not where the fleet is, unless it comes back there.
fn near_stop(game: &Game, view: &View, at: Place) -> bool {
    let Some(fleet) = find::commanded(game, view) else {
        return false;
    };
    let scan = nearest(game, view, at, ANYTHING | NEAR);
    let back = || fleet.waypoints.iter().skip(1);
    scan.all & WAYPOINT != 0
        && (scan.at != fleet.position || back().any(|stop| stop.position == scan.at))
}

/// What a waypoint is dropped on or a distance measured to: the nearest thing within reach, with
/// Shift only what is at the very place, and otherwise the place in space.
fn target(game: &Game, view: &View, at: Place, mods: Mods) -> Target {
    let how = if mods.shift { HERE } else { NEAR };
    let scan = nearest(game, view, at, ANYTHING | how);
    let at = if scan.class == 0 { at } else { scan.at };
    Target { scan, at }
}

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
    pub(super) fn reveal(&mut self, at: Place, map: Size, view: &mut View) {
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

    /// Aims the commanded planet's mass driver or its route at the planet that was found, or at
    /// nothing if that is the planet itself. Whether the press was meant for that.
    fn aim(session: &mut Session, scan: &Scan, mods: Mods) -> bool {
        let (game, view) = (&mut session.game, &mut session.view);
        let Command::Planet(id) = view.command else {
            return false;
        };
        let driver = game.planet(id);
        let driver = driver.is_some_and(|planet| mass_driver_warp(planet, game.designs()) > 0);
        let aim = if view.aim == Some(Aim::MassDriver) || mods.shift && driver {
            Aim::MassDriver
        } else if view.aim == Some(Aim::Route) || mods.ctrl {
            Aim::Route
        } else {
            return false;
        };
        let to = scan.planet.filter(|to| *to != id);
        orders::route(game, id, |planet| match aim {
            Aim::MassDriver => planet.fling_dest = to,
            Aim::Route => planet.route_dest = to,
        });
        if view.aim == Some(aim) {
            view.aim = None;
        }
        true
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
            world.wishes.push(Wish::Beep);
            let text = world.art.string(TOO_MANY);
            let text = text.replace("%d", &(MOST_STOPS - 1).to_string());
            return MessageBox::stop(text);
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

    /// Opens the menu of everything at the place of what was found, at that place.
    fn offer(&mut self, session: &Session, world: &World, scan: Scan, corner: Point) -> Answer {
        let (game, view) = (&session.game, &session.view);
        let (mut lines, mut texts, mut checked) = (Vec::new(), Vec::new(), None);
        if let Some(id) = scan.planet.filter(|_| scan.all & PLANET != 0) {
            checked = (view.command == Command::Planet(id)).then_some(0);
            lines.extend([Offer::Planet, Offer::Rule]);
            texts.extend([game.planet_name(id).to_string(), String::new()]);
        }
        for (at, fleet) in game.state.fleets.iter().enumerate() {
            if fleet.position != scan.at {
                continue;
            }
            if view.command == Command::Fleet(fleet.word()) {
                checked = Some(lines.len());
            }
            lines.push(Offer::Fleet(at));
            texts.push(game.fleet_name(fleet.word(), &world.art));
            if lines.len() >= MOST_FLEETS {
                break;
            }
        }
        // A planet with nothing around it stands alone.
        if lines.len() == 2 && lines[0] == Offer::Planet {
            lines.pop();
            texts.pop();
        }
        let mut ruled = lines.is_empty();
        for (word, _) in game.things().filter(|(_, at)| *at == scan.at) {
            if !std::mem::replace(&mut ruled, true) {
                lines.push(Offer::Rule);
                texts.push(String::new());
            }
            lines.push(Offer::Thing(word));
            texts.push(game.thing_name(word, &world.art));
            if lines.len() >= MOST_LINES {
                break;
            }
        }
        if lines.is_empty() {
            return Answer::Nothing;
        }
        let items = lines.iter().zip(texts).enumerate();
        let items = items.map(|(id, (line, text))| match line {
            Offer::Rule => Item::Separator,
            _ => Item::Command {
                id: u16::try_from(id).unwrap_or(0),
                text: text.replace('&', "&&"),
                enabled: true,
                checked: checked == Some(id),
            },
        });
        let items = items.collect();
        let at = self.frame.in_pane(scan.at);
        let at = Point::new(corner.x + at.x, corner.y + at.y);
        self.asked = Some(Asked::Menu(scan, lines));
        PopupMenu::answer(items, at)
    }

    /// Selects the line of the menu that was chosen, and takes command of it if it is the player's.
    fn choose(&mut self, session: &mut Session, mut scan: Scan, line: Offer, map: Size) {
        match line {
            Offer::Planet => scan.class = PLANET,
            Offer::Fleet(at) => (scan.class, scan.fleet) = (FLEET, Some(at)),
            Offer::Thing(word) => (scan.class, scan.thing) = (THING, Some(word)),
            Offer::Rule => return,
        }
        self.select(session, scan, true, map);
        self.command(session, scan, map);
    }

    /// Takes the chosen stop out of the commanded fleet's orders, and goes to the one before it, or
    /// to the one that took its place.
    fn delete_stop(&mut self, session: &mut Session, back: bool, map: Size) {
        let (game, view) = (&mut session.game, &mut session.view);
        let (Command::Fleet(word), stop) = (view.command, view.waypoint) else {
            return;
        };
        if !orders::delete_waypoint(game, word, stop) {
            return;
        }
        let Some(fleet) = game.fleet(word) else {
            return;
        };
        let last = fleet.waypoints.len() - 1;
        view.waypoint = if back { stop - 1 } else { stop.min(last) };
        let at = fleet.waypoints[view.waypoint].position;
        let scan = nearest(game, view, at, ANYTHING | HERE);
        self.select(session, scan, false, map);
        self.reveal(at, map, &mut session.view);
    }

    /// Puts the stop the mouse held where it was let go, or asks whether it is to go if that is
    /// where the fleet comes from or goes next. Whether it was moved at all.
    fn drop_stop(&mut self, world: &mut World, over: Option<Target>, map: Size) -> Option<Answer> {
        let session = world.session.as_mut()?;
        let (game, view) = (&mut session.game, &mut session.view);
        let (Command::Fleet(word), stop) = (view.command, view.waypoint) else {
            return None;
        };
        let fleet = game.fleet(word)?;
        let held = fleet.waypoints.get(stop)?;
        let before = fleet.waypoints.get(stop.checked_sub(1)?)?.position;
        let target = over?;
        // What is still on the pixel it was on has not moved.
        if self.frame.in_pane(target.at) == self.frame.in_pane(held.position) {
            return None;
        }
        let mut scan = target.scan;
        if scan.class == 0 {
            scan = Scan {
                at: target.at,
                class: WAYPOINT,
                all: WAYPOINT,
                waypoint: Some(stop),
                ..Scan::NOTHING
            };
        }
        let after = fleet.waypoints.get(stop + 1).map(|next| next.position);
        if scan.at == before || Some(scan.at) == after {
            self.asked = Some(Asked::Delete {
                back: scan.at == before,
            });
            let text = world.art.string(DELETE_STOP).to_string();
            return Some(MessageBox::question(text));
        }
        let mut flown = fleet.clone();
        let moved = &mut flown.waypoints[stop];
        moved.position = scan.at;
        (moved.target_class, moved.target) = (scan.class, scan.target(game));
        flown.waypoints[stop].warp = game.state.best_warp(&flown, stop, &known_empty(game));
        orders::set_waypoints(game, word, &flown.waypoints);
        scan.waypoint = Some(stop);
        scan.all |= WAYPOINT;
        self.select(session, scan, false, map);
        self.reveal(scan.at, map, &mut session.view);
        Some(Answer::Nothing)
    }

    pub(super) fn press(&mut self, button: Button, input: &Input, world: &mut World) -> Answer {
        let Some(parts) = self.parts() else {
            return Answer::Nothing;
        };
        let map = Size::new(parts.map.width(), parts.map.height());
        // The second click of a double one neither aims nor tells more, but selects like the first.
        let single = input.event == Event::Press(Button::Left);
        if parts.status.contains(input.at) {
            // The line with the name tells more of a planet or a fleet while it is pressed.
            let upper = input.at.y < parts.status.top + parts.status.height() / 2;
            if single && upper {
                return note::open(world, input.screen);
            }
            return Answer::Nothing;
        }
        let Some(session) = world
            .session
            .as_mut()
            .filter(|_| parts.map.contains(input.at))
        else {
            return Answer::Nothing;
        };
        let at = self.frame.in_universe(input.at);
        let classes = match session.view.aim {
            Some(_) => PLANET,
            None => ANYTHING,
        };
        let scan = nearest(&session.game, &session.view, at, classes);
        if single && Self::aim(session, &scan, input.mods) {
            return Answer::Nothing;
        }
        if button == Button::Middle || button == Button::Right && input.mods.shift {
            self.hold = Some(Hold::Tape {
                from: scan.at,
                over: None,
            });
            self.measure(session, input, parts.map);
            return Answer::Nothing;
        }
        let (game, view) = (&session.game, &session.view);
        match button {
            Button::Middle | Button::Right => {
                let corner = Point::new(input.screen.x - input.at.x, input.screen.y - input.at.y);
                let session = world.session.as_ref();
                session.map_or(Answer::Nothing, |session| {
                    self.offer(session, world, scan, corner)
                })
            }
            Button::Left => {
                let fleet = matches!(view.command, Command::Fleet(_));
                if fleet && (input.mods.shift || view.add_waypoints) {
                    return self.add_stop(world, at, scan, map);
                }
                let again = Some(scan.at) == view.position(game, view.selected);
                self.select(session, scan, false, map);
                if near_stop(&session.game, &session.view, at) {
                    self.grab(session, map);
                    self.hold = Some(Hold::Stop {
                        at: input.at,
                        over: None,
                        pressed: (scan, again),
                    });
                } else if again {
                    self.again(session, scan, map);
                }
                Answer::Nothing
            }
        }
    }

    /// A press where the fleet is takes the stop that brings it back there, not the place it is at.
    fn grab(&mut self, session: &mut Session, map: Size) {
        let (game, view) = (&session.game, &session.view);
        let Some(fleet) = find::commanded(game, view).filter(|_| view.waypoint == 0) else {
            return;
        };
        let mut later = fleet.waypoints.iter().skip(1);
        let Some(back) = later.position(|stop| stop.position == fleet.position) else {
            return;
        };
        let mut scan = nearest(game, view, fleet.position, WAYPOINT);
        scan.waypoint = Some(back + 1);
        self.select(session, scan, false, map);
    }

    fn measure(&mut self, session: &Session, input: &Input, map: Rect) {
        let Some(Hold::Tape { from, over }) = &mut self.hold else {
            return;
        };
        let at = Point::new(
            input.at.x.clamp(0, map.right),
            input.at.y.clamp(0, map.bottom),
        );
        let at = self.frame.in_universe(at);
        let to = target(&session.game, &session.view, at, input.mods);
        let near = |a: i16, b: i16| (a - b).abs() < SLACK;
        if over.is_none() && near(to.at.x, from.x) && near(to.at.y, from.y) {
            return;
        }
        *over = Some(to);
    }

    pub(super) fn drag(&mut self, input: &Input, world: &World) {
        let (Some(parts), Some(session)) = (self.parts(), &world.session) else {
            return;
        };
        let frame = self.frame;
        match &mut self.hold {
            Some(Hold::Tape { .. }) => self.measure(session, input, parts.map),
            Some(Hold::Stop { at, over, .. }) => {
                let now = Point::new(
                    input.at.x.clamp(0, parts.map.right),
                    input.at.y.clamp(0, parts.map.bottom),
                );
                if now == *at {
                    return;
                }
                *at = now;
                let (game, view) = (&session.game, &session.view);
                let place = frame.in_universe(now);
                if over.is_some() || !near_stop(game, view, place) {
                    *over = Some(target(game, view, place, input.mods));
                }
            }
            None => {}
        }
    }

    pub(super) fn release(&mut self, button: Button, world: &mut World) -> Answer {
        let Some(parts) = self.parts() else {
            return Answer::Nothing;
        };
        let map = Size::new(parts.map.width(), parts.map.height());
        match (button, self.hold) {
            (Button::Middle | Button::Right, Some(Hold::Tape { .. })) => self.hold = None,
            (Button::Left, Some(Hold::Stop { over, pressed, .. })) => {
                let answer = self.drop_stop(world, over, map);
                // While the player is asked about the stop, it stays where it was dropped.
                if self.asked.is_none() {
                    self.hold = None;
                }
                if let Some(answer) = answer {
                    return answer;
                }
                if let (Some(session), (scan, true)) = (&mut world.session, pressed) {
                    self.again(session, scan, map);
                }
            }
            _ => {}
        }
        Answer::Nothing
    }

    pub(super) fn answered(&mut self, reply: &Reply, world: &mut World) {
        let (Some(parts), Some(session)) = (self.parts(), &mut world.session) else {
            return;
        };
        let map = Size::new(parts.map.width(), parts.map.height());
        self.hold = None;
        match (self.asked.take(), reply) {
            (Some(Asked::Menu(scan, lines)), Reply::Number(line)) => {
                let line = usize::try_from(*line).ok().and_then(|at| lines.get(at));
                if let Some(line) = line {
                    self.choose(session, scan, *line, map);
                }
            }
            (Some(Asked::Delete { back }), Reply::Yes) => self.delete_stop(session, back, map),
            _ => {}
        }
    }

    pub(super) fn pointer_at(&self, at: Point, session: &Session) -> Option<&'static str> {
        if matches!(self.hold, Some(Hold::Stop { .. })) {
            return Some(CLOSED_HAND);
        }
        self.parts().filter(|parts| parts.map.contains(at))?;
        let (game, view, mods) = (&session.game, &session.view, self.mods);
        let adding = match view.command {
            Command::Fleet(_) => mods.shift || view.add_waypoints,
            Command::Planet(_) => false,
        };
        if adding {
            return Some(ADDING);
        }
        if near_stop(game, view, self.frame.in_universe(at)) {
            return Some(OPEN_HAND);
        }
        let aiming = match view.command {
            Command::Planet(id) => {
                let planet = game.planet(id);
                let driver = planet.is_some_and(|p| mass_driver_warp(p, game.designs()) > 0);
                view.aim.is_some() || mods.shift && driver || mods.ctrl
            }
            Command::Fleet(_) => false,
        };
        Some(if aiming { ADDING } else { POINTER })
    }
}
