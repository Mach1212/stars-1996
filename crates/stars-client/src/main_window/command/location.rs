//! Where the fleet is: the planet it orbits, with the way there and to its cargo.

use stars_core::fleet::Fleet;

use super::controls::BUTTON;
use super::picture::BUTTON_TEXTS;
use super::tile;
use super::ui::{Button, Ctx, Ui, Zone};
use crate::gfx::Rect;
use crate::win::text::fill;

const ORBITING: u16 = 0x354;
const DEEP_SPACE: u16 = 0x366;
const GOTO: u16 = BUTTON_TEXTS + 3;
const XFER: u16 = 0x365;
const JETTISON: u16 = 0x364;

#[must_use]
pub fn title(ctx: &Ctx, fleet: &Fleet) -> String {
    let planet = fleet.orbiting.and_then(|id| i16::try_from(id).ok());
    match planet {
        Some(id) => fill(ctx.text(ORBITING), &[&ctx.game.planet_name(id)]),
        None => ctx.text(DEEP_SPACE).to_string(),
    }
}

/// Whether there is a packet or salvage where the fleet is, which keeps it from throwing cargo out.
#[must_use]
pub fn packet_here(ctx: &Ctx, fleet: &Fleet) -> bool {
    let mut packets = ctx.game.state.packets.iter();
    packets.any(|packet| packet.position == fleet.position)
}

pub fn show(ui: &mut Ui, tile: Rect, ctx: &Ctx, fleet: &Fleet) {
    let body = tile::body(tile);
    let (left, right) = (body.left + 4, body.right - 4);
    let y = body.top + if ctx.small { 1 } else { 4 };
    let width = (right - left - 16) / 3;
    let planet = fleet.orbiting.and_then(|id| i16::try_from(id).ok());
    let planet = planet.and_then(|id| ctx.game.planet(id));
    let own = planet.is_some_and(|planet| ctx.game.is_mine(planet));
    let goto = Rect::at(left, y, width, BUTTON);
    ui.button(goto, ctx.text(GOTO), Button::Visit, own);
    let transfer = Rect::at(left + 2 * width + 16, y, width, BUTTON);
    if fleet.orbiting.is_some() {
        ui.button(transfer, ctx.text(XFER), Button::Transfer, true);
    } else {
        let free = !packet_here(ctx, fleet);
        ui.button(transfer, ctx.text(JETTISON), Button::Transfer, free);
        // Dead as it is, a press on it beeps, as in the original.
        if !free {
            ui.zone(transfer, Zone::Button(Button::Transfer));
        }
    }
}
