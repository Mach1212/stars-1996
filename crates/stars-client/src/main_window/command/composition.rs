//! Fleet Composition: the ships of the fleet, its battle plan, and how far and how hidden it flies.

use stars_core::fleet::Fleet;
use stars_core::movement::ideal_warp;
use stars_core::race::lrt;

use super::controls::{
    list_rows, Item, ListLook, Style, BOLD, BUTTON, DROP, ITEM, LINE, PLAIN, PLAIN_DROP,
};
use super::picture::BUTTON_TEXTS;
use super::status::NONE;
use super::text::fill;
use super::tile;
use super::ui::{Button, Ctx, Drop, Focus, List, Ui};
use crate::game::Game;
use crate::gfx::Rect;

pub const TITLE: u16 = 0x361;
const BATTLE_PLAN: u16 = 0x4ea;
pub const BATTLE_PLANS: u16 = 0x373;
const RANGE: u16 = 0x35e;
const CLOAKED: u16 = 0x35c;
const INFINITE: u16 = 0x35d;
const LIGHT_YEARS: u16 = 0x35f;
const WIDEST_RANGE: u16 = 0x362;
const SPLIT: u16 = BUTTON_TEXTS + 8;
/// How high the original makes the list of battle plans with its field.
pub const PLANS_FULL: i32 = 5 * DROP;
/// The most fleets a player can have.
const MOST_FLEETS: usize = 512;
/// A range that has no end: nothing is burnt at the best speed.
const NO_END: i32 = 1_000_000_000;

#[must_use]
pub fn list_area(tile: Rect, small: bool) -> Rect {
    let body = tile::body(tile);
    let rows = if small { 3 } else { 5 };
    Rect::at(
        body.left + 4,
        body.top + 3,
        body.width() - 8,
        rows * ITEM + 2,
    )
}

#[must_use]
pub fn rows(small: bool) -> i32 {
    list_rows(list_area(Rect::default(), small), Style::Plain)
}

/// The designs the fleet has ships of, in the order of the list.
#[must_use]
pub fn designs(fleet: &Fleet) -> Vec<u8> {
    let stacks = fleet.stacks.iter().filter(|stack| stack.count > 0);
    stacks.map(|stack| stack.design).collect()
}

fn lines(game: &Game, fleet: &Fleet) -> Vec<Item> {
    let me = usize::try_from(fleet.owner).unwrap_or(0);
    let line = |stack: &stars_core::ShipStack| Item {
        figure: stack.count.to_string(),
        // The damaged share of the ships times how badly, in 500ths, as a percentage.
        damage: (stack.damaged_pct * stack.damage_pct + 250) / 500,
        ..Item::new(game.design_name(me, stack.design).unwrap_or_default())
    };
    let stacks = fleet.stacks.iter().filter(|stack| stack.count > 0);
    stacks.map(line).collect()
}

/// The names in the list of battle plans: the way to the dialog first, then the player's plans.
#[must_use]
pub fn plans(ctx: &Ctx) -> Vec<Item> {
    let plans = ctx.game.player().battle_plans.iter();
    let first = Item::new(ctx.text(BATTLE_PLANS));
    std::iter::once(first)
        .chain(plans.map(|plan| Item::new(plan.name.clone())))
        .collect()
}

/// Whether the fleet may be split, split into single ships, and merged with others here.
#[must_use]
pub fn can(game: &Game, fleet: &Fleet) -> [bool; 3] {
    let fleets = game.own_fleets().count();
    let ships = usize::try_from(fleet.ships()).unwrap_or(0);
    let here = |other: &&Fleet| other.position == fleet.position;
    let together: i32 = game.own_fleets().filter(here).map(Fleet::ships).sum();
    let others = game.own_fleets().filter(here).count() > 1;
    [
        ships > 1 && fleets < MOST_FLEETS,
        ships > 1 && ships - 1 + fleets <= MOST_FLEETS,
        others && usize::try_from(together).unwrap_or(0) <= 32766 - (fleets - 1),
    ]
}

pub fn show(ui: &mut Ui, tile: Rect, ctx: &Ctx, fleet: &Fleet) {
    let body = tile::body(tile);
    let (left, right) = (body.left + 4, body.right - 4);
    let list = list_area(tile, ctx.small);
    let (selected, scroll) = &ctx.state.ships;
    let look = ListLook {
        style: Style::Plain,
        selected: *selected,
        focused: ui.focus == Some(Focus::List(List::Ships)),
        always_bar: false,
    };
    ui.list(list, List::Ships, &lines(ctx.game, fleet), scroll, look);
    let mut y = list.bottom + if ctx.small { 0 } else { 2 };
    let name = ctx.text(BATTLE_PLAN);
    ui.label(left, y + 4, name);
    let field = Rect::new(left + BOLD.width(name), y, right, y + PLAIN_DROP);
    let plans = plans(ctx);
    let plan = plans.get(usize::from(fleet.battle_plan) + 1);
    ui.drop(field, Drop::Plan, plan, Style::System);
    y += DROP + 3;
    let designs = ctx.game.designs();
    let race = &ctx.game.player().race;
    let room = PLAIN.width(ctx.text(WIDEST_RANGE)) + 6;
    ui.label(left, y, ctx.text(RANGE));
    let best = u8::try_from(ideal_warp(&fleet.stacks, designs, false)).unwrap_or(0);
    let range = match fleet.fuel_range(designs, best, race.has_lrt(lrt::IFE)) {
        NO_END.. => ctx.text(INFINITE).to_string(),
        range => fill(ctx.text(LIGHT_YEARS), &[&range]),
    };
    ui.figure(right, y, &range, room);
    if !ctx.small {
        y += LINE;
        ui.label(left, y, ctx.text(CLOAKED));
        let cloaked = match fleet.cloak_pct(designs, race) {
            0 => ctx.text(NONE).to_string(),
            percent => format!("{percent}%"),
        };
        ui.figure(right, y, &cloaked, room);
    }
    y += LINE + 2 - i32::from(ctx.small);
    let width = (right - left - 16) / 3;
    let buttons = [Button::Split, Button::SplitAll, Button::MergeAll];
    for ((place, button), enabled) in (0..).zip(buttons).zip(can(ctx.game, fleet)) {
        let area = Rect::at(left + place * (width + 8), y, width, BUTTON);
        let text = ctx.text(SPLIT + u16::try_from(place).unwrap_or(0));
        ui.button(area, text, button, enabled);
    }
}
