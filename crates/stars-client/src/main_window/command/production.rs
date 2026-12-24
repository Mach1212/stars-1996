//! Production: what the planet builds, when it will be done and where its ships are sent.

use stars_core::Planet;

use super::controls::{list_rows, Item, ListLook, Style, BOLD, BUTTON, ITEM, LINE};
use super::picture::BUTTON_TEXTS;
use super::status::NONE;
use super::tile;
use super::ui::{Button, Ctx, Focus, List, Ui};
use crate::dialogs::production::{completion, queue_line};
use crate::gfx::Rect;
use crate::view::Aim;

pub const TITLE: u16 = 0x31d;
const EMPTY: u16 = 0x32b;
const COMPLETION: u16 = 0x212;
const ROUTE_TO: u16 = 0x4da;
const ROUTE: u16 = 0x37a;
const CHANGE: u16 = BUTTON_TEXTS + 11;
const CLEAR: u16 = BUTTON_TEXTS + 12;
/// The six blanks that stand for the color and the count of a line of the queue in the original.
const LEAD: usize = 6;

/// Where the list of the queue is in the tile.
#[must_use]
pub fn list_area(tile: Rect, small: bool) -> Rect {
    let body = tile::body(tile);
    let rows = if small { 3 } else { 5 };
    Rect::at(
        body.left + 4,
        body.top + 4,
        body.width() - 8,
        rows * ITEM + 2,
    )
}

/// How many lines of the queue show at once.
#[must_use]
pub fn rows(small: bool) -> i32 {
    list_rows(list_area(Rect::default(), small), Style::Plain)
}

/// The lines of the queue as the list shows them.
fn lines(ctx: &Ctx, planet: &Planet) -> Vec<Item> {
    if planet.queue.is_empty() {
        let text = ctx.text(EMPTY);
        return vec![Item::new(text.get(LEAD..).unwrap_or(text))];
    }
    let line = |index| {
        let line = queue_line(ctx.world, ctx.game, planet, index);
        let color = line.color();
        Item {
            figure: line.amount,
            italic: line.auto,
            ..Item::colored(line.name, color)
        }
    };
    (0..planet.queue.len()).map(line).collect()
}

pub fn show(ui: &mut Ui, tile: Rect, ctx: &Ctx, planet: &Planet) {
    let body = tile::body(tile);
    let (left, right) = (body.left + 4, body.right - 4);
    let list = list_area(tile, ctx.small);
    let (selected, scroll) = &ctx.state.queue;
    let look = ListLook {
        style: Style::Plain,
        selected: ctx.state.shown(List::Queue, *selected),
        focused: ui.focus == Some(Focus::List(List::Queue)),
        caret: 0,
        always_bar: false,
    };
    ui.list(list, List::Queue, &lines(ctx, planet), scroll, look);
    let mut y = list.bottom + 2;
    if let Some(last) = planet.queue.len().checked_sub(1) {
        // With no line chosen the first one is told of.
        let index = selected.unwrap_or(0).min(last);
        let name = ctx.text(COMPLETION);
        ui.label(left, y, name);
        let room = right - left - BOLD.width(name);
        let when = completion(ctx.world, ctx.game, planet, index);
        ui.figure(right, y, &when, room);
    }
    y += LINE;
    let name = ctx.text(ROUTE_TO);
    ui.label(left, y, name);
    let to = planet.route_dest.map(|id| ctx.game.planet_name(id));
    let to = to.unwrap_or_else(|| ctx.text(NONE));
    ui.figure(right, y, to, right - left - BOLD.width(name));
    y += LINE;
    let width = (right - left - 16) / 3;
    let place = |at: i32| Rect::at(left + at * (width + 8), y, width, BUTTON);
    ui.button(place(0), ctx.text(CHANGE), Button::Change, true);
    let any = !planet.queue.is_empty();
    ui.button(place(1), ctx.text(CLEAR), Button::Clear, any);
    let routing = ctx.view.aim == Some(Aim::Route);
    ui.aim_button(place(2), ctx.text(ROUTE), Aim::Route, routing, true);
}
