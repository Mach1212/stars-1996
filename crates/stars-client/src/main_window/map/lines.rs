//! The lines that belong to what is selected: where another's fleet or a packet is headed, where a
//! planet sends what it builds and flings, and the waypoints of the commanded fleet.

use std::f64::consts::FRAC_PI_4;

use stars_core::movement::Point as Place;

use super::draw::{line, Sight};
use super::find::{self, Scan, FLEET, THING};
use super::geometry::to_pixels;
use super::mouse::Hold;
use crate::game::thing::{PACKET, TRADER};
use crate::gfx::{Canvas, Color, Mix, Point};
use crate::view::Command;

/// How far around a waypoint the path of the commanded fleet is left out.
const HOLE: i32 = 5;

pub fn draw(canvas: &mut Canvas, sight: &Sight, selected: Option<&Scan>) {
    if let Some((at, toward, warp)) = selected.and_then(|scan| course(sight, scan)) {
        years(canvas, sight, at, toward, warp);
    }
    match sight.view.command {
        Command::Planet(id) => targets(canvas, sight, id),
        Command::Fleet(_) => path(canvas, sight),
    }
    match sight.hold {
        Some(Hold::Stop {
            over: Some(target), ..
        }) => rubber(canvas, sight, target.at),
        // The line along which a distance is measured.
        Some(Hold::Tape {
            from,
            over: Some(target),
        }) => {
            let (from, to) = (sight.frame.in_pane(from), sight.frame.in_pane(target.at));
            canvas.mixing(Mix::Xor, |canvas| line(canvas, from, to, Color::GREEN));
        }
        _ => {}
    }
}

/// Where something that is not the player's flies: its place, its direction and its warp.
fn course(sight: &Sight, scan: &Scan) -> Option<(Place, (i32, i32), i32)> {
    let state = &sight.game.state;
    let toward = |from: Place, to: Place| {
        (
            i32::from(to.x) - i32::from(from.x),
            i32::from(to.y) - i32::from(from.y),
        )
    };
    let found = match (scan.class, scan.thing) {
        (THING, Some(word)) if word >> 13 == TRADER => {
            let trader = state.traders.iter().find(|t| t.id == word & 0x1ff)?;
            let direction = toward(trader.position, trader.destination);
            (trader.position, direction, i32::from(trader.warp))
        }
        (THING, Some(word)) if word >> 13 == PACKET => {
            let owner = i16::try_from(word >> 9 & 0xf).ok()?;
            let mut packets = state.packets.iter();
            let packet = packets.find(|p| p.owner == owner && p.id == word & 0x1ff)?;
            let target = sight.game.planet(i16::try_from(packet.target).ok()?);
            let target = target.and_then(|planet| planet.position);
            let target = target.or_else(|| {
                let places = sight.game.universe.planets_resolved();
                let place = places.get(usize::from(packet.target))?;
                Some(Place::new(
                    i16::try_from(place.x).ok()?,
                    i16::try_from(place.y).ok()?,
                ))
            })?;
            let warp = if packet.warp == 0 { 0 } else { packet.speed() };
            (packet.position, toward(packet.position, target), warp)
        }
        (FLEET, _) => {
            let fleet = state.fleets.get(scan.fleet?)?;
            let heading = fleet
                .heading
                .filter(|_| fleet.owner != sight.game.owner())?;
            let direction = (i32::from(heading.dx), i32::from(heading.dy));
            (
                fleet.position,
                direction,
                i32::from(fleet.warp.unwrap_or(0)),
            )
        }
        _ => return None,
    };
    (found.1 != (0, 0) && found.2 > 0).then_some(found)
}

/// A line through something along its course, five years' flight to either side: a tick for every
/// year behind it and an arrow head for every year ahead.
#[allow(clippy::cast_possible_truncation)]
fn years(canvas: &mut Canvas, sight: &Sight, at: Place, (dx, dy): (i32, i32), warp: i32) {
    let zoom = sight.view.zoom;
    let reach = warp * warp * 5;
    let far = if dx == 0 {
        (0, if dy >= 0 { reach } else { -reach })
    } else {
        let slope = f64::from(dy) / f64::from(dx);
        let x = (f64::from(reach) * f64::from(reach) / (slope * slope + 1.0)).sqrt() as i32;
        let x = if dx < 0 { -x } else { x };
        (x, x * dy / dx)
    };
    let far = Point::new(to_pixels(zoom, far.0), -to_pixels(zoom, far.1));
    let tick = if dy == 0 {
        (0, if dx >= 0 { 4 } else { -4 })
    } else {
        let slope = f64::from(-dx) / f64::from(dy);
        match (24.0 / (slope * slope + 1.0)).sqrt() as i32 {
            0 => (0, if dy >= 0 { 4 } else { -4 }),
            x => {
                let x = if dx > 0 { -x } else { x };
                (x, x * dx / dy)
            }
        }
    };
    let back = f64::from(-dy).atan2(f64::from(-dx));
    let barbs = [back - FRAC_PI_4, back + FRAC_PI_4].map(|angle| {
        (
            (5.0 * angle.cos() + 0.5) as i32,
            (5.0 * angle.sin() + 0.5) as i32,
        )
    });
    let middle = sight.frame.in_pane(at);
    canvas.mixing(Mix::Xor, |canvas| {
        let color = Color::BLUE;
        line(
            canvas,
            Point::new(middle.x - far.x, middle.y - far.y),
            Point::new(middle.x + far.x, middle.y + far.y),
            color,
        );
        // The original rounds the years behind down, the first ahead up, and the rest by its barbs.
        let mut rounding = -5;
        for year in (-5..=5).filter(|year| *year != 0) {
            if year == 1 {
                rounding = 5;
            }
            let spot = Point::new(
                middle.x + (far.x * year * 2 + rounding) / 10,
                middle.y + (far.y * year * 2 + rounding) / 10,
            );
            if year > 0 {
                for (x, y) in barbs {
                    line(canvas, Point::new(spot.x + x, spot.y - y), spot, color);
                }
                rounding = 2;
            } else {
                let end = Point::new(spot.x - tick.0, spot.y - tick.1);
                line(
                    canvas,
                    Point::new(spot.x + tick.0, spot.y + tick.1),
                    end,
                    color,
                );
                line(canvas, end, Point::new(end.x, end.y - 1), color);
            }
        }
    });
}

/// Two lines across the selection that show where it is.
pub fn cross(canvas: &mut Canvas, sight: &Sight) {
    /// How far the lines reach from the selection, in pixels.
    const REACH: i32 = 300;
    let Some(scan) = find::selected(sight.game, sight.view) else {
        return;
    };
    let at = sight.frame.in_pane(scan.at);
    canvas.mixing(Mix::Xor, |canvas| {
        for rise in [REACH, -REACH] {
            let from = Point::new(at.x - REACH, at.y - rise);
            let to = Point::new(at.x + REACH, at.y + rise);
            line(canvas, from, to, Color::YELLOW);
        }
    });
}

/// What follows the mouse while it holds a stop of the commanded fleet: lines from the stop before it
/// to where it would go, and on to the one after.
fn rubber(canvas: &mut Canvas, sight: &Sight, to: Place) {
    let spot = |at: Place| sight.frame.in_pane(at);
    let stops = find::commanded(sight.game, sight.view).map(|fleet| &fleet.waypoints);
    let stop = sight.view.waypoint;
    let place = |at: usize| Some(spot(stops?.get(at)?.position));
    let (Some(before), Some(held)) = (stop.checked_sub(1).and_then(place), place(stop)) else {
        return;
    };
    // A stop between two legs along the same way has one line, in a color of its own.
    let after = place(stop + 1).filter(|after| *after != before);
    let color = match (after, place(stop + 1)) {
        (None, Some(_)) => Color::WHITE,
        _ => Color::GREEN,
    };
    let holes: Vec<Point> = [Some(held), Some(before), after]
        .into_iter()
        .flatten()
        .collect();
    let to = spot(to);
    canvas.mixing(Mix::Xor, |canvas| {
        broken(canvas, before, to, &holes, color, false);
        if let Some(after) = after {
            broken(canvas, to, after, &holes, color, false);
        }
    });
}

/// From the commanded planet to the one its mass driver aims at, and to the one it sends fleets to.
fn targets(canvas: &mut Canvas, sight: &Sight, id: i16) {
    let game = sight.game;
    let Some(planet) = game.planet(id).filter(|planet| game.is_mine(planet)) else {
        return;
    };
    let Some(from) = planet.position else { return };
    let place = |id: i16| {
        let places = game.universe.planets_resolved();
        let place = places.get(usize::try_from(id).ok()?)?;
        Some(Place::new(
            i16::try_from(place.x).ok()?,
            i16::try_from(place.y).ok()?,
        ))
    };
    let flung = planet.fling_dest.filter(|_| planet.starbase);
    let lines = [
        (flung, Color::PURPLE),
        (planet.route_dest, Color::DARK_GREEN),
    ];
    for (target, color) in lines {
        if let Some(to) = target.and_then(place) {
            let (from, to) = (sight.frame.in_pane(from), sight.frame.in_pane(to));
            canvas.mixing(Mix::Xor, |canvas| line(canvas, from, to, color));
        }
    }
}

/// The commanded fleet's waypoints: its path once more, in another color and left out around every
/// waypoint. A stretch it flies twice is drawn once, in a color of its own.
fn path(canvas: &mut Canvas, sight: &Sight) {
    let Some(fleet) = find::commanded(sight.game, sight.view) else {
        return;
    };
    let places: Vec<Place> = fleet.waypoints.iter().map(|w| w.position).collect();
    if places.len() < 2 {
        return;
    }
    let spots: Vec<Point> = places.iter().map(|at| sight.frame.in_pane(*at)).collect();
    let shown = sight.view.fleet_paths;
    // The legs to and from a waypoint that the mouse has taken away lose the pen's color.
    let taken = match sight.hold {
        Some(Hold::Stop { over: Some(_), .. }) => Some(sight.view.waypoint),
        _ => None,
    };
    let repeats = repeats(&places);
    for (stop, repeat) in repeats.iter().enumerate().skip(1) {
        let (from, to, holes) = (spots[stop - 1], spots[stop], &spots[..=stop]);
        let loose = taken.is_some_and(|taken| stop == taken || stop == taken + 1);
        let pen = match repeat {
            Repeat::No if !loose => Color::GREEN,
            Repeat::First if !loose && shown => Color::YELLOW,
            Repeat::First if !loose => Color::WHITE,
            _ => {
                if shown {
                    line(canvas, from, to, Color::BLUE);
                }
                continue;
            }
        };
        // The pen goes over the blue path, which then only shows around the waypoints. Without
        // the path it goes by whatever is there.
        if shown {
            broken(canvas, from, to, holes, Color::BLUE, true);
            let color = Mix::Xor.of(pen, Color::BLUE);
            broken(canvas, from, to, holes, color, false);
        } else {
            canvas.mixing(Mix::Xor, |canvas| {
                broken(canvas, from, to, holes, pen, false);
            });
        }
    }
}

/// Whether the stretch to a waypoint is flown once more later, or was flown before.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Repeat {
    No,
    First,
    Again,
}

fn repeats(places: &[Place]) -> Vec<Repeat> {
    let mut repeats = vec![Repeat::No; places.len()];
    for first in 1..places.len() {
        if repeats[first] != Repeat::No {
            continue;
        }
        let ends = (places[first - 1], places[first]);
        for later in first + 1..places.len() {
            let other = (places[later - 1], places[later]);
            if other == ends || other == (ends.1, ends.0) {
                repeats[first] = Repeat::First;
                repeats[later] = Repeat::Again;
            }
        }
    }
    repeats
}

/// A line without what lies in the squares around some spots, or only what lies in them.
#[allow(clippy::cast_precision_loss)]
fn broken(
    canvas: &mut Canvas,
    from: Point,
    to: Point,
    holes: &[Point],
    color: Color,
    within: bool,
) {
    let (dx, dy) = ((to.x - from.x) as f32, (to.y - from.y) as f32);
    let length = dx.hypot(dy);
    if length == 0.0 {
        return;
    }
    // The parts of the way from one end to the other that lie in a square.
    let mut inside: Vec<(f32, f32)> = holes
        .iter()
        .filter_map(|hole| {
            let along = |start: i32, step: f32, middle: i32| {
                let (low, high) = ((middle - HOLE) as f32, (middle + HOLE + 1) as f32);
                let start = start as f32 + 0.5;
                if step == 0.0 {
                    return (low..=high)
                        .contains(&start)
                        .then_some((f32::MIN, f32::MAX));
                }
                let (a, b) = ((low - start) / step, (high - start) / step);
                Some((a.min(b), a.max(b)))
            };
            let (x, y) = (along(from.x, dx, hole.x)?, along(from.y, dy, hole.y)?);
            let (enter, leave) = (x.0.max(y.0).max(0.0), x.1.min(y.1).min(1.0));
            (enter < leave).then_some((enter, leave))
        })
        .collect();
    inside.sort_by(|a, b| a.0.total_cmp(&b.0));
    let spot = |part: f32| {
        (
            from.x as f32 + 0.5 + dx * part,
            from.y as f32 + 0.5 + dy * part,
        )
    };
    // A stroke reaches half a pixel beyond its ends, so it starts and stops that much later.
    let half = 0.5 / length;
    let mut stroke = |start: f32, end: f32| {
        if end - start > 2.0 * half {
            canvas.stroke(spot(start + half), spot(end - half), color);
        }
    };
    let mut start = 0.0;
    for (enter, leave) in inside.into_iter().chain([(1.0, 1.0)]) {
        if within {
            stroke(enter.max(start), leave);
        } else {
            stroke(start, enter);
        }
        start = leave.max(start);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stretch_flown_twice_is_marked_once() {
        let at = |x: i16| Place::new(x, 1000);
        let there_and_back = [at(1000), at(1100), at(1000), at(1200)];
        assert_eq!(
            repeats(&there_and_back),
            [Repeat::No, Repeat::First, Repeat::Again, Repeat::No]
        );
    }
}
