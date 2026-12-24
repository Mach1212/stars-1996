//! The two graphs among the facts of parts: what an engine burns at each warp, and how much of a
//! planet its defenses cover by their number.

use stars_core::components::Engine;

use super::{BOLD, LINE};
use crate::gfx::{Canvas, Color, Pattern, Point, Rect};
use crate::win::look::{FACE, TEXT};
use crate::world::World;

const FUEL_USAGE: u16 = 0x027;
const COVERAGE: u16 = 0x028;
const WARP: u16 = 0x470;
const NUM: &str = "Num";
const STANDARD: &str = "Standard";
const SMART: &str = "Smart";

const ONLY_ON_MINI_COLONIZER: u16 = 0x029;
const RADIATES: u16 = 0x02a;
const NEEDS_FUEL_EFFICIENCY: u16 = 0x02b;
const NEEDS_FUEL_EFFICIENCY_AND_SCOOPS: u16 = 0x02c;
const NEEDS_NO_SCOOPS: u16 = 0x02d;
const NOT_WITHOUT_SCOOPS: u16 = 0x188;
const ORIGIN_UNKNOWN: u16 = 0x394;

/// The engines that fly warp 10 without harm: the Interspace-10, the Enigma Pulsar, the
/// Trans-Star 10, the Trans-Galactic Mizer Scoop and the Galaxy Scoop.
const WARP_TEN: [usize; 5] = [7, 8, 9, 14, 15];
/// The fuel scoops that a race without ram scoops does not get, from the Sub-Galactic on.
const SCOOPS: std::ops::RangeInclusive<usize> = 11..=14;
/// An engine burns this much or less, in percent of what a ship's mass asks, at the warps it is
/// good for.
const THRIFTY: i16 = 120;

/// What marks the column of warp 10 for an engine that it harms: the dots of the map's standard
/// minefields, as they lie from the screen's corner when the map has painted itself whole at full
/// size. The original takes the map's own brush, wherever that lay last.
const HARMFUL: Pattern = Pattern {
    rows: [0x88, 0x00, 0x02, 0x00, 0x88, 0x00, 0x20, 0x00],
    on: Color::YELLOW,
    off: Some(FACE),
};

/// `a * b / c`, rounded as Windows rounds it.
fn scaled(a: i32, b: i32, c: i32) -> i32 {
    (a * b + c / 2) / c
}

/// The axes of a graph in `area`, with `label` before the numbers along the foot: where the
/// upright one stands, and how high the level one lies.
fn axes(canvas: &mut Canvas, area: Rect, label: &str) -> (i32, i32) {
    let labels = BOLD.width(label);
    let (upright, level) = (area.left + labels + 6, area.bottom - LINE - 4);
    let high = area.height() - LINE - 4;
    canvas.fill(Rect::at(upright, area.top, 1, high), TEXT);
    canvas.fill(Rect::at(upright, level, area.width() - labels - 6, 1), TEXT);
    canvas.text_right(area.left + labels, area.bottom - LINE, label, BOLD, TEXT);
    (upright, level)
}

/// A percentage beside the upright axis, with its mark.
fn percent(canvas: &mut Canvas, upright: i32, y: i32, percent: i32, color: Color) {
    let text = format!("{percent}%");
    canvas.text_right(upright - 6, y - (LINE >> 1), &text, BOLD, color);
    canvas.fill(Rect::at(upright - 2, y, 5, 1), TEXT);
}

/// A curve through points, as Windows draws one line after another.
fn curve(canvas: &mut Canvas, points: impl Iterator<Item = Point>, color: Color) {
    let mut from = None;
    for to in points {
        if let Some(from) = from {
            canvas.line_up_to(from, to, color);
        }
        from = Some(to);
    }
}

/// Fuel Usage vs. Warp Speed, on a scale that doubles from line to line. Says which note the
/// engine has at the foot of its panel.
pub(super) fn fuel(
    canvas: &mut Canvas,
    world: &World,
    engine: &Engine,
    item: usize,
    area: Rect,
) -> Option<u16> {
    let mut area = Rect::new(area.left, area.top, area.right - 2, area.bottom);
    let middle = (area.width() >> 1) + area.left;
    canvas.text_centered(middle, area.top, world.text(FUEL_USAGE), BOLD, TEXT);
    area.top += LINE;
    let label = world.text(WARP);
    let labels = BOLD.width(label);
    let step = (area.width() - labels - 8) / 10;
    let rise = (area.height() - LINE - 8) / 6;
    let (upright, level) = axes(canvas, area, label);
    let mut y = level - 6 * rise;
    for share in [800, 400, 200, 100, 50, 25] {
        if share == 100 {
            let whole = Rect::at(upright - 2, y, area.width() - labels - 4, 1);
            canvas.fill(whole, Color::GRAY);
        }
        let color = if share > 100 { Color::DARK_RED } else { TEXT };
        percent(canvas, upright, y, share, color);
        y += rise;
    }
    let (fast, used) = (WARP_TEN.contains(&item), &engine.fuel_used);
    let foot = area.bottom - LINE;
    let half_digit = BOLD.width("0") >> 1;
    for (warp, x) in (0..=10).zip((upright..).step_by(step.max(1).unsigned_abs() as usize)) {
        if warp == 10 && !fast {
            let column = Rect::at(x - step + 1, area.top, step, level - area.top);
            canvas.fill(column, canvas.from_screen(HARMFUL));
        }
        let last_good = (warp == 10 && fast) || used[warp + 1] > THRIFTY || (warp == 9 && !fast);
        let color = if used[warp] <= THRIFTY && last_good {
            Color::DARK_BLUE
        } else {
            TEXT
        };
        let digits = warp.to_string();
        let back = half_digit * i32::try_from(digits.len()).unwrap_or(1);
        canvas.text(x - back, foot, &digits, BOLD, color);
        if warp > 0 {
            canvas.fill(Rect::at(x, foot - 6, 1, 5), TEXT);
        }
    }
    let heights = used.iter().take(11).map(|used| {
        let used = i32::from(*used);
        let (mut share, mut y) = (25, level);
        while used >= share {
            share *= 2;
            y -= rise;
        }
        y - match (share, used) {
            (25, 0) => 1,
            (25, _) => (used * 4 * rise / 100).max(1),
            _ => scaled(used - share / 2, 100, share / 2) * rise / 100,
        }
    });
    let points = (upright..).step_by(step.max(1).unsigned_abs() as usize);
    let points = points.zip(heights).map(|(x, y)| Point::new(x, y));
    curve(canvas, points, Color::DARK_BLUE);
    match engine.abilities {
        1 => Some(ONLY_ON_MINI_COLONIZER),
        2 => Some(RADIATES),
        3 => Some(NEEDS_FUEL_EFFICIENCY),
        4 => Some(NEEDS_FUEL_EFFICIENCY_AND_SCOOPS),
        5 => Some(NEEDS_NO_SCOOPS),
        6 => Some(ORIGIN_UNKNOWN),
        _ => SCOOPS.contains(&item).then_some(NOT_WITHOUT_SCOOPS),
    }
}

/// Shield Coverage vs. Defense Quan: what up to a hundred defenses of a kind cover, against
/// ordinary bombs and against smart ones, which each defense stops half as well. `rating` is
/// what one defense covers, in tenths of a percent.
pub(super) fn coverage(canvas: &mut Canvas, world: &World, area: Rect, rating: i32) {
    let mut area = Rect::new(area.left, area.top, area.right - 2, area.bottom);
    let middle = (area.width() >> 1) + area.left;
    canvas.text_centered(middle, area.top, world.text(COVERAGE), BOLD, TEXT);
    area.top += LINE;
    let labels = BOLD.width(NUM);
    let step = (area.width() - labels - 10) / 5;
    let rise = (area.height() - LINE - 8) / 5;
    let (upright, level) = axes(canvas, area, NUM);
    let (right, bottom) = (area.right, area.bottom);
    canvas.text_right(
        right,
        bottom - 3 - 3 * LINE,
        STANDARD,
        BOLD,
        Color::DARK_BLUE,
    );
    canvas.text_right(right, bottom - 4 - 2 * LINE, SMART, BOLD, Color::DARK_RED);
    let mut y = level - 5 * rise;
    for share in [100, 80, 60, 40, 20] {
        percent(canvas, upright, y, share, TEXT);
        y += rise;
    }
    let foot = area.bottom - LINE;
    let digit = BOLD.width("0");
    for i in 0..=5 {
        let x = upright + i * step;
        let back = match i {
            0 => digit >> 1,
            5 => 3 * digit / 2,
            _ => digit,
        };
        canvas.text(x - back, foot, &(20 * i).to_string(), BOLD, TEXT);
        if i > 0 {
            canvas.fill(Rect::at(x, foot - 6, 1, 5), TEXT);
        }
    }
    let kinds = [
        (1000 - rating, Color::DARK_BLUE),
        (1000 - rating / 2, Color::DARK_RED),
    ];
    for (passes, color) in kinds {
        // What gets through, in millionths: each defense more lets `passes` thousandths of it by.
        let mut through = 1_000_000;
        let points = (0..=100).map(|count| {
            let covered = 1_000_000 - through;
            through = through * passes / 1000;
            Point::new(
                scaled(count, step, 20) + upright,
                level - covered * rise / 200_000,
            )
        });
        curve(canvas, points.collect::<Vec<_>>().into_iter(), color);
    }
}
