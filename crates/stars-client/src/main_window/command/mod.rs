//! The tiles of the planet or fleet the player commands.

mod actions;
mod cargo;
mod composition;
mod controls;
mod location;
mod menus;
mod minerals;
mod orbit;
pub(super) mod orders;
mod picture;
mod popups;
mod production;
mod starbase;
mod status;
mod task;
mod tile;
mod ui;
pub(super) mod waypoints;

use stars_core::Planet;
use stars_formats::{XferAction, CARGO_ORDER};

pub use self::actions::next_planet;
use self::controls::{DropList, Item, Style};
pub use self::popups::{industry as industry_note, resource as resources_note};
pub use self::status::resources;
use self::tile::{Kind, Tiles};
pub use self::ui::Drop;
use self::ui::{Ctx, Focus, Gauge, Info, List, State, Ui, Zone};
use crate::art::pointer;
use crate::dialogs::battle_plans::BattlePlansDialog;
use crate::dialogs::merge::MergeDialog;
use crate::dialogs::production::ProductionDialog;
use crate::dialogs::split::SplitDialog;
use crate::dialogs::transfer::TransferDialog;
use crate::gfx::{Canvas, Point, Rect, Size};
use crate::hull::{design_popup_with, Damage};
use crate::input::{Button, Event, Input};
use crate::main_window::pane::Pane;
use crate::part;
use crate::tutorial::Deed;
use crate::view::{Command, Layout, Object};
use crate::win::{Answer, Reply, Window};
use crate::world::World;

/// The names the arrangement of the tiles is remembered under.
const PLANET_TILES: &str = "PlanetTiles";
const SHIP_TILES: &str = "ShipTiles";

/// What the mouse holds from a press until it is let go.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Held {
    /// The button that closes a tile, and whether the pointer is on it.
    Close {
        tile: usize,
        inside: bool,
    },
    /// A tile by its title: where it was taken and where the pointer is.
    Tile {
        tile: usize,
        from: Point,
        at: Point,
    },
    Zone {
        zone: Zone,
        area: Rect,
        inside: bool,
    },
    Gauge {
        gauge: Gauge,
        area: Rect,
    },
    Scroll(List, Rect),
    Items(List, Rect),
    /// The field of an amount, whose digits the pointer selects as it moves.
    Amount(Rect),
}

/// What the window above the pane was opened for.
#[derive(Debug, Clone, PartialEq)]
enum Asked {
    Drop(Drop),
    Note,
    Target(Vec<menus::Target>),
    Zip(Vec<menus::Zip>),
    ClearQueue,
    Production,
    Cargo,
    Rename,
    Customize,
    /// The battle plans, opened from the list of a fleet: the plan shown last becomes the fleet's.
    Plans,
    /// Ships to split off, to move to another fleet or to merge: the list of the others starts
    /// over when that was done.
    Ships,
}

pub struct CommandPane {
    planet: Tiles,
    fleet: Tiles,
    state: State,
    /// What the state belongs to: what is commanded, and which waypoint is chosen. The waypoint
    /// is forgotten when its orders change, so that the tile shows them from their start.
    shown: Option<Command>,
    waypoint: Option<usize>,
    held: Option<Held>,
    focus: Option<Focus>,
    asked: Option<Asked>,
    /// The same for a dialog that one a report asked for lies on. It answers after that one.
    below: Option<Asked>,
    /// A list has just closed for a press beside the pane, which may be one that takes the keyboard
    /// from nobody.
    lost_list: Option<Drop>,
    /// Where the pane's corner is on the screen, as the last press told, and how large it is.
    corner: Point,
    size: Size,
}

/// The dialogs of other parts of the client that the tiles lead to.
pub fn open_production(world: &mut World, planet: i16) -> Answer {
    let dialog = ProductionDialog::new(world, planet);
    dialog.map_or(Answer::Nothing, |dialog| Answer::Open(Box::new(dialog)))
}

fn open<W: Window + 'static>(window: Option<W>) -> Answer {
    window.map_or(Answer::Nothing, |window| Answer::Open(Box::new(window)))
}

/// Cargo between two of a planet, a fleet, a packet and space.
pub fn open_cargo(world: &mut World, one: Object, other: Object) -> Answer {
    open(TransferDialog::new(world, one, other))
}

pub fn open_split(world: &mut World, fleet: u16) -> Answer {
    open(SplitDialog::new(world, fleet, None))
}

/// The fleets where a fleet is, to merge some into one.
pub fn open_merge(world: &mut World, fleet: u16) -> Answer {
    open(MergeDialog::new(world, fleet))
}

/// Ships between two fleets.
pub fn open_ship_transfer(world: &mut World, fleet: u16, other: u16) -> Answer {
    open(SplitDialog::new(world, fleet, Some(other)))
}

/// The battle plans. It answers with the number of the plan it showed last.
pub fn open_battle_plans(world: &mut World) -> Answer {
    open(BattlePlansDialog::new(world))
}

/// The note about a design of the player, with the corner it hangs from on the screen. It tells
/// of the damage the ships of the fleet in command, or the starbase of the planet, have taken.
pub fn open_design_note(world: &World, slot: usize, pointer: Point) -> Answer {
    let Some(session) = &world.session else {
        return Answer::Nothing;
    };
    let game = &session.game;
    let damage = match session.view.command {
        Command::Fleet(word) => game.fleet(word).and_then(|fleet| {
            let stack = fleet
                .stacks
                .iter()
                .find(|s| usize::from(s.design) == slot)?;
            (stack.damage_pct != 0).then(|| Damage {
                ships: stack.count * stack.damaged_pct / 100,
                percent: stack.damage_pct,
            })
        }),
        Command::Planet(id) => game
            .planet(id)
            .filter(|planet| planet.starbase_damage != 0)
            .map(|planet| Damage {
                ships: 1,
                percent: i32::from(planet.starbase_damage),
            }),
    };
    design_popup_with(world, game.me, slot, damage, pointer)
}

/// The note about the starbase of the planet in command, if it has one.
pub fn open_starbase_note(world: &World, planet: &Planet, pointer: Point) -> Answer {
    let slot = starbase::slot(planet);
    slot.map_or(Answer::Nothing, |slot| {
        open_design_note(world, slot, pointer)
    })
}

fn title(ctx: &Ctx, kind: Kind) -> Option<String> {
    let (planet, fleet) = (ctx.planet(), ctx.fleet());
    if planet.is_none() && fleet.is_none() {
        return None;
    }
    let text = |id: u16| ctx.text(id).to_string();
    Some(match kind {
        Kind::Picture => match ctx.view.command {
            Command::Planet(id) => ctx.game.planet_name(id).to_string(),
            Command::Fleet(word) => ctx.game.fleet_name(word, &ctx.world.art),
        },
        Kind::Minerals => text(minerals::TITLE),
        Kind::Status => text(status::TITLE),
        Kind::Orbit if fleet.is_some() => text(orbit::HERE),
        Kind::Orbit => text(orbit::IN_ORBIT),
        Kind::Production => text(production::TITLE),
        Kind::Starbase => {
            let design = planet.and_then(|planet| starbase::design(ctx.game, planet));
            design.map_or_else(|| text(starbase::NO_STARBASE), |design| design.name.clone())
        }
        Kind::Location => location::title(ctx, fleet?),
        Kind::Waypoints => text(waypoints::TITLE),
        Kind::Task => text(task::TITLE),
        Kind::Cargo => text(cargo::TITLE),
        Kind::Composition => text(composition::TITLE),
    })
}

fn body(ui: &mut Ui, ctx: &Ctx, kind: Kind, tile: Rect) {
    match (kind, ctx.planet(), ctx.fleet()) {
        (Kind::Picture, _, _) => picture::show(ui, tile, ctx),
        (Kind::Orbit, _, _) => orbit::show(ui, tile, ctx),
        (Kind::Minerals, Some(planet), _) => minerals::show(ui, tile, ctx, planet),
        (Kind::Status, Some(planet), _) => status::show(ui, tile, ctx, planet),
        (Kind::Production, Some(planet), _) => production::show(ui, tile, ctx, planet),
        (Kind::Starbase, Some(planet), _) => starbase::show(ui, tile, ctx, planet),
        (Kind::Location, _, Some(fleet)) => location::show(ui, tile, ctx, fleet),
        (Kind::Waypoints, _, Some(fleet)) => waypoints::show(ui, tile, ctx, fleet),
        (Kind::Task, _, Some(fleet)) => task::show(ui, tile, ctx, fleet),
        (Kind::Cargo, _, Some(fleet)) => cargo::show(ui, tile, ctx, fleet),
        (Kind::Composition, _, Some(fleet)) => composition::show(ui, tile, ctx, fleet),
        _ => {}
    }
}

fn is_small(world: &World) -> bool {
    let layout = world.session.as_ref().map(|session| session.view.layout);
    layout == Some(Layout::Small)
}

impl CommandPane {
    #[must_use]
    pub fn new(world: &World) -> Self {
        let kept = |name: &str| world.settings.get::<String>(name).unwrap_or_default();
        Self {
            planet: Tiles::new(false, &kept(PLANET_TILES)),
            fleet: Tiles::new(true, &kept(SHIP_TILES)),
            state: State::default(),
            shown: None,
            waypoint: None,
            held: None,
            focus: None,
            asked: None,
            below: None,
            lost_list: None,
            corner: Point::default(),
            size: Size::default(),
        }
    }

    fn ctx<'a>(&'a self, world: &'a World) -> Option<Ctx<'a>> {
        let session = world.session.as_ref()?;
        Some(Ctx {
            world,
            game: &session.game,
            view: &session.view,
            state: &self.state,
            small: session.view.layout == Layout::Small,
        })
    }

    fn tiles(&self, world: &World) -> Option<&Tiles> {
        Some(match world.session.as_ref()?.view.command {
            Command::Planet(_) => &self.planet,
            Command::Fleet(_) => &self.fleet,
        })
    }

    fn tiles_mut(&mut self, world: &World) -> Option<&mut Tiles> {
        Some(match world.session.as_ref()?.view.command {
            Command::Planet(_) => &mut self.planet,
            Command::Fleet(_) => &mut self.fleet,
        })
    }

    fn remember(&self, world: &mut World) {
        world.settings.set(PLANET_TILES, self.planet.arrangement());
        world.settings.set(SHIP_TILES, self.fleet.arrangement());
    }

    /// The cargo whose orders the task tile shows.
    fn cargo_kind(&self) -> usize {
        CARGO_ORDER[self.state.cargo.min(CARGO_ORDER.len() - 1)]
    }

    /// Brings what the pane keeps of its own in step with what is commanded.
    fn sync(&mut self, world: &World) {
        let Some(session) = &world.session else {
            return;
        };
        let (game, view) = (&session.game, &session.view);
        let small = view.layout == Layout::Small;
        if self.shown != Some(view.command) {
            self.shown = Some(view.command);
            self.waypoint = None;
            self.state = State::default();
            self.state.queue.0 = Some(0);
            self.focus = None;
        }
        let fleet = match view.command {
            Command::Fleet(word) => game.fleet(word),
            Command::Planet(_) => None,
        };
        let waypoint = fleet.and_then(|fleet| fleet.waypoints.get(view.waypoint));
        if self.waypoint != Some(view.waypoint) {
            self.waypoint = Some(view.waypoint);
            let orders = waypoint.map(task::transport);
            let busy = |kind: &usize| {
                orders.is_some_and(|orders| orders.items[*kind].action != XferAction::None)
            };
            self.state.cargo = CARGO_ORDER.iter().position(busy).unwrap_or(0);
            self.state.quantity_of = None;
            let (chosen, scroll) = (view.waypoint, &mut self.state.waypoints);
            let keep = if small { 1 } else { 2 };
            let chosen = i32::try_from(chosen).unwrap_or(0);
            scroll.total = fleet
                .map_or(0, |fleet| fleet.waypoints.len())
                .try_into()
                .unwrap_or(0);
            scroll.shown = waypoints::rows(small);
            scroll.go(if chosen > keep {
                chosen - keep
            } else {
                scroll.at.min(chosen)
            });
        }
        let count = |count: usize| i32::try_from(count).unwrap_or(i32::MAX);
        if let Command::Planet(id) = view.command {
            let lines = game.planet(id).map_or(0, |planet| planet.queue.len());
            let (selected, scroll) = &mut self.state.queue;
            *selected = selected.map(|line| line.min(lines.saturating_sub(1)));
            (scroll.total, scroll.shown) = (count(lines.max(1)), production::rows(small));
            scroll.go(scroll.at);
        }
        if let Some(fleet) = fleet {
            let scroll = &mut self.state.waypoints;
            (scroll.total, scroll.shown) = (count(fleet.waypoints.len()), waypoints::rows(small));
            scroll.go(scroll.at);
            let scroll = &mut self.state.ships.1;
            let designs = composition::designs(fleet).len();
            (scroll.total, scroll.shown) = (count(designs), composition::rows(small));
            scroll.go(scroll.at);
        }
        if let Some(waypoint) = waypoint {
            // The field of an amount is written anew when it comes to stand for another order.
            let kind = self.cargo_kind();
            let order = task::transport(waypoint).items[kind];
            let of = (view.waypoint, kind, waypoint.task, order.action.to_raw());
            if self.state.quantity_of != Some(of) {
                self.state.quantity_of = Some(of);
                self.state.quantity.set(i32::from(order.quantity));
            }
        }
        let others = orbit::others(game, view).len();
        self.state.other = self.state.other.min(others.saturating_sub(1));
    }

    /// Draws the tiles, or only finds out where their things are.
    fn show(&self, ui: &mut Ui, world: &World) {
        let (Some(ctx), Some(tiles)) = (self.ctx(world), self.tiles(world)) else {
            return;
        };
        let places = tiles.places(ctx.small);
        for (index, (tile, place)) in tiles.tiles().iter().zip(places).enumerate() {
            let Some(name) = title(&ctx, tile.kind) else {
                continue;
            };
            let closing = Held::Close {
                tile: index,
                inside: true,
            };
            let pressed = self.held == Some(closing);
            ui.paint(|canvas| tile::draw_frame(canvas, place, &name, tile.open, pressed));
            if tile.open {
                body(ui, &ctx, tile.kind, place);
            }
        }
    }

    fn zones(&self, world: &World) -> Vec<(Rect, Zone)> {
        let mut ui = Ui::new(None);
        self.show(&mut ui, world);
        ui.zones
    }

    fn press(&mut self, input: &Input, world: &mut World) -> Answer {
        self.focus = None;
        self.state.picked = None;
        self.corner = Point::new(input.screen.x - input.at.x, input.screen.y - input.at.y);
        let small = is_small(world);
        let Some(tiles) = self.tiles(world) else {
            return Answer::Nothing;
        };
        let Some(index) = tiles.at(input.at, small) else {
            return Answer::Nothing;
        };
        let place = tiles.places(small)[index];
        if input.at.y < place.top + tile::BODY {
            // The button begins a pixel below the top of the title.
            let on_button = input.at.x >= place.right - 16 && input.at.y > place.top;
            self.held = Some(if on_button {
                Held::Close {
                    tile: index,
                    inside: true,
                }
            } else {
                Held::Tile {
                    tile: index,
                    from: input.at,
                    at: input.at,
                }
            });
            return Answer::Nothing;
        }
        let mut zones = self.zones(world).into_iter();
        let Some((area, zone)) = zones.find(|(area, _)| area.contains(input.at)) else {
            return Answer::Nothing;
        };
        match zone {
            Zone::Button(_) | Zone::Aim(_) | Zone::Check => {
                self.held = Some(Held::Zone {
                    zone,
                    area,
                    inside: true,
                });
            }
            Zone::Drop(drop) => return self.open_drop(drop, area, None, world),
            Zone::List(list) => self.press_list(list, area, input),
            Zone::Gauge(gauge) => {
                self.held = Some(Held::Gauge { gauge, area });
                self.state.dragged_from = self.gauge_range(gauge, world).map_or(0, |r| r.now);
                self.drag_gauge(gauge, area, input.at.x, world);
            }
            Zone::Hold { other } => return self.open_hold(other, world),
            Zone::Info(info) => return self.note(info, input, world),
            Zone::Quantity => {
                self.focus = Some(Focus::Quantity);
                self.held = Some(Held::Amount(area));
                if input.event == Event::Double(Button::Left) {
                    self.state.quantity.select_all();
                } else {
                    self.state.quantity.press(input.at.x - area.left);
                }
            }
        }
        Answer::Nothing
    }

    /// What a list that drops down offers: its items and which is chosen, how they are drawn, and
    /// how high the original makes it.
    fn drop_items(&self, ctx: &Ctx, drop: Drop) -> Option<(Vec<Item>, Option<usize>, Style, i32)> {
        let fleet = ctx.fleet();
        let waypoint = fleet.and_then(|fleet| fleet.waypoints.get(ctx.view.waypoint));
        Some(match drop {
            Drop::Others => {
                let others = orbit::others(ctx.game, ctx.view);
                let chosen = (!others.is_empty()).then_some(self.state.other);
                let items = others.into_iter().map(|other| orbit::item(ctx, other));
                (items.collect(), chosen, Style::Bold, orbit::FULL)
            }
            Drop::Plan => {
                let plan = usize::from(fleet?.battle_plan) + 1;
                let full = composition::PLANS_FULL;
                (composition::plans(ctx), Some(plan), Style::System, full)
            }
            Drop::Task => {
                let chosen = usize::from(waypoint?.task);
                (task::tasks(ctx), Some(chosen), Style::System, task::FULL[0])
            }
            Drop::Second => {
                let (items, chosen) = task::second(ctx, fleet?, waypoint?);
                (items, Some(chosen), Style::Bold, task::FULL[1])
            }
            Drop::Action => {
                let kind = task::cargo_kind(ctx);
                let action = task::transport(waypoint?).items[kind].action;
                let chosen = usize::from(action.to_raw());
                let items = task::actions(ctx, kind == 4);
                (items, Some(chosen), Style::System, task::FULL[2])
            }
        })
    }

    /// Opens the list of a field. `again` is the first item to show when it opens anew after a
    /// key chose in it.
    fn open_drop(&mut self, drop: Drop, area: Rect, again: Option<i32>, world: &World) -> Answer {
        let Some(ctx) = self.ctx(world) else {
            return Answer::Nothing;
        };
        let Some((items, chosen, style, full)) = self.drop_items(&ctx, drop) else {
            return Answer::Nothing;
        };
        self.asked = Some(Asked::Drop(drop));
        let field = area.shift(self.corner.x, self.corner.y);
        DropList::answer(
            field,
            full,
            items,
            (style, chosen),
            again,
            drop == Drop::Plan,
        )
    }

    /// Whether the keyboard is in a field that takes letters.
    pub fn is_writing(&self) -> bool {
        self.focus == Some(Focus::Quantity)
    }

    /// Whether a list of the pane went away for the press that is being handled.
    pub fn takes_lost_list(&mut self) -> Option<Drop> {
        self.lost_list.take()
    }

    /// Drops a list again that went away for a press which takes the keyboard from nobody.
    pub fn drop_again(&mut self, drop: Drop, world: &World) -> Answer {
        let area = self.drop_area(drop, world);
        self.focus = None;
        area.map_or(Answer::Nothing, |area| {
            self.open_drop(drop, area, None, world)
        })
    }

    /// Where the field of a list is in the pane, if it shows.
    fn drop_area(&self, drop: Drop, world: &World) -> Option<Rect> {
        let mut zones = self.zones(world).into_iter();
        let field = zones.find(|(_, zone)| *zone == Zone::Drop(drop));
        field.map(|(area, _)| area)
    }

    fn note(&mut self, info: Info, input: &Input, world: &World) -> Answer {
        let Some(ctx) = self.ctx(world) else {
            return Answer::Nothing;
        };
        let answer = match (info, ctx.planet()) {
            (Info::Starbase, Some(planet)) => open_starbase_note(world, planet, input.screen),
            (Info::Scanner | Info::Defense | Info::Driver, Some(planet)) => {
                let part = actions::part(&ctx, info, planet);
                part.map_or_else(
                    || popups::open(&ctx, info, input.screen),
                    |(category, item)| part::popup(world, category, item, input.screen),
                )
            }
            _ => popups::open(&ctx, info, input.screen),
        };
        if matches!(answer, Answer::Open(_)) {
            self.asked = Some(Asked::Note);
        }
        answer
    }

    fn drag(&mut self, input: &Input, world: &mut World) {
        match &mut self.held {
            Some(Held::Tile { at, .. }) => *at = input.at,
            Some(Held::Zone { area, inside, .. }) => *inside = area.contains(input.at),
            Some(Held::Close { tile, .. }) => {
                let (small, tile) = (is_small(world), *tile);
                let places = self.tiles(world).map(|tiles| tiles.places(small));
                let button = places.and_then(|places| places.get(tile).copied());
                let on = button.is_some_and(|place| tile::button(place).contains(input.at));
                if let Some(Held::Close { inside, .. }) = &mut self.held {
                    *inside = on;
                }
            }
            Some(Held::Gauge { gauge, area }) => {
                let (gauge, area) = (*gauge, *area);
                self.drag_gauge(gauge, area, input.at.x, world);
            }
            Some(Held::Scroll(list, area)) => {
                let (list, area) = (*list, *area);
                self.scroll(list, area, input);
            }
            Some(Held::Items(list, area)) => {
                let (list, area) = (*list, *area);
                self.pick_item(list, area, input);
            }
            Some(Held::Amount(area)) => self.state.quantity.drag(input.at.x - area.left),
            None => {}
        }
    }

    fn release(&mut self, input: &Input, world: &mut World) -> Answer {
        let small = is_small(world);
        match self.held.take() {
            Some(Held::Close { tile, inside: true }) => {
                if let Some(tiles) = self.tiles_mut(world) {
                    tiles.toggle(tile);
                }
                self.remember(world);
            }
            Some(Held::Tile { tile, from, at }) => {
                let moved = (at.x - from.x, at.y - from.y);
                if let Some(tiles) = self.tiles_mut(world) {
                    let outline = outline(tiles, tile, small).shift(moved.0, moved.1);
                    tiles.move_to(tile, outline.center(), small);
                }
                self.remember(world);
            }
            Some(Held::Zone {
                zone, inside: true, ..
            }) => return self.click(zone, input.mods.shift, world),
            Some(Held::Gauge { gauge, .. }) => self.set_gauge(gauge, world),
            Some(Held::Scroll(list, area)) => self.scroll(list, area, input),
            Some(Held::Items(list, _)) => return self.choose_item(list, world),
            _ => {}
        }
        Answer::Nothing
    }
}

/// What follows the pointer while a tile is dragged: all of an open tile, the title of a closed one.
fn outline(tiles: &Tiles, tile: usize, small: bool) -> Rect {
    let place = tiles.places(small).get(tile).copied().unwrap_or_default();
    let open = tiles.tiles().get(tile).is_some_and(|tile| tile.open);
    let height = if open { place.height() } else { tile::TITLE };
    Rect::at(place.left, place.top, place.width() + 1, height + 1)
}

impl Pane for CommandPane {
    fn draw(&mut self, canvas: &mut Canvas, _size: Size, world: &World) {
        self.sync(world);
        let mut ui = Ui::new(Some(&mut *canvas));
        if let Some(Held::Zone { zone, inside, .. }) = self.held {
            ui.held = Some((zone, inside));
        }
        ui.focus = self.focus;
        self.show(&mut ui, world);
        if let (Some(Held::Tile { tile, from, at }), Some(tiles)) = (self.held, self.tiles(world)) {
            let outline = outline(tiles, tile, is_small(world));
            controls::drag_frame(canvas, outline.shift(at.x - from.x, at.y - from.y));
        }
    }

    fn handle(&mut self, input: &Input, size: Size, world: &mut World) -> Answer {
        self.size = size;
        self.sync(world);
        self.lost_list = None;
        world.tutorial.did(Deed::CargoOffered(self.cargo_kind()));
        match input.event {
            Event::Press(Button::Left) | Event::Double(Button::Left) => self.press(input, world),
            Event::Press(Button::Right) | Event::Double(Button::Right) => self.menu(input, world),
            Event::Move | Event::Tick => {
                self.drag(input, world);
                Answer::Nothing
            }
            Event::Release(_) => self.release(input, world),
            Event::Key(key) => self.key(key, input.mods, world),
            Event::Text(letter) => self.write(letter, world),
            Event::Press(Button::Middle) | Event::Double(Button::Middle) | Event::Wheel(_) => {
                Answer::Nothing
            }
        }
    }

    fn reply(&mut self, reply: Reply, world: &mut World) -> Answer {
        // The production dialog may have gone on to another planet.
        self.sync(world);
        self.answered(reply, world)
    }

    fn took_keyboard(&self) -> bool {
        true
    }

    fn blur(&mut self) {
        self.focus = None;
    }

    fn has_keyboard(&self) -> bool {
        self.focus.is_some()
    }

    fn pointer(&self, at: Point, _size: Size, world: &World) -> Option<&'static str> {
        let mut zones = self.zones(world).into_iter();
        let (_, zone) = zones.find(|(area, _)| area.contains(at))?;
        match zone {
            Zone::Info(_) => Some(pointer::HELP),
            Zone::Gauge(_) | Zone::Hold { .. } | Zone::Aim(_) => Some(pointer::HAND),
            _ => None,
        }
    }
}
