//! A fleet's face: its picture, its owner's emblem, and what the player knows of it.

use stars_core::fleet::grobj;
use stars_core::minefield::fleet_sweep;
use stars_core::Fleet;
use stars_formats::resources::art::{self, EmblemSize, ShipSize};

use super::fill;
use crate::game::Game;
use crate::gfx::{Canvas, Color, Font, Point, Rect};
use crate::view::{Layout, Object};
use crate::win::look::{FACE, HILITE, SHADOW, TEXT};
use crate::world::{Session, World};

const SHIPS: u16 = 0x21a;
const FUEL: u16 = 0x219;
const CARGO: u16 = 0x43;
const MASS: u16 = 0x217;
const MASS_SHORT: u16 = 0x26f;
const WAYPOINT: u16 = 0x214;
const WAYPOINT_SHORT: u16 = 0x26c;
const NO_WAYPOINT: u16 = 0x218;
const TASK: u16 = 0x213;
const TASK_SHORT: u16 = 0x26b;
/// The name of having no task, with those of the tasks after it.
const TASKS: u16 = 0x63;
const STARGATE: u16 = 0x383;
const WARP: u16 = 0x215;
const WARP_SHORT: u16 = 0x26d;
const STOPPED: u16 = 0x216;
const STOPPED_SHORT: u16 = 0x26e;
const SWEEPS: u16 = 0xe4;
const FUEL_OF: u16 = 0x35b;
const CARGO_OF: u16 = 0x35a;

const LINE: i32 = Font::Arial8.height();
const FONT: Font = Font::Arial8Bold;
/// How far the texts are from the left edge of the pane, and one line from the next.
pub const TEXT_LEFT: i32 = 86;
pub const PITCH: i32 = LINE + 2;
/// The warp that stands for going through a stargate.
const BY_GATE: u8 = 11;
/// What a hold is filled with, in the order of its kinds: the minerals and the people.
const CARGO_COLORS: [Color; 4] = [Color::BLUE, Color::DARK_GREEN, Color::YELLOW, Color::WHITE];
const FUEL_COLOR: Color = Color::RED;

/// Draws the sunken frame of a picture 64 pixels square with its corner at `at`, and below it the
/// smaller one of an owner's emblem when there is an owner to show.
pub fn draw_frame(canvas: &mut Canvas, at: Point, with_owner: bool) {
    let Point { x, y } = at;
    let mut fill = |left: i32, top: i32, width: i32, height: i32, color: Color| {
        canvas.fill(Rect::at(x + left, y + top, width, height), color);
    };
    fill(0, 0, 70, 2, SHADOW);
    fill(0, 2, 2, 68, SHADOW);
    fill(68, 2, 2, 66, HILITE);
    fill(69, 1, 1, 1, HILITE);
    fill(2, 2, 66, 66, Color::BLACK);
    if !with_owner {
        fill(2, 68, 68, 1, HILITE);
        fill(1, 69, 69, 1, HILITE);
        return;
    }
    fill(16, 68, 2, 38, SHADOW);
    fill(2, 68, 15, 1, HILITE);
    fill(1, 69, 15, 1, HILITE);
    fill(52, 68, 18, 2, HILITE);
    fill(17, 104, 37, 2, HILITE);
    fill(16, 105, 1, 1, HILITE);
    fill(52, 70, 2, 34, HILITE);
    fill(18, 68, 34, 36, Color::BLACK);
}

/// Draws a player's emblem in the smaller frame below a picture whose frame is at `at`.
pub fn draw_emblem(canvas: &mut Canvas, at: Point, world: &World, game: &Game, owner: i16) {
    let player = usize::try_from(owner).ok();
    let logo = player.and_then(|player| game.state.players.get(player));
    let cell = logo.and_then(|player| art::emblem(player.logo, EmblemSize::Large));
    if let Some(cell) = cell {
        world
            .art
            .draw(canvas, cell, Rect::at(at.x + 19, at.y + 71, 32, 32));
    }
}

/// The picture of a design of a player, the player's own or one seen of another.
fn picture(game: &Game, owner: usize, slot: u8) -> u16 {
    let own = game.state.designs.get(owner);
    let own = own.and_then(|designs| designs.get(usize::from(slot)));
    let own = own.filter(|design| design.hull_id >= 0);
    let seen = game.designs_seen.get(&(owner, usize::from(slot)));
    own.map(|design| design.picture)
        .or(seen.map(|design| design.pic))
        .map_or(0, u16::from)
}

/// A white cross in a corner of the picture for each design a fleet has beyond the first, up to three.
fn draw_more(canvas: &mut Canvas, corner: Point, designs: usize) {
    let near = |from: i32| from + 2;
    let far = |from: i32| from + 64 - 2 - 8;
    let places = [
        (near(corner.x), near(corner.y)),
        (far(corner.x), near(corner.y)),
        (far(corner.x), far(corner.y)),
    ];
    for (x, y) in places.into_iter().take(designs.min(4).saturating_sub(1)) {
        canvas.fill(Rect::at(x, y + 3, 8, 2), Color::WHITE);
        canvas.fill(Rect::at(x + 3, y, 2, 8), Color::WHITE);
    }
}

/// A bar that shows how full something is, in parts of several colors, with a text over it.
fn draw_gauge(canvas: &mut Canvas, area: Rect, parts: &[(i32, Color)], most: i32, text: &str) {
    canvas.frame(area, TEXT);
    let inside = area.grow(-1, -1);
    let (mut left, mut sum) = (inside.left, 0i64);
    for (amount, color) in parts.iter().filter(|_| most > 0) {
        sum += i64::from(*amount);
        let across = i64::from(inside.width()) * sum / i64::from(most);
        let right = area.left + 1 + i32::try_from(across).unwrap_or(0);
        if right > left {
            canvas.fill(Rect::new(left, inside.top, right, inside.bottom), *color);
        }
        left = right;
    }
    canvas.fill(
        Rect::new(left, inside.top, area.right - 1, inside.bottom),
        FACE,
    );
    if FONT.width(text) < area.width() - 3 {
        canvas.text_in(area, text, FONT, TEXT);
    }
}

/// Where a waypoint is, by the name of what is there.
fn waypoint_name(world: &World, game: &Game, waypoint: &stars_core::fleet::Waypoint) -> String {
    let object = match (waypoint.target_class, waypoint.target) {
        (grobj::PLANET, Some(id)) => {
            i16::try_from(id).map_or(Object::Space(waypoint.position), Object::Planet)
        }
        (grobj::FLEET, Some(word)) => Object::Fleet(word),
        (grobj::THING, Some(word)) => Object::Thing(word),
        _ => Object::Space(waypoint.position),
    };
    game.place_name(object, &world.art)
}

/// The texts beside the picture, one line below the other.
struct Lines {
    left: i32,
    top: i32,
}

impl Lines {
    /// Writes a line, and says where the next one begins.
    fn write(&mut self, canvas: &mut Canvas, text: &str) -> i32 {
        canvas.text(self.left, self.top, text, FONT, TEXT);
        self.top += PITCH;
        self.top
    }
}

pub fn draw(canvas: &mut Canvas, body: Rect, world: &World, session: &Session, fleet: &Fleet) {
    let game = &session.game;
    let corner = Point::new(body.left + 6, body.top + 6);
    draw_frame(canvas, corner, true);
    let owner = usize::try_from(fleet.owner).unwrap_or(0);
    let (main, designs) = game.main_design(fleet);
    let shown = picture(game, owner, main.unwrap_or(0));
    let inside = Point::new(corner.x + 2, corner.y + 2);
    let cell = art::ship(shown, ShipSize::Large);
    world
        .art
        .draw(canvas, cell, Rect::at(inside.x, inside.y, 64, 64));
    draw_more(canvas, inside, designs);
    draw_emblem(canvas, corner, world, game, fleet.owner);
    let short = session.view.layout == Layout::Small;
    let mut lines = Lines {
        left: body.left + TEXT_LEFT,
        top: corner.y,
    };
    let mut line = |canvas: &mut Canvas, text: &str| -> i32 { lines.write(canvas, text) };
    let top = line(
        canvas,
        &fill(world.text(SHIPS), &[&fleet.ships().to_string()]),
    );
    let mine = fleet.owner == game.owner();
    let mass = if mine {
        let (fuel, cargo) = (world.text(FUEL), world.text(CARGO));
        let labels = FONT.width(fuel).max(FONT.width(cargo));
        let gauge = Rect::new(body.left + 90 + labels, top, body.right - 4, top + LINE);
        if gauge.left < gauge.right {
            let hold = fleet.cargo;
            line(canvas, fuel);
            let room = fleet.fuel_capacity(game.designs());
            let text = fill(
                world.text(FUEL_OF),
                &[&hold.fuel.to_string(), &room.to_string()],
            );
            draw_gauge(canvas, gauge, &[(hold.fuel, FUEL_COLOR)], room, &text);
            line(canvas, cargo);
            let room = fleet.cargo_capacity(game.designs());
            let kinds = hold.minerals.into_iter().chain([hold.colonists]);
            let parts: Vec<_> = kinds.zip(CARGO_COLORS).collect();
            let text = fill(
                world.text(CARGO_OF),
                &[&hold.mass().to_string(), &room.to_string()],
            );
            draw_gauge(canvas, gauge.shift(0, LINE + 4), &parts, room, &text);
        }
        i64::from(fleet.mass(game.designs()))
    } else {
        game.masses.get(&fleet.word()).copied().map_or(0, i64::from)
    };
    let label = world.text(if short { MASS_SHORT } else { MASS });
    line(canvas, &fill(label, &[&mass.to_string()]));
    let pick = |long: u16, brief: u16| world.text(if short { brief } else { long });
    let moving = |warp: u8| match warp {
        0 => pick(STOPPED, STOPPED_SHORT).to_string(),
        warp => fill(pick(WARP, WARP_SHORT), &[&warp.to_string()]),
    };
    if !mine {
        if let Some(heading) = fleet.heading {
            line(canvas, &moving(heading.warp));
        }
        return;
    }
    let next = fleet.waypoints.get(1);
    let Some(order) = next.or(fleet.waypoints.first()) else {
        return;
    };
    let to = next.map_or_else(
        || world.text(NO_WAYPOINT).to_string(),
        |next| waypoint_name(world, game, next),
    );
    line(canvas, &fill(pick(WAYPOINT, WAYPOINT_SHORT), &[&to]));
    let task = world.text(TASKS + u16::from(order.task));
    line(canvas, &fill(pick(TASK, TASK_SHORT), &[task]));
    let speed = match next {
        Some(next) if next.warp == BY_GATE => world.text(STARGATE).to_string(),
        Some(next) => fill(pick(WARP, WARP_SHORT), &[&next.warp.to_string()]),
        None => moving(0),
    };
    line(canvas, &speed);
    let sweeps = fleet_sweep(fleet, game.designs());
    if sweeps > 0 {
        line(canvas, &fill(world.text(SWEEPS), &[&sweeps.to_string()]));
    }
}
