//! Fuel & Cargo: what the fleet has in its tanks and its holds.

use stars_core::fleet::Fleet;

use super::controls::{BOLD, CARGO, LINE};
use super::minerals::KT;
use super::orbit::{cargo_gauge, fuel_gauge, CARGO_NAME, FUEL_NAME};
use super::tile;
use super::ui::{Ctx, Gauge, Ui, Zone};
use crate::gfx::Rect;
use crate::names::MINERALS;
use crate::win::text::fill;

pub const TITLE: u16 = 0x363;
const COLONISTS: u16 = 0x1ad;

pub fn show(ui: &mut Ui, tile: Rect, ctx: &Ctx, fleet: &Fleet) {
    let body = tile::body(tile);
    let (left, right) = (body.left + 4, body.right - 4);
    let names = [ctx.text(FUEL_NAME), ctx.text(CARGO_NAME)];
    let wide = BOLD.width(names[0]).max(BOLD.width(names[1]));
    let mut y = body.top + 1;
    ui.label(left, y, names[0]);
    // While the fuel of another fleet here is dragged, this one gives or takes the difference.
    let fuel = match ctx.state.dragged {
        Some((Gauge::Fuel, other)) => fleet.cargo.fuel - (other - ctx.state.dragged_from),
        _ => fleet.cargo.fuel,
    };
    fuel_gauge(
        ui,
        ctx,
        Rect::new(left + wide, y, right, y + LINE),
        fleet,
        fuel,
    );
    y += LINE + if ctx.small { 2 } else { 4 };
    ui.label(left, y, names[1]);
    let hold = Rect::new(left + wide, y, right, y + LINE);
    cargo_gauge(ui, ctx, hold, fleet);
    ui.zone(hold, Zone::Hold { other: false });
    y += LINE + 4;
    if ctx.small {
        return;
    }
    let room = right - left;
    let cargo = fleet.cargo;
    let amounts = cargo.minerals.into_iter().chain([cargo.colonists]);
    let names = MINERALS.into_iter().chain([ctx.text(COLONISTS)]);
    for ((name, amount), color) in names.zip(amounts).zip(CARGO) {
        ui.colored_label(left, y, name, color);
        ui.figure(right, y, &fill(ctx.text(KT), &[&amount]), room);
        y += LINE;
    }
}
