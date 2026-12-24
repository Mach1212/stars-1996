//! A hull drawn with its slots, as the designer shows a design and the pop-ups of a design show it.

use stars_core::combat::{battle_speed_at_mass, fittings};
use stars_core::components::{slot, Hull};
use stars_core::design::{cloak_pct_of_points, ShipDesign};
use stars_core::parts::{picture_cell, Builder};
use stars_core::race::{lrt, Prt};
use stars_core::score::design_power;
use stars_core::startup::FIRST_STARBASE_SLOT;
use stars_core::visibility::design_scan;
use stars_formats::resources::art::{self, Cell, ShipSize};
use stars_formats::resources::Name;

use crate::art::Art;
use crate::game::Game;
use crate::gfx::{Canvas, Color, Font, Pattern, Point, Rect, Size, Tile};
use crate::names::MINERALS;
use crate::win::look::{widest_amount, FACE, HILITE, SHADOW, TEXT};
use crate::win::popup::{Left, Popup};
use crate::win::text::fill;
use crate::win::Answer;
use crate::world::World;

/// A slot is this many pixels square, on a grid of half slots.
pub const SLOT: i32 = 64;
/// How wide the pop-up of a design is, with its border.
pub const POPUP_WIDTH: i32 = 340;

const OF: u16 = 0x2dd;
const NEEDS: u16 = 0x2e2;
const UP_TO: u16 = 0x2e3;
const CARGO: u16 = 0x2d8;
const MAX: u16 = 0x2db;
const SPACE: u16 = 0x330;
const DOCK: u16 = 0x2da;
const UNLIMITED: u16 = 0x2dc;
const EXIST_OF_BUILT: u16 = 0x2de;
const COST_OF_ONE: u16 = 0x2f1;
const HULL: u16 = 0x2f0;
const COST: u16 = 0x331;
const MASS: u16 = 0x26f;
const MAX_FUEL: u16 = 0x2f2;
const ARMOR: u16 = 0x2f3;
const SHIELDS: u16 = 0x2f4;
const NONE: u16 = 0x218;
const RATING: u16 = 0x2f5;
const CLOAK_JAM: u16 = 0x49d;
const PERCENTS: u16 = 0x382;
const INITIATIVE_MOVES: u16 = 0x49b;
const NUMBER_AND_TEXT: u16 = 0x4a2;
const SCANNER_RANGE: u16 = 0x49e;
const RANGES: u16 = 0x4a0;
const RANGES_AND_DETECT: u16 = 0x4a1;
const MAX_POPULATION: u16 = 0x4e8;
const DAMAGE: u16 = 0x2f6;
const SHIPS_AT_PERCENT: u16 = 0x48f;
const KT: u16 = 0x2ed;

const PLAQUE: Cell = Cell {
    resource: art::PLAQUE,
    x: 0,
    y: 0,
    width: 60,
    height: 30,
};
/// The mark in the corners of a filled slot, a piece of the scanner's glyphs.
const RIVET: Rect = Rect::at(22, 33, 4, 4);
const SCANNER_GLYPHS: &str = "ScannerBmp";
const CARGO_BRUSH: &str = "CargoBmp";
const DOCK_BRUSH: &str = "DockBmp";
/// Battle moves a round, from none to two and a half.
const MOVES: [&str; 10] = [
    "--", "\u{bd}", "\u{be}", "1", "1\u{bc}", "1\u{bd}", "1\u{be}", "2", "2\u{bc}", "2\u{bd}",
];
/// How many people an Alternate Reality race's starbases hold, by hull, in hundreds.
const POPULATION_OF_BASE: [i32; 5] = [2500, 5000, 10_000, 20_000, 30_000];

/// Where a hull's slots lie, from the corner of the grid.
#[must_use]
pub fn slot_areas(hull: &Hull, corner: Point) -> Vec<Rect> {
    let places = &hull.slot_pos[..usize::from(hull.slot_count)];
    places
        .iter()
        .map(|place| {
            let (column, row) = (i32::from(place & 0xf), i32::from(place >> 4));
            Rect::at(
                corner.x + column * SLOT / 2,
                corner.y + row * SLOT / 2,
                SLOT,
                SLOT,
            )
        })
        .collect()
}

/// Where a hull's hold is drawn, if it has one.
#[must_use]
pub fn cargo_area(hull: &Hull, corner: Point) -> Option<Rect> {
    if hull.cargo_max == 0 {
        return None;
    }
    let cell = |byte: u16| {
        Point::new(
            corner.x + i32::from(byte & 0xf) * SLOT / 2,
            corner.y + i32::from(byte >> 4 & 0xf) * SLOT / 2,
        )
    };
    let (from, to) = (cell(hull.cargo_pos >> 8), cell(hull.cargo_pos & 0xff));
    Some(Rect::new(from.x, from.y, to.x, to.y))
}

/// Where the plaque with the ships' count goes, from the corner of the grid.
#[must_use]
pub const fn plaque_corner(corner: Point) -> Point {
    Point::new(corner.x + 258, corner.y + 273)
}

/// How a design's slots are shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SlotLook {
    /// In the editor the filled slots have no marks in their corners.
    pub editing: bool,
    pub selected: Option<usize>,
}

/// A design's slots and hold, on the grid at `corner`.
pub fn draw_slots(
    canvas: &mut Canvas,
    world: &World,
    design: &ShipDesign,
    corner: Point,
    look: SlotLook,
) {
    let Some(hull) = design.hull() else {
        return;
    };
    let art = &world.art;
    if let Some(hold) = cargo_area(hull, corner) {
        draw_hold(canvas, world, design, hull, hold);
    }
    let rivets = art.image(&Name::Text(SCANNER_GLYPHS.to_string()));
    for (i, area) in slot_areas(hull, corner).into_iter().enumerate() {
        let (allowed, capacity) = (hull.slots[i].allowed, i32::from(hull.slots[i].capacity));
        let fitted = design.slots.get(i).filter(|s| s.count > 0);
        let label = match fitted {
            Some(fitted) => {
                let part = stars_core::design::slot_part(fitted);
                let cell = part.and_then(|p| picture_cell(p.category, p.picture, 0));
                if let Some(cell) = cell {
                    art.draw(canvas, cell, area);
                }
                if !look.editing {
                    for (dx, dy) in [(3, 3), (3, 57), (57, 3), (57, 57)] {
                        let to = Rect::at(area.left + dx, area.top + dy, 4, 4);
                        canvas.image(&rivets, RIVET, to);
                    }
                }
                let only_one = fitted.count == 1 && capacity == 1;
                if only_one && fitted.category == slot::SPECIAL_SB {
                    String::new()
                } else {
                    fill(world.text(OF), &[&fitted.count, &capacity])
                }
            }
            None => {
                art.draw(canvas, art::empty_slot(allowed), area);
                let text = if allowed & slot::ENGINE != 0 {
                    NEEDS
                } else {
                    UP_TO
                };
                fill(world.text(text), &[&capacity])
            }
        };
        let y = area.bottom - Font::Tiny.height() - 4;
        canvas.text_centered(area.left + SLOT / 2, y, &label, Font::Arial8Bold, TEXT);
        if look.selected == Some(i) {
            let dots = Pattern {
                rows: [0x55, 0xAA, 0x55, 0xAA, 0x55, 0xAA, 0x55, 0xAA],
                on: TEXT,
                off: Some(HILITE),
            };
            canvas.frame(area, dots);
            canvas.frame(area.grow(-1, -1), dots);
        }
    }
}

/// The hold of a ship, or the dock of a starbase: a round one on the Space Dock and the Death
/// Star, a square one on the rest.
fn draw_hold(canvas: &mut Canvas, world: &World, design: &ShipDesign, hull: &Hull, area: Rect) {
    let starbase = design.is_starbase();
    let brush = brush(&world.art, if starbase { DOCK_BRUSH } else { CARGO_BRUSH });
    if starbase && matches!(hull.id, 33 | 36) {
        canvas.fill_ellipse(area.grow(12, 12), TEXT);
        canvas.fill_ellipse(area.grow(11, 11), brush);
    } else {
        canvas.fill(area, TEXT);
        canvas.fill(area.grow(-1, -1), brush);
    }
    let kt = |amount: i32| format!("{amount}{}", world.text(KT));
    let lines = if starbase {
        let space = if hull.cargo_max == 0xffff {
            world.text(UNLIMITED).to_string()
        } else {
            kt(i32::from(hull.cargo_max))
        };
        [
            space,
            world.text(SPACE).to_string(),
            world.text(DOCK).to_string(),
        ]
    } else {
        let hold = kt(design.cargo_capacity().unwrap_or(0));
        [
            world.text(CARGO).to_string(),
            hold,
            world.text(MAX).to_string(),
        ]
    };
    let middle = area.top + area.height() / 2;
    let upper = Rect::new(area.left, area.top, area.right, middle);
    let lower = Rect::new(area.left, middle, area.right, area.bottom - 1);
    for (place, line) in [upper, area, lower].into_iter().zip(&lines) {
        text_in(canvas, place, line, Font::Arial8Bold);
    }
}

/// Writes in the middle of an area as the original centers text: rounding down on both sides.
fn text_in(canvas: &mut Canvas, area: Rect, text: &str, font: Font) {
    let x = area.left + (area.width() - font.width(text)) / 2;
    let y = area.top + (area.height() - font.height()) / 2;
    canvas.text(x, y, text, font, TEXT);
}

/// One of the original's eight by eight brushes.
fn brush(art: &Art, name: &str) -> Tile {
    let picture = art.pack().bitmap(&Name::Text(name.to_string())).ok();
    let mut tile = Tile([HILITE; 64]);
    for (i, color) in tile.0.iter_mut().enumerate() {
        let (x, y) = (
            u32::try_from(i % 8).unwrap_or(0),
            u32::try_from(i / 8).unwrap_or(0),
        );
        if let Some((r, g, b, _)) = picture.as_ref().and_then(|p| p.pixel(x, y)) {
            *color = Color(r, g, b);
        }
    }
    tile
}

/// A ship's or starbase's picture, 64 pixels square, with the sunken frame around it or not.
pub fn picture(canvas: &mut Canvas, art: &Art, at: Point, index: u16, framed: bool) {
    let mut at = at;
    if framed {
        canvas.fill(Rect::at(at.x, at.y, 68, 2), SHADOW);
        canvas.fill(Rect::at(at.x, at.y, 2, 68), SHADOW);
        canvas.fill(Rect::at(at.x + 2, at.y + 66, 66, 1), HILITE);
        canvas.fill(Rect::at(at.x + 3, at.y + 66, 65, 1), HILITE);
        canvas.fill(Rect::at(at.x + 66, at.y + 2, 1, 64), HILITE);
        canvas.fill(Rect::at(at.x + 67, at.y + 1, 1, 65), HILITE);
        at = Point::new(at.x + 2, at.y + 2);
    }
    let cell = art::ship(index, ShipSize::Large);
    art.draw(canvas, cell, Rect::at(at.x, at.y, SLOT, SLOT));
}

/// The plaque that counts the ships of a design: those there are, of those ever built.
pub fn plaque(canvas: &mut Canvas, world: &World, at: Point, exist: u32, built: u32) {
    let area = Rect::at(at.x, at.y, 60, 30);
    world.art.draw(canvas, PLAQUE, area);
    let text = fill(world.text(EXIST_OF_BUILT), &[&exist, &built]);
    let mut font = Font::Arial8Bold;
    if font.width(&text) > 50 {
        font = Font::Small;
        if font.width(&text) > 50 {
            font = Font::Tiny;
        }
    }
    text_in(canvas, area, &text, font);
}

/// Whose numbers a design is shown with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Whose {
    /// One of the player's own, or one being made: at their prices, with their race.
    Mine,
    /// A bare hull: its price and armor, nothing more.
    Hull,
    /// The same at the price of the tables, however much the player knows.
    ListedHull,
    /// Another player's. Its file knows no price and no mass when it was seen inside, and
    /// nothing but its hull when it was not.
    Theirs { known_inside: bool },
}

impl Whose {
    fn is_bare(self) -> bool {
        matches!(self, Self::Hull | Self::ListedHull)
    }
}

/// How many ships of a design are hurt, and how badly: `percent` in 500ths of the armor, as the
/// game keeps it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Damage {
    pub ships: i32,
    pub percent: i32,
}

/// A stack of a battle as the recording has it at one step, for the pop-up of its design.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stack {
    /// The ships left of it. Of none, the pop-up tells nothing but the parts.
    pub ships: i32,
    /// The armor they have left between them, and their shields.
    pub armor: i32,
    pub shields: i32,
    /// The mass of one, as it went into the battle.
    pub mass: i32,
    pub damage: Option<Damage>,
}

/// A design with what is known of it.
#[derive(Debug, Clone, Copy)]
pub struct Shown<'a> {
    pub design: &'a ShipDesign,
    pub whose: Whose,
    pub damage: Option<Damage>,
}

/// The cost of one and what it can do, in two columns from the top left of `area`: the price
/// and mass at the left, the rest at the right. A pop-up puts a starbase's heading one line
/// lower and calls it only its cost.
pub fn properties(canvas: &mut Canvas, world: &World, shown: Shown, area: Rect, in_popup: bool) {
    draw_properties(canvas, world, shown, None, area, in_popup);
}

/// [`properties`], or those of a stack of a battle: its own mass, armor and shields, and no fuel.
fn draw_properties(
    canvas: &mut Canvas,
    world: &World,
    shown: Shown,
    stack: Option<Stack>,
    area: Rect,
    in_popup: bool,
) {
    let Some(session) = &world.session else {
        return;
    };
    if stack.is_some_and(|stack| stack.ships == 0) {
        return;
    }
    let game = &session.game;
    let design = shown.design;
    let line = Font::Arial8.height();
    let kt = world.text(KT);
    let (bold, plain) = (Font::Arial8Bold, Font::Arial8);
    let (width_kt, width_mineral) = (plain.width(kt), bold.width(MINERALS[2]) + 6);
    let width_amount = widest_amount();
    let starbase = design.is_starbase();
    let mut top = area.top;
    let heading = if in_popup && starbase {
        top += line;
        world.text(COST).to_string()
    } else {
        let hull = if shown.whose.is_bare() {
            world.text(HULL)
        } else {
            ""
        };
        fill(world.text(COST_OF_ONE), &[&design.name, &hull])
    };
    canvas.text(area.left, top, &heading, bold, TEXT);
    let (left, right) = (area.left + 8, area.right - 8);
    let cost = match shown.whose {
        Whose::Theirs { known_inside: true } => stars_core::design::Cost::default(),
        Whose::ListedHull => design.list_cost(&game.player().race).unwrap_or_default(),
        _ => design
            .true_cost(&Builder::player(game.player()))
            .unwrap_or_default(),
    };
    let amounts = [cost.minerals[0], cost.minerals[1], cost.minerals[2]];
    let colors = [Color::BLUE, Color::DARK_GREEN, Color::YELLOW, TEXT];
    let end = left + width_mineral + width_amount - width_kt;
    let rows = MINERALS.iter().copied().chain(["Resources"]).zip(colors);
    for (i, (name, color)) in rows.enumerate() {
        top += line;
        canvas.text(left, top, name, bold, color);
        let amount = amounts.get(i).copied().unwrap_or(cost.resources);
        // The amount's place is cleared first, as wide as the widest, over the end of a long name.
        let amount = amount.to_string();
        let cleared = Rect::new(
            end - width_amount,
            top,
            end - plain.width(&amount),
            top + line,
        );
        canvas.fill(cleared, FACE);
        canvas.text_right(end, top, &amount, plain, TEXT);
        if i < 3 {
            canvas.text(end, top, kt, plain, TEXT);
        }
    }
    let mass = match (stack, shown.whose) {
        (Some(stack), _) => stack.mass,
        (None, Whose::Theirs { known_inside: true }) => 0,
        (None, _) => design.mass().unwrap_or(0),
    };
    top += line;
    if !starbase {
        let text = fill(world.text(MASS), &[&mass]);
        canvas.text(area.left, top, &text, bold, TEXT);
    }
    top -= line * 4;
    let column = Column {
        left: area.left + width_mineral + width_amount + 24,
        right: right - 8,
        top,
        line,
    };
    stats(canvas, world, game, shown, stack, column);
}

/// Where the right column of the properties goes.
#[derive(Debug, Clone, Copy)]
struct Column {
    left: i32,
    right: i32,
    top: i32,
    line: i32,
}

impl Column {
    /// A label at the left and its value at the right, and the next line.
    fn row(&mut self, canvas: &mut Canvas, label: &str, value: &str, color: Color) {
        canvas.text_right(self.right, self.top, value, Font::Arial8Bold, color);
        canvas.text(self.left, self.top, label, Font::Arial8Bold, color);
        self.top += self.line;
    }
}

/// What a design can do: fuel, armor, shields, rating, cloaking and jamming, initiative and
/// moves, and its scanners' reach or the people its starbase holds.
fn stats(
    canvas: &mut Canvas,
    world: &World,
    game: &Game,
    shown: Shown,
    stack: Option<Stack>,
    mut column: Column,
) {
    let design = shown.design;
    let starbase = design.is_starbase();
    let race = &game.player().race;
    let regenerating = race.has_lrt(lrt::REGENERATING_SHIELDS);
    let mut row = |canvas: &mut Canvas, label: u16, value: &str| {
        column.row(canvas, world.text(label), value, TEXT);
    };
    if !starbase && stack.is_none() {
        let fuel = format!("{}mg", design.fuel_capacity().unwrap_or(0));
        row(canvas, MAX_FUEL, &fuel);
    }
    let armor = match (stack, shown.whose) {
        (Some(stack), _) => stack.armor,
        (None, Whose::Theirs { known_inside: true }) => i32::from(design.stored_armor),
        (None, _) => design.armor(regenerating).unwrap_or(0),
    };
    row(canvas, ARMOR, &format!("{armor}dp"));
    if shown.whose.is_bare() {
        return;
    }
    let shields = match stack.map_or_else(|| design.shields(regenerating), |stack| stack.shields) {
        0 => world.text(NONE).to_string(),
        dp => format!("{dp}dp"),
    };
    row(canvas, SHIELDS, &shields);
    let power = design_power(design);
    if power != 0 {
        row(canvas, RATING, &power.to_string());
    }
    let owner = match shown.whose {
        Whose::Mine => Some(game.me),
        _ => None,
    };
    let cloak = match shown.whose {
        Whose::Mine => design.cloak_pct(race),
        _ => cloak_pct_of_points(i64::from(design.cloak_points())),
    };
    let fitted = fittings(design);
    let mut jam = fitted.pct_jam;
    if design.hull_id > 32 {
        jam -= jam / 4;
    }
    let jam = jam.min(95);
    let percents = fill(world.text(PERCENTS), &[&cloak, &jam]);
    row(canvas, CLOAK_JAM, &percents);
    let has_engine = design.slots.first().is_some_and(|s| s.count > 0);
    let moves = if starbase || !has_engine {
        0
    } else {
        let mass = match shown.whose {
            Whose::Theirs { known_inside: true } => 0,
            _ => design.mass().unwrap_or(0),
        };
        usize::from(battle_speed_at_mass(design, false, mass)) + 1
    };
    let initiative = fill(
        world.text(NUMBER_AND_TEXT),
        &[&fitted.initiative, &MOVES[moves.min(9)]],
    );
    row(canvas, INITIATIVE_MOVES, &initiative);
    if !starbase {
        let range = design_scan(&game.state, owner, design);
        let detect = design.tachyon_pct();
        if range.normal > 0 {
            let (normal, deep) = (range.normal, range.penetrating);
            let text = if detect >= 100 {
                fill(world.text(RANGES), &[&normal, &deep])
            } else {
                fill(world.text(RANGES_AND_DETECT), &[&normal, &deep, &detect])
            };
            row(canvas, SCANNER_RANGE, &text);
        }
    } else if race.prt() == Some(Prt::Ar) {
        let hull = usize::try_from(design.hull_id - 32).unwrap_or(0);
        let people = POPULATION_OF_BASE.get(hull).copied().unwrap_or(0) * 100;
        row(canvas, MAX_POPULATION, &with_commas(people));
    }
    if let Some(damage) = stack.map_or(shown.damage, |stack| stack.damage) {
        let percent = (damage.percent / 5).max(1);
        let text = if starbase {
            format!("{percent}%")
        } else {
            fill(
                world.text(SHIPS_AT_PERCENT),
                &[&damage.ships.max(1), &percent],
            )
        };
        column.row(canvas, world.text(DAMAGE), &text, Color::DARK_RED);
    }
}

/// A number with a comma every three digits.
#[must_use]
pub fn with_commas(number: i32) -> String {
    let digits: Vec<char> = number.abs().to_string().chars().collect();
    let mut out = String::new();
    for (i, digit) in digits.iter().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(*digit);
    }
    if number < 0 {
        out.insert(0, '-');
    }
    out
}

/// A design of a hull with nothing in its slots, named and pictured as the hull is.
#[must_use]
pub fn bare_design(hull: &Hull) -> ShipDesign {
    ShipDesign {
        hull_id: hull.id,
        slots: hull.slots[..usize::from(hull.slot_count)]
            .iter()
            .map(|s| stars_core::design::DesignSlot {
                category: s.allowed,
                item: 0,
                count: 0,
            })
            .collect(),
        name: hull.name.to_string(),
        picture: u8::try_from(hull.picture).unwrap_or(0),
        stored_armor: hull.armor,
        ..ShipDesign::none()
    }
}

/// A design of a player as the game knows it: their own as it is, another's as it was seen.
#[must_use]
pub fn known_design(game: &Game, owner: usize, slot: usize) -> Option<(ShipDesign, Whose)> {
    let own = game.state.designs.get(owner).and_then(|d| d.get(slot));
    if let Some(design) = own.filter(|d| d.hull_id >= 0) {
        let whose = if owner == game.me {
            Whose::Mine
        } else {
            Whose::Theirs { known_inside: true }
        };
        return Some((design.clone(), whose));
    }
    let record = game.designs_seen.get(&(owner, slot))?;
    let mut hull_id = i16::from(record.hull_id);
    if slot >= usize::from(FIRST_STARBASE_SLOT) && hull_id < 32 {
        hull_id += 32;
    }
    let mut design = bare_design(stars_core::components::hull(hull_id)?);
    design.name.clone_from(&record.name);
    design.picture = record.pic;
    design.gift = record.transferred;
    Some((
        design,
        Whose::Theirs {
            known_inside: false,
        },
    ))
}

/// The pop-up that shows one of a player's designs whole, above and to the left of the pointer,
/// as long as the mouse button is held.
#[must_use]
pub fn design_popup(world: &World, owner: usize, slot: usize, pointer: Point) -> Answer {
    design_note(world, owner, slot, (None, None), false, pointer)
}

/// The same for a stack of a battle, with what the recording has of it.
#[must_use]
pub fn stack_popup(
    world: &World,
    owner: usize,
    slot: usize,
    stack: Stack,
    pointer: Point,
) -> Answer {
    design_note(world, owner, slot, (None, Some(stack)), true, pointer)
}

/// [`design_popup`], with the damage the ships of the design have taken, as the tile of a fleet
/// or a planet tells it.
#[must_use]
pub fn design_popup_with(
    world: &World,
    owner: usize,
    slot: usize,
    damage: Option<Damage>,
    pointer: Point,
) -> Answer {
    design_note(world, owner, slot, (damage, None), true, pointer)
}

/// `tells_damage` is whether the note would show damage if there were any. The damage is that of
/// the design's ships in a fleet, or the pop-up is about a stack of a battle.
fn design_note(
    world: &World,
    owner: usize,
    slot: usize,
    (damage, stack): (Option<Damage>, Option<Stack>),
    tells_damage: bool,
    pointer: Point,
) -> Answer {
    let Some(game) = world.session.as_ref().map(|s| &s.game) else {
        return Answer::Nothing;
    };
    let Some((design, whose)) = known_design(game, owner, slot) else {
        return Answer::Nothing;
    };
    let counts = (owner == game.me).then(|| {
        let exist = game.state.ships_of(game.me, slot);
        (exist, design.built.max(exist))
    });
    // The original says in the numbers its notes share whether it tells of damage, and whether it
    // leaves out how many ships there are.
    let left = [Some(tells_damage), Some(owner != game.me)];
    popup(design, whose, (damage, stack), counts, left, pointer)
}

/// The pop-up that shows a hull with its slots empty, as the Technology Browser does.
#[must_use]
pub fn hull_popup(hull: &Hull, pointer: Point) -> Answer {
    popup(
        bare_design(hull),
        Whose::ListedHull,
        (None, None),
        None,
        [Some(false), None],
        pointer,
    )
}

/// The pop-up of a design. `counts` are the ships there are of it, and those ever built.
fn popup(
    design: ShipDesign,
    whose: Whose,
    (damage, stack): (Option<Damage>, Option<Stack>),
    counts: Option<(u32, u32)>,
    left: Left,
    pointer: Point,
) -> Answer {
    let line = Font::Arial8.height();
    let rows = if whose.is_bare() { 6 } else { 9 };
    let size = Size::new(POPUP_WIDTH, line + 306 + rows * line + 8);
    Popup::leaving(left, pointer, size, FACE, move |canvas, world| {
        let inside = size.width - 2;
        picture(
            canvas,
            &world.art,
            Point::new(4, 6),
            u16::from(design.picture),
            true,
        );
        let corner = Point::new(12, line + 12);
        draw_slots(canvas, world, &design, corner, SlotLook::default());
        if let Some((exist, built)) = counts {
            plaque(canvas, world, plaque_corner(corner), exist, built);
        }
        let middle = (inside - 76) / 2 + 76;
        canvas.text_centered(middle, 6, &design.name, Font::Arial8Bold, TEXT);
        let shown = Shown {
            design: &design,
            whose,
            damage,
        };
        let area = Rect::new(6, line + 306, inside, size.height - 2);
        draw_properties(canvas, world, shown, stack, area, true);
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slots_and_hold_lie_on_the_grid_of_half_slots() {
        let hull = stars_core::components::hull(0).unwrap();
        let areas = slot_areas(hull, Point::new(280, 32));
        assert_eq!(areas.len(), usize::from(hull.slot_count));
        for area in &areas {
            assert_eq!((area.width(), area.height()), (SLOT, SLOT));
            assert_eq!(((area.left - 280) % 32, (area.top - 32) % 32), (0, 0));
        }
        let hold = cargo_area(hull, Point::new(280, 32)).unwrap();
        assert!(hold.width() > 0 && hold.height() > 0);
        let scout = stars_core::components::hull(4).unwrap();
        assert_eq!(cargo_area(scout, Point::new(0, 0)), None);
    }

    #[test]
    fn numbers_get_their_commas() {
        assert_eq!(with_commas(250_000), "250,000");
        assert_eq!(with_commas(999), "999");
        assert_eq!(with_commas(1000), "1,000");
    }
}
