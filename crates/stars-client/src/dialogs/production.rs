//! What a planet is to build: everything it can, and its queue.

use stars_core::parts::Builder;
use stars_core::production::{
    apply_template, design_cost_at, eta, inventory, item, item_cost, item_name, Available, Eta,
    EtaMark, QueueItem, UNLIMITED,
};
use stars_core::startup::FIRST_STARBASE_SLOT;
use stars_core::Planet;
use stars_formats::{LogRecord, PlanetRoutingOrder, ProductionQueueRecord, QueueClass};

use super::templates::{templates, TemplatesDialog};
use crate::art::pointer;
use crate::game::Game;
use crate::gfx::{Canvas, Color, Font, Point, Rect, Size};
use crate::guide;
use crate::input::{Button, Event, Input, Mods};
use crate::names::MINERALS;
use crate::tutorial::{self, Deed, Dialog};
use crate::win::form::{Item, CANCEL, HELP, OK};
use crate::win::look::{diamond, HILITE, TEXT};
use crate::win::menu;
use crate::win::popup::{Popup, PopupMenu};
use crate::win::text::fill;
use crate::win::{Answer, Form, Reply, What, Window};
use crate::world::World;

const TEMPLATE: u16 = 93;
const TOPIC: u32 = 1059;
const STOCK: u16 = 1046;
const QUEUE: u16 = 1047;
const ADD: u16 = 1048;
const REMOVE: u16 = 1049;
const UP: u16 = 1081;
const DOWN: u16 = 1082;
const CLEAR: u16 = 1069;
const LEFTOVER: u16 = 139;
const PREV: u16 = 1070;
const NEXT: u16 = 1071;

/// Texts of the original.
const TITLE: u16 = 0x32d;
const REQUIRED: u16 = 0x32e;
const KT: u16 = 0x2ed;
const DONE: u16 = 0x32f;
const QUEUE_EMPTY: u16 = 0x32b;
const TOP_OF_QUEUE: u16 = 0x32c;
const APPLY_TEMPLATE: u16 = 0xce;
const HOW_TO_APPLY: u16 = 0xcf;
const CUSTOMIZE: u16 = 0x4af;
const RESOURCES: u16 = 0x454;
const ITEM_NAMES: u16 = 0x7e;
const SCANNER: u16 = 0x50c;
const UP_TO: u16 = 0x509;
const AS_NEEDED: u16 = 0x323;
const NEVER: u16 = 0x321;
const UNKNOWN: u16 = 0x24e;
const SKIPPED: u16 = 0x322;
const YEAR: u16 = 0x320;
const YEARS: u16 = 0x31f;
const YEARS_OR_MORE: u16 = 0x31e;

/// The inside of the dialog on a screen as large as ours.
const SIZE: Size = Size::new(750, 551);
/// How many kinds of things a queue takes, and how many of one kind.
const LONGEST: usize = 40;
const MOST: i32 = 1020;
/// How wide the note is that says what the diamond is for.
const NOTE: i32 = 180;
/// The number the menu of templates gives for its last line.
const CUSTOMIZE_CHOSEN: u16 = 100;
/// Where the settings keep the place of the dialog, and how the Planets report is sorted.
const PLACE: &str = "ProduceDlg";
const REPORT_SORT: &str = "ReportPlanSort";

const DARK_GREEN: Color = Color::DARK_GREEN;
const DARK_BLUE: Color = Color::DARK_BLUE;

/// A line of a list of things to build, as the lists here and the planet's own queue show it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub mark: EtaMark,
    /// Whether it is built as far as the planet has use for it, which is written slanted.
    pub auto: bool,
    pub name: String,
    /// How many, at the right.
    pub amount: String,
}

impl Line {
    /// The sign the original puts before the line, which typing it in the list finds.
    fn sign(&self) -> char {
        match self.mark {
            EtaMark::Idle => '&',
            EtaMark::AllNextYear => '*',
            EtaMark::FirstNextYear => '#',
            EtaMark::Ordinary if self.auto => 'I',
            EtaMark::Ordinary => ' ',
            EtaMark::Never => '!',
        }
    }

    /// The color that says when it is built.
    #[must_use]
    pub const fn color(&self) -> Color {
        match self.mark {
            EtaMark::Idle => Color::GRAY,
            EtaMark::AllNextYear => DARK_GREEN,
            EtaMark::FirstNextYear => DARK_BLUE,
            EtaMark::Ordinary => TEXT,
            EtaMark::Never => Color::RED,
        }
    }

    /// The colors of its letters and of what is behind them.
    fn colors(&self, selected: bool) -> (Color, Color) {
        let color = self.color();
        if selected {
            (HILITE, color)
        } else {
            (color, HILITE)
        }
    }
}

/// Draws a line of a list of things to build over all of `row`, in the list's `font`.
pub fn draw_line(canvas: &mut Canvas, row: Rect, line: &Line, selected: bool, font: Font) {
    let (ink, paper) = line.colors(selected);
    canvas.fill(row, paper);
    let inside = row.grow(-2, -1);
    let slanted = if line.auto {
        Font::Arial8BoldItalic
    } else {
        font
    };
    let mut name = line.name.as_str();
    while slanted.width(name) > inside.width() {
        let shorter = name.char_indices().next_back().map_or(0, |(at, _)| at);
        name = &name[..shorter];
    }
    canvas.text(inside.left, inside.top, name, slanted, ink);
    canvas.text_right(inside.right, inside.top, &line.amount, font, ink);
}

/// What a planet's queue says of one of its items.
#[must_use]
pub fn queue_line(world: &World, game: &Game, planet: &Planet, index: usize) -> Line {
    let entry = planet.queue[index];
    let when = estimate(game, planet, index);
    Line {
        mark: when.mark(entry.item, entry.ship),
        auto: entry.is_auto(),
        name: name(world, game, planet, entry.item, entry.ship),
        amount: amount(world, entry),
    }
}

/// When an item of a planet's queue is finished, in the original's words.
#[must_use]
pub fn completion(world: &World, game: &Game, planet: &Planet, index: usize) -> String {
    when(world, estimate(game, planet, index), planet.queue[index])
}

fn estimate(game: &Game, planet: &Planet, index: usize) -> Eta {
    let player = game.player();
    let who = Builder::player(player).in_tutorial(game.state.tutorial);
    eta(planet, &who, player.research_pct, game.designs(), index)
}

/// What the original calls something a planet builds.
fn name(world: &World, game: &Game, planet: &Planet, item: u16, ship: bool) -> String {
    if !ship {
        return match item {
            item::PLANETARY_SCANNER => world.text(SCANNER).to_string(),
            item::PLANETARY_SCANNER_FIRST..=item::PLANETARY_SCANNER_LAST => {
                item_name(item).to_string()
            }
            item => world.text(ITEM_NAMES + item).to_string(),
        };
    }
    let designs = game.designs();
    let Some(design) = designs.get(usize::from(item)) else {
        return String::new();
    };
    let first = usize::from(FIRST_STARBASE_SLOT);
    let there = planet.starbase_design.filter(|_| planet.starbase);
    let there = there.and_then(|slot| designs.get(first + usize::from(slot)));
    // A base on another hull than the one in orbit is more of a base, or less.
    let change = match there {
        Some(there) if usize::from(item) >= first => there.hull_id.cmp(&design.hull_id),
        _ => std::cmp::Ordering::Equal,
    };
    let change = match change {
        std::cmp::Ordering::Greater => " (downgrade)",
        std::cmp::Ordering::Less => " (upgrade)",
        std::cmp::Ordering::Equal => "",
    };
    format!("{}{change}", design.name)
}

/// How many of an item a queue asks for, as its line says it.
fn amount(world: &World, entry: QueueItem) -> String {
    let terraforming = [
        item::TERRAFORM,
        item::AUTO_MIN_TERRAFORM,
        item::AUTO_MAX_TERRAFORM,
    ];
    let percent = if !entry.ship && terraforming.contains(&entry.item) {
        "%"
    } else {
        ""
    };
    if !entry.is_auto() {
        format!("{}{percent}", entry.count)
    } else if entry.item == item::AUTO_ALCHEMY {
        world.text(AS_NEEDED).to_string()
    } else {
        format!("{}{}{percent}", world.text(UP_TO), entry.count)
    }
}

/// When an item is finished, in the original's words.
fn when(world: &World, eta: Eta, entry: QueueItem) -> String {
    let text = |id: u16| world.text(id).to_string();
    match (eta.first, eta.last) {
        (100, _) if entry.is_auto() => text(UNKNOWN),
        (100, _) => text(NEVER),
        (first, 100) => fill(world.text(YEARS_OR_MORE), &[&first]),
        (0, 0) => text(SKIPPED),
        (-1, -1) => text(AS_NEEDED),
        (1, 1) => fill(world.text(YEAR), &[&1]),
        (first, last) if first == last => format!("{}s", fill(world.text(YEAR), &[&first])),
        (first, last) => fill(world.text(YEARS), &[&first, &last]),
    }
}

/// How many are added or taken with one press, by the keys held.
const fn many(mods: Mods) -> i32 {
    match (mods.ctrl, mods.shift) {
        (true, true) => MOST,
        (true, false) => 100,
        (false, true) => 10,
        (false, false) => 1,
    }
}

/// The player's next planet, or the one before: in the order of the Planets report, which is by
/// name here, or by number among those whose starbase can build ships.
fn adjacent(game: &Game, from: i16, forward: bool, with_dock: bool, ascending: bool) -> i16 {
    let designs = game.designs();
    let has_dock = |planet: &&Planet| {
        let slot = planet.starbase_design.filter(|_| planet.starbase);
        let design = slot.and_then(|s| designs.get(usize::from(FIRST_STARBASE_SLOT + s)));
        let hull = design.and_then(|d| stars_core::components::hull(d.hull_id));
        hull.is_some_and(|hull| hull.cargo_max != 0)
    };
    let mut planets: Vec<&Planet> = if with_dock {
        game.own_planets().filter(has_dock).collect()
    } else {
        game.own_planets().collect()
    };
    if !with_dock {
        planets.sort_by_key(|planet| game.planet_name(planet.id));
        if !ascending {
            planets.reverse();
        }
    }
    let Some(last) = planets.len().checked_sub(1) else {
        return from;
    };
    let ids: Vec<i16> = planets.iter().map(|planet| planet.id).collect();
    let next = if with_dock {
        let after = ids.iter().position(|id| *id > from);
        let before = ids.iter().rposition(|id| *id < from);
        if forward {
            after.unwrap_or(0)
        } else {
            before.unwrap_or(last)
        }
    } else {
        let here = ids.iter().position(|id| *id == from).unwrap_or(0);
        match (forward, here) {
            (true, here) if here == last => 0,
            (true, here) => here + 1,
            (false, 0) => last,
            (false, here) => here - 1,
        }
    };
    ids[next]
}

/// The queue as it is put together, and what is left to put into it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Lists {
    /// Everything the planet can build, and how many more of each.
    stock: Vec<Available>,
    queue: Vec<QueueItem>,
}

impl Lists {
    /// What a planet can build, and its queue without what it cannot build any more, and with no
    /// more of anything than it can.
    fn new(mut stock: Vec<Available>, mut queue: Vec<QueueItem>) -> Self {
        queue.retain_mut(|entry| {
            let same = |row: &&mut Available| row.item == entry.item && row.ship == entry.ship;
            let Some(row) = stock.iter_mut().find(same) else {
                return false;
            };
            entry.count = entry.count.min(row.count);
            if row.count != UNLIMITED {
                row.count -= entry.count;
            }
            true
        });
        Self { stock, queue }
    }

    fn stock_of(&mut self, entry: QueueItem) -> Option<&mut Available> {
        let same = |row: &&mut Available| row.item == entry.item && row.ship == entry.ship;
        self.stock.iter_mut().find(same)
    }

    /// Puts up to `count` of an item of the stock below a line of the queue's list, or adds them to
    /// those of its kind in that line or the next. Says where in the queue they are, unless the
    /// queue is full.
    fn add(&mut self, source: usize, count: i32, line: Option<usize>) -> Option<usize> {
        let row = &self.stock[source];
        let entry = QueueItem {
            count: count.min(row.count),
            item: row.item,
            ship: row.ship,
            completion: 0,
        };
        let same = |other: &QueueItem| other.item == entry.item && other.ship == entry.ship;
        let length = self.queue.len();
        // With no line selected the last one counts.
        let above = match line {
            Some(line) => line.checked_sub(1),
            None => length.checked_sub(1),
        };
        let below = above.map_or(0, |at| at + 1);
        let joined = above.filter(|at| same(&self.queue[*at]));
        let joined = joined.or(Some(below).filter(|at| self.queue.get(*at).is_some_and(same)));
        let at = match joined {
            Some(at) => {
                let alchemy = !entry.ship && entry.item == item::AUTO_ALCHEMY;
                let sum = (self.queue[at].count + entry.count).min(MOST);
                self.queue[at].count = if alchemy { 1 } else { sum };
                at
            }
            None if length >= LONGEST => return None,
            None => {
                self.queue.insert(below, entry);
                below
            }
        };
        let row = &mut self.stock[source];
        if row.count != UNLIMITED {
            row.count -= entry.count;
        }
        Some(at)
    }

    /// Takes up to `count` of an item out of the queue. Says which line of the queue's list is
    /// selected afterwards, and whether the stock has the item again that it had none of.
    fn remove(&mut self, at: usize, count: i32) -> (Option<usize>, bool) {
        let entry = self.queue[at];
        let all = !entry.ship && entry.item == item::AUTO_ALCHEMY;
        let count = if all { MOST } else { count }.min(entry.count);
        let mut back = false;
        if let Some(row) = self.stock_of(entry) {
            back = row.count == 0;
            if row.count != UNLIMITED {
                row.count += count;
            }
        }
        self.queue[at].count -= count;
        if self.queue[at].count > 0 {
            return (Some(at + 1), back);
        }
        self.queue.remove(at);
        // The item that follows takes its line, and the one before it when it was the last.
        let line = if at < self.queue.len() {
            Some(at + 1)
        } else {
            Some(at).filter(|at| *at > 0)
        };
        (line, back)
    }

    fn give_back(&mut self) {
        for entry in std::mem::take(&mut self.queue) {
            if let Some(row) = self.stock_of(entry).filter(|row| row.count != UNLIMITED) {
                row.count += entry.count;
            }
        }
    }

    /// Moves an item of the queue one up or down, and says where it is then.
    fn shift(&mut self, at: usize, down: bool) -> Option<usize> {
        let other = if down { at + 1 } else { at.checked_sub(1)? };
        (other < self.queue.len()).then(|| self.queue.swap(at, other))?;
        Some(other)
    }
}

/// What the dialog waits to hear of from a window it opened.
enum Asked {
    /// The menu of templates, with the slots its lines stand for.
    Menu(Vec<usize>),
    Customize,
}

pub struct ProductionDialog {
    form: Form,
    planet: i16,
    lists: Lists,
    /// Which of the stock each line of its list is.
    shown: Vec<usize>,
    stock_lines: Vec<Line>,
    queue_lines: Vec<Line>,
    times: Vec<Eta>,
    diamond: Rect,
    asked: Option<Asked>,
}

impl ProductionDialog {
    #[must_use]
    pub fn new(world: &World, planet: i16) -> Option<Self> {
        let game = &world.session.as_ref()?.game;
        game.planet(planet).filter(|p| game.is_mine(p))?;
        let mut form = Form::new(&world.art.pack().dialog(TEMPLATE).ok()?);
        form.size = SIZE;
        // The original leaves it to Windows what the buttons stand on.
        form.paper = HILITE;
        arrange(&mut form);
        let several = game.own_planets().nth(1).is_some();
        form.enable(PREV, several);
        form.enable(NEXT, several);
        let line = Font::Arial8.height();
        let top = SIZE.height - (5 * line / 2 + 12);
        let mut dialog = Self {
            form,
            planet,
            lists: Lists::default(),
            shown: Vec::new(),
            stock_lines: Vec::new(),
            queue_lines: Vec::new(),
            times: Vec::new(),
            diamond: Rect::new(6, top, 6 + line, top + (line | 1)),
            asked: None,
        };
        dialog.load(world);
        Some(dialog)
    }

    fn load(&mut self, world: &World) {
        let Some(session) = &world.session else {
            return;
        };
        let game = &session.game;
        let Some(planet) = game.planet(self.planet) else {
            return;
        };
        let who = Builder::player(game.player()).in_tutorial(game.state.tutorial);
        let stock = inventory(planet, &who, game.designs(), &[]);
        self.lists = Lists::new(stock, planet.queue.clone());
        self.form.check(LEFTOVER, planet.no_research);
        self.fill_stock(world, Some(0));
        let built_once = |entry: &QueueItem| !entry.is_auto();
        let last = self.lists.queue.iter().rposition(built_once);
        self.fill_queue(world, Some(last.map_or(0, |at| at + 1)));
    }

    /// The planet as it would be with the queue and the box as they are here.
    fn planned(&self, game: &Game) -> Option<Planet> {
        let mut planet = game.planet(self.planet)?.clone();
        planet.queue.clone_from(&self.lists.queue);
        planet.no_research = self.form.is_checked(LEFTOVER);
        Some(planet)
    }

    fn fill_stock(&mut self, world: &World, selected: Option<usize>) {
        let Some(session) = &world.session else {
            return;
        };
        let game = &session.game;
        let Some(planet) = game.planet(self.planet) else {
            return;
        };
        let left = |at: &usize| self.lists.stock[*at].count > 0;
        self.shown = (0..self.lists.stock.len()).filter(left).collect();
        let lines = self.shown.iter().map(|at| {
            let row = &self.lists.stock[*at];
            let mark = match (row.ship, row.item < u16::from(FIRST_STARBASE_SLOT)) {
                (true, true) => EtaMark::AllNextYear,
                (true, false) => EtaMark::FirstNextYear,
                (false, _) => EtaMark::Ordinary,
            };
            let mut name = name(world, game, planet, row.item, row.ship);
            if row.auto {
                name.push_str(" (Auto Build)");
            }
            Line {
                mark,
                auto: row.auto,
                name,
                amount: String::new(),
            }
        });
        self.stock_lines = lines.collect();
        refill(&mut self.form, STOCK, &self.stock_lines, selected);
    }

    fn fill_queue(&mut self, world: &World, selected: Option<usize>) {
        let Some(session) = &world.session else {
            return;
        };
        let game = &session.game;
        let Some(planet) = self.planned(game) else {
            return;
        };
        let top = if self.lists.queue.is_empty() {
            QUEUE_EMPTY
        } else {
            TOP_OF_QUEUE
        };
        let top = Line {
            mark: EtaMark::Ordinary,
            auto: false,
            name: world.text(top).trim_start().to_string(),
            amount: String::new(),
        };
        let items = 0..self.lists.queue.len();
        self.times = items.clone().map(|i| estimate(game, &planet, i)).collect();
        let lines = items.map(|i| queue_line(world, game, &planet, i));
        self.queue_lines = std::iter::once(top).chain(lines).collect();
        refill(&mut self.form, QUEUE, &self.queue_lines, selected);
    }

    fn stock_selected(&self) -> Option<usize> {
        self.shown.get(self.form.selected(STOCK)?).copied()
    }

    /// The item of the queue that is selected, which the line at its top is not.
    fn queue_selected(&self) -> Option<usize> {
        self.form.selected(QUEUE)?.checked_sub(1)
    }

    fn add(&mut self, mods: Mods, world: &World) {
        let Some(source) = self.stock_selected() else {
            return;
        };
        let line = self.form.selected(QUEUE);
        let Some(at) = self.lists.add(source, many(mods), line) else {
            return;
        };
        if self.lists.stock[source].count == 0 {
            self.fill_stock(world, None);
        }
        self.fill_queue(world, Some(at + 1));
    }

    fn remove(&mut self, mods: Mods, world: &World) {
        let Some(at) = self.queue_selected() else {
            return;
        };
        let (line, back) = self.lists.remove(at, many(mods));
        self.fill_queue(world, line);
        if back {
            self.fill_stock(world, None);
        }
    }

    fn clear(&mut self, world: &World) {
        self.lists.give_back();
        self.fill_queue(world, Some(0));
        self.fill_stock(world, Some(0));
    }

    fn shift(&mut self, down: bool, world: &World) {
        let moved = self
            .queue_selected()
            .and_then(|at| self.lists.shift(at, down));
        if let Some(at) = moved {
            self.fill_queue(world, Some(at + 1));
        }
    }

    /// Puts what a template builds in place of everything in the queue that is built as far as the
    /// planet has use for it. The original then takes the stock for fuller than it is, until the
    /// dialog is opened anew.
    fn apply(&mut self, slot: usize, world: &World) {
        let Some(session) = &world.session else {
            return;
        };
        let all = templates(world);
        let Some(template) = all.get(slot).and_then(|t| t.queue.as_ref()) else {
            return;
        };
        let kept = self.lists.queue.clone();
        self.lists.give_back();
        let trait_ = session.game.player().race.prt();
        self.lists.queue = apply_template(&kept, template, trait_);
        self.form.check(LEFTOVER, template.no_research);
        self.fill_queue(world, Some(0));
        self.fill_stock(world, Some(0));
    }

    /// Gives the planet the queue as it is here, if that is another one than it has.
    fn write(&self, world: &mut World) {
        let Some(session) = &mut world.session else {
            return;
        };
        let game = &mut session.game;
        let (Some(planet), Ok(id)) = (game.planet(self.planet), u16::try_from(self.planet)) else {
            return;
        };
        let leftover = self.form.is_checked(LEFTOVER);
        let target = |planet: Option<i16>| {
            let number = planet.and_then(|id| u16::try_from(id + 1).ok());
            number.unwrap_or(0)
        };
        let routing = PlanetRoutingOrder {
            planet_id: id,
            no_research: leftover,
            fling_target: target(planet.fling_dest),
            fling_warp: planet.fling_warp,
            route_target: target(planet.route_dest),
            reserved: 0,
        };
        let (queue_changed, box_changed) = (
            planet.queue != self.lists.queue,
            planet.no_research != leftover,
        );
        if queue_changed {
            let items = self
                .lists
                .queue
                .iter()
                .map(|entry| stars_formats::QueueItem {
                    count: u16::try_from(entry.count).unwrap_or(0),
                    item: entry.item,
                    class: if entry.ship {
                        QueueClass::Fleet
                    } else {
                        QueueClass::Planet
                    },
                    completion: u16::try_from(entry.completion).unwrap_or(0),
                });
            let record = ProductionQueueRecord {
                planet_id: Some(id),
                items: items.collect(),
            };
            game.give(LogRecord::production_queue(&record));
        }
        if box_changed {
            game.give(LogRecord::planet_routing(routing));
        }
    }

    /// Writes the queue and goes on to another of the player's planets.
    fn step(&mut self, forward: bool, with_dock: bool, world: &mut World) {
        self.write(world);
        let Some(session) = &mut world.session else {
            return;
        };
        // The report is sorted by name from Z to A until the settings say otherwise.
        let sort: i32 = world.settings.get(REPORT_SORT).unwrap_or(0);
        let ascending = sort & 0x100 != 0;
        self.planet = adjacent(&session.game, self.planet, forward, with_dock, ascending);
        session.show_planet(self.planet);
        self.load(world);
    }

    /// The menu of the templates there are, and a line to make them.
    fn menu(&mut self, world: &World, at: Point) -> Answer {
        let all = templates(world);
        let slots: Vec<usize> = (0..all.len())
            .filter(|slot| all[*slot].queue.is_some())
            .collect();
        let mut items: Vec<menu::Item> = (0..)
            .zip(&slots)
            .map(|(id, slot)| menu::Item::Command {
                id,
                text: all[*slot].name.replace('&', "&&"),
                enabled: true,
                checked: false,
            })
            .collect();
        items.push(menu::Item::Separator);
        items.push(menu::Item::Command {
            id: CUSTOMIZE_CHOSEN,
            text: world.text(CUSTOMIZE).to_string(),
            enabled: true,
            checked: false,
        });
        self.asked = Some(Asked::Menu(slots));
        PopupMenu::answer(items, at)
    }

    /// What one of what the selected line of a list builds takes, or all of them in the queue.
    fn costs(&self, game: &Game, list: u16) -> Option<[i64; 4]> {
        let planet = game.planet(self.planet)?;
        let (item, ship, count) = if list == STOCK {
            let row = &self.lists.stock[self.stock_selected()?];
            (row.item, row.ship, 1)
        } else {
            let entry = self.lists.queue[self.queue_selected()?];
            (entry.item, entry.ship, entry.count)
        };
        let who = Builder::player(game.player()).in_tutorial(game.state.tutorial);
        let one = if ship {
            design_cost_at(planet, game.designs(), usize::from(item), &who, &who)
        } else {
            item_cost(item, &who)
        };
        let one = one.unwrap_or_default();
        let [ironium, boranium, germanium] = one.minerals;
        Some([ironium, boranium, germanium, one.resources].map(|one| i64::from(one * count)))
    }

    /// The original leaves the names below the list of what can be built standing when nothing is
    /// selected there, and takes away only the numbers.
    fn draw_costs(&self, canvas: &mut Canvas, world: &World, game: &Game, list: u16) {
        let costs = self.costs(game, list);
        if costs.is_none() && list == QUEUE {
            return;
        }
        let (bold, plain) = (Font::Arial8Bold, Font::Arial8);
        let line = plain.height();
        let area = self.form.get(list).area;
        let mut y = area.bottom + 4;
        canvas.text(area.left, y, world.text(REQUIRED), bold, TEXT);
        let unit = world.text(KT);
        let right = area.right - 20 - plain.width(unit);
        let names = MINERALS.into_iter().chain([world.text(RESOURCES)]);
        let colors = [Color::BLUE, DARK_GREEN, Color::YELLOW, TEXT];
        for (i, (name, color)) in names.zip(colors).enumerate() {
            y += line;
            canvas.text(area.left + 20, y, name, bold, color);
            let Some(costs) = costs else {
                continue;
            };
            canvas.text_right(right - 2, y, &costs[i].to_string(), plain, TEXT);
            if i < MINERALS.len() {
                canvas.text(right, y, unit, plain, TEXT);
            }
        }
        if let Some(at) = self.queue_selected().filter(|_| list == QUEUE) {
            let entry = self.lists.queue[at];
            let done = fill(world.text(DONE), &[&entry.completion]);
            let text = format!("{done}{}", when(world, self.times[at], entry));
            canvas.text(area.left, y + 3 * line / 2, &text, bold, TEXT);
        }
    }

    fn act(&mut self, id: u16, what: What, input: &Input, world: &mut World) -> Answer {
        match (id, what) {
            (ADD, _) | (STOCK, What::Double) => self.add(input.mods, world),
            (REMOVE, _) | (QUEUE, What::Double) => self.remove(input.mods, world),
            (UP, _) => self.shift(false, world),
            (DOWN, _) => self.shift(true, world),
            (CLEAR, _) => self.clear(world),
            (LEFTOVER, _) => {
                let selected = self.form.selected(QUEUE);
                self.fill_queue(world, selected);
            }
            (PREV | NEXT, _) => self.step(id == NEXT, input.mods.shift, world),
            (OK, _) => {
                self.write(world);
                world.tutorial.did(Deed::QueueAccepted);
                return Answer::Close(Reply::Ok);
            }
            (CANCEL, _) => return Answer::Close(Reply::Cancel),
            (HELP, _) => return guide::open(world, Some(TOPIC)),
            _ => {}
        }
        Answer::Nothing
    }

    fn answer(&mut self, input: &Input, world: &mut World) -> Answer {
        if self.diamond.contains(input.at) {
            match input.event {
                Event::Press(Button::Left) | Event::Double(Button::Left) => {
                    return Popup::text(input.screen, world.text(HOW_TO_APPLY), NOTE);
                }
                Event::Press(Button::Right) => return self.menu(world, input.screen),
                _ => {}
            }
        }
        match self.form.handle(input) {
            Some(act) => self.act(act.id, act.what, input, world),
            None => Answer::Nothing,
        }
    }
}

/// Puts the controls where the original puts them when it opens the dialog.
fn arrange(form: &mut Form) {
    let Size { width, height } = form.size;
    let line = Font::Arial8.height();
    let button = 3 * line / 2;
    let foot = height - (button + 6);
    let right = 11 * width / 20 + 16;
    let step = (width - right) / 4;
    form.get_mut(LEFTOVER).area = Rect::at(6, foot, right - 12, button);
    for (i, id) in (0..).zip([PREV, NEXT, OK, CANCEL]) {
        form.get_mut(id).area = Rect::at(right + i * step, foot, step - 6, button);
    }
    let wide = step + 24;
    let middle = width / 2 - (wide - 6) / 2;
    let lists = height - 17 * line / 2 - 24;
    let (mut top, mut gap) = (8, (lists - 9 * line) / 5 + button - 3);
    if gap > 50 {
        top += (gap - 50) * 5 / 2;
        gap = 50;
    }
    for (i, id) in (0..).zip([ADD, REMOVE, UP, DOWN, CLEAR, HELP]) {
        form.get_mut(id).area = Rect::at(middle, top + i * gap, wide - 6, button);
    }
    // A list is as high as whole lines fit into it.
    let row = line + 2;
    let high = (lists - 2) / row * row + 2;
    for (id, left) in [(STOCK, 6), (QUEUE, middle + wide)] {
        form.get_mut(id).area = Rect::at(left, 6, middle - 12, high);
        let list = form.list_mut(id);
        (list.line, list.owner_drawn) = (row, true);
    }
}

/// Fills a list anew, from its top, as the original does.
fn refill(form: &mut Form, id: u16, lines: &[Line], selected: Option<usize>) {
    let texts = lines
        .iter()
        .map(|line| format!("{}     {}", line.sign(), line.name));
    form.list_mut(id).scroll.at = 0;
    form.fill(id, texts.collect(), selected);
}

impl Window for ProductionDialog {
    fn title(&self, world: &World) -> String {
        let name = world
            .session
            .as_ref()
            .map(|s| s.game.planet_name(self.planet));
        fill(world.text(TITLE), &[&name.unwrap_or("")])
    }

    fn size(&self) -> Size {
        self.form.size
    }

    fn place(&self, world: &World) -> Option<Point> {
        world.settings.place(PLACE)
    }

    fn moved(&mut self, corner: Point, world: &mut World) {
        world.settings.set_place(PLACE, corner);
    }

    fn draw(&mut self, canvas: &mut Canvas, world: &World) {
        let (stock, queue) = (&self.stock_lines, &self.queue_lines);
        self.form
            .draw_items(canvas, &mut |canvas: &mut Canvas, item: &Item| {
                let lines = if item.list == STOCK { stock } else { queue };
                if let Some(line) = lines.get(item.index) {
                    draw_line(canvas, item.area, line, item.selected, Font::Dialog);
                }
            });
        if let Some(session) = &world.session {
            self.draw_costs(canvas, world, &session.game, STOCK);
            self.draw_costs(canvas, world, &session.game, QUEUE);
        }
        diamond(canvas, self.diamond, Color::BLUE);
        let (x, y) = (self.diamond.right + 4, self.diamond.top);
        canvas.text(x, y, world.text(APPLY_TEMPLATE), Font::Arial8Bold, TEXT);
    }

    fn handle(&mut self, input: &Input, world: &mut World) -> Answer {
        let answer = self.answer(input, world);
        tutorial::watch(world, Dialog::Production, &answer);
        answer
    }

    fn reply(&mut self, reply: Reply, world: &mut World) -> Answer {
        match (self.asked.take(), reply) {
            (Some(Asked::Menu(_)), Reply::Number(chosen))
                if chosen == i32::from(CUSTOMIZE_CHOSEN) =>
            {
                let leftover = self.form.is_checked(LEFTOVER);
                let Some(dialog) = TemplatesDialog::new(world, &self.lists.queue, leftover) else {
                    return Answer::Nothing;
                };
                self.asked = Some(Asked::Customize);
                Answer::Open(Box::new(dialog))
            }
            (Some(Asked::Menu(slots)), Reply::Number(chosen)) => {
                let slot = usize::try_from(chosen).ok().and_then(|at| slots.get(at));
                if let Some(slot) = slot {
                    self.apply(*slot, world);
                }
                Answer::Nothing
            }
            _ => Answer::Nothing,
        }
    }

    fn pointer(&self, at: Point, _world: &World) -> Option<&'static str> {
        self.diamond.contains(at).then_some(pointer::HELP)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lists(stock: &[(u16, i32)], queue: &[(u16, i32)]) -> Lists {
        let row = |(item, count): &(u16, i32)| Available {
            item: *item,
            ship: false,
            count: *count,
            name: String::new(),
            auto: item::is_auto(*item),
        };
        let entry = |(item, count): &(u16, i32)| QueueItem {
            count: *count,
            item: *item,
            ship: false,
            completion: 0,
        };
        Lists::new(
            stock.iter().map(row).collect(),
            queue.iter().map(entry).collect(),
        )
    }

    fn counts(lists: &Lists) -> Vec<(u16, i32)> {
        let entries = lists.queue.iter();
        entries.map(|entry| (entry.item, entry.count)).collect()
    }

    #[test]
    fn a_queue_keeps_only_what_the_planet_can_build() {
        let lists = lists(&[(item::MINE, 5)], &[(item::MINE, 8), (item::FACTORY, 2)]);
        assert_eq!(counts(&lists), [(item::MINE, 5)]);
        assert_eq!(lists.stock[0].count, 0);
    }

    #[test]
    fn items_go_below_the_selected_line_or_join_their_kind() {
        let stock = [(item::MINE, 50), (item::FACTORY, UNLIMITED)];
        let mut lists = lists(&stock, &[(item::FACTORY, 3)]);
        assert_eq!(lists.add(0, 10, Some(0)), Some(0), "below the top line");
        assert_eq!(lists.add(1, 1, Some(1)), Some(1), "to its kind below");
        assert_eq!(lists.add(0, 100, None), Some(2), "at the end");
        let queue = [(item::MINE, 10), (item::FACTORY, 4), (item::MINE, 40)];
        assert_eq!(counts(&lists), queue);
        assert_eq!((lists.stock[0].count, lists.stock[1].count), (0, UNLIMITED));
    }

    #[test]
    fn a_queue_takes_forty_kinds_and_1020_of_one() {
        let mut lists = lists(
            &[(item::ALCHEMY, UNLIMITED), (item::AUTO_ALCHEMY, UNLIMITED)],
            &[],
        );
        assert_eq!(lists.add(0, MOST, None), Some(0));
        assert_eq!(lists.add(0, MOST, None), Some(0));
        assert_eq!(lists.add(1, 100, None), Some(1));
        assert_eq!(lists.add(1, 100, None), Some(1));
        assert_eq!(
            counts(&lists),
            [(item::ALCHEMY, MOST), (item::AUTO_ALCHEMY, 1)]
        );
        lists.queue.resize(LONGEST, lists.queue[0]);
        assert_eq!(lists.add(1, 1, Some(9)), None);
    }

    #[test]
    fn what_is_removed_goes_back_to_the_stock() {
        let mut lists = lists(&[(item::MINE, 12)], &[(item::MINE, 12)]);
        lists.queue.push(QueueItem {
            item: item::AUTO_ALCHEMY,
            ..lists.queue[0]
        });
        assert_eq!(lists.remove(0, 10), (Some(1), true));
        assert_eq!(lists.remove(1, 1), (Some(1), false), "alchemy goes whole");
        assert_eq!(lists.remove(0, 10), (None, false));
        assert!(lists.queue.is_empty());
        assert_eq!(lists.stock[0].count, 12);
    }

    #[test]
    fn items_move_within_the_queue_only() {
        let mut lists = lists(&[(item::MINE, 9), (item::FACTORY, 9)], &[(item::MINE, 1)]);
        lists.add(1, 1, None);
        assert_eq!(lists.shift(0, false), None);
        assert_eq!(lists.shift(1, true), None);
        assert_eq!(lists.shift(0, true), Some(1));
        assert_eq!(counts(&lists), [(item::FACTORY, 1), (item::MINE, 1)]);
    }
}
