//! The reports: planets, fleets, others' fleets and battles, in a sizable window of sortable columns.

mod battles;
mod columns;
mod fleets;
mod others;
mod planets;

pub use columns::{count_text, Kind};
pub use fleets::{destination, eta, location, space, stays, task_name};
pub use others::ships_of;
pub use planets::{coverage_text, queue_line, queue_top};

use std::cmp::Ordering;

use self::columns::Cell;
use crate::game::Game;
use crate::gfx::{Canvas, Font, Point, Rect, Size, SCREEN};
use crate::input::{Button, Event, Input, Key as Pressed};
use crate::main_window::{
    industry_note, object_at, open_starbase_note, people_note, report_mineral_note, resources_note,
    ships_note,
};
use crate::part;
use crate::tutorial::{self, Deed, Dialog};
use crate::view::{Object, View, Wanted};
use crate::win::look::{thin_frame, BAR, FACE, SHADOW, TEXT};
use crate::win::menu::Item;
use crate::win::popup::PopupMenu;
use crate::win::scroll::Scroll;
use crate::win::{Answer, Frame, Reply, Window};
use crate::world::{Session, Settings, Wish, World};

/// How high the header and each row are: a line of Arial 8 and its rules.
const ROW: i32 = 18;
/// Where the header begins, and the rows below it.
const TOP: i32 = 2;
const ROWS_TOP: i32 = TOP + ROW;
/// What a window's height holds besides rows.
const SPARE: i32 = 36;
/// The frame of the window around what it shows: 4 at the sides and below, the title and 5 above.
const FRAME: Size = Size::new(8, 27);
const FIRST_SIZE: Size = Size::new(600, 400);
const LEAST: Size = Size::new(300, 220);
/// How many columns a page of the bar below moves.
const COLUMN_PAGE: i32 = 3;
/// How many rows a notch of the wheel moves.
const WHEEL_ROWS: i32 = 3;
/// The name of a column's menu lines: sort, reverse sort, hide and show, with the column's name.
const SORT: u16 = 0x45c;
const REVERSE: u16 = 0x45d;
const HIDE: u16 = 0x45e;
const COLUMN: u16 = 0x45f;
const SHOW: u16 = 0x460;
/// The last line of a menu that sorts by one mineral: by all of them together.
const WEIGHTED_AVERAGE: &str = "Weighted Average";
/// The minerals those menus name, and colonists for what a fleet holds.
const MINERALS: [&str; 4] = ["Ironium", "Boranium", "Germanium", "Colonists"];
/// The names of what the original's settings file keeps of each report.
const WINDOW_NAMES: [u16; 4] = [0x0b1, 0x0b2, 0x0b3, 0x0b4];
const FIELD_NAMES: [u16; 4] = [0x0b5, 0x0b7, 0x0b9, 0x0bb];
const SORT_NAMES: [u16; 4] = [0x0b6, 0x0b8, 0x0ba, 0x0bc];
/// The report on the player's fleets as the tutorial has it: by the column after the names, upwards.
pub const FIRST_COLUMN_UPWARDS: i32 = 0x101;
/// What a line of a column's menu answers with.
const SORT_UP: i32 = 1000;
const SORT_DOWN: i32 = 2000;
const HIDE_COLUMN: i32 = 3000;
const SHOW_COLUMN: i32 = 4000;

/// What a report remembers between openings.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Memory {
    /// A bit for each column that is shown.
    visible: u32,
    sort: usize,
    ascending: bool,
    /// Which mineral a column of several sorts by, or one past them for all together.
    mineral: usize,
    /// The first column after the first that is shown: the bar below scrolls to it.
    first_column: usize,
    first_row: usize,
    /// Where the frame was left, or (-1, -1) for the middle of the screen.
    place: Point,
    /// The frame's size.
    size: Size,
}

/// The sort before the one in force, which breaks its ties; the reports share it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Previous {
    sort: Option<usize>,
    mineral: usize,
    ascending: bool,
}

fn index(kind: Kind) -> usize {
    Kind::ALL.iter().position(|k| *k == kind).unwrap_or(0)
}

/// The setting that keeps how a report is sorted: the column, and 0x100 for upwards.
#[must_use]
pub fn sort_setting(kind: Kind, world: &World) -> String {
    world.text(SORT_NAMES[index(kind)]).to_string()
}

impl Memory {
    fn load(kind: Kind, world: &World) -> Self {
        let settings = &world.settings;
        let name = |ids: [u16; 4]| world.text(ids[index(kind)]).to_string();
        let own = |what: &str| format!("Report{}{what}", kind.setting());
        let sort: i32 = settings.get(&sort_setting(kind, world)).unwrap_or(0);
        let (place, size) = settings
            .window(&name(WINDOW_NAMES))
            .unwrap_or((Point::new(-1, -1), FIRST_SIZE));
        Self {
            visible: settings
                .get::<i64>(&name(FIELD_NAMES))
                .map_or(u32::MAX, |v| v as u32),
            sort: usize::try_from(sort & 0xff).unwrap_or(0),
            ascending: sort & 0x100 != 0,
            mineral: settings.get(&own("Sub")).unwrap_or(0),
            first_column: settings.get(&own("First")).unwrap_or(1).max(1),
            first_row: settings.get(&own("Row")).unwrap_or(0),
            place,
            size,
        }
    }

    fn save(&self, kind: Kind, world: &mut World) {
        let names = |ids: [u16; 4]| world.text(ids[index(kind)]).to_string();
        let (window, fields) = (names(WINDOW_NAMES), names(FIELD_NAMES));
        let own = |what: &str| format!("Report{}{what}", kind.setting());
        self.save_sort(kind, world);
        let settings = &mut world.settings;
        settings.keep_window(&window, self.place, self.size);
        settings.set(&fields, i64::from(self.visible & 0xffff));
        settings.set(&own("First"), self.first_column);
        settings.set(&own("Row"), self.first_row);
    }

    /// Keeps the column and direction of the sort, and its mineral.
    fn save_sort(&self, kind: Kind, world: &mut World) {
        let sort = sort_setting(kind, world);
        let sort_word = i32::try_from(self.sort).unwrap_or(0) | (i32::from(self.ascending) << 8);
        world.settings.set(&sort, sort_word);
        let own = format!("Report{}Sub", kind.setting());
        world.settings.set(&own, self.mineral);
    }

    fn shows(&self, column: usize) -> bool {
        column < 32 && self.visible & (1 << column) != 0
    }
}

impl Previous {
    fn load(settings: &Settings) -> Self {
        let text: String = settings.get("ReportSortPrev").unwrap_or_default();
        let mut parts = text.split(' ').filter_map(|p| p.parse::<i32>().ok());
        let sort = parts.next().and_then(|s| usize::try_from(s).ok());
        Self {
            sort,
            mineral: parts
                .next()
                .and_then(|m| usize::try_from(m).ok())
                .unwrap_or(0),
            ascending: parts.next().unwrap_or(1) != 0,
        }
    }

    fn save(self, settings: &mut Settings) {
        let sort = self.sort.map_or(-1, |s| i64::try_from(s).unwrap_or(0));
        let text = format!("{sort} {} {}", self.mineral, u8::from(self.ascending));
        settings.set("ReportSortPrev", text);
    }
}

/// What a report lists, in the order the player last sorted it by, whether it is open or not: Prev
/// and Next go through it too.
#[must_use]
pub fn in_order(world: &World, kind: Kind) -> Vec<u32> {
    let Some(session) = &world.session else {
        return Vec::new();
    };
    let memory = Memory::load(kind, world);
    let previous = Previous::load(&world.settings);
    sorted(kind, &memory, previous, &session.game, world)
}

/// What a report lists, in the order of the game's file.
fn list(kind: Kind, game: &Game) -> Vec<u32> {
    match kind {
        Kind::Planets => planets::rows(game),
        Kind::Fleets => fleets::rows(game),
        Kind::Others => others::rows(game),
        Kind::Battles => battles::rows(game),
    }
}

/// What a report lists, in the order of its sort, and of the sort before it where that leaves rows
/// equal.
fn sorted(kind: Kind, now: &Memory, before: Previous, game: &Game, world: &World) -> Vec<u32> {
    let art = &world.art;
    let key = |row: u32, column: usize, mineral: usize| match kind {
        Kind::Planets => planets::key(game, art, row, column, mineral),
        Kind::Fleets => fleets::key(game, art, row, column, mineral),
        Kind::Others => others::key(game, art, row, column),
        Kind::Battles => battles::key(game, art, row, column),
    };
    let compare = |a: u32, b: u32, column: usize, mineral: usize, ascending: bool| {
        let order = key(a, column, mineral).compare(&key(b, column, mineral));
        if ascending {
            order
        } else {
            order.reverse()
        }
    };
    let another = |sort: &usize| *sort != now.sort || before.mineral != now.mineral;
    let before_it = before.sort.filter(another);
    let mut rows = list(kind, game);
    rows.sort_by(|a, b| {
        let first = compare(*a, *b, now.sort, now.mineral, now.ascending);
        first.then_with(|| {
            before_it.map_or(Ordering::Equal, |sort| {
                compare(*a, *b, sort, before.mineral, before.ascending)
            })
        })
    });
    rows
}

/// Which bar of the window the mouse is held on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Bar {
    Rows,
    Columns,
}

pub struct ReportWindow {
    kind: Kind,
    memory: Memory,
    previous: Previous,
    /// What is inside the frame.
    size: Size,
    /// How wide each column is.
    widths: Vec<i32>,
    /// What the report lists, in order: planet ids, fleet words or battle numbers.
    rows: Vec<u32>,
    /// How many rows fit.
    shown: usize,
    rows_bar: Scroll,
    columns_bar: Scroll,
    held: Option<Bar>,
    /// The column whose menu is open.
    menu: Option<usize>,
}

impl ReportWindow {
    /// Nothing when no game is open.
    #[must_use]
    pub fn new(world: &mut World, kind: Kind) -> Option<Self> {
        world.report = Some(kind);
        let session = world.session.as_ref()?;
        let text = |id: u16| world.text(id).to_string();
        let widths = (0..kind.columns())
            .map(|column| kind.width(column, &text))
            .collect();
        let memory = Memory::load(kind, world);
        let mut window = Self {
            kind,
            size: Size::new(
                memory.size.width - FRAME.width,
                memory.size.height - FRAME.height,
            ),
            memory,
            previous: Previous::load(&world.settings),
            widths,
            rows: Vec::new(),
            shown: 0,
            rows_bar: Scroll::default(),
            columns_bar: Scroll::default(),
            held: None,
            menu: None,
        };
        window.sort(&session.game, world);
        window.fit();
        Some(window)
    }

    fn cell(&self, game: &Game, world: &World, view: &View, row: u32, column: usize) -> Cell {
        let art = &world.art;
        match self.kind {
            Kind::Planets => planets::cell(game, art, view, row, column),
            Kind::Fleets => fleets::cell(game, art, view, row, column),
            Kind::Others => others::cell(game, art, view, row, column),
            Kind::Battles => battles::cell(game, art, view, row, column),
        }
    }

    /// Lists what the report shows anew, in order.
    fn sort(&mut self, game: &Game, world: &World) {
        self.rows = sorted(self.kind, &self.memory, self.previous, game, world);
    }

    /// Takes up a sort the player chose, remembering the one before.
    fn sort_by(&mut self, column: usize, ascending: bool, mineral: usize, world: &mut World) {
        self.previous = Previous {
            sort: Some(self.memory.sort),
            mineral: self.memory.mineral,
            ascending: self.memory.ascending,
        };
        self.memory.sort = column;
        self.memory.ascending = ascending;
        self.memory.mineral = mineral;
        if let Some(session) = &world.session {
            self.sort(&session.game, world);
        }
        // The command pane's Prev and Next walk through the sort at once, open report or not.
        self.memory.save_sort(self.kind, world);
        self.previous.save(&mut world.settings);
    }

    /// The columns drawn, from left to right.
    fn columns(&self) -> impl Iterator<Item = usize> + '_ {
        let first = self.memory.first_column;
        (0..self.kind.columns()).filter(move |c| self.memory.shows(*c) && (*c == 0 || *c >= first))
    }

    /// Where the columns drawn begin, with their widths.
    fn places(&self) -> impl Iterator<Item = (usize, i32, i32)> + '_ {
        let mut x = TOP;
        self.columns().map(move |column| {
            let place = (column, x, self.widths[column]);
            x += self.widths[column];
            place
        })
    }

    /// Fits the rows and columns to the window, as it is sized now.
    fn fit(&mut self) {
        let fit = usize::try_from((self.size.height - SPARE) / ROW).unwrap_or(0);
        self.shown = fit.min(self.rows.len());
        if self.shown >= self.rows.len() {
            self.memory.first_row = 0;
        } else {
            self.memory.first_row = self.memory.first_row.min(self.rows.len() - self.shown);
        }
        self.rows_bar.total = i32::try_from(self.rows.len()).unwrap_or(0);
        self.rows_bar.shown = i32::try_from(self.shown).unwrap_or(0);
        self.rows_bar
            .go(i32::try_from(self.memory.first_row).unwrap_or(0));
        self.fit_columns();
    }

    /// Works out how far the bar below can go. The last column is measured by the showing of the
    /// one after it, as the original does; with every column shown that makes no difference.
    fn fit_columns(&mut self) {
        let mut room = self.size.width - self.widths[0] - TOP - 2 - BAR;
        let (mut skipped, mut hidden) = (0, 0);
        for column in (1..self.kind.columns()).rev() {
            if !self.memory.shows(column + 1) {
                continue;
            }
            if column < self.memory.first_column {
                skipped += 1;
            }
            room -= self.widths[column];
            if room < 0 {
                hidden += 1;
            }
        }
        if hidden == 0 || skipped > hidden {
            skipped = 0;
            self.memory.first_column = 1;
        }
        self.columns_bar.total = hidden + COLUMN_PAGE + 1;
        self.columns_bar.shown = COLUMN_PAGE + 1;
        self.columns_bar.go(skipped);
    }

    /// The first column after the first the bar below has scrolled to.
    fn scrolled_column(&self) -> usize {
        let mut left = self.columns_bar.at;
        let mut column = 1;
        while column < self.kind.columns() && (!self.memory.shows(column) || left > 0) {
            if self.memory.shows(column) {
                left -= 1;
            }
            column += 1;
        }
        column
    }

    fn shows_rows_bar(&self) -> bool {
        self.shown < self.rows.len()
    }

    fn shows_columns_bar(&self) -> bool {
        self.columns_bar.furthest() > 0
    }

    fn rows_bar_area(&self) -> Rect {
        let height = ROW * i32::try_from(self.shown).unwrap_or(0) + 1;
        Rect::at(self.size.width - BAR, ROWS_TOP, BAR, height)
    }

    fn columns_bar_area(&self) -> Rect {
        let left = self.widths[0] + TOP;
        let top = ROWS_TOP + ROW * i32::try_from(self.shown).unwrap_or(0) + 1;
        Rect::at(left, top, self.size.width - BAR - left, BAR)
    }

    fn title_text(&self, world: &World) -> String {
        let count = world.session.as_ref().map_or(0, |s| self.count(&s.game));
        let plural = if count == 1 { ' ' } else { 's' };
        world
            .text(self.kind.title())
            .replacen("%d", &count.to_string(), 1)
            .replacen("%c", &plural.to_string(), 1)
    }

    /// How many things the title counts: a planet of the player's counts whatever is known of it.
    fn count(&self, game: &Game) -> usize {
        match self.kind {
            Kind::Planets => game.own_planets().count(),
            _ => self.rows.len(),
        }
    }

    fn draw_header(&self, canvas: &mut Canvas, world: &World) {
        let font = Font::Arial8Bold;
        for (column, x, width) in self.places() {
            let area = Rect::new(x, TOP, x + width - 1, TOP + ROW);
            thin_frame(canvas, area, false);
            let title = world.text(self.kind.header(column));
            if column == 0 {
                canvas.text(area.left + 3, area.top + 2, title, font, TEXT);
            } else {
                let middle = area.left + area.width() / 2;
                let x = middle - font.width(title) / 2;
                canvas.text(x, area.top + 2, title, font, TEXT);
            }
        }
    }

    fn draw_rows(&self, canvas: &mut Canvas, world: &World) {
        let Some(session) = &world.session else {
            return;
        };
        let (game, view) = (&session.game, &session.view);
        let last = (self.memory.first_row + self.shown).min(self.rows.len());
        for (k, row) in self.rows[self.memory.first_row..last].iter().enumerate() {
            let y = ROWS_TOP + ROW * i32::try_from(k).unwrap_or(0);
            canvas.fill(Rect::at(TOP, y, 1, ROW), SHADOW);
            for (column, x, width) in self.places() {
                canvas.fill(Rect::at(x + width - 1, y, 1, ROW), SHADOW);
                canvas.fill(Rect::at(x, y + ROW, width, 1), SHADOW);
                let area = Rect::new(x + 2, y + 2, x + width - 3, y + ROW - 1);
                self.cell(game, world, view, *row, column)
                    .draw(canvas, area);
            }
        }
    }

    /// Which row and column a point is on: the header is row none.
    fn hit(&self, at: Point) -> Option<(Option<usize>, usize)> {
        if at.y < TOP || at.x < TOP {
            return None;
        }
        let row = if at.y < ROWS_TOP {
            None
        } else {
            let k = usize::try_from((at.y - ROWS_TOP) / ROW).ok()?;
            if k >= self.shown {
                return None;
            }
            Some(self.memory.first_row + k)
        };
        let (column, _, _) = self.places().find(|(_, x, width)| x + width > at.x)?;
        Some((row, column))
    }

    /// The menu of a column's header.
    fn open_menu(&mut self, column: usize, at: Point, world: &World) -> Answer {
        let text = |id: u16| world.text(id).to_string();
        let name = text(self.kind.header(column));
        let line = |id: i32, label: String| Item::Command {
            id: u16::try_from(id).unwrap_or(0),
            text: label,
            enabled: true,
            checked: false,
        };
        let mut items = Vec::new();
        for (first, reverse) in [(SORT_UP, SORT), (SORT_DOWN, REVERSE)] {
            let label = format!("{}{name}", text(reverse));
            match self.kind.minerals(column) {
                None => items.push(line(first, label)),
                Some(count) => {
                    let mut minerals: Vec<Item> = (0..count)
                        .map(|m| line(first + i32::try_from(m).unwrap_or(0), MINERALS[m].into()))
                        .collect();
                    minerals.push(Item::Separator);
                    let all = first + i32::try_from(count).unwrap_or(0);
                    minerals.push(line(all, WEIGHTED_AVERAGE.into()));
                    items.push(Item::Menu {
                        text: label,
                        items: minerals,
                        checked: false,
                    });
                }
            }
        }
        if column > 0 {
            items.push(Item::Separator);
            let label = format!("{}{name}{}", text(HIDE), text(COLUMN));
            items.push(line(HIDE_COLUMN, label));
        }
        let hidden: Vec<usize> = (0..self.kind.columns())
            .filter(|c| !self.memory.shows(*c))
            .collect();
        if !hidden.is_empty() {
            items.push(Item::Separator);
            for c in hidden {
                let label = format!(
                    "{}{}{}",
                    text(SHOW),
                    text(self.kind.header(c)),
                    text(COLUMN)
                );
                items.push(line(SHOW_COLUMN + i32::try_from(c).unwrap_or(0), label));
            }
        }
        self.menu = Some(column);
        PopupMenu::answer(items, at)
    }

    /// Does what a line of a column's menu says.
    fn chose(&mut self, column: usize, id: i32, world: &mut World) {
        match id {
            SORT_UP..SORT_DOWN | SORT_DOWN..HIDE_COLUMN => {
                let reverse = id >= SORT_DOWN;
                let mineral = usize::try_from(id % 1000).unwrap_or(0);
                // The original works the direction out from the line's place in a flat list,
                // where the fourth mineral pushes the last line of the fleets' first menu past it.
                let misplaced = self.kind == Kind::Fleets && mineral == 4;
                self.sort_by(column, !reverse && !misplaced, mineral, world);
            }
            HIDE_COLUMN => {
                self.memory.visible &= !(1 << column);
                self.fit_columns();
            }
            SHOW_COLUMN.. => {
                self.memory.visible |= 1 << (id - SHOW_COLUMN);
                self.fit_columns();
            }
            _ => {}
        }
        self.memory.save(self.kind, world);
    }

    /// What a press on a row does: it selects what the row is about, and more for some columns.
    /// The rows of planets do nothing while the production dialog is open, nor those of fleets
    /// while cargo or ships are moved: the original only beeps then.
    /// `x` is where the press was across the window, `pointer` where it was on the screen.
    fn click(
        &mut self,
        (row, column): (usize, usize),
        x: i32,
        pointer: Point,
        world: &mut World,
    ) -> Answer {
        let stopped = match self.kind {
            Kind::Planets => world.producing,
            Kind::Fleets | Kind::Others => world.transferring,
            Kind::Battles => false,
        };
        if stopped {
            world.wishes.push(Wish::Beep);
            return Answer::Nothing;
        }
        let (Some(session), Some(id)) = (&mut world.session, self.rows.get(row).copied()) else {
            return Answer::Nothing;
        };
        match self.kind {
            Kind::Planets => {
                let id = i16::try_from(id).unwrap_or(-1);
                session.show_planet(id);
                return self.planet_cell(id, column, x, pointer, world);
            }
            Kind::Fleets => {
                let word = u16::try_from(id).unwrap_or(0);
                session.show_fleet(word);
                return Self::fleet_cell(word, column, pointer, world);
            }
            Kind::Others => {
                let (game, view) = (&session.game, &mut session.view);
                let word = u16::try_from(id).unwrap_or(0);
                view.selected = Object::Fleet(word);
                view.reveal = game.fleet(word).map(|fleet| fleet.position);
                world.others_row = Some(row);
            }
            Kind::Battles => {
                let (game, view) = (&session.game, &mut session.view);
                let Some(battle) = game.battles.get(usize::try_from(id).unwrap_or(0)) else {
                    return Answer::Nothing;
                };
                if battles::is_selected(game, view, battle) {
                    let index = usize::try_from(id).unwrap_or(0);
                    return ask(Wanted::Recording(index), world);
                }
                let (_, at) = battles::place(battle);
                view.selected = object_at(game, view, at);
                view.center = at;
            }
        }
        Answer::Nothing
    }

    /// What a cell of a planet's row opens for as long as the button is held, or for good.
    fn planet_cell(
        &self,
        id: i16,
        column: usize,
        x: i32,
        pointer: Point,
        world: &mut World,
    ) -> Answer {
        if column == planets::PRODUCTION {
            return ask(Wanted::Production, world);
        }
        let world = &*world;
        let game = world.session.as_ref().map(|session| &session.game);
        let Some((game, planet)) = game.and_then(|game| Some((game, game.planet(id)?))) else {
            return Answer::Nothing;
        };
        match column {
            // The dot of a starbase stands in the last pixels of the name.
            planets::NAME if x > self.widths[planets::NAME] - 8 => {
                open_starbase_note(world, planet, pointer)
            }
            planets::STARBASE => open_starbase_note(world, planet, pointer),
            planets::POPULATION | planets::VALUE => people_note(world, game, planet, pointer),
            planets::MINES => industry_note(world, game, planet, false, pointer),
            planets::FACTORIES => industry_note(world, game, planet, true, pointer),
            planets::DEFENSES if planet.defenses > 0 => {
                let (category, item) = part::best_defense(game.player());
                part::popup(world, category, item, pointer)
            }
            planets::MINERALS | planets::MINING_RATE | planets::CONCENTRATIONS => {
                let mut places = self.places();
                let left = places
                    .find(|place| place.0 == column)
                    .map_or(0, |place| place.1);
                let kind = third(self.widths[column], x - left);
                report_mineral_note(world, game, planet, kind, pointer)
            }
            planets::RESOURCES => resources_note(world, game, planet, pointer),
            _ => Answer::Nothing,
        }
    }

    /// The same for a fleet's row.
    fn fleet_cell(word: u16, column: usize, pointer: Point, world: &mut World) -> Answer {
        match column {
            fleets::DESTINATION | fleets::ETA | fleets::TASK => {
                if let Some(session) = &mut world.session {
                    show_next_waypoint(session, word);
                }
                Answer::Nothing
            }
            fleets::FUEL | fleets::CARGO => ask(Wanted::Cargo, world),
            fleets::COMPOSITION => {
                let game = world.session.as_ref().map(|session| &session.game);
                let fleet = game.and_then(|game| Some((game, game.fleet(word)?)));
                fleet.map_or(Answer::Nothing, |(game, fleet)| {
                    ships_note(world, game, fleet, pointer)
                })
            }
            _ => Answer::Nothing,
        }
    }

    /// Hands the mouse to a bar, and takes up where it went.
    fn scroll(&mut self, bar: Bar, input: &Input) {
        let moved = match bar {
            Bar::Rows => self.rows_bar.handle(input, self.rows_bar_area()),
            Bar::Columns => self.columns_bar.handle(input, self.columns_bar_area()),
        };
        let held = match bar {
            Bar::Rows => self.rows_bar.is_held(),
            Bar::Columns => self.columns_bar.is_held(),
        };
        self.held = held.then_some(bar);
        if moved {
            self.memory.first_row = usize::try_from(self.rows_bar.at).unwrap_or(0);
            self.memory.first_column = self.scrolled_column();
        }
    }

    fn wheel(&mut self, notches: i32, shift: bool) {
        if shift {
            self.columns_bar.go(self.columns_bar.at + notches);
        } else {
            self.rows_bar.go(self.rows_bar.at + notches * WHEEL_ROWS);
        }
        self.memory.first_row = usize::try_from(self.rows_bar.at).unwrap_or(0);
        self.memory.first_column = self.scrolled_column();
    }

    /// Keeps up with the game: a report lists what there is now.
    fn refresh(&mut self, world: &World) {
        let Some(session) = &world.session else {
            return;
        };
        if list(self.kind, &session.game) != self.unsorted() {
            self.sort(&session.game, world);
            self.fit();
        }
    }

    /// The rows in the order the game lists them.
    fn unsorted(&self) -> Vec<u32> {
        let mut rows = self.rows.clone();
        rows.sort_unstable();
        rows
    }

    fn close(&mut self, world: &mut World) -> Answer {
        self.memory.save(self.kind, world);
        world.report = None;
        Answer::Close(Reply::Cancel)
    }
}

/// Has the main window show where a fleet goes next, if it goes anywhere: its second waypoint.
fn show_next_waypoint(session: &mut Session, word: u16) {
    let (game, view) = (&session.game, &mut session.view);
    let going = game.fleet(word).filter(|fleet| !stays(fleet));
    if let Some(next) = going.and_then(|fleet| fleet.waypoints.get(1)) {
        view.waypoint = 1;
        view.selected = match object_at(game, view, next.position) {
            Object::Planet(id) => Object::Planet(id),
            _ => Object::Space(next.position),
        };
        view.reveal = Some(next.position);
    }
}

/// Leaves word for the tiles of the main window, which open the dialog as their own buttons do.
fn ask(wanted: Wanted, world: &mut World) -> Answer {
    let Some(session) = &mut world.session else {
        return Answer::Nothing;
    };
    session.view.wanted = Some(wanted);
    Answer::Wake
}

/// Which of its three minerals a place in a cell is on, this far from the left of a cell this wide.
fn third(width: i32, from_left: i32) -> usize {
    (1..=2).filter(|part| part * width / 3 <= from_left).count()
}

/// Selects the fleet below or above the one chosen last in the report of others' fleets, while that
/// report is open.
pub fn next_of_others(world: &mut World, below: bool) {
    if world.report != Some(Kind::Others) {
        return;
    }
    let Some(mut report) = ReportWindow::new(world, Kind::Others) else {
        return;
    };
    if let Some(row) = next_row(world.others_row, below, report.rows.len()) {
        report.click((row, 0), 0, Point::default(), world);
    }
}

/// The row below or above another, and past either end the one at the other.
fn next_row(chosen: Option<usize>, below: bool, count: usize) -> Option<usize> {
    let last = count.checked_sub(1)?;
    let row = match (chosen, below) {
        (None, true) => 0,
        (None | Some(0), false) => last,
        (Some(row), true) => row + 1,
        (Some(row), false) => row - 1,
    };
    Some(if row > last { 0 } else { row })
}

impl ReportWindow {
    fn tell_tutorial(&self, world: &mut World, answer: &Answer) {
        let number = |at: usize| i16::try_from(at).unwrap_or(0);
        let memory = &self.memory;
        world.tutorial.did(Deed::ReportSorted(
            number(memory.sort),
            memory.ascending,
            number(memory.mineral),
        ));
        tutorial::watch(world, Dialog::Report, answer);
    }
}

impl Window for ReportWindow {
    fn frame(&self) -> Frame {
        Frame::Sizable
    }

    fn title(&self, world: &World) -> String {
        self.title_text(world)
    }

    fn size(&self) -> Size {
        self.size
    }

    fn least(&self) -> Size {
        LEAST
    }

    fn only_one(&self) -> Option<&'static str> {
        Some("report")
    }

    /// The original paints its first header cell for its icon, 35 by 24 pixels.
    fn draw_icon(&self, canvas: &mut Canvas, area: Rect, world: &World) {
        // The window itself, too small for more than the start of its first column's name.
        let area = Rect::at(area.left, area.top, 36, 36);
        canvas.fill(area, FACE);
        let cell = Rect::at(area.left + 2, area.top + 2, SCREEN.width, 19);
        canvas.clipped(area, |canvas| {
            thin_frame(canvas, cell, false);
            let title = world.text(self.kind.header(0));
            canvas.text(cell.left + 3, cell.top + 2, title, Font::Arial8Bold, TEXT);
        });
    }

    /// The original reads its accelerators and a few keys of the map, the messages and the
    /// waypoints before any window gets them. The letters of the tiles are not among them: they
    /// are for the main window while that is in use.
    fn passes_keys(&self, input: &Input) -> bool {
        let letter = match input.event {
            Event::Key(Pressed::Char(letter)) | Event::Text(letter) => letter,
            Event::Key(
                Pressed::Enter | Pressed::Tab | Pressed::PageUp | Pressed::PageDown | Pressed::Alt,
            ) => {
                return false;
            }
            _ => return true,
        };
        // With Alt they are for the menus of the window in use, and a report has only the one of its box.
        let of_the_map = !letter.is_ascii_alphabetic() || letter.eq_ignore_ascii_case(&'v');
        !input.mods.alt && (input.mods.ctrl || of_the_map)
    }

    fn beside_dialogs(&self) -> bool {
        true
    }

    fn place(&self, _world: &World) -> Option<Point> {
        let place = self.memory.place;
        (place != Point::new(-1, -1)).then_some(place)
    }

    fn is_modal(&self) -> bool {
        false
    }

    fn draw(&mut self, canvas: &mut Canvas, world: &World) {
        self.refresh(world);
        canvas.fill(Rect::at(0, 0, self.size.width, self.size.height), FACE);
        self.draw_header(canvas, world);
        self.draw_rows(canvas, world);
        if self.shows_rows_bar() {
            self.rows_bar.draw(canvas, self.rows_bar_area());
        }
        if self.shows_columns_bar() {
            self.columns_bar.draw(canvas, self.columns_bar_area());
        }
    }

    fn handle(&mut self, input: &Input, world: &mut World) -> Answer {
        let answer = self.answer(input, world);
        self.tell_tutorial(world, &answer);
        answer
    }

    fn reply(&mut self, reply: Reply, world: &mut World) -> Answer {
        let answer = self.replied(reply, world);
        self.tell_tutorial(world, &answer);
        answer
    }

    fn resize(&mut self, size: Size) {
        self.size = Size::new(
            size.width.max(LEAST.width - FRAME.width),
            size.height.max(LEAST.height - FRAME.height),
        );
        self.memory.size = Size::new(
            self.size.width + FRAME.width,
            self.size.height + FRAME.height,
        );
        self.fit();
    }

    fn moved(&mut self, corner: Point, world: &mut World) {
        self.memory.place = Point::new(
            corner.x.clamp(0, SCREEN.width),
            corner.y.clamp(0, SCREEN.height),
        );
        self.memory.save(self.kind, world);
    }
}

impl ReportWindow {
    fn answer(&mut self, input: &Input, world: &mut World) -> Answer {
        if let Some(bar) = self.held {
            self.scroll(bar, input);
            if input.released() {
                self.memory.save(self.kind, world);
            }
            return Answer::Nothing;
        }
        match input.event {
            Event::Tick if world.report != Some(self.kind) => return Answer::Close(Reply::Cancel),
            // Beside a dialog the original reads no keys for its reports.
            Event::Key(Pressed::Escape) if !world.in_dialog => return self.close(world),
            Event::Key(Pressed::F(3)) if !world.in_dialog => {
                let next = self.kind.next();
                if next == self.kind {
                    return self.close(world);
                }
                self.memory.save(self.kind, world);
                let window = ReportWindow::new(world, next);
                return window.map_or(Answer::Nothing, |w| Answer::Replace(Box::new(w)));
            }
            Event::Wheel(notches) => {
                self.wheel(notches, input.mods.shift);
                self.memory.save(self.kind, world);
            }
            Event::Press(button) | Event::Double(button) => {
                let bars = [
                    (Bar::Rows, self.shows_rows_bar()),
                    (Bar::Columns, self.shows_columns_bar()),
                ];
                for (bar, shown) in bars {
                    let area = match bar {
                        Bar::Rows => self.rows_bar_area(),
                        Bar::Columns => self.columns_bar_area(),
                    };
                    if shown && area.contains(input.at) && button == Button::Left {
                        self.scroll(bar, input);
                        return Answer::Nothing;
                    }
                }
                match self.hit(input.at) {
                    Some((None, column)) => return self.open_menu(column, input.screen, world),
                    Some((Some(row), column)) => {
                        return self.click((row, column), input.at.x, input.screen, world);
                    }
                    None => {}
                }
            }
            _ => {}
        }
        Answer::Nothing
    }

    fn replied(&mut self, reply: Reply, world: &mut World) -> Answer {
        if let (Some(column), Reply::Number(id)) = (self.menu.take(), reply) {
            self.chose(column, id, world);
        }
        Answer::Nothing
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stepping_goes_round_the_rows() {
        assert_eq!(next_row(None, true, 3), Some(0));
        assert_eq!(next_row(None, false, 3), Some(2));
        assert_eq!(next_row(Some(0), true, 3), Some(1));
        assert_eq!(next_row(Some(2), true, 3), Some(0));
        assert_eq!(next_row(Some(0), false, 3), Some(2));
        assert_eq!(
            next_row(Some(7), false, 3),
            Some(0),
            "fewer rows than before"
        );
        assert_eq!(next_row(None, true, 0), None);
    }

    #[test]
    fn a_cell_of_minerals_is_cut_in_three_by_whole_pixels() {
        assert_eq!(
            [-1, 29, 30, 59, 60, 89].map(|x| third(90, x)),
            [0, 0, 1, 1, 2, 2]
        );
        assert_eq!([23, 24, 47, 48, 71].map(|x| third(72, x)), [0, 1, 1, 2, 2]);
        assert_eq!([25, 26, 51, 52].map(|x| third(78, x)), [0, 1, 1, 2]);
    }

    #[test]
    fn the_sort_before_is_kept_as_three_numbers() {
        let mut settings = Settings::default();
        let before = Previous {
            sort: Some(4),
            mineral: 3,
            ascending: false,
        };
        before.save(&mut settings);
        assert_eq!(Previous::load(&settings), before);
        assert_eq!(Previous::load(&Settings::default()).sort, None);
    }
}
