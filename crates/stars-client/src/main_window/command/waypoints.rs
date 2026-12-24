//! Fleet Waypoints: where the fleet goes, and what the way to the chosen stop takes.

use std::borrow::Cow;

use stars_core::fleet::{grobj, Arrival, Fleet, Waypoint};
use stars_core::movement::{distance, ideal_warp};
use stars_core::stargate::WARP as STARGATE;

use super::controls::{colored_figure, list_rows, Item, ListLook, Style, BOLD, CARGO, LINE};
use super::starbase::WARP;
use super::tile;
use super::ui::{Ctx, Focus, Gauge, Info, List, Ui, Zone};
use crate::game::Game;
use crate::gfx::{Color, Point, Rect};
use crate::view::Object;
use crate::win::text::fill;

pub const TITLE: u16 = 0x370;
const COMING_FROM: u16 = 0x371;
const NEXT: u16 = 0x372;
const DISTANCE: u16 = 0x36f;
const WARP_FACTOR: u16 = 0x36d;
const TRAVEL_TIME: u16 = 0x36e;
const FUEL_USAGE: u16 = 0x36a;
const LIGHT_YEARS: u16 = 0x34f;
const WARP_FIGURE: u16 = 0x359;
const USE_STARGATE: u16 = 0x383;
const STOPPED: u16 = 0x357;
const MG: u16 = 0x36c;
const YEAR: u16 = 0x320;
const NEVER: u16 = 0x321;
const DANGER: u16 = 0x324;
const UNLOAD: u16 = 0x325;
const UNCERTAIN: u16 = 0x326;
const REPEAT: u16 = 0x30e;
/// The steps of the bar a leg's speed is set on: warp 0 to 10, and the stargate.
pub const WARP_STEPS: i32 = 11;

#[must_use]
pub fn list_area(tile: Rect, small: bool) -> Rect {
    let body = tile::body(tile);
    let (rows, top) = if small { (3, 2) } else { (4, 4) };
    Rect::at(
        body.left + 4,
        body.top + top,
        body.width() - 8,
        rows * LINE + 2,
    )
}

#[must_use]
pub fn rows(small: bool) -> i32 {
    list_rows(list_area(Rect::default(), small), Style::System)
}

/// What a waypoint is called: the planet, fleet or thing it is at, or the place in space.
#[must_use]
pub fn name(ctx: &Ctx, waypoint: &Waypoint) -> String {
    let at = waypoint.position;
    let object = match (waypoint.target_class, waypoint.target) {
        (grobj::PLANET, Some(id)) => Object::Planet(i16::try_from(id).unwrap_or(-1)),
        (grobj::FLEET, Some(word)) => Object::Fleet(word),
        (grobj::THING, Some(word)) => Object::Thing(word),
        _ => Object::Space(at),
    };
    ctx.game.place_name(object, &ctx.world.art)
}

/// The fleet with the speed a bar is being dragged to, so that the figures follow the drag.
#[must_use]
pub fn shown<'a>(ctx: &Ctx, fleet: &'a Fleet) -> Cow<'a, Fleet> {
    let Some((Gauge::Warp, warp)) = ctx.state.dragged else {
        return Cow::Borrowed(fleet);
    };
    let mut fleet = fleet.clone();
    if let Some(waypoint) = fleet.waypoints.get_mut(ctx.view.waypoint) {
        waypoint.warp = u8::try_from(warp).unwrap_or(0);
    }
    Cow::Owned(fleet)
}

/// The bar of a speed: red, or yellow where the engines are driven beyond what they bear.
pub fn warp_gauge(ui: &mut Ui, ctx: &Ctx, area: Rect, fleet: &Fleet, warp: i32, steps: i32) {
    let best = ideal_warp(&fleet.stacks, ctx.game.designs(), false);
    let strained = warp > 10 || warp == 10 && best < 10;
    let color = if strained { CARGO[2] } else { CARGO[4] };
    let text = match (warp, steps) {
        (0, WARP_STEPS) => ctx.text(STOPPED).to_string(),
        (0, _) => ctx.text(super::task::AUTOMATIC).to_string(),
        (warp, _) if warp >= i32::from(STARGATE) => ctx.text(USE_STARGATE).to_string(),
        (warp, _) => fill(ctx.text(WARP), &[&warp]),
    };
    ui.gauge(area, &[(warp, color)], steps, &text);
}

/// A distance to the hundredth of a light year. The text of the original takes all the digits in
/// one piece and leaves a blank more than it needs after them: the point is put in afterwards.
fn light_years(text: &str, distance: f64) -> String {
    #[allow(clippy::cast_possible_truncation)]
    let hundredths = (distance * 100.0 + 0.5) as i64;
    let written = fill(text, &[&hundredths]);
    let digits = written.chars().take_while(char::is_ascii_digit).count();
    let (number, unit) = written.split_at(digits);
    let (whole, part) = number.split_at(digits.saturating_sub(2));
    format!("{whole}.{part}{}", unit.strip_prefix(' ').unwrap_or(unit))
}

/// Says of a planet nobody owns whether the player has seen that this year.
pub fn known_empty(game: &Game) -> impl Fn(&stars_core::Planet) -> bool + '_ {
    let now = u16::try_from(game.state.turn).unwrap_or(0);
    move |planet| planet.owner.is_none() && game.seen.get(&planet.id) == Some(&now)
}

/// How long the fleet takes to a waypoint, and the color that is written in.
#[must_use]
pub fn travel_time(ctx: &Ctx, fleet: &Fleet, waypoint: usize) -> (String, Color) {
    let warning = Color(127, 127, 0);
    match ctx
        .game
        .state
        .arrival(fleet, waypoint, &known_empty(ctx.game))
    {
        Arrival::Years(years) => {
            let plural = if years == 1 { "" } else { "s" };
            let text = format!("{}{plural}", fill(ctx.text(YEAR), &[&years]));
            (text, Color::BLACK)
        }
        Arrival::Never => (ctx.text(NEVER).to_string(), Color::RED),
        Arrival::Danger => (ctx.text(DANGER).to_string(), warning),
        Arrival::Unload => (ctx.text(UNLOAD).to_string(), warning),
        Arrival::Uncertain => (ctx.text(UNCERTAIN).to_string(), warning),
    }
}

pub fn show(ui: &mut Ui, tile: Rect, ctx: &Ctx, fleet: &Fleet) {
    let body = tile::body(tile);
    let (left, right) = (body.left + 4, body.right - 4);
    let small = i32::from(ctx.small);
    let list = list_area(tile, ctx.small);
    let items: Vec<Item> = fleet
        .waypoints
        .iter()
        .map(|w| Item::new(name(ctx, w)))
        .collect();
    let look = ListLook {
        style: Style::System,
        selected: ctx.state.shown(List::Waypoints, Some(ctx.view.waypoint)),
        focused: ui.focus == Some(Focus::List(List::Waypoints)),
        caret: 0,
        always_bar: true,
    };
    ui.list(list, List::Waypoints, &items, &ctx.state.waypoints, look);
    let mut y = list.bottom - 2 + if ctx.small { 2 } else { 4 };
    let chosen = ctx.view.waypoint;
    let wide = BOLD
        .width(ctx.text(COMING_FROM))
        .max(BOLD.width(ctx.text(NEXT)));
    let room = right - left - wide;
    // With the fleet's own place chosen the tile tells of the first leg, and else of the leg
    // that ends at the chosen stop.
    let (label, other, leg) = match chosen {
        0 => (NEXT, fleet.waypoints.get(1), 1),
        chosen => (COMING_FROM, fleet.waypoints.get(chosen - 1), chosen),
    };
    ui.label(left, y, ctx.text(label));
    let other_name = other.map_or_else(String::new, |other| name(ctx, other));
    ui.figure(right, y, &other_name, room);
    y += LINE;
    let fleet = shown(ctx, fleet);
    if let (Some(from), Some(to)) = (fleet.waypoints.get(leg - 1), fleet.waypoints.get(leg)) {
        ui.label(left, y, ctx.text(DISTANCE));
        let apart = light_years(ctx.text(LIGHT_YEARS), distance(from.position, to.position));
        ui.figure(right, y, &apart, room);
        y += LINE - small;
        ui.label(left, y, ctx.text(WARP_FACTOR));
        let warp = i32::from(to.warp);
        if chosen == 0 {
            let speed = if to.warp < STARGATE {
                fill(ctx.text(WARP_FIGURE), &[&warp])
            } else {
                ctx.text(USE_STARGATE).to_string()
            };
            ui.figure(right, y, &speed, room);
        } else {
            let bar = Rect::new(left + wide, y, right - 1, y + LINE);
            warp_gauge(ui, ctx, bar, &fleet, warp, WARP_STEPS);
            ui.zone(bar, Zone::Gauge(Gauge::Warp));
        }
        y += LINE;
        ui.label(left, y, ctx.text(TRAVEL_TIME));
        let (time, color) = travel_time(ctx, &fleet, leg);
        ui.paint(|canvas| colored_figure(canvas, right, y, &time, room, color));
        y += LINE - small;
        ui.label(left, y, ctx.text(FUEL_USAGE));
        let fuel = ctx.game.state.fuel_to_waypoint(&fleet, leg);
        let color = if fuel > fleet.cargo.fuel {
            Color::RED
        } else {
            Color::BLACK
        };
        let fuel = fill(ctx.text(MG), &[&fuel]);
        ui.paint(|canvas| colored_figure(canvas, right, y, &fuel, room - 20, color));
        y += LINE;
    } else {
        y += 4 * (LINE - small) + 2 * small;
    }
    ui.check(Point::new(left, y), ctx.text(REPEAT), fleet.repeat_orders);
    let mark = Rect::new(right - (LINE | 1), y, right, y + (LINE | 1));
    ui.paint(|canvas| super::controls::diamond(canvas, mark));
    ui.zone(mark, Zone::Info(Info::Target));
}
