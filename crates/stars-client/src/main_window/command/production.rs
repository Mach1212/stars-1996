//! Production: what the planet builds, when it will be done and where its ships are sent.

use stars_core::parts::Builder;
use stars_core::production::{eta, item, item_name, EtaMark, QueueItem};
use stars_core::Planet;

use super::controls::{list_rows, Item, ListLook, Style, BOLD, BUTTON, ITEM, LINE};
use super::picture::BUTTON_TEXTS;
use super::status::NONE;
use super::tile;
use super::ui::{Button, Ctx, Focus, List, Ui};
use crate::game::Game;
use crate::gfx::{Color, Rect};
use crate::view::Aim;
use crate::win::look::TEXT;

pub const TITLE: u16 = 0x31d;
const EMPTY: u16 = 0x32b;
const COMPLETION: u16 = 0x212;
const ROUTE_TO: u16 = 0x4da;
const ROUTE: u16 = 0x37a;
const AS_NEEDED: u16 = 0x323;
const UP_TO: u16 = 0x509;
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

fn name(game: &Game, entry: &QueueItem) -> String {
    if entry.ship {
        let design = game.designs().get(usize::from(entry.item));
        return design.map_or_else(String::new, |design| design.name.clone());
    }
    item_name(entry.item).to_string()
}

/// The lines of the queue as the list shows them.
#[must_use]
pub fn lines(ctx: &Ctx, planet: &Planet) -> Vec<Item> {
    if planet.queue.is_empty() {
        let text = ctx.text(EMPTY);
        return vec![Item::new(text.get(LEAD..).unwrap_or(text))];
    }
    let player = ctx.game.player();
    let who = Builder::player(player).in_tutorial(ctx.game.state.tutorial);
    let line = |(index, entry): (usize, &QueueItem)| {
        let when = eta(planet, &who, player.research_pct, ctx.game.designs(), index);
        let color = match when.mark(entry.item, entry.ship) {
            EtaMark::Idle => Color(127, 127, 127),
            EtaMark::AllNextYear => Color::DARK_GREEN,
            EtaMark::FirstNextYear => Color::DARK_BLUE,
            EtaMark::Ordinary => TEXT,
            EtaMark::Never => Color::RED,
        };
        let auto = !entry.ship && item::is_auto(entry.item);
        let terraform = !entry.ship
            && [
                item::TERRAFORM,
                item::AUTO_MIN_TERRAFORM,
                item::AUTO_MAX_TERRAFORM,
            ]
            .contains(&entry.item);
        let count = format!("{}{}", entry.count, if terraform { "%" } else { "" });
        let figure = if !auto {
            count
        } else if entry.item == item::AUTO_ALCHEMY {
            ctx.text(AS_NEEDED).to_string()
        } else {
            format!("{}{count}", ctx.text(UP_TO))
        };
        Item {
            figure,
            italic: auto,
            ..Item::colored(name(ctx.game, entry), color)
        }
    };
    planet.queue.iter().enumerate().map(line).collect()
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
        always_bar: false,
    };
    ui.list(list, List::Queue, &lines(ctx, planet), scroll, look);
    let mut y = list.bottom + 2;
    let player = ctx.game.player();
    // With no line chosen the first one is told of.
    let chosen = selected.unwrap_or(0);
    if let Some(entry) = planet.queue.get(chosen).or(planet.queue.first()) {
        let index = chosen.min(planet.queue.len() - 1);
        let who = Builder::player(player).in_tutorial(ctx.game.state.tutorial);
        let when = eta(planet, &who, player.research_pct, ctx.game.designs(), index);
        let name = ctx.text(COMPLETION);
        ui.label(left, y, name);
        let room = right - left - BOLD.width(name);
        ui.figure(right, y, &when.text(entry.item, entry.ship), room);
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
