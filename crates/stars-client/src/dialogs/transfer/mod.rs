//! Cargo moves between a fleet and what is where it is.

pub mod board;
mod hold;

use stars_core::fleet::grobj;
use stars_core::orders::{
    packet_capacity, packet_word, CARGO_KINDS, COLONISTS, FUEL, UNKNOWN_ROOM,
};
use stars_formats::{CargoTransfer, LogRecord, LogRecordType};

use self::board::{filled, Arrows, Step, FONT};
use self::hold::{Holder, Loads, Side};
use crate::game::Game;
use crate::gfx::{Canvas, Color, Point, Rect, Size};
use crate::guide;
use crate::input::{Event, Input};
use crate::tutorial::{self, Dialog};
use crate::view::Object;
use crate::win::form::{CANCEL, HELP, OK};
use crate::win::look::TEXT;
use crate::win::{Answer, Busy, Form, Reply, Window};
use crate::world::World;

const TOPIC: u32 = 1075;
/// Space as the other side of a transfer, which has the name of deep space.
const DEEP_SPACE: Object = Object::Space(stars_core::movement::Point { x: -1, y: -1 });
const FUEL_NAME: u16 = 0x1a8;
const HOLD_NAME: u16 = 0x1a9;
/// The name of ironium; those of boranium, germanium and colonists follow it.
const KIND_NAMES: u16 = 0x1aa;
const SHELL_NAME: u16 = 0x1ae;
/// The texts that say how much there is, and of how much.
const KT: u16 = 0x36b;
const MG: u16 = 0x36c;
const OF_KT: u16 = 0x35a;
const OF_MG: u16 = 0x35b;
const COLORS: [Color; CARGO_KINDS] = [
    Color::BLUE,
    Color::DARK_GREEN,
    Color::YELLOW,
    Color::WHITE,
    Color::RED,
];
/// The row of each kind of cargo. The hold as a whole has the one after fuel.
const ROWS: [i32; CARGO_KINDS] = [2, 3, 4, 5, 0];
const HOLD_ROW: i32 = 1;
/// How far into a side the names of the rows end, and the quantities begin.
const NAMES: i32 = 79;
const QUANTITIES: i32 = 85;

pub struct TransferDialog {
    form: Form,
    ends: [Object; 2],
    names: [String; 2],
    sides: [Side; 2],
    /// What the first side had when the dialog opened.
    before: Loads,
    arrows: Arrows,
    /// The side and the kind of the gauge the mouse is held in.
    gauge: Option<(usize, usize)>,
}

impl TransferDialog {
    /// Between a fleet or a planet of the player's, which is on the left, and what is where it
    /// is: a planet, a fleet, a packet or salvage, or space, where cargo is thrown away.
    #[must_use]
    pub fn new(world: &World, one: Object, other: Object) -> Option<Self> {
        let game = &world.session.as_ref()?.game;
        let form = board::form(world)?;
        let ends = [one, other].map(|end| match end {
            Object::Space(_) => DEEP_SPACE,
            end => end,
        });
        let [left, right] = ends;
        let sides = [side(game, left, right)?, side(game, right, left)?];
        let rows = board::side(form.size, false);
        let packet = matches!(sides[1].holder, Holder::Shell(_));
        let top = |kind: usize| (kind != FUEL || !packet).then(|| board::row(rows, ROWS[kind]));
        let mut dialog = Self {
            form,
            ends,
            names: ends.map(|end| game.place_name(end, &world.art)),
            sides,
            before: sides[0].has,
            arrows: Arrows::new((0..CARGO_KINDS).map(top).collect()),
            gauge: None,
        };
        dialog.update_arrows();
        Some(dialog)
    }

    fn update_arrows(&mut self) {
        for (kind, dead) in self.arrows.dead.iter_mut().enumerate() {
            *dead = [0, 1].map(|taker| !hold::can_pass(&self.sides, kind, taker));
        }
    }

    fn area(&self, side: usize) -> Rect {
        let area = board::side(self.form.size, side == 1);
        Rect::at(area.left, area.top, area.width(), area.width())
    }

    /// Where the gauge of a kind is on a side, or would be.
    fn gauge_area(&self, side: usize, kind: usize) -> Rect {
        let area = self.area(side);
        let top = board::row(area, ROWS[kind]);
        Rect::new(
            area.left + QUANTITIES,
            top,
            area.right - 4,
            top + FONT.height(),
        )
    }

    /// The side and kind of the gauge at a place. Planets have none.
    fn gauge_at(&self, at: Point) -> Option<(usize, usize)> {
        let gauges = (0..2).flat_map(|side| (0..CARGO_KINDS).map(move |kind| (side, kind)));
        let mut there = gauges.filter(|(side, _)| self.sides[*side].holder != Holder::Planet);
        there.find(|(side, kind)| self.gauge_area(*side, *kind).contains(at))
    }

    /// How much a gauge shows when it is full, for one that the player can set: those of their own
    /// fleets, and those of the minerals on both sides when the other is a packet or salvage.
    fn full(&self, side: usize, kind: usize) -> Option<i32> {
        match (self.sides[side].holder, self.sides[1].holder) {
            (Holder::Shell(size), _) => (kind < COLONISTS).then_some(size),
            (Holder::Fleet { hold, .. }, Holder::Shell(_)) => (kind < COLONISTS).then_some(hold),
            (Holder::Fleet { tank, hold, known }, _) => {
                known.then_some(if kind == FUEL { tank } else { hold })
            }
            _ => None,
        }
    }

    /// Follows the mouse in a gauge: there is as much on board as the place of the pointer stands
    /// for, as far as that can be.
    fn drag(&mut self, input: &Input) -> bool {
        if input.pressed() {
            let Some(gauge) = self.gauge_at(input.at) else {
                return false;
            };
            self.gauge = self.full(gauge.0, gauge.1).map(|_| gauge);
        }
        let Some((side, kind)) = self.gauge else {
            return input.pressed();
        };
        if input.released() {
            self.gauge = None;
            self.update_arrows();
        } else if input.pressed() || input.event == Event::Move {
            let area = self.gauge_area(side, kind);
            let full = self.full(side, kind).unwrap_or(0);
            let wanted = hold::gauged(input.at.x - area.left, area.width(), full);
            let more = wanted - self.sides[side].amount(kind);
            hold::pass(&mut self.sides, kind, if side == 0 { more } else { -more });
        }
        true
    }

    /// Gives the order for what has moved, with the first side's gains.
    fn order(&self, world: &mut World) {
        let gained = (0..CARGO_KINDS).map(|kind| self.sides[0].has[kind] - self.before[kind]);
        let moved: Vec<(usize, i32)> = gained.enumerate().filter(|(_, by)| *by != 0).collect();
        let Some(session) = world.session.as_mut().filter(|_| !moved.is_empty()) else {
            return;
        };
        let [(id1, grobj1), (id2, grobj2)] = self.ends.map(end);
        session.game.give(LogRecord::cargo(&CargoTransfer {
            id1,
            id2,
            grobj1,
            grobj2,
            items_mask: moved.iter().fold(0, |mask, (kind, _)| mask | 1 << kind),
            quantities: moved.iter().map(|(_, by)| *by).collect(),
            quantity_bytes: Vec::new(),
        }));
    }
}

/// How an order names one end of a transfer, and what it says it is.
fn end(object: Object) -> (u16, u8) {
    match object {
        Object::Planet(id) => (u16::try_from(id).unwrap_or(0), grobj::PLANET),
        Object::Fleet(word) => (word, grobj::FLEET),
        Object::Thing(word) => (word, grobj::THING),
        Object::Space(_) => (u16::MAX, grobj::POSITION),
    }
}

/// What one end of a transfer holds. Deep space holds what was thrown away where `other` is.
fn side(game: &Game, end: Object, other: Object) -> Option<Side> {
    let mut has = [0; CARGO_KINDS];
    let holder = match end {
        Object::Planet(id) => {
            let planet = game.planet(id)?;
            has[..COLONISTS].copy_from_slice(&planet.surface_min);
            has[COLONISTS] = planet.pop;
            Holder::Planet
        }
        Object::Fleet(word) => {
            let fleet = game.fleet(word)?;
            has[..COLONISTS].copy_from_slice(&fleet.cargo.minerals);
            (has[COLONISTS], has[FUEL]) = (fleet.cargo.colonists, fleet.cargo.fuel);
            let (known, designs) = (fleet.owner == game.owner(), game.designs());
            let room = |of: i32| if known { of } else { UNKNOWN_ROOM };
            Holder::Fleet {
                tank: room(fleet.fuel_capacity(designs)),
                hold: room(fleet.cargo_capacity(designs)),
                known,
            }
        }
        Object::Thing(word) => {
            let mut packets = game.state.packets.iter();
            let packet = packets.find(|p| packet_word(p.owner, p.id) == word)?;
            for (held, mineral) in has.iter_mut().zip(packet.minerals) {
                *held = i32::from(mineral);
            }
            Holder::Shell(packet_capacity(packet))
        }
        Object::Space(_) => {
            let Object::Fleet(fleet) = other else {
                return None;
            };
            has = thrown_away(game, game.fleet(fleet)?.position);
            Holder::Space
        }
    };
    Some(Side { holder, has })
}

/// What the player's fleets at a place have thrown away this year, which can be taken back. The
/// original overlooks orders whose quantities take more than sixteen bits.
fn thrown_away(game: &Game, at: stars_core::movement::Point) -> Loads {
    let mut lying = [0; CARGO_KINDS];
    for record in &game.log {
        let narrow = matches!(
            record.record_type,
            LogRecordType::CargoXfer8 | LogRecordType::CargoXfer16
        );
        let Some(order) = record.as_cargo_transfer().filter(|_| narrow) else {
            continue;
        };
        let there = game.fleet(order.id1).is_some_and(|f| f.position == at);
        if (order.grobj1, order.grobj2) != (grobj::FLEET, grobj::POSITION) || !there {
            continue;
        }
        let kinds = (0..CARGO_KINDS).filter(|kind| order.items_mask & (1 << kind) != 0);
        for (kind, gained) in kinds.zip(&order.quantities) {
            if kind != FUEL {
                lying[kind] -= gained;
            }
        }
    }
    lying
}

/// A bar that shows how much there is of `full`, in parts of different colors. Says how much it is
/// altogether.
fn gauge(canvas: &mut Canvas, area: Rect, parts: &[(i32, Color)], full: i32) -> i32 {
    canvas.frame(area, TEXT);
    let inner = area.grow(-1, -1);
    // The original counts in thousands when that many fit.
    let unit = if full >= 10_000_000 { 1000 } else { 1 };
    let (mut sum, mut left) = (0, inner.left);
    for (amount, color) in parts.iter().filter(|_| full > 0) {
        sum += amount / unit;
        let right = inner.left + inner.width() * sum / (full / unit);
        canvas.fill(Rect::new(left, inner.top, right, inner.bottom), *color);
        left = right;
    }
    sum * unit
}

/// Writes on a gauge, if it is wide enough.
fn gauge_text(canvas: &mut Canvas, area: Rect, text: &str) {
    if FONT.width(text) < area.width() - 3 {
        canvas.text_in(area, text, FONT, TEXT);
    }
}

impl TransferDialog {
    fn draw_side(&self, canvas: &mut Canvas, world: &World, at: usize) {
        let (area, side) = (self.area(at), &self.sides[at]);
        let name = |canvas: &mut Canvas, row: i32, id: u16| {
            board::label(canvas, area, row, NAMES, world.text(id));
        };
        let kinds = |canvas: &mut Canvas, count: usize| {
            for (kind, id) in (0..count).zip(KIND_NAMES..) {
                name(canvas, ROWS[kind], id);
            }
        };
        let figure = |canvas: &mut Canvas, kind: usize, wider: i32| {
            let from = Point::new(area.left + QUANTITIES, board::row(area, ROWS[kind]));
            let unit = if kind == FUEL { MG } else { KT };
            let text = filled(world.text(unit), &[side.has[kind]]);
            board::figure(canvas, from, wider, &text);
        };
        let bar = |canvas: &mut Canvas, kind: usize, full: i32| {
            let area = self.gauge_area(at, kind);
            let sum = gauge(canvas, area, &[(side.has[kind], COLORS[kind])], full);
            let text = match kind {
                FUEL => filled(world.text(OF_MG), &[sum, full]),
                _ => filled(world.text(KT), &[sum]),
            };
            gauge_text(canvas, area, &text);
        };
        let whole = |canvas: &mut Canvas, kinds: usize, full: i32| {
            let hold = self.gauge_area(at, FUEL).shift(0, board::ROW * HOLD_ROW);
            let parts: Vec<_> = (0..kinds).map(|k| (side.has[k], COLORS[k])).collect();
            let sum = gauge(canvas, hold, &parts, full);
            gauge_text(canvas, hold, &filled(world.text(OF_KT), &[sum, full]));
        };
        match side.holder {
            Holder::Planet | Holder::Space => {
                kinds(canvas, FUEL);
                (0..FUEL).for_each(|kind| figure(canvas, kind, 12));
            }
            Holder::Fleet { tank, hold, known } => {
                name(canvas, ROWS[FUEL], FUEL_NAME);
                name(canvas, HOLD_ROW, HOLD_NAME);
                kinds(canvas, FUEL);
                if known {
                    whole(canvas, FUEL, hold);
                    bar(canvas, FUEL, tank);
                    (0..FUEL).for_each(|kind| bar(canvas, kind, hold));
                } else {
                    (0..CARGO_KINDS).for_each(|kind| figure(canvas, kind, 0));
                }
            }
            Holder::Shell(size) => {
                name(canvas, HOLD_ROW, SHELL_NAME);
                kinds(canvas, COLONISTS);
                whole(canvas, COLONISTS, size);
                (0..COLONISTS).for_each(|kind| bar(canvas, kind, size));
            }
        }
    }
}

impl Window for TransferDialog {
    fn title(&self, world: &World) -> String {
        let dialog = world.art.pack().dialog(board::TEMPLATE);
        dialog.map_or_else(|_| String::new(), |d| d.caption)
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

    fn draw(&mut self, canvas: &mut Canvas, world: &World) {
        for side in 0..2 {
            board::frame(canvas, self.form.size, self.area(side), &self.names[side]);
            self.draw_side(canvas, world, side);
        }
        self.arrows.draw(canvas, self.form.size.width / 2);
        self.form.draw(canvas);
    }

    fn handle(&mut self, input: &Input, world: &mut World) -> Answer {
        let answer = self.answer(input, world);
        tutorial::watch(world, Dialog::CargoTransfer, &answer);
        answer
    }
}

impl TransferDialog {
    fn answer(&mut self, input: &Input, world: &mut World) -> Answer {
        match self.arrows.handle(input, self.form.size.width / 2) {
            Some(Step::Move {
                pair,
                right,
                amount,
            }) => {
                let into_left = if right { -amount } else { amount };
                hold::pass(&mut self.sides, pair, into_left);
            }
            Some(Step::Done) => self.update_arrows(),
            None if self.arrows.is_held() || self.drag(input) => {}
            None => return self.act(input, world),
        }
        Answer::Nothing
    }

    fn act(&mut self, input: &Input, world: &mut World) -> Answer {
        let Some(act) = self.form.handle(input) else {
            return Answer::Nothing;
        };
        match act.id {
            OK => {
                self.order(world);
                Answer::Close(Reply::Ok)
            }
            CANCEL => Answer::Close(Reply::Cancel),
            HELP => guide::open(world, Some(TOPIC)),
            _ => Answer::Nothing,
        }
    }
}
