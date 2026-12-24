//! The starbase of the planet, and the mass driver it throws packets with.

use stars_core::production::mass_driver;
use stars_core::race::lrt;
use stars_core::startup::FIRST_STARBASE_SLOT;
use stars_core::{Planet, ShipDesign};

use super::controls::{colored_figure, BOLD, CARGO, LINE};
use super::minerals::KT;
use super::status::NONE;
use super::tile;
use super::ui::{Ctx, Gauge, Info, Ui, Zone};
use crate::game::Game;
use crate::gfx::{Color, Rect};
use crate::view::Aim;
use crate::win::text::fill;

pub const NO_STARBASE: u16 = 0x332;
const DOCK: u16 = 0x333;
const ARMOR: u16 = 0x334;
const SHIELDS: u16 = 0x335;
const DAMAGE: u16 = 0x336;
const POINTS: u16 = 0x337;
const UNLIMITED: u16 = 0x2dc;
const DRIVER: u16 = 0x338;
const DRIVER_WARP: u16 = 0x26d;
const DESTINATION: u16 = 0x464;
const SET_DEST: u16 = 0x379;
pub const WARP: u16 = 0x358;
/// What a dock without a limit holds, as the hull says it.
const NO_LIMIT: u16 = 0xffff;
/// The slowest a packet is thrown, and how much slower than that the planet's own number counts.
const SLOWEST: i32 = 5;
const WARP_BIAS: i32 = 4;

/// The design of the planet's starbase.
#[must_use]
pub fn design<'a>(game: &'a Game, planet: &Planet) -> Option<&'a ShipDesign> {
    let slot = usize::from(FIRST_STARBASE_SLOT) + usize::from(planet.starbase_design?);
    game.designs().get(slot).filter(|_| planet.starbase)
}

/// The place of the starbase's design among the player's designs.
#[must_use]
pub fn slot(planet: &Planet) -> Option<usize> {
    let slot = usize::from(FIRST_STARBASE_SLOT) + usize::from(planet.starbase_design?);
    planet.starbase.then_some(slot)
}

/// The speed the planet throws packets at now.
#[must_use]
pub fn throw_warp(planet: &Planet) -> i32 {
    (i32::from(planet.fling_warp) + WARP_BIAS).max(SLOWEST)
}

/// The bar of the speed packets are thrown at: purple while the driver takes it, yellow up to two
/// warps above that and red beyond. A second driver of the same kind takes one warp more.
pub fn warp_gauge(ui: &mut Ui, ctx: &Ctx, area: Rect, driver: i32, paired: bool, warp: i32) {
    let safe = driver + i32::from(paired);
    let color = if warp <= safe {
        Color::PURPLE
    } else if warp < safe + 3 {
        Color::YELLOW
    } else {
        CARGO[4]
    };
    let text = fill(ctx.text(WARP), &[&warp]);
    ui.gauge(area, &[(warp - WARP_BIAS, color)], driver - 1, &text);
}

pub fn show(ui: &mut Ui, tile: Rect, ctx: &Ctx, planet: &Planet) {
    let Some(design) = design(ctx.game, planet) else {
        return;
    };
    let body = tile::body(tile);
    let (left, right) = (body.left + 4, body.right - 4);
    let room = right - left - BOLD.width(ctx.text(DOCK));
    let none = || ctx.text(NONE).to_string();
    let points = |dp: i32| match dp {
        0 => none(),
        dp => fill(ctx.text(POINTS), &[&dp]),
    };
    let race = &ctx.game.player().race;
    let regenerating = race.has_lrt(lrt::REGENERATING_SHIELDS);
    let dock = match design.hull().map_or(0, |hull| hull.cargo_max) {
        0 => none(),
        NO_LIMIT => ctx.text(UNLIMITED).to_string(),
        dock => fill(ctx.text(KT), &[&dock]),
    };
    // A scratch still shows as one percent: the damage is kept in 500ths of the armor.
    let damage = i32::from(planet.starbase_damage.max(5)) / 5;
    let rows = [
        (DOCK, dock),
        (ARMOR, points(design.armor(regenerating).unwrap_or(0))),
        (SHIELDS, points(design.shields(regenerating))),
    ];
    let mut y = body.top;
    ui.zone(
        Rect::new(left, y, right, y + 4 * LINE),
        Zone::Info(Info::Starbase),
    );
    for (name, value) in rows {
        ui.label(left, y, ctx.text(name));
        ui.figure(right, y, &value, room);
        y += LINE;
    }
    ui.label(left, y, ctx.text(DAMAGE));
    if planet.starbase_damage == 0 {
        ui.figure(right, y, &none(), room);
    } else {
        let text = format!("{damage}%");
        ui.paint(|canvas| colored_figure(canvas, right, y, &text, room, Color::DARK_RED));
    }
    y += LINE;
    ui.rule(tile, y);
    y += 1;
    let driver = mass_driver(planet, ctx.game.designs());
    let has_driver = driver.warp > 0;
    let throws = if has_driver {
        let pair = if driver.paired { "+" } else { "" };
        format!("{}{pair}", fill(ctx.text(DRIVER_WARP), &[&driver.warp]))
    } else {
        none()
    };
    if has_driver {
        ui.zone(
            Rect::new(left, y, right, y + LINE),
            Zone::Info(Info::Driver),
        );
    }
    ui.label(left, y, ctx.text(DRIVER));
    ui.figure(right, y, &throws, room);
    y += LINE;
    ui.label(left, y, ctx.text(DESTINATION));
    let to = planet.fling_dest.map(|id| ctx.game.planet_name(id));
    ui.figure(right, y, to.unwrap_or_else(|| ctx.text(NONE)), room);
    y += LINE;
    let width = (right - left) / 3;
    let aiming = ctx.view.aim == Some(Aim::MassDriver);
    let button = Rect::at(left, y, width, LINE + 6);
    ui.aim_button(
        button,
        ctx.text(SET_DEST),
        Aim::MassDriver,
        aiming,
        has_driver,
    );
    if has_driver {
        let bar = Rect::new(left + width + 4, y + 3, right, y + LINE + 3);
        let warp = match ctx.state.dragged {
            Some((Gauge::DriverWarp, warp)) => warp,
            _ => throw_warp(planet),
        };
        warp_gauge(ui, ctx, bar, driver.warp, driver.paired, warp);
        ui.zone(bar, Zone::Gauge(Gauge::DriverWarp));
    }
}
