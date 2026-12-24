//! The first tile: a picture of the planet or the fleet, and the buttons that go to the next one.

use stars_core::fleet::Fleet;
use stars_formats::resources::art::{planet, ship, ShipSize};

use super::controls::BUTTON;
use super::tile;
use super::ui::{Button, Ctx, Ui};
use crate::gfx::{Canvas, Color, Rect};
use crate::view::Command;
use crate::win::look::{HILITE, SHADOW, TEXT};

/// The first of the texts on the buttons of the tiles.
pub const BUTTON_TEXTS: u16 = 0x19b;
const PREV: u16 = BUTTON_TEXTS + 4;
const NEXT: u16 = BUTTON_TEXTS + 5;
const RENAME: u16 = BUTTON_TEXTS + 6;
/// How many pictures of planets there are.
const PLANETS: i16 = 28;

pub fn show(ui: &mut Ui, tile: Rect, ctx: &Ctx) {
    let body = tile::body(tile);
    let (left, right) = (body.left + 12, body.right - 12);
    let top = body.top + if ctx.small { 2 } else { 6 };
    ui.paint(|canvas| match ctx.view.command {
        Command::Planet(id) => draw_planet(canvas, ctx, left, top, id),
        Command::Fleet(word) => {
            if let Some(fleet) = ctx.game.fleet(word) {
                draw_fleet(canvas, ctx, left, top, fleet);
            }
        }
    });
    let width = right - left - 95;
    let (mut y, height, gap) = if ctx.small {
        (top - 2, BUTTON - 2, 2)
    } else {
        (top - 4, BUTTON, 3)
    };
    let fleet = matches!(ctx.view.command, Command::Fleet(_));
    let buttons = [
        (Button::Prev, PREV),
        (Button::Next, NEXT),
        (Button::Rename, RENAME),
    ];
    for (button, text) in buttons.into_iter().take(if fleet { 3 } else { 2 }) {
        let area = Rect::at(right - width, y, width, height);
        ui.button(area, ctx.text(text), button, true);
        y += height + gap;
    }
}

fn draw_planet(canvas: &mut Canvas, ctx: &Ctx, x: i32, y: i32, id: i16) {
    canvas.fill(Rect::at(x, y, 70, 2), SHADOW);
    canvas.fill(Rect::at(x, y + 2, 2, 68), SHADOW);
    canvas.fill(Rect::at(x + 2, y + 68, 68, 2), HILITE);
    canvas.fill(Rect::at(x + 68, y + 2, 2, 66), HILITE);
    canvas.fill(Rect::at(x + 1, y + 69, 1, 1), HILITE);
    canvas.fill(Rect::at(x + 69, y + 1, 1, 1), HILITE);
    canvas.frame(Rect::at(x + 2, y + 2, 66, 66), TEXT);
    let index = u16::try_from((id + 8).rem_euclid(PLANETS)).unwrap_or(0);
    if let Some(cell) = planet(index) {
        ctx.world
            .art
            .draw(canvas, cell, Rect::at(x + 3, y + 3, 64, 64));
    }
}

fn draw_fleet(canvas: &mut Canvas, ctx: &Ctx, x: i32, y: i32, fleet: &Fleet) {
    canvas.fill(Rect::at(x, y, 68, 2), SHADOW);
    canvas.fill(Rect::at(x, y, 2, 68), SHADOW);
    canvas.fill(Rect::at(x + 2, y + 66, 66, 1), HILITE);
    canvas.fill(Rect::at(x + 66, y + 2, 1, 64), HILITE);
    canvas.fill(Rect::at(x + 67, y + 1, 1, 65), HILITE);
    let (x, y) = (x + 2, y + 2);
    let (main, designs) = ctx.game.main_design(fleet);
    let design = main.and_then(|slot| ctx.game.designs().get(usize::from(slot)));
    let picture = design.map_or(0, |design| u16::from(design.picture));
    let to = Rect::at(x, y, 64, 64);
    ctx.world
        .art
        .draw(canvas, ship(picture, ShipSize::Large), to);
    // A white cross in a corner for each further design, up to three.
    let corners = [(x + 2, y + 2), (x + 54, y + 2), (x + 54, y + 54)];
    for (x, y) in corners.into_iter().take(designs.clamp(1, 4) - 1) {
        canvas.fill(Rect::at(x, y + 3, 8, 2), Color::WHITE);
        canvas.fill(Rect::at(x + 3, y, 2, 8), Color::WHITE);
    }
}
