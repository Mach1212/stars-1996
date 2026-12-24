//! Fleets in Orbit, or Other Fleets Here: who else is where the planet or the fleet is.

use stars_core::fleet::Fleet;
use stars_core::orders::{packet_capacity, packet_word};
use stars_core::packet::Packet;

use super::controls::{Item, Style, BOLD, BUTTON, CARGO, DROP, LINE};
use super::picture::BUTTON_TEXTS;
use super::tile;
use super::ui::{Button, Ctx, Drop, Gauge, Ui, Zone};
use crate::game::Game;
use crate::gfx::{Color, Rect};
use crate::view::{Command, View};
use crate::win::text::fill;

pub const IN_ORBIT: u16 = 0x327;
pub const HERE: u16 = 0x328;
pub const CARGO_NAME: u16 = 0x2d8;
pub const FUEL_NAME: u16 = 0x2d9;
pub const OF_KT: u16 = 0x35a;
pub const OF_MG: u16 = 0x35b;
/// How high the original makes the list with its field.
pub const FULL: i32 = 5 * DROP;

/// A fleet or a packet that is where the commanded planet or fleet is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Other {
    /// By [`Fleet::word`].
    Fleet(u16),
    /// A packet or salvage, by its number with its kind and owner.
    Packet(u16),
}

/// Everything else at the place, fleets first, in the order of the list.
#[must_use]
pub fn others(game: &Game, view: &View) -> Vec<Other> {
    let (planet, fleet) = match view.command {
        Command::Planet(id) => (u16::try_from(id).ok(), None),
        Command::Fleet(word) => (None, game.fleet(word)),
    };
    let position = match (planet, fleet) {
        (Some(id), _) => game
            .planet(i16::try_from(id).unwrap_or(-1))
            .and_then(|p| p.position),
        (None, Some(fleet)) => Some(fleet.position),
        (None, None) => None,
    };
    let here = |other: &&Fleet| match fleet {
        Some(fleet) => other.word() != fleet.word() && other.position == fleet.position,
        None => other.orbiting.is_some() && other.orbiting == planet,
    };
    let fleets = game.state.fleets.iter().filter(here);
    let packets = game.state.packets.iter();
    let packets = packets.filter(|packet| Some(packet.position) == position);
    fleets
        .map(|fleet| Other::Fleet(fleet.word()))
        .chain(packets.map(|packet| Other::Packet(packet_word(packet.owner, packet.id))))
        .collect()
}

#[must_use]
pub fn packet(game: &Game, word: u16) -> Option<&Packet> {
    let mut packets = game.state.packets.iter();
    packets.find(|packet| packet_word(packet.owner, packet.id) == word)
}

/// How an entry of the list reads: the player's own in black, anybody else's in red.
#[must_use]
pub fn item(ctx: &Ctx, other: Other) -> Item {
    let (name, owner) = match other {
        Other::Fleet(word) => (
            ctx.game.fleet_name(word, &ctx.world.art),
            ctx.game.fleet(word).map(|fleet| fleet.owner),
        ),
        Other::Packet(word) => (
            ctx.game.thing_name(word, &ctx.world.art),
            packet(ctx.game, word).map(|packet| packet.owner),
        ),
    };
    let mine = owner == Some(ctx.game.owner());
    Item::colored(name, if mine { Color::BLACK } else { Color::RED })
}

/// The fuel of a fleet and what it holds of each cargo, as the bars show them.
pub fn fuel_gauge(ui: &mut Ui, ctx: &Ctx, area: Rect, fleet: &Fleet, fuel: i32) {
    let most = fleet.fuel_capacity(ctx.game.designs());
    let text = fill(ctx.text(OF_MG), &[&fuel, &most]);
    ui.gauge(area, &[(fuel, CARGO[4])], most, &text);
}

pub fn cargo_gauge(ui: &mut Ui, ctx: &Ctx, area: Rect, fleet: &Fleet) {
    let most = fleet.cargo_capacity(ctx.game.designs());
    let cargo = fleet.cargo;
    let amounts = [
        cargo.minerals[0],
        cargo.minerals[1],
        cargo.minerals[2],
        cargo.colonists,
    ];
    let parts: Vec<(i32, Color)> = amounts.into_iter().zip(CARGO).collect();
    let text = fill(ctx.text(OF_KT), &[&cargo.mass(), &most]);
    ui.gauge(area, &parts, most, &text);
}

pub fn show(ui: &mut Ui, tile: Rect, ctx: &Ctx) {
    let body = tile::body(tile);
    let (left, right) = (body.left + 4, body.right - 4);
    let mut y = body.top + 2;
    let others = others(ctx.game, ctx.view);
    let chosen = others.get(ctx.state.other).copied();
    let field = Rect::at(left, y, right - left, DROP);
    let shown = chosen.map(|other| item(ctx, other));
    ui.drop(field, Drop::Others, shown.as_ref(), Style::Bold);
    y += DROP + 3;
    let commanding_fleet = matches!(ctx.view.command, Command::Fleet(_));
    let fleet = match chosen {
        Some(Other::Fleet(word)) => ctx.game.fleet(word),
        _ => None,
    };
    let own = fleet.filter(|fleet| fleet.owner == ctx.game.owner());
    let packet = match chosen {
        Some(Other::Packet(word)) => packet(ctx.game, word),
        _ => None,
    };
    if !ctx.small {
        let names = [ctx.text(CARGO_NAME), ctx.text(FUEL_NAME)];
        let wide = BOLD.width(names[0]).max(BOLD.width(names[1]));
        if let Some(fleet) = own {
            ui.label(left, y, names[1]);
            let bar = Rect::new(left + wide, y, right, y + LINE);
            let fuel = match ctx.state.dragged {
                Some((Gauge::Fuel, fuel)) => fuel,
                _ => fleet.cargo.fuel,
            };
            fuel_gauge(ui, ctx, bar, fleet, fuel);
            if commanding_fleet {
                ui.zone(bar, Zone::Gauge(Gauge::Fuel));
            }
            y += LINE + 4;
            ui.label(left, y, names[0]);
            let bar = Rect::new(left + wide, y, right, y + LINE);
            cargo_gauge(ui, ctx, bar, fleet);
            ui.zone(bar, Zone::Hold { other: true });
            y += LINE + 4;
        } else if let Some(packet) = packet {
            ui.label(left, y, names[0]);
            let bar = Rect::new(left + BOLD.width(names[0]), y, right, y + LINE);
            let minerals = packet.minerals.map(i32::from);
            let parts: Vec<(i32, Color)> = minerals.into_iter().zip(CARGO).collect();
            let most = packet_capacity(packet);
            let text = fill(ctx.text(OF_KT), &[&minerals.iter().sum::<i32>(), &most]);
            ui.gauge(bar, &parts, most, &text);
            ui.zone(bar, Zone::Hold { other: true });
            y += 2 * (LINE + 4);
        } else {
            y += 2 * (LINE + 4);
        }
    }
    let width = (right - left - 16) / 3;
    let buttons = [
        (Button::Goto, 1, own.is_some()),
        (Button::Merge, 2, own.is_some() && commanding_fleet),
        (Button::Cargo, 0, chosen.is_some()),
    ];
    for (place, (button, text, enabled)) in (0..).zip(buttons) {
        if button == Button::Merge && !commanding_fleet {
            continue;
        }
        let area = Rect::at(left + place * (width + 8), y, width, BUTTON);
        ui.button(area, ctx.text(BUTTON_TEXTS + text), button, enabled);
    }
}
