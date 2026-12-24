//! The bar with the buttons that say what the map shows.

use stars_core::startup::FIRST_STARBASE_SLOT;
use stars_core::ShipDesign;
use stars_formats::resources::Name;

mod percent;

use self::percent::{Field, PercentList};
use super::pane::Pane;
use crate::art::Art;
use crate::game::Game;
use crate::gfx::{Canvas, Color, Font, Pattern, Point, Rect, Size, SCREEN};
use crate::input::{Button, Event, Input, Key};
use crate::view::{MapMode, View, ZOOMS};
use crate::win::look::{FACE, HILITE, SHADOW, TEXT};
use crate::win::menu::Item;
use crate::win::popup::PopupMenu;
use crate::win::{Answer, Reply};
use crate::world::{Wish, World};

/// What is on the bar, from left to right.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tool {
    Mode(MapMode),
    AddWaypoints,
    Coverage,
    /// The list with how well scanners are taken to work.
    CoveragePercent,
    Minefields,
    FleetPaths,
    PlanetNames,
    ShipCounts,
    IdleFleets,
    Designs,
    DesignsMenu,
    Classes,
    ClassesMenu,
    Zoom,
    Gap(i32),
}

const TOOLS: [Tool; 29] = [
    Tool::Mode(MapMode::Normal),
    Tool::Mode(MapMode::SurfaceMinerals),
    Tool::Mode(MapMode::Concentrations),
    Tool::Mode(MapMode::Value),
    Tool::Mode(MapMode::Population),
    Tool::Mode(MapMode::NoPlayers),
    Tool::Gap(6),
    Tool::AddWaypoints,
    Tool::Gap(6),
    Tool::Coverage,
    Tool::Gap(2),
    Tool::CoveragePercent,
    Tool::Gap(6),
    Tool::Minefields,
    Tool::Gap(6),
    Tool::FleetPaths,
    Tool::Gap(6),
    Tool::PlanetNames,
    Tool::ShipCounts,
    Tool::Gap(6),
    Tool::IdleFleets,
    Tool::Gap(6),
    Tool::Designs,
    Tool::DesignsMenu,
    Tool::Gap(6),
    Tool::Classes,
    Tool::ClassesMenu,
    Tool::Gap(6),
    Tool::Zoom,
];

/// The picture with the images of the buttons, 24 pixels wide each.
const IMAGES: u16 = 178;
const HEIGHT: i32 = 28;
/// The texts of the tips, by the number of a button's image, and the one of the percentage.
const TIPS: u16 = 0x166;
const PERCENT_TIP: u16 = 0x178;
/// The lines of the menus: all, the other way round and none of the designs, the classes of ships,
/// all and none of the minefields, and whose minefields.
const ALL_DESIGNS: u16 = 0x4ec;
const CLASSES: u16 = 0x179;
const ALL_FIELDS: u16 = 0x4ef;
const FIELDS: u16 = 0x4f1;
/// Every party's minefields.
const EVERYBODY: u8 = 0xf;
const FONT: Font = Font::Arial8Bold;
/// The paper of a tip: on the original's screen of 256 colors its pale yellow is made of these two.
const TIP: Pattern = Pattern {
    rows: [0x44, 0xAA, 0x11, 0xAA, 0x44, 0xAA, 0x11, 0xAA],
    on: Color::YELLOW,
    off: Some(Color::WHITE),
};
/// How long the pointer rests on a button before its tip shows, how long after one tip the next
/// shows at once, and how long a tip stays.
const REST: f64 = 700.0;
const SOON: f64 = 400.0;
const STAY: f64 = 10_000.0;

impl Tool {
    const fn width(self) -> i32 {
        match self {
            Self::Gap(width) => width,
            Self::CoveragePercent => 60,
            Self::DesignsMenu | Self::ClassesMenu => 11,
            _ => 29,
        }
    }

    fn image(self) -> Option<u16> {
        let mode = |mode| MapMode::ALL.iter().position(|m| *m == mode);
        Some(match self {
            Self::Mode(m) => u16::try_from(mode(m)?).ok()?,
            Self::AddWaypoints => 6,
            Self::Coverage => 7,
            Self::Minefields => 8,
            Self::FleetPaths => 9,
            Self::PlanetNames => 11,
            Self::ShipCounts => 17,
            Self::IdleFleets => 10,
            Self::Designs => 12,
            Self::DesignsMenu => 13,
            Self::Classes => 14,
            Self::ClassesMenu => 15,
            Self::Zoom => 16,
            Self::CoveragePercent | Self::Gap(_) => return None,
        })
    }

    const fn is_down(self, view: &View) -> bool {
        match self {
            Self::Mode(mode) => view.mode as u8 == mode as u8,
            Self::AddWaypoints => view.add_waypoints,
            Self::Coverage => view.coverage,
            Self::Minefields => view.minefields == EVERYBODY,
            Self::FleetPaths => view.fleet_paths,
            Self::PlanetNames => view.planet_names,
            Self::ShipCounts => view.ship_counts,
            Self::IdleFleets => view.idle_fleets,
            Self::Designs => view.filter_designs,
            Self::Classes => view.filter_classes,
            _ => false,
        }
    }

    /// The buttons that open a menu as soon as they are pressed.
    const fn opens_menu(self) -> bool {
        matches!(
            self,
            Self::Minefields | Self::DesignsMenu | Self::ClassesMenu | Self::Zoom
        )
    }

    /// The text of its tip.
    fn tip(self) -> Option<u16> {
        match self {
            Self::CoveragePercent => Some(PERCENT_TIP),
            tool => tool.image().map(|image| TIPS + image),
        }
    }
}

/// Where everything on the bar is.
fn places() -> impl Iterator<Item = (Tool, Rect)> {
    let mut left = 4;
    TOOLS.into_iter().map(move |tool| {
        let place = Rect::at(left, 4, tool.width(), HEIGHT);
        left = place.right;
        (tool, place)
    })
}

/// The button or the field at a place.
fn tool_at(at: Point) -> Option<(Tool, Rect)> {
    let mut all = places().filter(|(tool, _)| !matches!(tool, Tool::Gap(_)));
    all.find(|(_, place)| place.contains(at))
}

fn place_of(tool: Tool) -> Rect {
    let found = places().find(|(other, _)| *other == tool);
    found.map_or(Rect::default(), |(_, place)| place)
}

/// The field with the percentage, and the button that drops its list.
fn field_places() -> (Rect, Rect) {
    let place = place_of(Tool::CoveragePercent);
    let height = FONT.height() + 7;
    let field = Rect::at(place.left, place.top + 3, place.width() - 24, height);
    (field, Rect::at(place.right - 17, field.top, 17, height))
}

/// The tip of a button: which text, over which part of the bar, and since when.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Tip {
    text: u16,
    /// While the pointer is in here the tip stays. Only the upper rows of a button count.
    over: Rect,
    since: f64,
    /// Where on the screen the pointer was when it showed, and when that was.
    shown: Option<(Point, f64)>,
}

#[derive(Default)]
pub struct Toolbar {
    /// The button the mouse went down on, and whether the pointer is on it.
    held: Option<(Tool, bool)>,
    /// The button whose menu or list is open.
    asked: Option<Tool>,
    field: Field,
    /// Whether the mouse went down in the field and selects there as it moves.
    selecting: bool,
    /// The list of percentages has just closed. A press that closed it is not for its button as
    /// well, which would drop it again.
    list_gone: bool,
    tips: Tips,
}

/// The tips of the buttons: the one that waits or shows, and what its timing goes by.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Tips {
    tip: Option<Tip>,
    /// When a tip was last seen, and when the bar last heard of the time.
    gone: f64,
    heard: f64,
    /// Where the pointer last moved to on the bar. Only another place begins a tip.
    seen: Point,
}

impl Toolbar {
    fn press(&mut self, input: &Input, list_gone: bool, world: &mut World) -> Answer {
        self.tips.hide(input.now);
        let (art, Some(session)) = (&world.art, &mut world.session) else {
            return Answer::Nothing;
        };
        let view = &mut session.view;
        let (field, drop) = field_places();
        if drop.contains(input.at) {
            if list_gone {
                return Answer::Nothing;
            }
            return self.open_list(input, view, true);
        }
        if field.contains(input.at) {
            // The press that gives the field the keyboard selects all, and does no more.
            if self.field.focused {
                let double = input.event == Event::Double(Button::Left);
                self.field.press(input.at.x - field.left, double);
                self.selecting = true;
            } else {
                self.field.focus(view.coverage_percent);
            }
            return Answer::Nothing;
        }
        // What lies between the field and its button is theirs too, and gives the field the keyboard.
        let between = Rect::new(field.right, field.top, drop.left, field.bottom);
        if between.contains(input.at) && !self.field.focused {
            self.field.focus(view.coverage_percent);
            return Answer::Nothing;
        }
        let Some((tool, _)) = tool_at(input.at).filter(|(tool, _)| tool.image().is_some()) else {
            return Answer::Nothing;
        };
        if tool.opens_menu() {
            self.asked = Some(tool);
            return PopupMenu::answer(menu_lines(tool, art, &session.game, view), input.screen);
        }
        // The mode that is on cannot be pressed again: the original beeps.
        if matches!(tool, Tool::Mode(_)) && tool.is_down(view) {
            world.wishes.push(Wish::Beep);
        } else {
            self.held = Some((tool, true));
        }
        Answer::Nothing
    }

    /// Drops the list of percentages below the field, which takes the keyboard. `held` says that a
    /// button of the mouse did it and is still down.
    fn open_list(&mut self, input: &Input, view: &View, held: bool) -> Answer {
        self.field.focus(view.coverage_percent);
        self.asked = Some(Tool::CoveragePercent);
        let bar = Point::new(input.screen.x - input.at.x, input.screen.y - input.at.y);
        let list = PercentList::new(self.field.clone(), bar, held, self.tips);
        Answer::Open(Box::new(list))
    }

    /// Whether a press at a place has just closed the list, and not on the list's own button.
    pub fn lost_list(&self, at: Point) -> bool {
        self.list_gone && !field_places().1.contains(at)
    }

    /// Drops the list again, for a mouse that is relative to the bar.
    pub fn drop_again(&mut self, input: &Input, world: &World) -> Answer {
        let Some(session) = &world.session else {
            return Answer::Nothing;
        };
        self.open_list(input, &session.view, false)
    }

    /// What a button does when the mouse is let go on it.
    fn push(tool: Tool, view: &mut View) {
        let turn = |flag: &mut bool| *flag = !*flag;
        match tool {
            Tool::Mode(mode) => view.mode = mode,
            Tool::AddWaypoints => turn(&mut view.add_waypoints),
            Tool::Coverage => turn(&mut view.coverage),
            Tool::FleetPaths => turn(&mut view.fleet_paths),
            Tool::PlanetNames => turn(&mut view.planet_names),
            Tool::ShipCounts => turn(&mut view.ship_counts),
            Tool::IdleFleets => turn(&mut view.idle_fleets),
            Tool::Designs => turn(&mut view.filter_designs),
            Tool::Classes => turn(&mut view.filter_classes),
            _ => {}
        }
    }

    /// What a line of a menu does.
    fn choose(tool: Tool, line: usize, view: &mut View) {
        match tool {
            Tool::Minefields => {
                view.minefields = match line {
                    0 => EVERYBODY,
                    1 => 0,
                    party => view.minefields ^ (1 << (party - 2)),
                };
            }
            Tool::DesignsMenu => {
                (view.designs, view.filter_designs) =
                    chosen(view.designs, line, view.filter_designs);
            }
            Tool::ClassesMenu => {
                let (classes, on) = chosen(u16::from(view.classes), line, view.filter_classes);
                (view.classes, view.filter_classes) = (classes.to_le_bytes()[0], on);
            }
            Tool::Zoom => view.zoom = line.min(ZOOMS.len() - 1),
            _ => {}
        }
    }

    /// Takes the percentage that is written, or what it was before, and gives the keyboard back.
    fn leave_field(&mut self, keep: bool, view: &mut View) {
        if keep && self.field.percent() != view.coverage_percent {
            view.coverage_percent = self.field.percent();
            view.coverage = true;
        }
        self.field = Field::default();
    }

    /// The keys of the map's modes and of what else it shows, wherever the pointer is.
    fn key(&mut self, key: Key, input: &Input, world: &mut World) -> Answer {
        let (art, Some(session)) = (&world.art, &mut world.session) else {
            return Answer::Nothing;
        };
        let view = &mut session.view;
        if input.mods.alt {
            return Answer::Nothing;
        }
        let tool = match key {
            Key::Char(digit @ '1'..='6') => {
                let mode = usize::from(u8::try_from(digit).unwrap_or(b'1') - b'1');
                Tool::Mode(MapMode::ALL[mode])
            }
            Key::Char('7') => Tool::Coverage,
            Key::Char('8') => {
                self.asked = Some(Tool::Minefields);
                let lines = menu_lines(Tool::Minefields, art, &session.game, view);
                return PopupMenu::for_key(lines, input.screen);
            }
            Key::Char('9') => Tool::FleetPaths,
            Key::Char(')') => Tool::ShipCounts,
            Key::Char('0') if input.mods.shift => Tool::ShipCounts,
            Key::Char('0') => Tool::PlanetNames,
            _ => return Answer::Nothing,
        };
        Self::push(tool, view);
        view.remember(&mut world.settings);
        Answer::Nothing
    }

    fn in_field(&mut self, input: &Input, view: &mut View) -> Answer {
        match input.event {
            Event::Key(Key::Enter) => self.leave_field(true, view),
            Event::Key(Key::Escape) => self.leave_field(false, view),
            Event::Key(Key::Up | Key::Down) if input.mods.alt => {
                return self.open_list(input, view, false);
            }
            Event::Key(key) => self.field.key(key, input.mods.shift),
            Event::Text(letter) if !letter.is_control() => self.field.write(letter),
            _ => {}
        }
        Answer::Nothing
    }
}

impl Tips {
    /// Shows, moves and hides the tip as the pointer moves and time goes by. The pointer's place is
    /// counted from the bar's corner.
    fn follow(&mut self, input: &Input) {
        let now = input.now;
        self.heard = now;
        if input.event == Event::Move && input.at != self.seen {
            self.seen = input.at;
            let over = tool_at(input.at).and_then(|(tool, place)| {
                let over = Rect::new(place.left, place.top, place.right, HEIGHT);
                Some((tool.tip()?, over))
            });
            let known = self.tip.map(|tip| (tip.text, tip.over));
            if let Some((text, over)) = over.filter(|over| Some(*over) != known) {
                let seen = self.tip.is_some_and(|tip| tip.shown.is_some());
                let at_once = seen || now <= self.gone + SOON;
                self.tip = Some(Tip {
                    text,
                    over,
                    since: now,
                    shown: at_once.then_some((input.screen, now)),
                });
            }
        }
        let Some(tip) = &mut self.tip else { return };
        let inside = tip.over.contains(input.at);
        match tip.shown {
            Some((_, first)) => {
                self.gone = now;
                if !inside || first + STAY < now {
                    self.tip = None;
                }
            }
            None if now >= tip.since + REST => {
                if inside {
                    tip.shown = Some((input.screen, now));
                } else {
                    self.tip = None;
                }
            }
            None => {}
        }
    }

    fn hide(&mut self, now: f64) {
        if self.tip.take().is_some_and(|tip| tip.shown.is_some()) {
            self.gone = now;
        }
    }

    /// Draws the tip over whatever is below the bar. The screen's corner is the origin.
    fn draw(&self, canvas: &mut Canvas, world: &World) {
        let Some((tip, (at, _))) = self.tip.and_then(|tip| Some((tip, tip.shown?))) else {
            return;
        };
        // Without news of the time the pointer may long be elsewhere.
        if world.now > self.heard + 2.0 * SOON {
            return;
        }
        let text = world.text(tip.text);
        let font = Font::Arial8;
        let width = font.width(text);
        let left = if at.x + width > SCREEN.width {
            SCREEN.width - width - 5
        } else {
            at.x
        };
        let area = Rect::at(
            left,
            at.y + 3 * font.height() / 2,
            width + 6,
            font.height() + 6,
        );
        canvas.fill(area, TIP);
        canvas.frame(area, TEXT);
        canvas.text(area.left + 3, area.top + 3, text, font, TEXT);
    }
}

impl Toolbar {
    /// Draws the tip of a button over whatever is below the bar. The screen's corner is the origin.
    pub fn draw_tip(&self, canvas: &mut Canvas, world: &World) {
        self.tips.draw(canvas, world);
    }
}

/// The lines of the menu that a button opens.
fn menu_lines(tool: Tool, art: &Art, game: &Game, view: &View) -> Vec<Item> {
    let line = |id: usize, text: &str, checked: bool| Item::Command {
        id: u16::try_from(id).unwrap_or(0),
        text: text.replace('&', "&&"),
        enabled: true,
        checked,
    };
    let mut items = Vec::new();
    match tool {
        Tool::Minefields => {
            let names = (ALL_FIELDS..).take(2).chain(FIELDS..).take(6);
            let all = [view.minefields == EVERYBODY, view.minefields == 0];
            let whose = (0..4).map(|party| view.minefields >> party & 1 != 0);
            let checked = all.into_iter().chain(whose);
            let lines = names.zip(checked).enumerate();
            items.extend(lines.map(|(id, (name, checked))| line(id, art.string(name), checked)));
            items.insert(2, Item::Separator);
        }
        Tool::DesignsMenu | Tool::ClassesMenu => {
            let texts = (ALL_DESIGNS..).take(3).enumerate();
            items.extend(texts.map(|(id, text)| line(id, art.string(text), false)));
            items.push(Item::Separator);
            if tool == Tool::DesignsMenu {
                let chosen = |slot: usize| view.designs >> slot & 1 != 0;
                let designs = ship_designs(game);
                items.extend(designs.map(|(slot, d)| line(3 + slot, &d.name, chosen(slot))));
            } else {
                items.extend((0..8u8).map(|class| {
                    let name = art.string(CLASSES + u16::from(class));
                    line(3 + usize::from(class), name, view.classes >> class & 1 != 0)
                }));
            }
        }
        Tool::Zoom => {
            let zooms = ZOOMS.iter().enumerate();
            let lines = zooms.map(|(id, zoom)| line(id, &format!("{zoom}%"), id == view.zoom));
            items.extend(lines);
        }
        _ => {}
    }
    items
}

/// What a line of a filter's menu makes of the chosen designs or classes: all, the others, none, or
/// one more or less. Choosing some turns the filter on, and nothing here turns it off again.
fn chosen(mask: u16, line: usize, on: bool) -> (u16, bool) {
    let mask = match line {
        0 => u16::MAX,
        1 => !mask,
        2 => 0,
        one => mask ^ (1 << (one - 3)),
    };
    let some = match line {
        0..=2 => mask != 0,
        one => mask >> (one - 3) & 1 != 0,
    };
    (mask, on || some)
}

/// The player's ship designs with their places.
pub fn ship_designs(game: &Game) -> impl Iterator<Item = (usize, &ShipDesign)> {
    let designs = game.designs().iter().enumerate();
    let ships = designs.take(usize::from(FIRST_STARBASE_SLOT));
    ships.filter(|(_, design)| design.hull_id >= 0)
}

impl Pane for Toolbar {
    fn draw(&mut self, canvas: &mut Canvas, _size: Size, world: &World) {
        let Some(session) = &world.session else {
            return;
        };
        let view = &session.view;
        canvas.fill(Rect::at(0, 0, SCREEN.width, 1), TEXT);
        canvas.fill(Rect::at(0, 35, SCREEN.width, 1), TEXT);
        if view.layout == crate::view::Layout::Large {
            canvas.fill(Rect::at(0, 0, 1, 36), TEXT);
        }
        for (tool, place) in places() {
            let Some(image) = tool.image() else { continue };
            let held = self
                .held
                .is_some_and(|(held, inside)| held == tool && inside);
            let down = i32::from(tool.is_down(view)) + i32::from(held);
            button(canvas, &world.art, place, image, down);
        }
        percent::draw(canvas, field_places(), &self.field, view.coverage_percent);
    }

    fn handle(&mut self, input: &Input, _size: Size, world: &mut World) -> Answer {
        match input.event {
            // While a button is held no tip shows, whatever the pointer passes.
            Event::Move | Event::Tick if self.held.is_none() => self.tips.follow(input),
            _ => {}
        }
        let list_gone = std::mem::take(&mut self.list_gone);
        if input.pressed() {
            return self.press(input, list_gone, world);
        }
        if let Event::Key(key) = input.event {
            if !self.field.focused {
                return self.key(key, input, world);
            }
        }
        let Some(session) = &mut world.session else {
            return Answer::Nothing;
        };
        let view = &mut session.view;
        match input.event {
            Event::Key(_) | Event::Text(_) if self.field.focused => {
                let answer = self.in_field(input, view);
                view.remember(&mut world.settings);
                return answer;
            }
            Event::Move => {
                if let Some((tool, inside)) = &mut self.held {
                    *inside = place_of(*tool).contains(input.at);
                }
                if self.selecting {
                    self.field.drag(input.at.x - field_places().0.left);
                }
            }
            _ if input.released() => {
                self.selecting = false;
                if let Some((tool, inside)) = self.held.take() {
                    if inside {
                        Self::push(tool, view);
                        view.remember(&mut world.settings);
                    }
                    // With the button up Windows tells the bar where the pointer is by now.
                    let event = Event::Move;
                    self.tips.follow(&Input { event, ..*input });
                }
            }
            _ => {}
        }
        Answer::Nothing
    }

    /// What is typed goes into the field with the percentage while that is written in.
    fn has_keyboard(&self) -> bool {
        self.field.focused
    }

    /// What was written stays in the field, and counts for nothing until Enter is pressed there.
    fn blur(&mut self) {
        self.field.blur();
        self.selecting = false;
    }

    fn reply(&mut self, reply: Reply, world: &mut World) -> Answer {
        let (Some(tool), Some(session)) = (self.asked.take(), &mut world.session) else {
            return Answer::Nothing;
        };
        match &reply {
            Reply::Number(line) => {
                Self::choose(tool, usize::try_from(*line).unwrap_or(0), &mut session.view);
            }
            Reply::Text(text) if tool == Tool::CoveragePercent => self.field.set_text(text),
            _ => {}
        }
        if tool == Tool::CoveragePercent {
            self.leave_field(reply != Reply::Cancel, &mut session.view);
            self.list_gone = true;
        }
        session.view.remember(&mut world.settings);
        Answer::Nothing
    }
}

/// A button as the original draws it: up, down because what it stands for is on, or pressed further
/// while the mouse holds it.
fn button(canvas: &mut Canvas, art: &Art, place: Rect, image: u16, down: i32) {
    let Rect {
        left,
        top,
        right,
        bottom,
    } = place;
    let (light, dark) = if down > 0 {
        (SHADOW, HILITE)
    } else {
        (HILITE, SHADOW)
    };
    canvas.fill(place.grow(-1, -1), FACE);
    canvas.fill(Rect::new(left + 2, top, right - 2, top + 1), light);
    canvas.fill(Rect::new(left, top + 2, left + 1, bottom - 2), light);
    canvas.fill(Rect::at(left + 1, top + 1, 1, 1), light);
    canvas.fill(Rect::at(left + 1, bottom - 2, 1, 1), light);
    canvas.fill(Rect::new(left + 2, bottom - 1, right - 2, bottom), dark);
    canvas.fill(Rect::new(right - 1, top + 2, right, bottom - 2), dark);
    canvas.fill(Rect::at(right - 2, top + 1, 1, 1), dark);
    canvas.fill(Rect::at(right - 2, bottom - 2, 1, 1), dark);
    let width = if place.width() >= 24 { 24 } else { 7 };
    let sheet = art.image(&Name::Id(IMAGES));
    let to = Rect::at(left + 2 + down, top + 2 + down, width, 23);
    canvas.image(&sheet, Rect::at(24 * i32::from(image), 0, width, 23), to);
    if down > 1 {
        canvas.fill(Rect::at(right - 2, bottom - 2, 1, 1), HILITE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choosing_designs_turns_their_filter_on() {
        assert_eq!(chosen(0, 4, false), (0b10, true));
        assert_eq!(chosen(0b10, 4, true), (0, true));
        assert_eq!(chosen(0b10, 2, false), (0, false));
        assert_eq!(chosen(0b10, 1, false), (!0b10, true));
        assert_eq!(chosen(5, 0, false), (u16::MAX, true));
    }

    #[test]
    fn every_button_has_its_place() {
        assert_eq!(place_of(Tool::Zoom), Rect::at(577, 4, 29, 28));
        assert_eq!(field_places().0, Rect::at(250, 7, 36, 21));
        assert_eq!(
            tool_at(Point::new(331, 18)).map(|(tool, _)| tool),
            Some(Tool::Minefields)
        );
        assert_eq!(tool_at(Point::new(180, 18)), None);
    }
}
