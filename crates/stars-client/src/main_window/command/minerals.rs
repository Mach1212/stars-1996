//! Minerals On Hand: what lies on the planet, and its mines and factories.

use stars_core::mining::mines_operating;
use stars_core::resources::{max_operable_factories, max_operable_mines};
use stars_core::Planet;

use super::controls::{CARGO, LINE};
use super::tile;
use super::ui::{Ctx, Info, Ui, Zone};
use crate::gfx::Rect;
use crate::names::MINERALS;
use crate::win::text::fill;

pub const TITLE: u16 = 0x310;
const MINES: u16 = 0x311;
const FACTORIES: u16 = 0x312;
pub const KT: u16 = 0x36b;
pub const OF: u16 = 0x2dd;
/// How many mines a race works that builds none.
const WORKED: u16 = 0x2df;
pub const NOT_APPLICABLE: u16 = 0x4db;

pub fn show(ui: &mut Ui, tile: Rect, ctx: &Ctx, planet: &Planet) {
    let body = tile::body(tile);
    let (left, right) = (body.left + 4, body.right - 4);
    let room = right - left;
    let mut y = body.top;
    for (kind, name) in MINERALS.into_iter().enumerate() {
        let row = Rect::new(left, y, right, y + LINE);
        ui.zone(row, Zone::Info(Info::Mineral(kind)));
        ui.colored_label(left, y, name, CARGO[kind]);
        let amount = fill(ctx.text(KT), &[&planet.surface_min[kind]]);
        ui.figure(right, y, &amount, room);
        y += LINE;
    }
    ui.rule(tile, y);
    y += 1;
    let race = &ctx.game.player().race;
    let of = |have: i16, most: i16| fill(ctx.text(OF), &[&have, &most]);
    let (mines, factories) = if race.is_ar() {
        let worked = fill(ctx.text(WORKED), &[&mines_operating(planet, race)]);
        (worked, ctx.text(NOT_APPLICABLE).to_string())
    } else {
        (
            of(planet.mines, max_operable_mines(planet, race, false)),
            of(
                planet.factories,
                max_operable_factories(planet, race, false),
            ),
        )
    };
    let rows = [
        (MINES, mines, Info::Mines),
        (FACTORIES, factories, Info::Factories),
    ];
    for (name, count, info) in rows {
        ui.zone(Rect::new(left, y, right, y + LINE), Zone::Info(info));
        ui.label(left, y, ctx.text(name));
        ui.figure(right, y, &count, room);
        y += LINE;
    }
}
