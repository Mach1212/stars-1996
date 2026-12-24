//! Ships move between two of the player's fleets, one of which may be new.

use stars_core::fleet::{grobj, Fleet};
use stars_core::turn::next_fleet_id;
use stars_formats::{CargoTransfer, FleetSplit, LogRecord};

use super::transfer::board::{self, Arrows, Step};
use crate::game::Game;
use crate::gfx::{Canvas, Point, Size};
use crate::guide;
use crate::input::Input;
use crate::tutorial::{self, Dialog};
use crate::view::Command;
use crate::win::form::{CANCEL, HELP, OK};
use crate::win::look::widest_amount;
use crate::win::{Answer, Busy, Form, Reply, Window};
use crate::world::World;

const TOPIC: u32 = 1080;
const TITLE: u16 = 0x356;
/// How many fleets a player can have.
const MOST_FLEETS: usize = 512;
/// How many ships of a design a fleet can have.
const MOST_SHIPS: i32 = 32766;
/// With more designs than this the dialog is half again as high.
const ROWS: usize = 10;

pub struct SplitDialog {
    form: Form,
    /// The fleets by [`Fleet::word`]. The second is not there yet when it is to be a new one.
    fleets: [u16; 2],
    new: bool,
    names: [String; 2],
    /// The slots and names of the designs either fleet has ships of.
    designs: Vec<(u8, String)>,
    /// How many ships of each design the fleets have.
    ships: [Vec<i32>; 2],
    /// How many the first one had when the dialog opened.
    before: Vec<i32>,
    arrows: Arrows,
}

fn ships_of(fleet: Option<&Fleet>, slot: u8) -> i32 {
    let stack = fleet.and_then(|f| f.stacks.iter().find(|s| s.design == slot));
    stack.map_or(0, |s| s.count)
}

/// Whether a fleet of the player's has ships to part with, and the player room for another fleet.
#[must_use]
pub fn can_split(game: &Game, fleet: u16) -> bool {
    let ships = game.fleet(fleet).map_or(0, Fleet::ships);
    ships > 1 && game.own_fleets().count() < MOST_FLEETS
}

/// Whether every ship of a fleet can become a fleet of its own.
#[must_use]
pub fn can_split_all(game: &Game, fleet: u16) -> bool {
    let ships = game.fleet(fleet).map_or(0, Fleet::ships);
    let more = usize::try_from(ships - 1).unwrap_or(0);
    ships > 1 && game.own_fleets().count() + more <= MOST_FLEETS
}

/// The word of the fleet a split of one of the player's would make.
fn new_fleet(game: &Game) -> u16 {
    (u16::try_from(game.me).unwrap_or(0) << 9) | next_fleet_id(&game.state, game.owner())
}

/// The orders that take ships of one design each from a fleet into another: `moved` is how many
/// more of each slot the first has.
fn ship_orders(fleets: [u16; 2], new: bool, moved: &[(u8, i32)]) -> Vec<LogRecord> {
    let split = new.then(|| {
        LogRecord::split_fleet(FleetSplit {
            fleet_id: fleets[0],
        })
    });
    let ships = LogRecord::ships(&CargoTransfer {
        id1: fleets[0],
        id2: fleets[1],
        grobj1: grobj::FLEET,
        grobj2: grobj::FLEET,
        items_mask: moved.iter().fold(0, |mask, (slot, _)| mask | 1 << slot),
        quantities: moved.iter().map(|(_, by)| *by).collect(),
        quantity_bytes: Vec::new(),
    });
    split.into_iter().chain([ships]).collect()
}

/// Makes a fleet of every ship of one of the player's fleets but the first.
pub fn split_all(world: &mut World, fleet: u16) {
    if let Some(session) = &mut world.session {
        split_into_ships(&mut session.game, fleet);
    }
}

fn split_into_ships(game: &mut Game, fleet: u16) {
    if !can_split_all(game, fleet) {
        return;
    }
    let stacks = game
        .fleet(fleet)
        .map_or_else(Vec::new, |f| f.stacks.clone());
    let ships = stacks
        .iter()
        .flat_map(|s| (0..s.count).map(|_| s.design))
        .skip(1);
    for slot in ships {
        for order in ship_orders([fleet, new_fleet(game)], true, &[(slot, -1)]) {
            game.give(order);
        }
    }
}

impl SplitDialog {
    /// Between one of the player's fleets and another of theirs where it is, or a new one.
    #[must_use]
    pub fn new(world: &World, fleet: u16, other: Option<u16>) -> Option<Self> {
        let game = &world.session.as_ref()?.game;
        let mine = |fleet: &&Fleet| fleet.owner == game.owner();
        let left = game.fleet(fleet).filter(mine)?;
        let with = |other: &&Fleet| other.position == left.position && other.id != left.id;
        let right = match other {
            Some(other) => Some(game.fleet(other).filter(mine).filter(with)?),
            None => None,
        };
        let fleets = [fleet, other.unwrap_or_else(|| new_fleet(game))];
        let slots =
            (0..16).filter(|slot| ships_of(Some(left), *slot) != 0 || ships_of(right, *slot) != 0);
        let designs: Vec<(u8, String)> = slots
            .map(|slot| {
                let name = game.design_name(game.me, slot).unwrap_or_default();
                (slot, name.to_string())
            })
            .collect();
        let ships = [Some(left), right].map(|fleet| {
            designs
                .iter()
                .map(|(slot, _)| ships_of(fleet, *slot))
                .collect()
        });
        let mut form = board::form(world)?;
        if designs.len() > ROWS {
            grow(&mut form);
        }
        let rows = board::side(form.size, false);
        let tops = (0..)
            .zip(&designs)
            .map(|(row, _)| Some(board::row(rows, row)));
        let mut dialog = Self {
            arrows: Arrows::new(tops.collect()),
            form,
            fleets,
            new: other.is_none(),
            names: fleets.map(|fleet| game.fleet_name(fleet, &world.art)),
            designs,
            before: Vec::new(),
            ships,
        };
        dialog.before.clone_from(&dialog.ships[0]);
        dialog.update_arrows();
        Some(dialog)
    }

    fn update_arrows(&mut self) {
        for (row, dead) in self.arrows.dead.iter_mut().enumerate() {
            *dead = [0, 1].map(|taker| {
                self.ships[taker][row] == MOST_SHIPS || self.ships[1 - taker][row] == 0
            });
        }
    }

    /// Moves up to `amount` ships of a row into a side.
    fn pass(&mut self, row: usize, taker: usize, amount: i32) {
        let mut moved = amount.min(self.ships[1 - taker][row]);
        if moved != 0 && self.ships[taker][row] >= MOST_SHIPS - moved {
            moved = 1;
        }
        self.ships[taker][row] += moved;
        self.ships[1 - taker][row] -= moved;
    }

    /// Gives the orders for the ships that have moved, and says whether there were any.
    fn order(&self, world: &mut World) -> bool {
        let gained = self.ships[0]
            .iter()
            .zip(&self.before)
            .map(|(now, before)| now - before);
        let slots = self.designs.iter().map(|(slot, _)| *slot);
        let moved: Vec<(u8, i32)> = slots.zip(gained).filter(|(_, by)| *by != 0).collect();
        let nothing_new = self.new && self.ships[1].iter().all(|count| *count <= 0);
        let Some(session) = world
            .session
            .as_mut()
            .filter(|_| !moved.is_empty() && !nothing_new)
        else {
            return false;
        };
        for order in ship_orders(self.fleets, self.new, &moved) {
            session.game.give(order);
        }
        // The player goes on with the other fleet when the one in command has no ship left.
        let gone = session.game.fleet(self.fleets[0]).is_none();
        if gone && session.view.command == Command::Fleet(self.fleets[0]) {
            session.view.take_command(Command::Fleet(self.fleets[1]));
        }
        true
    }

    fn draw_side(&self, canvas: &mut Canvas, at: usize) {
        let area = board::side(self.form.size, at == 1);
        board::frame(canvas, self.form.size, area, &self.names[at]);
        let figures = area.width() - 6 - widest_amount();
        for ((row, (_, name)), ships) in (0..).zip(&self.designs).zip(&self.ships[at]) {
            board::label(canvas, area, row, figures - 8, name);
            let from = Point::new(area.left + figures, board::row(area, row));
            board::figure(canvas, from, 0, &ships.to_string());
        }
    }
}

/// Makes the dialog half again as high for more designs than it has room for, and moves its
/// buttons down.
fn grow(form: &mut Form) {
    let more = form.size.height / 2;
    form.size.height += more;
    for id in [OK, CANCEL, HELP] {
        let button = form.get_mut(id);
        button.area = button.area.shift(0, more);
    }
}

impl Window for SplitDialog {
    fn title(&self, world: &World) -> String {
        world.text(TITLE).to_string()
    }

    fn size(&self) -> Size {
        self.form.size
    }

    fn busy(&self) -> Option<Busy> {
        Some(Busy::Transfer)
    }

    fn place(&self, world: &World) -> Option<Point> {
        world.settings.place(board::PLACE)
    }

    fn moved(&mut self, corner: Point, world: &mut World) {
        world.settings.set_place(board::PLACE, corner);
    }

    fn draw(&mut self, canvas: &mut Canvas, _world: &World) {
        for side in 0..2 {
            self.draw_side(canvas, side);
        }
        self.arrows.draw(canvas, self.form.size.width / 2);
        self.form.draw(canvas);
    }

    fn handle(&mut self, input: &Input, world: &mut World) -> Answer {
        let answer = self.answer(input, world);
        tutorial::watch(world, Dialog::SplitFleet, &answer);
        answer
    }
}

impl SplitDialog {
    fn answer(&mut self, input: &Input, world: &mut World) -> Answer {
        match self.arrows.handle(input, self.form.size.width / 2) {
            Some(Step::Move {
                pair,
                right,
                amount,
            }) => self.pass(pair, usize::from(right), amount),
            Some(Step::Done) => self.update_arrows(),
            None if self.arrows.is_held() => {}
            None => return self.act(input, world),
        }
        Answer::Nothing
    }
}

impl SplitDialog {
    fn act(&mut self, input: &Input, world: &mut World) -> Answer {
        let Some(act) = self.form.handle(input) else {
            return Answer::Nothing;
        };
        match act.id {
            OK if self.order(world) => Answer::Close(Reply::Ok),
            OK | CANCEL => Answer::Close(Reply::Cancel),
            HELP => guide::open(world, Some(TOPIC)),
            _ => Answer::Nothing,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::TurnFiles;
    use stars_formats::{FleetMerge, LogRecordType};

    fn game() -> Option<Game> {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/incoming/turn1");
        let read = |name: &str| std::fs::read(std::path::Path::new(folder).join(name)).ok();
        let (universe, turn) = (read("Game.xy")?, read("Game.m1")?);
        let files = TurnFiles {
            universe: &universe,
            turn: &turn,
            history: None,
            orders: None,
        };
        Game::open(&files).ok()
    }

    fn ships(game: &Game) -> Vec<(u16, Vec<(u8, i32)>)> {
        let designs = |f: &Fleet| f.stacks.iter().map(|s| (s.design, s.count)).collect();
        game.own_fleets().map(|f| (f.word(), designs(f))).collect()
    }

    #[test]
    fn fleets_merged_into_one_split_into_their_ships_again() {
        use LogRecordType::{FleetCargoXfer, FleetMerge as Merge, FleetSplit as Split};
        let Some(mut game) = game() else { return };
        let (before, fuel) = (ships(&game), |game: &Game| -> i32 {
            game.own_fleets().map(|f| f.cargo.fuel).sum()
        });
        let all = fuel(&game);
        // Four fleets of one ship each stand at home, numbered from 3 on.
        let fleets = vec![2, 3, 4, 5];
        assert!(!can_split(&game, 2));
        assert!(game.give(LogRecord::merge_fleets(&FleetMerge { fleets })));
        assert_eq!(game.fleet(2).map(Fleet::ships), Some(4));
        assert!(can_split(&game, 2) && can_split_all(&game, 2));
        split_into_ships(&mut game, 2);
        assert_eq!(
            ships(&game),
            before,
            "the new fleets take the lowest free numbers"
        );
        assert_eq!(fuel(&game), all);
        let kinds: Vec<_> = game.log.iter().map(|r| r.record_type).collect();
        let pairs = [Split, FleetCargoXfer].repeat(3);
        assert_eq!(kinds, [&[Merge][..], &pairs].concat());
    }
}
