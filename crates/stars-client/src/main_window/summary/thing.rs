//! The faces of what is in space beside planets and fleets: minefields, packets and what is left
//! of ships, wormholes and the trader.

use stars_core::minefield::{decay_amount, Minefield};
use stars_core::packet::Packet;
use stars_core::race::Prt;
use stars_core::wormhole::{jump_chance, MysteryTrader, Wormhole};
use stars_formats::resources::Name;

use super::fill;
use super::fleet::{draw_emblem, draw_frame, PITCH, TEXT_LEFT};
use super::things::Thing;
use crate::game::Game;
use crate::gfx::{Canvas, Font, Point, Rect, Size};
use crate::names::{MINEFIELDS, MINERALS};
use crate::win::look::TEXT;
use crate::win::text::lines;
use crate::world::{Session, World};

/// The sheet with a picture for each kind of minefield, for salvage, a packet, a wormhole and
/// the trader, in this order.
const PICTURES: u16 = 87;
const SALVAGE: i32 = 3;
const HOLE: i32 = 5;
const TRADER: i32 = 6;

const FIELD_AT: u16 = 0x2c2;
const FIELD_KIND: u16 = 0x2c3;
const FIELD_RADIUS: u16 = 0x2c4;
const FIELD_DECAY: u16 = 0x2c5;
const FIELD_OF: u16 = 0x51f;
pub const DETONATE: u16 = 0x4ac;
const TRAVELING: u16 = 0x37b;
const BOUND_FOR: u16 = 0x37d;
const NAMED: u16 = 0x37c;
const LOCATION: u16 = 0x3bd;
const DESTINATION: u16 = 0x3be;
const STABILITY: u16 = 0x3bf;
const PLACE: u16 = 0x3c0;
const UNKNOWN: u16 = 0x24e;
/// The name of the steadiest wormhole, with those of the less steady after it.
const STABILITIES: u16 = 0x3b6;
const TRADER_ASKS: u16 = 0x3c1;
const TRADER_WARP: u16 = 0x3c2;

const LINE: i32 = Font::Arial8.height();
const FONT: Font = Font::Arial8Bold;
/// A field of the standard kind, the only one that can be set off.
const STANDARD: u8 = 0;

/// Whether a minefield is one the player can set off: a standard one of their own, if their
/// race knows how.
#[must_use]
pub fn can_detonate(game: &Game, field: &Minefield) -> bool {
    let knows = game.player().race.prt() == Some(Prt::Sd);
    field.kind == STANDARD && field.owner == game.owner() && knows
}

/// Where the box is that sets a minefield off, in a pane of a size.
#[must_use]
pub const fn detonate_box(size: Size) -> Rect {
    Rect::at(80, size.height - 2 * LINE, size.width - 88, LINE + 4)
}

/// How many mines a field loses in a year, by what the player knows of its owner.
fn decay(game: &Game, field: &Minefield) -> i32 {
    let mines = i64::from(field.mines);
    let (x, y) = (i64::from(field.position.x), i64::from(field.position.y));
    let planets = game.universe.planets_resolved();
    let inside = planets.iter().filter(|planet| {
        let (dx, dy) = (i64::from(planet.x) - x, i64::from(planet.y) - y);
        dx * dx + dy * dy <= mines
    });
    let owner = usize::try_from(field.owner).ok();
    let owner = owner.and_then(|owner| game.state.players.get(owner));
    let demolition = owner.is_some_and(|owner| owner.race.prt() == Some(Prt::Sd));
    decay_amount(
        field,
        i32::try_from(inside.count()).unwrap_or(i32::MAX),
        demolition,
    )
}

fn draw_picture(canvas: &mut Canvas, corner: Point, world: &World, picture: i32) {
    let sheet = world.art.image(&Name::Id(PICTURES));
    let to = Rect::at(corner.x + 2, corner.y + 2, 64, 64);
    canvas.image(&sheet, Rect::at(picture * 64, 0, 64, 64), to);
}

fn draw_field(canvas: &mut Canvas, body: Rect, world: &World, game: &Game, field: &Minefield) {
    let at = field.position;
    let radius = f64::from(field.mines.max(0)).sqrt().floor();
    let mut texts = vec![
        fill(
            world.text(FIELD_AT),
            &[&at.x.to_string(), &at.y.to_string()],
        ),
        fill(
            world.text(FIELD_KIND),
            &[MINEFIELDS[usize::from(field.kind).min(2)]],
        ),
        fill(
            world.text(FIELD_RADIUS),
            &[&radius.to_string(), &field.mines.to_string()],
        ),
        fill(world.text(FIELD_DECAY), &[&decay(game, field).to_string()]),
    ];
    if field.owner == game.owner() {
        let own = game
            .state
            .minefields
            .iter()
            .filter(|f| f.owner == field.owner);
        let number = own
            .clone()
            .position(|f| f.id == field.id)
            .map_or(0, |at| at + 1);
        let count = own.count();
        texts.push(fill(
            world.text(FIELD_OF),
            &[&number.to_string(), &count.to_string()],
        ));
    }
    let left = body.left + TEXT_LEFT;
    for (text, top) in texts.iter().zip((body.top + 6..).step_by(PITCH as usize)) {
        canvas.text(left, top, text, FONT, TEXT);
    }
}

fn draw_packet(canvas: &mut Canvas, body: Rect, world: &World, game: &Game, packet: &Packet) {
    let left = body.left + TEXT_LEFT;
    let mut top = body.top + 6;
    if packet.warp != 0 {
        let speed = fill(world.text(TRAVELING), &[&packet.speed().to_string()]);
        canvas.text(left, top, &speed, FONT, TEXT);
        top += PITCH;
        let target = i16::try_from(packet.target).unwrap_or(-1);
        let to = format!("{}{}", world.text(BOUND_FOR), game.planet_name(target));
        canvas.text(left, top, &to, FONT, TEXT);
    }
    top += 3 * LINE / 2;
    let column = left + FONT.width(MINERALS[2]);
    for (name, amount) in MINERALS.iter().zip(packet.minerals) {
        canvas.text_right(column, top, &fill(world.text(NAMED), &[name]), FONT, TEXT);
        canvas.text(column, top, &format!("{amount}kT"), FONT, TEXT);
        top += PITCH;
    }
}

fn draw_wormhole(canvas: &mut Canvas, body: Rect, world: &World, game: &Game, hole: &Wormhole) {
    let column = body.left + 100 + FONT.width(world.text(LOCATION)) + 20;
    let place = |at: stars_core::movement::Point| {
        fill(world.text(PLACE), &[&at.x.to_string(), &at.y.to_string()])
    };
    let been_through = hole.traversed_by & (1 << game.me) != 0;
    let other_end = match game.thing(hole.partner) {
        Some(Thing::Wormhole(end)) if been_through => Some(end),
        _ => None,
    };
    let rows = [
        (LOCATION, place(hole.position)),
        (
            DESTINATION,
            other_end.map_or_else(
                || world.text(UNKNOWN).to_string(),
                |end| place(end.position),
            ),
        ),
        (
            STABILITY,
            world
                .text(
                    STABILITIES
                        + jump_chance(hole.stability, hole.years_still).unsigned_abs() as u16,
                )
                .to_string(),
        ),
    ];
    for ((label, value), top) in rows
        .iter()
        .zip((body.top + 6..).step_by((3 * LINE / 2) as usize))
    {
        canvas.text_right(column - 4, top, world.text(*label), FONT, TEXT);
        canvas.text(column, top, value, FONT, TEXT);
    }
}

fn draw_trader(
    canvas: &mut Canvas,
    body: Rect,
    world: &World,
    game: &Game,
    trader: &MysteryTrader,
) {
    let left = body.left + TEXT_LEFT;
    let mut top = body.top + 6;
    if trader.detected_by & (1 << game.me) == 0 {
        let width = body.right - 8 - left;
        for line in lines(world.text(TRADER_ASKS), FONT, width) {
            canvas.text(left, top, &line, FONT, TEXT);
            top += FONT.height();
        }
        top += 8;
    }
    let speed = fill(world.text(TRADER_WARP), &[&trader.warp.to_string()]);
    canvas.text(left, top, &speed, FONT, TEXT);
}

pub fn draw(canvas: &mut Canvas, body: Rect, world: &World, session: &Session, thing: Thing) {
    let game = &session.game;
    let corner = Point::new(body.left + 6, body.top + 6);
    let (picture, owner) = match thing {
        Thing::Field(field) => (i32::from(field.kind), Some(field.owner)),
        Thing::Packet(packet) => (SALVAGE + i32::from(packet.warp != 0), Some(packet.owner)),
        Thing::Wormhole(_) => (HOLE, None),
        Thing::Trader(_) => (TRADER, None),
    };
    draw_frame(canvas, corner, owner.is_some());
    if let Some(owner) = owner {
        draw_emblem(canvas, corner, world, game, owner);
    }
    draw_picture(canvas, corner, world, picture);
    match thing {
        Thing::Field(field) => draw_field(canvas, body, world, game, field),
        Thing::Packet(packet) => draw_packet(canvas, body, world, game, packet),
        Thing::Wormhole(hole) => draw_wormhole(canvas, body, world, game, hole),
        Thing::Trader(trader) => draw_trader(canvas, body, world, game, trader),
    }
}
