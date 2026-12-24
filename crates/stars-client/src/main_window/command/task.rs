//! Waypoint Task: what the fleet does at the chosen stop, with what the task needs to know.

use stars_core::components::slot;
use stars_core::fleet::{grobj, Fleet, Waypoint};
use stars_core::minefield::{mines_laid, MINE_KINDS};
use stars_core::mining::{minerals_mined, remote_mines};
use stars_formats::{task, TransportTask, XferAction, CARGO_ORDER};

use super::controls::{diamond, Item, Style, BOLD, CARGO, DROP, LINE, PLAIN, PLAIN_DROP};
use super::tile;
use super::ui::{Ctx, Drop, Focus, Gauge, Info, Ui, Zone};
use super::waypoints::warp_gauge;
use crate::gfx::{Color, Font, Rect};
use crate::names::MINERALS;
use crate::win::look::{FACE, TEXT};
use crate::win::text::fill;
use crate::win::text::lines;

pub const TITLE: u16 = 0x369;
const TASKS: u16 = 0x63;
const ACTIONS: u16 = 0x6d;
const LOAD_OPTIMAL: u16 = 0x77;
const WITHIN: u16 = 0x4a4;
const ANY_ENEMY: u16 = 0x4a5;
const FOR_YEARS: u16 = 0x374;
const INDEFINITELY: u16 = 0x375;
const INTERCEPT: u16 = 0x4eb;
const WARP_FACTOR: u16 = 0x36d;
pub const AUTOMATIC: u16 = 0x4f9;
const WIDEST_AMOUNT: u16 = 0x368;
const MINING_RATE: u16 = 0x367;
const NO_MODULE: u16 = 0x023;
const SETTLES: u16 = 0x024;
const SCRAPPED: u16 = 0x025;
const LOAD_COLONISTS: u16 = 0x0da;
const NO_ROBOTS: u16 = 0x0de;
const UNINHABITED_ONLY: u16 = 0x0e1;
const NO_PODS: u16 = 0x0e2;
const LAYS: u16 = 0x0e5;
const NO_DATA: u16 = 0x0ef;
const NOT_A_FLEET: u16 = 0x4c2;
const COLONISTS: u16 = 0x1ad;
/// How high the original makes each of the three lists with its field.
pub const FULL: [i32; 3] = [10 * LINE + DROP, 6 * DROP, 9 * DROP];
/// The units of ironium, boranium, germanium, colonists and fuel, and of a share of the hold.
const UNITS: [&str; 6] = ["kT", "kT", "kT", "00", "mg", "% "];
/// The colonization modules among the mechanical parts.
const COLONIZERS: [u8; 2] = [0, 1];
const DARK_RED: Color = Color::DARK_RED;
/// How many years a mine layer keeps at it without an end.
pub const FOR_EVER: u16 = 5;
/// The ranges a patrol can be given: eleven steps of fifty light years, and any.
const RANGES: i32 = 11;

/// The words a task keeps beside it, by their number.
#[must_use]
pub fn word(waypoint: &Waypoint, number: usize) -> u16 {
    let byte = |at: usize| waypoint.task_data.get(at).copied().unwrap_or(0);
    u16::from_le_bytes([byte(2 * number), byte(2 * number + 1)])
}

#[must_use]
pub fn transport(waypoint: &Waypoint) -> TransportTask {
    TransportTask::decode(&waypoint.task_data)
}

/// The names of the tasks, in the order of their numbers.
#[must_use]
pub fn tasks(ctx: &Ctx) -> Vec<Item> {
    let names = (TASKS..TASKS + 10).map(|id| Item::new(ctx.text(id)));
    names.collect()
}

/// An item whose first letter says its color, as the original keeps it: a blank for black, a
/// star for green, anything else for red.
fn marked(text: &str) -> Item {
    let mut letters = text.chars();
    let color = match letters.next() {
        Some(' ') | None => TEXT,
        Some('*') => Color::DARK_GREEN,
        Some(_) => Color::RED,
    };
    Item::colored(letters.as_str(), color)
}

/// The cargoes a transport can be told about, fuel first: only fuel for a fleet without a hold.
#[must_use]
pub fn cargoes(ctx: &Ctx, fleet: &Fleet, waypoint: &Waypoint) -> Vec<Item> {
    let orders = transport(waypoint);
    let hold = fleet.cargo_capacity(ctx.game.designs());
    let names = [
        MINERALS[0],
        MINERALS[1],
        MINERALS[2],
        ctx.text(COLONISTS),
        "Fuel",
    ];
    let item = |kind: &usize| {
        let busy = orders.items[*kind].action != XferAction::None;
        let color = if busy { Color::DARK_GREEN } else { TEXT };
        Item::colored(names[*kind], color)
    };
    let count = if hold == 0 { 1 } else { CARGO_ORDER.len() };
    CARGO_ORDER.iter().take(count).map(item).collect()
}

/// What the second list offers for a task, and which of it is chosen.
#[must_use]
pub fn second(ctx: &Ctx, fleet: &Fleet, waypoint: &Waypoint) -> (Vec<Item>, usize) {
    match waypoint.task {
        task::TRANSPORT => (cargoes(ctx, fleet, waypoint), ctx.state.cargo),
        task::LAY_MINES => {
            let years = (1..=5).map(|years| {
                let plural = if years == 1 { ' ' } else { 's' };
                marked(&fill(ctx.text(FOR_YEARS), &[&years, &plural]))
            });
            let all = years.chain([marked(ctx.text(INDEFINITELY))]).collect();
            (all, usize::from(word(waypoint, 0)))
        }
        task::PATROL => {
            let ranges = (1..=RANGES).map(|step| marked(&fill(ctx.text(WITHIN), &[&(50 * step)])));
            let all = ranges.chain([marked(ctx.text(ANY_ENEMY))]).collect();
            (all, usize::from(word(waypoint, 1)))
        }
        task::TRANSFER => {
            let players = 0..ctx.game.state.players.len();
            let others = players.filter(|player| *player != ctx.game.me);
            let names =
                others.map(|player| Item::new(format!("The {}", ctx.game.race_name(player, true))));
            (names.collect(), usize::from(word(waypoint, 0)))
        }
        _ => (Vec::new(), 0),
    }
}

/// The actions a cargo can be given, in the order of their numbers.
#[must_use]
pub fn actions(ctx: &Ctx, fuel: bool) -> Vec<Item> {
    let dunnage = usize::from(XferAction::LoadDunnage.to_raw());
    let name = |(at, id): (usize, u16)| {
        let id = if fuel && at == dunnage {
            LOAD_OPTIMAL
        } else {
            id
        };
        Item::new(ctx.text(id))
    };
    (ACTIONS..ACTIONS + 10).enumerate().map(name).collect()
}

/// The cargo the tile shows the orders of.
#[must_use]
pub fn cargo_kind(ctx: &Ctx) -> usize {
    CARGO_ORDER[ctx.state.cargo.min(CARGO_ORDER.len() - 1)]
}

/// Whether any ship of the fleet can settle a planet.
#[must_use]
pub fn can_colonize(ctx: &Ctx, fleet: &Fleet) -> bool {
    let designs = ctx.game.designs();
    let settles = |stack: &stars_core::ShipStack| {
        let design = designs.get(usize::from(stack.design));
        design.is_some_and(|design| {
            let mut slots = design.slots.iter();
            slots.any(|s| s.category == slot::SPECIAL_M && COLONIZERS.contains(&s.item))
        })
    };
    fleet.stacks.iter().filter(|s| s.count > 0).any(settles)
}

/// What the tile says below a task: the text, and whether it warns.
fn note(ctx: &Ctx, fleet: &Fleet, waypoint: &Waypoint) -> Option<(String, bool)> {
    let text = |id: u16| ctx.text(id).to_string();
    Some(match waypoint.task {
        task::SCRAP => (text(SCRAPPED), true),
        task::MERGE if waypoint.target_class != grobj::FLEET => (text(NOT_A_FLEET), true),
        task::COLONIZE if !can_colonize(ctx, fleet) => (text(NO_MODULE), true),
        task::COLONIZE if fleet.cargo.colonists == 0 => (text(LOAD_COLONISTS), true),
        task::COLONIZE => (text(SETTLES), false),
        task::LAY_MINES => {
            let kinds = (0..MINE_KINDS).filter_map(|kind| u8::try_from(kind).ok());
            let laid = kinds.map(|kind| mines_laid(fleet, ctx.game.designs(), kind));
            match laid.sum() {
                0 => (text(NO_PODS), true),
                mines => (fill(ctx.text(LAYS), &[&mines]), true),
            }
        }
        _ => return None,
    })
}

fn write_note(ui: &mut Ui, area: Rect, text: &str, font: Font, color: Color) {
    ui.paint(|canvas| {
        canvas.clipped(area, |canvas| {
            for (row, line) in (0..).zip(lines(text, font, area.width())) {
                canvas.text(
                    area.left,
                    area.top + row * font.height(),
                    &line,
                    font,
                    color,
                );
            }
        });
    });
}

fn mining(ui: &mut Ui, ctx: &Ctx, area: Rect, fleet: &Fleet, waypoint: &Waypoint) {
    let robots = remote_mines(ctx.game.designs(), &fleet.stacks);
    let race = &ctx.game.player().race;
    let planet = (waypoint.target_class == grobj::PLANET)
        .then_some(waypoint.target)
        .flatten()
        .and_then(|id| ctx.game.planet(i16::try_from(id).ok()?));
    let minable =
        planet.filter(|planet| planet.owner.is_none() || ctx.game.is_mine(planet) && race.is_ar());
    let (text, warns) = match (robots, minable) {
        (0, _) => (NO_ROBOTS, true),
        (_, None) => (UNINHABITED_ONLY, false),
        (_, Some(planet)) if planet.detail == stars_core::planet::Detail::Minimal => {
            write_note(ui, area, ctx.text(NO_DATA), PLAIN, DARK_RED);
            return;
        }
        (robots, Some(planet)) => {
            let mined = minerals_mined(planet, race, Some(robots), None);
            ui.paint(|canvas| {
                canvas.text(area.left, area.top, ctx.text(MINING_RATE), PLAIN, TEXT);
                let mut x = area.left;
                for (amount, color) in mined.into_iter().zip(CARGO) {
                    let y = area.top + LINE;
                    x += canvas.text(x, y, &amount.to_string(), PLAIN, color);
                    x += canvas.text(x, y, "kT  ", PLAIN, TEXT);
                }
            });
            return;
        }
    };
    let color = if warns { DARK_RED } else { TEXT };
    write_note(ui, area, ctx.text(text), Font::Small, color);
}

pub fn show(ui: &mut Ui, tile: Rect, ctx: &Ctx, fleet: &Fleet) {
    let Some(waypoint) = fleet.waypoints.get(ctx.view.waypoint) else {
        return;
    };
    let body = tile::body(tile);
    let (mut left, right) = (body.left + 4, body.right - 4);
    let width = right - left;
    let foot = tile.bottom - 4;
    let mut y = body.top + if ctx.small { 2 } else { 4 };
    let tasks = tasks(ctx);
    let field = Rect::at(left, y, width, PLAIN_DROP);
    ui.drop(
        field,
        Drop::Task,
        tasks.get(usize::from(waypoint.task)),
        Style::System,
    );
    y += DROP + 3;
    let mut below = Rect::new(left, y, right, foot + 2);
    let (items, chosen) = second(ctx, fleet, waypoint);
    let chosen = items.get(chosen);
    match waypoint.task {
        task::TRANSPORT => {
            let field = Rect::at(left, y, width - DROP + 2, DROP);
            ui.drop(field, Drop::Second, chosen, Style::Bold);
            let mark = Rect::new(right - (DROP | 1) + 8, y + 3, right, y + (DROP | 1) - 5);
            ui.paint(|canvas| diamond(canvas, mark));
            ui.zone(mark, Zone::Info(Info::ZipOrders));
        }
        task::LAY_MINES => {
            ui.drop(
                Rect::at(left, y, width, DROP),
                Drop::Second,
                chosen,
                Style::Bold,
            );
            below.top = y + DROP + 3;
        }
        task::PATROL | task::TRANSFER => {
            let patrol = waypoint.task == task::PATROL;
            let name = if patrol { ctx.text(INTERCEPT) } else { "To: " };
            let wide = if patrol {
                BOLD.width(ctx.text(WARP_FACTOR))
            } else {
                BOLD.width(name)
            };
            ui.label(left, y + 4, name);
            left += wide + 4;
            ui.drop(
                Rect::new(left, y, right, y + DROP),
                Drop::Second,
                chosen,
                Style::Bold,
            );
            if patrol {
                let y = y + DROP + 4;
                ui.label(body.left + 4, y, ctx.text(WARP_FACTOR));
                let bar = Rect::new(left, y, right - 1, y + LINE);
                let warp = match ctx.state.dragged {
                    Some((Gauge::PatrolWarp, warp)) => warp,
                    _ => i32::from(word(waypoint, 0)),
                };
                warp_gauge(ui, ctx, bar, fleet, warp, 10);
                ui.zone(bar, Zone::Gauge(Gauge::PatrolWarp));
            }
        }
        _ => {}
    }
    y += DROP + 3;
    if waypoint.task == task::TRANSPORT {
        let kind = cargo_kind(ctx);
        let order = transport(waypoint).items[kind];
        let amount = BOLD.width(ctx.text(WIDEST_AMOUNT));
        let unit = UNITS.iter().map(|unit| BOLD.width(unit)).max().unwrap_or(0);
        let left = body.left + 4;
        let field = Rect::at(left, y, width - amount - 8, PLAIN_DROP);
        let actions = actions(ctx, kind == 4);
        let action = actions.get(usize::from(order.action.to_raw()));
        ui.drop(field, Drop::Action, action, Style::System);
        let counted = order.action.needs_quantity();
        let edit = Rect::at(right - amount - 4, y, amount - unit, DROP);
        // The caret of the field shows for half of every second.
        #[allow(clippy::cast_possible_truncation)]
        let caret = (ctx.world.now / 500.0) as i64 % 2 == 0;
        let focused = ui.focus == Some(Focus::Quantity);
        let quantity = &ctx.state.quantity;
        ui.paint(|canvas| quantity.draw(canvas, edit, counted, (focused, caret)));
        if counted {
            ui.zone(edit, Zone::Quantity);
            let percent = matches!(
                order.action,
                XferAction::FillPercent | XferAction::WaitPercent
            );
            let unit_name = UNITS[if percent { 5 } else { kind }];
            ui.paint(|canvas| {
                canvas.fill(
                    Rect::new(right - unit - 1, y + 2, right - 1, y + 2 + LINE),
                    FACE,
                );
                canvas.text(right - unit - 1, y + 2, unit_name, BOLD, TEXT);
            });
        }
    }
    if waypoint.task == task::REMOTE_MINING {
        mining(ui, ctx, below, fleet, waypoint);
    } else if let Some((text, warns)) = note(ctx, fleet, waypoint) {
        let color = if warns { DARK_RED } else { TEXT };
        write_note(ui, below, &text, Font::Small, color);
    }
}
