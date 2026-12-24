//! What the presses, drags and keys in the tiles do.

use stars_core::components::{best_planetary_scanner, slot, PLANETARY};
use stars_core::fleet::{grobj, Fleet, Waypoint};
use stars_core::production::mass_driver;
use stars_core::Planet;
use stars_formats::{task as tasks, TransportTask, XferAction};

use super::controls::{
    drop_rows, key_choice, list_bar, list_item_at, list_item_level, moved_by, window_takes, Chose,
    Item, ListLook, Style,
};
use super::orbit::Other;
use super::ui::{Button, Ctx, Drop, Focus, Gauge, Info, List, Zone};
use super::{
    composition, menus, open_battle_plans, open_cargo, open_design_note, open_merge,
    open_production, open_ship_transfer, open_split, orbit, orders, starbase, task, waypoints,
    Asked, CommandPane, Held,
};
use crate::dialogs::rename::RenameDialog;
use crate::dialogs::split::split_all;
use crate::dialogs::zip_orders::{self, ZipOrdersDialog};
use crate::game::Game;
use crate::gfx::{Point, Rect};
use crate::input::{Button as MouseButton, Event, Input, Key, Mods};
use crate::reports;
use crate::tutorial::Deed;
use crate::view::{Command, Layout, Object, View, Wanted};
use crate::win::message::{Buttons, Icon, MessageBox};
use crate::win::popup::PopupMenu;
use crate::win::scroll::Scroll;
use crate::win::{Answer, Reply};
use crate::world::{Wish, World};

const CLEAR_SURE: u16 = 0x1e1;
const AMOUNT_LIMITS: u16 = 0x01f;
/// The most of a cargo, and the most of a hold in percent, that a transport can be told.
const MOST_AMOUNT: i32 = 4000;
const MOST_PERCENT: i32 = 100;
/// The first mass driver among the parts of starbases is two below the warp it throws at.
const DRIVER_BELOW_WARP: usize = 2;

/// Scrolls a list as little as brings one of its rows into sight.
fn show_row(scroll: &mut Scroll, row: usize) {
    let row = i32::try_from(row).unwrap_or(0);
    scroll.go(scroll.at.clamp(row - scroll.shown + 1, row));
}

/// The steps of a bar, how far it can be set, and what it is at.
pub struct Range {
    pub steps: i32,
    pub least: i32,
    pub most: i32,
    pub now: i32,
}

/// The part a row of a planet's tiles is about, by its category and number.
pub fn part(ctx: &Ctx, info: Info, planet: &Planet) -> Option<(u16, usize)> {
    let player = ctx.game.player();
    let levels = player.research.levels;
    let number = |part: &stars_core::components::Planetary| {
        PLANETARY.iter().position(|other| other.id == part.id)
    };
    match info {
        Info::Scanner if player.race.is_ar() => None,
        Info::Scanner => {
            let best = best_planetary_scanner(&player.race, &levels)?;
            Some((slot::PLANETARY, number(best)?))
        }
        Info::Defense => Some(crate::part::best_defense(player)),
        Info::Driver => {
            let warp = mass_driver(planet, ctx.game.designs()).warp;
            let item = usize::try_from(warp).ok()? + DRIVER_BELOW_WARP;
            Some((slot::SPECIAL_SB, item))
        }
        _ => None,
    }
}

fn set_word(waypoint: &mut Waypoint, number: usize, value: u16) {
    if waypoint.task_data.len() < 10 {
        waypoint.task_data.resize(10, 0);
    }
    waypoint.task_data[2 * number..2 * number + 2].copy_from_slice(&value.to_le_bytes());
    let transport = waypoint.task == tasks::TRANSPORT;
    waypoint.transport = transport.then(|| TransportTask::decode(&waypoint.task_data));
}

fn set_transport(waypoint: &mut Waypoint, orders: &TransportTask) {
    waypoint.task_data = orders.encode();
    waypoint.transport = Some(*orders);
}

/// Gives a waypoint another task. What the task before kept beside it is gone, a mine layer is
/// set to go on without an end, and a fleet that is to merge is pointed at a fleet there is.
fn set_task(game: &Game, fleet: &Fleet, waypoint: &mut Waypoint, new: u8) {
    waypoint.task = new;
    waypoint.task_data = vec![0; 10];
    waypoint.transport = None;
    match new {
        tasks::NONE => waypoint.task_data.clear(),
        tasks::LAY_MINES => set_word(waypoint, 0, task::FOR_EVER),
        tasks::TRANSPORT => waypoint.transport = Some(TransportTask::decode(&[])),
        tasks::MERGE if waypoint.target_class != grobj::FLEET => {
            if let Some(other) = merge_target(game, fleet, waypoint) {
                waypoint.target_class = grobj::FLEET;
                waypoint.target = Some(other);
            }
        }
        _ => {}
    }
}

/// The fleet a fleet is to merge with at a waypoint: one of the player's there with ships of the
/// design this fleet has most of, and of those rather one that stays there.
fn merge_target(game: &Game, fleet: &Fleet, waypoint: &Waypoint) -> Option<u16> {
    let count = |fleet: &Fleet, design: u8| {
        let stack = fleet.stacks.iter().find(|stack| stack.design == design);
        stack.map_or(0, |stack| stack.count)
    };
    let main = (1..16).fold(0, |main, design| {
        if count(fleet, design) > count(fleet, main) {
            design
        } else {
            main
        }
    });
    let there = game.own_fleets().filter(|other| {
        other.position == waypoint.position && other.word() != fleet.word() && !other.is_empty()
    });
    let mut best: Option<&Fleet> = None;
    for other in there {
        let stays = other.waypoints.len() == 1;
        if count(other, main) > 0 {
            best = Some(other);
            if stays {
                break;
            }
        } else if best.is_none_or(|best| best.waypoints.len() > 1 && stays) {
            best = Some(other);
        }
    }
    best.map(Fleet::word)
}

/// What a step from a row of a report leads to, in the order the report is sorted by.
fn neighbor(world: &World, report: reports::Kind, of: u32, step: i32) -> Option<u32> {
    let all = reports::in_order(world, report);
    let at = all.iter().position(|other| *other == of)?;
    let count = i32::try_from(all.len()).ok()?;
    let next = (i32::try_from(at).ok()? + step).rem_euclid(count);
    all.get(usize::try_from(next).ok()?).copied()
}

/// The planet Next leads to, or Prev with a step back; only starbases with a dock if asked for.
#[must_use]
pub fn next_planet(world: &World, of: i16, step: i32, starbases: bool) -> Option<i16> {
    if starbases {
        return starbase_neighbor(&world.session.as_ref()?.game, of, step > 0);
    }
    let row = u32::try_from(of).ok()?;
    let next = neighbor(world, reports::Kind::Planets, row, step)?;
    i16::try_from(next).ok()
}

fn next_fleet(world: &World, of: u16, step: i32) -> Option<u16> {
    let next = neighbor(world, reports::Kind::Fleets, u32::from(of), step)?;
    u16::try_from(next).ok()
}

/// The next of the player's planets with a starbase that has a dock, in the order of their numbers.
fn starbase_neighbor(game: &Game, of: i16, forward: bool) -> Option<i16> {
    let docks = game.own_planets().filter(|planet| {
        let hull = starbase::design(game, planet).and_then(stars_core::ShipDesign::hull);
        hull.is_some_and(|hull| hull.cargo_max != 0)
    });
    let docks: Vec<i16> = docks.map(|planet| planet.id).collect();
    if forward {
        let after = docks.iter().find(|id| **id > of);
        after.or(docks.first()).copied()
    } else {
        let before = docks.iter().rev().find(|id| **id < of);
        before.or(docks.last()).copied()
    }
}

fn object(command: Command) -> Object {
    match command {
        Command::Planet(id) => Object::Planet(id),
        Command::Fleet(word) => Object::Fleet(word),
    }
}

/// What the place of a fleet offers it to trade with: the planet, or else space.
fn place(game: &Game, word: u16) -> Option<Object> {
    let fleet = game.fleet(word)?;
    let planet = fleet.orbiting.and_then(|id| i16::try_from(id).ok());
    Some(planet.map_or(Object::Space(fleet.position), Object::Planet))
}

/// The same for the tile of the fleet, which offers nothing where a packet is in space.
fn ground(game: &Game, word: u16) -> Option<Object> {
    let at = game.fleet(word)?.position;
    let mut packets = game.state.packets.iter();
    match place(game, word)? {
        Object::Space(_) if packets.any(|packet| packet.position == at) => None,
        end => Some(end),
    }
}

fn other_object(other: Other) -> Object {
    match other {
        Other::Fleet(word) => Object::Fleet(word),
        Other::Packet(word) => Object::Thing(word),
    }
}

impl CommandPane {
    fn chosen_other(&self, game: &Game, view: &View) -> Option<Other> {
        orbit::others(game, view).get(self.state.other).copied()
    }

    /// Takes command of a planet or a fleet. What was commanded before is then the one chosen
    /// among those there, when the player went from one to the other at the same place.
    fn command(&mut self, world: &mut World, command: Command, keep: bool) {
        let Some(session) = &mut world.session else {
            return;
        };
        let before = session.view.command;
        match command {
            Command::Planet(id) => session.show_planet(id),
            Command::Fleet(word) => session.show_fleet(word),
        }
        self.sync(world);
        let Some(session) = &world.session else {
            return;
        };
        if let (true, Command::Fleet(word)) = (keep, before) {
            let others = orbit::others(&session.game, &session.view);
            let came_from = others.iter().position(|other| *other == Other::Fleet(word));
            self.state.other = came_from.unwrap_or(0);
        }
    }

    fn step(&mut self, world: &mut World, step: i32, starbases: bool) {
        let Some(session) = &world.session else {
            return;
        };
        let next = match session.view.command {
            Command::Planet(id) => next_planet(world, id, step, starbases).map(Command::Planet),
            Command::Fleet(word) => next_fleet(world, word, step).map(Command::Fleet),
        };
        if let Some(next) = next {
            self.command(world, next, false);
        }
    }

    /// Goes to the first of the player's planets, or from there to the first of their fleets.
    fn first(&mut self, world: &mut World) {
        let Some(session) = &world.session else {
            return;
        };
        let (game, now) = (&session.game, session.view.command);
        let planet = game
            .own_planets()
            .next()
            .map(|planet| Command::Planet(planet.id));
        let fleet = game
            .own_fleets()
            .next()
            .map(|fleet| Command::Fleet(fleet.word()));
        let mut both = [planet, fleet].into_iter().flatten();
        if let Some(first) = both.find(|first| *first != now) {
            self.command(world, first, false);
        }
    }

    pub(super) fn gauge_range(&self, gauge: Gauge, world: &World) -> Option<Range> {
        let ctx = self.ctx(world)?;
        let waypoint = || ctx.fleet()?.waypoints.get(ctx.view.waypoint);
        Some(match gauge {
            Gauge::Warp => Range {
                steps: waypoints::WARP_STEPS,
                least: 0,
                most: waypoints::WARP_STEPS,
                now: i32::from(waypoint()?.warp),
            },
            Gauge::PatrolWarp => Range {
                steps: 10,
                least: 0,
                most: 10,
                now: i32::from(task::word(waypoint()?, 0)),
            },
            Gauge::DriverWarp => {
                let planet = ctx.planet()?;
                let driver = mass_driver(planet, ctx.game.designs()).warp;
                Range {
                    steps: driver - 1,
                    least: 1,
                    most: driver - 1,
                    now: i32::from(planet.fling_warp),
                }
            }
            Gauge::Fuel => {
                let mine = ctx.fleet()?;
                let Some(Other::Fleet(word)) = self.chosen_other(ctx.game, ctx.view) else {
                    return None;
                };
                let other = ctx.game.fleet(word)?;
                let designs = ctx.game.designs();
                let room = mine.fuel_capacity(designs) - mine.cargo.fuel;
                let tank = other.fuel_capacity(designs);
                Range {
                    steps: tank,
                    least: (other.cargo.fuel - room).max(0),
                    most: tank.min(other.cargo.fuel + mine.cargo.fuel),
                    now: other.cargo.fuel,
                }
            }
        })
    }

    /// Sets a bar to where the pointer is, a step being as wide as the bar has room for.
    pub(super) fn drag_gauge(&mut self, gauge: Gauge, area: Rect, x: i32, world: &World) {
        let Some(range) = self.gauge_range(gauge, world) else {
            return;
        };
        let width = i64::from(area.width() - 2);
        if width <= 0 || range.steps <= 0 {
            return;
        }
        let steps = i64::from(range.steps);
        let half = (width / (steps + 1)) >> 1;
        let value = (i64::from(x - area.left) + half) * steps / width;
        let value = i32::try_from(value).unwrap_or(range.most).min(range.most);
        let value = value.max(range.least);
        let shown = if gauge == Gauge::DriverWarp {
            value + 4
        } else {
            value
        };
        self.state.dragged = Some((gauge, shown));
    }

    pub(super) fn set_gauge(&mut self, gauge: Gauge, world: &mut World) {
        let Some((_, value)) = self.state.dragged.take() else {
            return;
        };
        let Some(session) = &mut world.session else {
            return;
        };
        let other = self.chosen_other(&session.game, &session.view);
        let (game, view) = (&mut session.game, &session.view);
        let small = u8::try_from(value).unwrap_or(0);
        match (gauge, view.command) {
            (Gauge::Warp, Command::Fleet(word)) => {
                orders::change_waypoint(game, word, view.waypoint, |waypoint| {
                    waypoint.warp = small;
                });
            }
            (Gauge::PatrolWarp, Command::Fleet(word)) => {
                orders::change_waypoint(game, word, view.waypoint, |waypoint| {
                    set_word(waypoint, 0, u16::from(small));
                });
            }
            (Gauge::DriverWarp, Command::Planet(id)) => {
                orders::route(game, id, |planet| {
                    planet.fling_warp = small.saturating_sub(4)
                });
            }
            (Gauge::Fuel, Command::Fleet(word)) => {
                if let Some(Other::Fleet(other)) = other {
                    orders::move_fuel(game, other, word, value - self.state.dragged_from);
                }
            }
            _ => {}
        }
    }

    fn list_parts(&mut self, list: List) -> (&mut Scroll, ListLook) {
        let look = |style, always_bar| ListLook {
            style,
            selected: None,
            focused: false,
            caret: 0,
            always_bar,
        };
        match list {
            List::Waypoints => (&mut self.state.waypoints, look(Style::System, true)),
            List::Ships => (&mut self.state.ships.1, look(Style::Plain, false)),
            List::Queue => (&mut self.state.queue.1, look(Style::Plain, false)),
        }
    }

    pub(super) fn scroll(&mut self, list: List, area: Rect, input: &Input) {
        let (scroll, look) = self.list_parts(list);
        if let Some(bar) = list_bar(area, scroll, look.always_bar) {
            scroll.handle(input, bar);
        }
    }

    pub(super) fn press_list(&mut self, list: List, area: Rect, input: &Input) {
        let (scroll, look) = self.list_parts(list);
        let bar = list_bar(area, scroll, look.always_bar);
        if let Some(bar) = bar.filter(|bar| bar.contains(input.at)) {
            if scroll.furthest() > 0 {
                scroll.handle(input, bar);
                self.held = Some(Held::Scroll(list, area));
            }
            return;
        }
        self.focus = Some(Focus::List(list));
        // Only a press on an item is held on to. On the empty part the list just takes the
        // keyboard.
        if self.pick_item(list, area, input) {
            self.held = Some(Held::Items(list, area));
        }
    }

    /// Opens the note about the design chosen in the list of ships. The original does so when a
    /// press in the list ends and when a key chooses in it, and leaves the note until a mouse
    /// button is let go the next time. The list gives up the keyboard for it.
    pub(super) fn open_ship_note(&mut self, world: &World) -> Answer {
        let chosen = self.ctx(world).and_then(|ctx| {
            let designs = composition::designs(ctx.fleet()?);
            designs.get(self.state.ships.0?).copied()
        });
        let mut zones = self.zones(world).into_iter();
        let list = zones.find(|(_, zone)| *zone == Zone::List(List::Ships));
        let (Some(design), Some((area, _))) = (chosen, list) else {
            return Answer::Nothing;
        };
        // It hangs from a spot a little into the list, wherever the mouse is.
        let corner = Point::new(
            self.corner.x + area.left + 11,
            self.corner.y + area.top + 11,
        );
        let answer = open_design_note(world, usize::from(design), corner);
        if matches!(answer, Answer::Open(_)) {
            self.asked = Some(Asked::Note);
            self.focus = None;
        }
        answer
    }

    /// Marks the item of a list the pointer is on, and says whether there is one. While the
    /// button is held the list follows the height of the pointer wherever that goes, as the
    /// original's lists do.
    pub(super) fn pick_item(&mut self, list: List, area: Rect, input: &Input) -> bool {
        let held = matches!(self.held, Some(Held::Items(..)));
        let (scroll, look) = self.list_parts(list);
        let count = scroll.total.max(0).unsigned_abs() as usize;
        let item = if held {
            scroll.roll(input, area);
            list_item_level(area, scroll, look, count, input.at)
        } else {
            list_item_at(area, scroll, look, count, input.at)
        };
        if let Some(item) = item {
            self.state.picked = Some((list, item));
        }
        item.is_some()
    }

    /// The list tells of the item it was left on, as the original's do when the button is let
    /// go: the tiles follow only then, and a design of the fleet shows its note.
    pub(super) fn choose_item(&mut self, list: List, world: &mut World) -> Answer {
        let (Some((_, item)), Some(session)) = (self.state.picked.take(), &mut world.session)
        else {
            return Answer::Nothing;
        };
        match list {
            List::Waypoints => session.view.waypoint = item,
            List::Queue => {
                self.state.queue.0 = Some(item);
                world.tutorial.did(Deed::QueueLinePicked);
            }
            List::Ships => {
                self.state.ships.0 = Some(item);
                return self.open_ship_note(world);
            }
        }
        Answer::Nothing
    }

    /// Opens the cargo dialog between what is commanded and the other one chosen here, or else
    /// what the place of the commanded fleet offers.
    pub(super) fn open_hold(&mut self, other: bool, world: &mut World) -> Answer {
        let Some(session) = &world.session else {
            return Answer::Nothing;
        };
        let (game, view) = (&session.game, &session.view);
        let end = match (other, view.command) {
            (true, _) => self.chosen_other(game, view).map(other_object),
            (false, Command::Fleet(word)) => {
                let end = ground(game, word);
                // Over a packet or salvage in deep space the original only beeps.
                if end.is_none() && game.fleet(word).is_some_and(|f| f.orbiting.is_none()) {
                    world.wishes.push(Wish::Beep);
                }
                end
            }
            (false, Command::Planet(_)) => None,
        };
        self.trade(end, world)
    }

    /// Opens the cargo dialog between what is commanded and something else.
    fn trade(&mut self, end: Option<Object>, world: &mut World) -> Answer {
        let commanded = world.session.as_ref().map(|s| object(s.view.command));
        let answer = match (commanded, end) {
            (Some(commanded), Some(end)) => open_cargo(world, commanded, end),
            _ => Answer::Nothing,
        };
        if matches!(answer, Answer::Open(_)) {
            self.asked = Some(Asked::Cargo);
        }
        answer
    }

    /// Opens the dialog a report asks for, as the buttons of the tiles do. A dialog of the tiles
    /// that is open already answers after it.
    pub fn open_wanted(&mut self, wanted: Wanted, world: &mut World) -> Answer {
        self.sync(world);
        let Some(session) = &world.session else {
            return Answer::Nothing;
        };
        let below = self.asked.take();
        let answer = match (wanted, session.view.command) {
            (Wanted::Production, Command::Planet(id)) => self.change_queue(world, id),
            (Wanted::Cargo, Command::Fleet(word)) => {
                let end = place(&session.game, word);
                self.trade(end, world)
            }
            _ => Answer::Nothing,
        };
        if self.asked.is_some() {
            self.below = below;
        } else {
            self.asked = below;
        }
        answer
    }

    pub(super) fn click(&mut self, zone: Zone, shift: bool, world: &mut World) -> Answer {
        let Some(session) = &mut world.session else {
            return Answer::Nothing;
        };
        match zone {
            Zone::Button(button) => return self.button(button, shift, world),
            Zone::Aim(aim) => {
                let view = &mut session.view;
                view.aim = (view.aim != Some(aim)).then_some(aim);
            }
            Zone::Check => {
                if let Command::Fleet(word) = session.view.command {
                    let repeats = session.game.fleet(word).is_some_and(|f| f.repeat_orders);
                    orders::repeat_orders(&mut session.game, word, !repeats);
                }
            }
            _ => {}
        }
        Answer::Nothing
    }

    fn button(&mut self, button: Button, shift: bool, world: &mut World) -> Answer {
        let Some(session) = &mut world.session else {
            return Answer::Nothing;
        };
        let command = session.view.command;
        let other = self.chosen_other(&session.game, &session.view);
        let fleet = match command {
            Command::Fleet(word) => session.game.fleet(word),
            Command::Planet(_) => None,
        };
        match (button, command) {
            (Button::Prev, _) => self.step(world, -1, shift),
            (Button::Next, _) => self.step(world, 1, shift),
            (Button::Rename, Command::Fleet(word)) => {
                let name = session.game.fleet_name(word, &world.art);
                return self.ask(Asked::Rename, RenameDialog::fleet(world, &name));
            }
            (Button::Goto, _) => {
                if let Some(Other::Fleet(word)) = other {
                    self.command(world, Command::Fleet(word), true);
                }
            }
            (Button::Merge, Command::Fleet(word)) => {
                if let Some(Other::Fleet(other)) = other {
                    self.asked = Some(Asked::Ships);
                    return open_ship_transfer(world, word, other);
                }
            }
            (Button::Cargo, _) => return self.open_hold(true, world),
            (Button::Change, Command::Planet(id)) => return self.change_queue(world, id),
            (Button::Clear, Command::Planet(_)) => {
                let sure = MessageBox::new(Icon::Question, world.text(CLEAR_SURE), Buttons::YesNo);
                return self.ask(Asked::ClearQueue, Some(sure));
            }
            (Button::Visit, _) => {
                let planet = fleet.and_then(|fleet| fleet.orbiting);
                if let Some(id) = planet.and_then(|id| i16::try_from(id).ok()) {
                    self.command(world, Command::Planet(id), true);
                }
            }
            (Button::Transfer, _) => return self.open_hold(false, world),
            (Button::Split, Command::Fleet(word)) => {
                self.asked = Some(Asked::Ships);
                return open_split(world, word);
            }
            (Button::SplitAll, Command::Fleet(word)) => {
                split_all(world, word);
                self.state.other = 0;
            }
            (Button::MergeAll, Command::Fleet(word)) => {
                self.asked = Some(Asked::Ships);
                return open_merge(world, word);
            }
            _ => {}
        }
        Answer::Nothing
    }

    fn change_queue(&mut self, world: &mut World, planet: i16) -> Answer {
        let answer = open_production(world, planet);
        if matches!(answer, Answer::Open(_)) {
            self.asked = Some(Asked::Production);
        }
        answer
    }

    fn ask<W: crate::win::Window + 'static>(&mut self, why: Asked, window: Option<W>) -> Answer {
        let Some(window) = window else {
            return Answer::Nothing;
        };
        self.asked = Some(why);
        Answer::Open(Box::new(window))
    }

    /// Makes the commanded fleet fly a leg a warp faster or slower.
    fn nudge_warp(world: &mut World, step: i32) {
        let Some(session) = &mut world.session else {
            return;
        };
        let (Command::Fleet(word), chosen) = (session.view.command, session.view.waypoint) else {
            return;
        };
        let legs = session.game.fleet(word).map_or(0, |f| f.waypoints.len());
        if legs < 2 {
            return;
        }
        orders::change_waypoint(&mut session.game, word, chosen.max(1), |waypoint| {
            let warp = i32::from(waypoint.warp) + step;
            if (0..=waypoints::WARP_STEPS).contains(&warp) {
                waypoint.warp = u8::try_from(warp).unwrap_or(0);
            }
        });
    }

    fn delete_waypoint(world: &mut World) {
        let Some(session) = &mut world.session else {
            return;
        };
        let (game, view) = (&mut session.game, &mut session.view);
        let (Command::Fleet(word), chosen) = (view.command, view.waypoint) else {
            return;
        };
        if chosen == 0 {
            world.wishes.push(Wish::Beep);
        } else if orders::delete_waypoint(game, word, chosen) {
            view.waypoint = chosen - 1;
        }
    }

    pub(super) fn key(&mut self, key: Key, mods: Mods, world: &mut World) -> Answer {
        // The window takes these keys before a control sees them, except from the controls
        // that it leaves all keys to. The waypoint list keeps the keys that move its choice.
        let early = window_takes(key);
        let moves = matches!(key, Key::Up | Key::Down | Key::Home | Key::End);
        let for_window = match self.focus {
            None => true,
            // This one is the map's wherever the keyboard is.
            _ if key == Key::Char('v') => true,
            Some(Focus::Drop(Drop::Plan)) => early,
            Some(Focus::List(List::Waypoints)) => early && !moves,
            Some(_) => false,
        };
        if mods.alt {
            return Answer::Nothing;
        }
        match self.focus {
            Some(focus) if !for_window => return self.control_key(focus, key, mods, world),
            _ => {}
        }
        let command = world.session.as_ref().map(|session| session.view.command);
        match (key, command) {
            (Key::Delete | Key::Backspace, Some(Command::Fleet(_))) => Self::delete_waypoint(world),
            (Key::Char(',' | '<'), _) => Self::nudge_warp(world, -1),
            (Key::Char('.' | '>'), _) => Self::nudge_warp(world, 1),
            (Key::Char('[' | '{'), _) => reports::next_of_others(world, false),
            (Key::Char(']' | '}'), _) => reports::next_of_others(world, true),
            // Letters reach the window only while it has the keyboard itself.
            _ if self.focus.is_some() || mods.ctrl => {}
            (Key::Char('f'), _) => self.first(world),
            (Key::Char('q'), Some(Command::Planet(id))) => return self.change_queue(world, id),
            (Key::Char('n'), _) => self.step(world, 1, mods.shift),
            (Key::Char('p'), _) => self.step(world, -1, mods.shift),
            (Key::Char('r'), Some(Command::Fleet(_))) => {
                return self.button(Button::Rename, false, world);
            }
            _ => {}
        }
        Answer::Nothing
    }

    /// A key for the control that has the keyboard.
    fn control_key(&mut self, focus: Focus, key: Key, mods: Mods, world: &mut World) -> Answer {
        let small = world
            .session
            .as_ref()
            .is_some_and(|session| session.view.layout == Layout::Small);
        match focus {
            Focus::Quantity => {
                if self.state.quantity.key(key, mods.shift) {
                    return self.set_quantity(world);
                }
            }
            Focus::Drop(drop) => {
                let Some(area) = self.drop_area(drop, world) else {
                    return Answer::Nothing;
                };
                let items = self.ctx(world).and_then(|ctx| self.drop_items(&ctx, drop));
                let Some((items, chosen, style, full)) = items else {
                    return Answer::Nothing;
                };
                let page = drop_rows(area, full, style);
                let next = key_choice(key, &items, chosen, page);
                if let Some(next) = next.filter(|next| Some(*next) != chosen) {
                    return self.choose(drop, next, world);
                }
            }
            Focus::List(List::Waypoints) => {
                let Some(ctx) = self.ctx(world) else {
                    return Answer::Nothing;
                };
                let names = ctx.fleet().map_or_else(Vec::new, |fleet| {
                    let names = fleet.waypoints.iter();
                    names.map(|w| Item::new(waypoints::name(&ctx, w))).collect()
                });
                let page = waypoints::rows(small);
                let next = key_choice(key, &names, Some(ctx.view.waypoint), page);
                if let (Some(next), Some(session)) = (next, &mut world.session) {
                    session.view.waypoint = next;
                }
            }
            Focus::List(List::Queue) => {
                let (chosen, scroll) = &mut self.state.queue;
                let count = usize::try_from(scroll.total).unwrap_or(0);
                if let Some(next) = moved_by(key, *chosen, count, scroll.shown) {
                    *chosen = Some(next);
                    show_row(scroll, next);
                    world.tutorial.did(Deed::QueueLinePicked);
                }
            }
            Focus::List(List::Ships) => {
                let (chosen, scroll) = &mut self.state.ships;
                let count = usize::try_from(scroll.total).unwrap_or(0);
                if let Some(next) = moved_by(key, *chosen, count, scroll.shown) {
                    *chosen = Some(next);
                    show_row(scroll, next);
                    return self.open_ship_note(world);
                }
            }
        }
        Answer::Nothing
    }

    pub(super) fn write(&mut self, letter: char, world: &mut World) -> Answer {
        if self.focus == Some(Focus::Quantity) && self.state.quantity.write(letter) {
            return self.set_quantity(world);
        }
        Answer::Nothing
    }

    /// Orders what was written into the field of an amount, as far as an amount can go.
    fn set_quantity(&mut self, world: &mut World) -> Answer {
        let Some(ctx) = self.ctx(world) else {
            return Answer::Nothing;
        };
        let (kind, chosen) = (task::cargo_kind(&ctx), ctx.view.waypoint);
        let Some(waypoint) = ctx.fleet().and_then(|fleet| fleet.waypoints.get(chosen)) else {
            return Answer::Nothing;
        };
        let action = task::transport(waypoint).items[kind].action;
        let percent = matches!(action, XferAction::FillPercent | XferAction::WaitPercent);
        let most = if percent { MOST_PERCENT } else { MOST_AMOUNT };
        let written = self.state.quantity.value();
        let amount = written.min(most);
        let Some(session) = &mut world.session else {
            return Answer::Nothing;
        };
        let Command::Fleet(word) = session.view.command else {
            return Answer::Nothing;
        };
        orders::change_waypoint(&mut session.game, word, chosen, |waypoint| {
            let mut orders = task::transport(waypoint);
            orders.items[kind].quantity = u16::try_from(amount).unwrap_or(0);
            set_transport(waypoint, &orders);
        });
        if amount == written {
            return Answer::Nothing;
        }
        self.state.quantity.set(amount);
        MessageBox::stop(world.text(AMOUNT_LIMITS))
    }

    /// What follows from what an open list told as it closed.
    fn list_told(&mut self, drop: Drop, chose: Chose, world: &mut World) -> Answer {
        self.focus = Some(Focus::Drop(drop));
        let (item, again) = match chose {
            Chose::Item(item) => (item, None),
            // The list of what a task needs is filled anew, which brings the choice to its top.
            Chose::Kept(item, _) if drop == Drop::Second => (item, i32::try_from(item).ok()),
            Chose::Kept(item, top) => (item, Some(top)),
            Chose::Beside(screen, button) => return self.press_beside(drop, screen, button, world),
        };
        let answer = self.choose(drop, item, world);
        // A key chose: the list stays open, unless the choice opened something itself.
        let field = again.and_then(|_| self.drop_area(drop, world));
        match (answer, field) {
            (Answer::Nothing, Some(field)) => {
                self.focus = None;
                self.open_drop(drop, field, again, world)
            }
            (answer, _) => answer,
        }
    }

    /// A press beside an open list closes it and goes on to what it hits in the pane. A press
    /// on the list's own field does no more than close it.
    fn press_beside(
        &mut self,
        drop: Drop,
        screen: Point,
        button: MouseButton,
        world: &mut World,
    ) -> Answer {
        let at = Point::new(screen.x - self.corner.x, screen.y - self.corner.y);
        let inside = Rect::at(0, 0, self.size.width, self.size.height).contains(at);
        let own = self
            .drop_area(drop, world)
            .is_some_and(|field| field.contains(at));
        if own || !inside {
            self.lost_list = (!inside).then_some(drop);
            return Answer::Nothing;
        }
        let input = Input {
            event: Event::Press(button),
            at,
            screen,
            mods: Mods::default(),
            now: world.now,
        };
        match button {
            MouseButton::Left => self.press(&input, world),
            MouseButton::Middle => Answer::Nothing,
            MouseButton::Right => self.menu(&input, world),
        }
    }

    /// What choosing an item of a list that drops down does.
    fn choose(&mut self, drop: Drop, item: usize, world: &mut World) -> Answer {
        if drop == Drop::Others {
            self.state.other = item;
            return Answer::Nothing;
        }
        if drop == Drop::Second && self.task(world) == Some(tasks::TRANSPORT) {
            self.state.cargo = item;
            return Answer::Nothing;
        }
        let kind = self.ctx(world).map_or(0, |ctx| task::cargo_kind(&ctx));
        let Some(session) = &mut world.session else {
            return Answer::Nothing;
        };
        let (Command::Fleet(word), chosen) = (session.view.command, session.view.waypoint) else {
            return Answer::Nothing;
        };
        let game = &mut session.game;
        let value = u16::try_from(item).unwrap_or(0);
        match drop {
            Drop::Plan if item == 0 => {
                self.asked = Some(Asked::Plans);
                return open_battle_plans(world);
            }
            Drop::Plan => {
                orders::battle_plan(game, word, u8::try_from(item - 1).unwrap_or(0));
            }
            Drop::Task => {
                let Some(fleet) = game.fleet(word).cloned() else {
                    return Answer::Nothing;
                };
                let new = u8::try_from(item).unwrap_or(0);
                let mut changed = None;
                if fleet.waypoints.get(chosen).is_some_and(|w| w.task != new) {
                    let mut waypoint = fleet.waypoints[chosen].clone();
                    set_task(game, &fleet, &mut waypoint, new);
                    changed = Some(waypoint);
                }
                if let Some(changed) = changed {
                    orders::change_waypoint(game, word, chosen, |waypoint| *waypoint = changed);
                    self.waypoint = None;
                }
            }
            Drop::Second => {
                orders::change_waypoint(game, word, chosen, |waypoint| match waypoint.task {
                    tasks::LAY_MINES => {
                        set_word(waypoint, 0, value);
                        set_word(waypoint, 1, value);
                    }
                    tasks::PATROL => set_word(waypoint, 1, value),
                    tasks::TRANSFER => set_word(waypoint, 0, value),
                    _ => {}
                });
            }
            Drop::Action => {
                orders::change_waypoint(game, word, chosen, |waypoint| {
                    let mut orders = task::transport(waypoint);
                    orders.items[kind].action =
                        XferAction::from_raw(u8::try_from(item).unwrap_or(0));
                    set_transport(waypoint, &orders);
                });
            }
            Drop::Others => {}
        }
        Answer::Nothing
    }

    fn task(&self, world: &World) -> Option<u8> {
        let ctx = self.ctx(world)?;
        let waypoint = ctx.fleet()?.waypoints.get(ctx.view.waypoint)?;
        Some(waypoint.task)
    }

    /// The menus that the right button of the mouse opens on the two diamonds.
    pub(super) fn menu(&mut self, input: &Input, world: &mut World) -> Answer {
        self.focus = None;
        let mut zones = self.zones(world).into_iter();
        let Some((_, zone)) = zones.find(|(area, _)| area.contains(input.at)) else {
            return Answer::Nothing;
        };
        let Some(ctx) = self.ctx(world) else {
            return Answer::Nothing;
        };
        let (items, asked) = match zone {
            Zone::Info(Info::Target) => {
                let Some((items, targets)) = menus::targets(&ctx) else {
                    return Answer::Nothing;
                };
                (items, Asked::Target(targets))
            }
            Zone::Info(Info::ZipOrders) => {
                let (items, zips) = menus::zips(&ctx);
                (items, Asked::Zip(zips))
            }
            _ => return Answer::Nothing,
        };
        self.asked = Some(asked);
        PopupMenu::answer(items, input.screen)
    }

    /// The original fills the list of the queue anew at several ends, and from then on no line of
    /// it is chosen: when the queue was cleared, when the production dialog, a transfer or
    /// research was accepted, and when the ship designer closes. The last two leave an empty
    /// queue's line alone, which is what `even_empty` is not set for.
    pub fn queue_refilled(&mut self, world: &World, even_empty: bool) {
        let session = world.session.as_ref();
        let planet = session.and_then(|session| match session.view.command {
            Command::Planet(id) => session.game.planet(id),
            Command::Fleet(_) => None,
        });
        if planet.is_some_and(|planet| even_empty || !planet.queue.is_empty()) {
            self.state.queue.0 = None;
        }
    }

    pub(super) fn answered(&mut self, reply: Reply, world: &mut World) -> Answer {
        let asked = self.asked.take();
        self.asked = self.below.take();
        let number = match &reply {
            Reply::Number(number) => usize::try_from(*number).ok(),
            _ => None,
        };
        let Some(session) = &mut world.session else {
            return Answer::Nothing;
        };
        let (game, view) = (&mut session.game, &session.view);
        match (asked, reply, view.command) {
            (Some(Asked::Drop(drop)), Reply::Number(number), _) => {
                return self.list_told(drop, Chose::of(number), world);
            }
            (Some(Asked::Drop(drop)), _, _) => self.focus = Some(Focus::Drop(drop)),
            (Some(Asked::Target(targets)), Reply::Number(_), Command::Fleet(word)) => {
                if let Some(target) = number.and_then(|at| targets.get(at)) {
                    orders::change_waypoint(game, word, view.waypoint, |waypoint| {
                        menus::aim_at(waypoint, *target);
                    });
                }
            }
            (Some(Asked::Zip(zips)), Reply::Number(_), Command::Fleet(word)) => {
                match number.and_then(|at| zips.get(at)) {
                    Some(menus::Zip::Customize) => {
                        let waypoint = game
                            .fleet(word)
                            .and_then(|f| f.waypoints.get(view.waypoint));
                        let now = waypoint.map(task::transport);
                        return self.ask(Asked::Customize, ZipOrdersDialog::new(world, now));
                    }
                    Some(zip) => {
                        let kept = zip_orders::kept(&world.settings);
                        orders::change_waypoint(game, word, view.waypoint, |waypoint| {
                            let mut orders = task::transport(waypoint);
                            menus::apply(&mut orders, *zip, &kept);
                            set_transport(waypoint, &orders);
                        });
                        self.waypoint = None;
                    }
                    None => {}
                }
            }
            (Some(Asked::ClearQueue), Reply::Yes, Command::Planet(id)) => {
                orders::clear_queue(game, id);
                self.queue_refilled(world, true);
            }
            (Some(Asked::Production), Reply::Ok, _) => self.queue_refilled(world, true),
            (Some(Asked::Cargo), Reply::Ok, _) => {
                self.state.ships.0 = None;
                self.queue_refilled(world, true);
            }
            (Some(Asked::Ships), Reply::Ok, _) => {
                self.state.other = 0;
                self.state.ships.0 = None;
            }
            (Some(Asked::Plans), Reply::Number(_), Command::Fleet(word)) => {
                if let Some(plan) = number.and_then(|plan| u8::try_from(plan).ok()) {
                    orders::battle_plan(game, word, plan);
                }
            }
            (Some(Asked::Rename), Reply::Text(name), Command::Fleet(word))
                if name != game.fleet_name(word, &world.art) =>
            {
                orders::rename(game, word, &name);
            }
            _ => {}
        }
        Answer::Nothing
    }
}
