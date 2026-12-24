//! Where Goto takes the player.

use stars_core::message::{Goto, Message};
use stars_core::movement::Point;

use crate::game::Game;
use crate::input::Key;
use crate::main_window::pane::Request;
use crate::view::{Command, Object};
use crate::world::Session;

/// The lines of the menu that Goto chooses.
const RESEARCH: u16 = 0x7e;
const SHIP_DESIGN: u16 = 0x7d;
const SCORE: u16 = 0x5f;
const RELATIONS: u16 = 0x7de;
const BATTLES: u16 = 0x901;
/// The kinds of message about a planet's queue, for which a second Goto opens the queue: it is
/// empty, or building by itself has come to an end.
const QUEUE_EMPTY: [u16; 2] = [0x3e, 0x3f];
const BUILT_ALL: std::ops::RangeInclusive<u16> = 0xaf..=0xb4;
/// The key that opens the queue of the planet in command.
const QUEUE: Key = Key::Char('q');
/// Packets are things of this kind, and those that lie still are salvage.
const PACKET: u16 = 1;

/// What a message is about, as far as Goto is concerned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Nothing,
    Planet(i16),
    Fleet(u16),
    Thing(u16),
    /// A battle by the number its recording has, and where it was: -1 and a planet or a fleet, or a
    /// place in space.
    Battle(usize, i16, i16),
    Command(u16),
    Part(u16, usize),
}

/// What a message points at.
#[must_use]
pub fn of(game: &Game, message: &Message) -> Target {
    let fleets: Vec<u16> = game.state.fleets.iter().map(|fleet| fleet.word()).collect();
    match message.goto(&fleets) {
        Goto::None | Goto::SerialNumber => Target::Nothing,
        Goto::Planet(id) => Target::Planet(id),
        Goto::Fleet(word) => Target::Fleet(word),
        Goto::Thing(word) => Target::Thing(word),
        Goto::Position(x, y) => {
            let battle = usize::from(message.object.cast_unsigned() & 0x3fff);
            Target::Battle(battle, x, y)
        }
        Goto::Research => Target::Command(RESEARCH),
        Goto::ShipDesign => Target::Command(SHIP_DESIGN),
        Goto::Score => Target::Command(SCORE),
        Goto::BattleReport => Target::Command(BATTLES),
        Goto::PlayerRelations => Target::Command(RELATIONS),
        Goto::Part(word) => Target::Part(1 << (word >> 8 & 0xf), usize::from(word & 0xff)),
    }
}

/// Goes where a message points. `seen` says that Goto was pressed on it before. Says what the
/// main window has to do, and whether the next press is the second.
pub fn go(session: &mut Session, message: &Message, seen: bool) -> (Vec<Request>, bool) {
    match of(&session.game, message) {
        Target::Nothing => (Vec::new(), seen),
        Target::Planet(id) => {
            show_planet(session, id);
            let about_queue = QUEUE_EMPTY.contains(&message.id) || BUILT_ALL.contains(&message.id);
            let commanded = session.view.command == Command::Planet(id);
            let open = (about_queue && seen && commanded).then_some(Request::Key(QUEUE));
            let asked = std::iter::once(Request::PointOut).chain(open);
            (asked.collect(), about_queue)
        }
        Target::Fleet(word) => {
            show_fleet(session, word);
            (vec![Request::PointOut], seen)
        }
        Target::Thing(word) => {
            if let Some(at) = session.game.thing_position(word) {
                session.view.selected = Object::Thing(word);
                session.view.center = at;
            }
            (Vec::new(), seen)
        }
        Target::Battle(battle, x, y) => {
            let salvage = show_battle(session, x, y).then_some(Request::PointOut);
            let mut recordings = session.game.battles.iter();
            let recording = recordings.position(|recorded| usize::from(recorded.id) == battle);
            let recording = recording.filter(|_| seen).map(Request::Recording);
            (salvage.into_iter().chain(recording).collect(), true)
        }
        Target::Command(command) => (vec![Request::Command(command)], seen),
        Target::Part(category, item) => (vec![Request::Part(category, item)], seen),
    }
}

/// Selects a planet as a click on the map does, takes command of one of the player's, and brings it
/// to the middle of the map.
pub fn show_planet(session: &mut Session, id: i16) {
    let (game, view) = (&session.game, &mut session.view);
    if game.planet(id).is_some_and(|planet| game.is_mine(planet)) {
        view.take_command(Command::Planet(id));
    } else {
        view.selected = Object::Planet(id);
    }
    if let Some(at) = game.planet_position(id) {
        view.center = at;
    }
}

/// The same for a fleet. On the map the planet it is at is selected instead, and somebody else's
/// stands for its place: the planet, else a fleet of the player's, else the first fleet there.
pub fn show_fleet(session: &mut Session, word: u16) {
    let (game, view) = (&session.game, &mut session.view);
    let Some(fleet) = game.fleet(word) else {
        return;
    };
    let at = fleet.position;
    let mut shown = word;
    if fleet.owner == game.owner() {
        view.take_command(Command::Fleet(word));
    } else {
        let here = || {
            game.state
                .fleets
                .iter()
                .filter(|other| other.position == at)
        };
        let ours = here().find(|other| other.owner == game.owner());
        shown = ours
            .or_else(|| here().next())
            .map_or(word, |fleet| fleet.word());
    }
    view.selected = game
        .planet_at(at)
        .map_or(Object::Fleet(shown), Object::Planet);
    view.center = at;
}

/// Selects what the player has where a battle was: a fleet of theirs, else the planet, else the
/// wreckage, else somebody else's fleet. The wreckage is shown with as little movement of the map
/// as it takes; whether it was that.
fn show_battle(session: &mut Session, x: i16, y: i16) -> bool {
    let game = &session.game;
    let at = match (x, y) {
        (-1, fleet) if fleet < 0 => {
            show_fleet(session, fleet.cast_unsigned() & 0x7fff);
            return false;
        }
        (-1, planet) => game.planet_position(planet),
        (x, y) => Some(Point::new(x, y)),
    };
    let Some(at) = at else { return false };
    let here = || {
        game.state
            .fleets
            .iter()
            .filter(|fleet| fleet.position == at)
    };
    let ours = here().find(|fleet| fleet.owner == game.owner());
    let salvage = game
        .state
        .packets
        .iter()
        .find(|p| p.position == at && p.warp == 0);
    if let Some(fleet) = ours {
        show_fleet(session, fleet.word());
    } else if let Some(planet) = game.planet_at(at) {
        show_planet(session, planet);
    } else if let Some(salvage) = salvage {
        let owner = u16::try_from(salvage.owner).unwrap_or(0) & 0xf;
        let word = PACKET << 13 | owner << 9 | salvage.id & 0x1ff;
        session.view.selected = Object::Thing(word);
        session.view.reveal = Some(at);
        return true;
    } else if let Some(fleet) = here().next() {
        show_fleet(session, fleet.word());
    }
    false
}
