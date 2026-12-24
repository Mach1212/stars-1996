//! The bar with the buttons that say what the map shows.

use stars_core::startup::FIRST_STARBASE_SLOT;
use stars_core::ShipDesign;
use stars_formats::resources::Name;

use super::pane::Pane;
use crate::art::Art;
use crate::game::Game;
use crate::gfx::{Canvas, Color, Font, Pattern, Point, Rect, Size, SCREEN};
use crate::input::{Button, Event, Input, Key};
use crate::view::{MapMode, View, ZOOMS};
use crate::win::look::{arrow_button, Arrow, ACTIVE, FACE, HILITE, SHADOW, TEXT};
use crate::win::menu::Item;
use crate::win::popup::PopupMenu;
use crate::win::{Answer, Reply};
use crate::world::World;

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
/// How high the bar is, with its lines above and below the buttons.
const BAR: i32 = 36;
/// The lines of the list of percentages: 100% down to 10%.
const LINES: usize = 10;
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

/// The field in which the percentage is written. What is written stays, shown from its start once
/// the keyboard leaves, until a percentage is taken or dropped: so the original's does.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct Field {
    text: Vec<char>,
    /// Where the next letter goes, and where what is selected ends.
    cursor: usize,
    other_end: usize,
    /// The first letter shown, of a text wider than the field.
    first: usize,
    focused: bool,
    /// The line of the list the text came from, until something else is written.
    line: Option<usize>,
}

impl Field {
    /// Of the percentage that counts, selected whole, with the list standing at its line.
    fn of(percent: i32) -> Self {
        let line = usize::try_from((100 - percent) / 10).unwrap_or(0);
        let mut field = Self {
            text: format!("{percent}%").chars().collect(),
            focused: true,
            line: Some(line.min(LINES - 1)),
            ..Self::default()
        };
        field.select_all();
        field
    }

    fn line_text(line: usize) -> String {
        format!("{}%", 100 - 10 * line)
    }

    fn select_all(&mut self) {
        (self.other_end, self.cursor) = (0, self.text.len());
    }

    /// Puts the caret at the end, with nothing selected.
    fn collapse(&mut self) {
        self.cursor = self.text.len();
        self.other_end = self.cursor;
    }

    fn range(&self) -> std::ops::Range<usize> {
        self.cursor.min(self.other_end)..self.cursor.max(self.other_end)
    }

    /// How wide the letters from the first one shown up to `end` are.
    fn x(&self, end: usize) -> i32 {
        let letters = &self.text[self.first.min(end)..end];
        letters.iter().map(|c| FONT.letter_width(*c)).sum()
    }

    fn letter_at(&self, x: i32) -> usize {
        let mut end = 0;
        let middles = self.text[self.first..].iter().map(|letter| {
            let width = FONT.letter_width(*letter);
            end += width;
            end - width / 2
        });
        self.first + middles.take_while(|middle| *middle <= x).count()
    }

    /// Scrolls by whole letters, as Windows does, until the caret is less than `inside` from the
    /// left of the text.
    fn reveal(&mut self, inside: i32) {
        self.first = self.first.min(self.cursor);
        while self.first < self.cursor && self.x(self.cursor) >= inside {
            self.first += 1;
        }
    }

    /// The letters shown: from the first, as many whole ones as fit within `inside`.
    fn shown(&self, inside: i32) -> std::ops::Range<usize> {
        let mut last = self.first;
        while last < self.text.len() && self.x(last + 1) <= inside {
            last += 1;
        }
        self.first..last
    }

    fn write(&mut self, letter: char) {
        let range = self.range();
        self.cursor = range.start;
        self.text.drain(range);
        self.text.insert(self.cursor, letter);
        self.cursor += 1;
        self.other_end = self.cursor;
        self.line = None;
    }

    fn key(&mut self, key: Key, shift: bool) {
        let last = self.text.len();
        match key {
            Key::Backspace | Key::Delete if !self.range().is_empty() => {
                let range = self.range();
                self.cursor = range.start;
                self.text.drain(range);
                self.line = None;
            }
            Key::Backspace if self.cursor > 0 => {
                self.cursor -= 1;
                self.text.remove(self.cursor);
                self.line = None;
            }
            Key::Delete if self.cursor < last => {
                self.text.remove(self.cursor);
                self.line = None;
            }
            Key::Left => self.cursor = self.cursor.saturating_sub(1),
            Key::Right => self.cursor = (self.cursor + 1).min(last),
            Key::Home => self.cursor = 0,
            Key::End => self.cursor = last,
            _ => return,
        }
        if !shift || matches!(key, Key::Backspace | Key::Delete) {
            self.other_end = self.cursor;
        }
    }

    /// A key of the list: a line down or up, the first or the last. At an end the selection goes
    /// away; with no line, the first that begins with what is written is taken, or the first.
    fn step(&mut self, key: Key) {
        let line = match (key, self.line) {
            (Key::Down, Some(line)) if line + 1 == LINES => return self.collapse(),
            (Key::Up, Some(0)) => return self.collapse(),
            (Key::Down, Some(line)) => line + 1,
            (Key::Up, Some(line)) => line - 1,
            (Key::PageUp, _) => 0,
            (Key::PageDown, _) => LINES - 1,
            _ => self.found(),
        };
        self.go_to(line);
    }

    fn found(&self) -> usize {
        let written: String = self.text.iter().collect();
        let begins = |line: &usize| Self::line_text(*line).starts_with(written.trim_start());
        (0..LINES).find(begins).unwrap_or(0)
    }

    /// Takes a line of the list for the text, selected whole.
    fn go_to(&mut self, line: usize) {
        self.text = Self::line_text(line).chars().collect();
        self.line = Some(line);
        self.select_all();
    }

    /// What is written, as many whole letters as fit, with what is selected and the caret while it
    /// has the keyboard.
    fn draw(&self, canvas: &mut Canvas, field: Rect) {
        let (left, top) = (field.left + 3, field.top + 3);
        let shown = self.shown(field.width() - 4);
        let x = |end: usize| left + self.x(end.clamp(shown.start, shown.end));
        let line = FONT.height() + 1;
        let range = self.range();
        if self.focused && !range.is_empty() {
            let area = Rect::new(x(range.start), top, x(range.end), top + line);
            canvas.fill(area, ACTIVE);
        }
        let text: String = self.text[shown.clone()].iter().collect();
        canvas.text(left, top, &text, FONT, TEXT);
        if self.focused {
            canvas.fill(Rect::at(x(self.cursor), top, 1, line), TEXT);
        }
    }

    /// The percentage that is written: digits, and after them nothing or the sign.
    fn percent(&self) -> i32 {
        let digits = self.text.iter().take_while(|c| c.is_ascii_digit());
        let rest = self.text.iter().find(|c| !c.is_ascii_digit());
        let value = digits.fold(0i32, |value, digit| {
            let digit = digit.to_digit(10).and_then(|d| i32::try_from(d).ok());
            value.saturating_mul(10).saturating_add(digit.unwrap_or(0))
        });
        let value = if matches!(rest, None | Some('%')) {
            value
        } else {
            0
        };
        value.clamp(2, 100)
    }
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

/// The list of percentages, while it is dropped below the field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Dropped {
    /// Where the bar's corner is on the screen, to draw the list over what lies below.
    origin: Point,
    /// The line the field stood at when the list dropped, which Escape goes back to.
    opened: Option<usize>,
    /// The line the bar is on while the mouse is held in the list, which takes the lines it
    /// passes; beside the list it goes back to the field's. The text follows only when the mouse
    /// is let go.
    tracking: Option<Option<usize>>,
}

#[derive(Default)]
pub struct Toolbar {
    /// The button the mouse went down on, and whether the pointer is on it.
    held: Option<(Tool, bool)>,
    /// The button whose menu is open.
    asked: Option<Tool>,
    /// What is written in the field, once something is.
    field: Option<Field>,
    dropped: Option<Dropped>,
    /// The mouse is held in the field, and selects as it moves.
    dragging: bool,
    tip: Option<Tip>,
    /// When a tip was last seen, and when the bar last heard of the time.
    tip_gone: f64,
    heard: f64,
}

impl Toolbar {
    fn press(&mut self, input: &Input, world: &mut World) -> Answer {
        self.hide_tip(input.now);
        let (art, Some(session)) = (&world.art, &mut world.session) else {
            return Answer::Nothing;
        };
        let view = &mut session.view;
        let (field, drop) = field_places();
        if let Some(dropped) = &mut self.dropped {
            // A line is taken while the button is held; the arrow and anything off the bar put the
            // list away; the rest of the bar swallows the press.
            if let Some(line) = list_line_at(input.at) {
                dropped.tracking = Some(Some(line));
            } else if field.contains(input.at) {
                self.press_field(input, field);
            } else if drop.contains(input.at)
                || !Rect::at(0, 0, SCREEN.width, BAR).contains(input.at)
            {
                self.take(view);
                view.remember(&mut world.settings);
            }
            return Answer::Nothing;
        }
        if drop.contains(input.at) || field.contains(input.at) {
            let percent = view.coverage_percent;
            let written = self.field.get_or_insert_with(|| Field::of(percent));
            // The press that brings the keyboard selects the whole text.
            let first = !written.focused;
            if first {
                written.focused = true;
                written.select_all();
            }
            if drop.contains(input.at) {
                written.select_all();
                self.dropped = Some(Dropped {
                    origin: Point::new(input.screen.x - input.at.x, input.screen.y - input.at.y),
                    opened: written.line,
                    tracking: None,
                });
            } else if !first {
                self.press_field(input, field);
            }
            return Answer::Nothing;
        }
        let Some((tool, _)) = tool_at(input.at).filter(|(tool, _)| tool.image().is_some()) else {
            return Answer::Nothing;
        };
        if tool.opens_menu() {
            self.asked = Some(tool);
            return PopupMenu::answer(menu_lines(tool, art, &session.game, view), input.screen);
        }
        // The mode that is on cannot be pressed again.
        if !(matches!(tool, Tool::Mode(_)) && tool.is_down(view)) {
            self.held = Some((tool, true));
        }
        Answer::Nothing
    }

    /// A press in the field that has the keyboard puts the caret where it is, and selects from
    /// there while the button is held; a double click selects the whole text.
    fn press_field(&mut self, input: &Input, field: Rect) {
        let Some(written) = &mut self.field else {
            return;
        };
        if input.event == Event::Double(Button::Left) {
            written.select_all();
        } else {
            written.cursor = written.letter_at(input.at.x - field.left - 3);
            written.other_end = written.cursor;
            self.dragging = true;
        }
    }

    /// Takes what is written as the percentage that counts, and shows the coverage for it, as
    /// the original does when the keyboard or the dropped list leaves the field.
    fn take(&mut self, view: &mut View) {
        if let Some(written) = self.field.take() {
            let percent = written.percent();
            if percent != view.coverage_percent {
                view.coverage_percent = percent;
                view.coverage = true;
            }
        }
        self.dropped = None;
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

    /// What a line of a menu does, or of the list of percentages.
    fn choose(&mut self, tool: Tool, line: usize, view: &mut View) {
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

    /// What is typed while the field has the keyboard. Enter takes the percentage and Escape
    /// drops it, both with the list if it is down; Alt with an arrow drops the list and puts it
    /// away again; the arrows alone go along the list.
    fn in_field(&mut self, input: &Input, view: &mut View) {
        let Some(written) = &mut self.field else {
            return;
        };
        match input.event {
            Event::Key(Key::Enter) => self.take(view),
            Event::Key(Key::Escape) => {
                if let Some(dropped) = self.dropped {
                    if let Some(line) = dropped.opened {
                        written.go_to(line);
                    }
                    self.take(view);
                } else {
                    self.field = None;
                }
            }
            // Putting the list away, however, takes the percentage, as it does in the original.
            Event::Key(Key::Down | Key::Up) if input.mods.alt => {
                if self.dropped.is_some() {
                    self.take(view);
                } else {
                    written.select_all();
                    self.dropped = Some(Dropped {
                        origin: Point::new(
                            input.screen.x - input.at.x,
                            input.screen.y - input.at.y,
                        ),
                        opened: written.line,
                        tracking: None,
                    });
                }
            }
            Event::Key(key @ (Key::Down | Key::Up | Key::PageUp | Key::PageDown)) => {
                written.step(key);
            }
            Event::Key(key) => written.key(key, input.mods.shift),
            Event::Text(letter) if !letter.is_control() => written.write(letter),
            _ => {}
        }
        if let Some(written) = &mut self.field {
            written.reveal(field_places().0.width() - 4);
        }
    }

    /// The mouse while the list is down, or held in the field: the line under it is taken while
    /// the button is held, and letting go on one takes it for good.
    fn track(&mut self, input: &Input, view: &mut View) {
        let line = list_line_at(input.at);
        let released = matches!(input.event, Event::Release(_));
        if self.dragging {
            if let Some(written) = &mut self.field {
                let (field, _) = field_places();
                written.cursor = written.letter_at(input.at.x - field.left - 3);
                written.reveal(field.width() - 4);
            }
            self.dragging &= !released;
            return;
        }
        let Some(dropped) = &mut self.dropped else {
            return;
        };
        if dropped.tracking.is_none() {
            return;
        }
        let own = self.field.as_ref().and_then(|written| written.line);
        dropped.tracking = Some(line.or(own));
        if released {
            if let (Some(line), Some(written)) = (line, &mut self.field) {
                written.go_to(line);
            }
            self.take(view);
        }
    }

    /// Shows, moves and hides the tip as the pointer moves and time goes by.
    fn follow_tip(&mut self, input: &Input) {
        let now = input.now;
        self.heard = now;
        if input.event == Event::Move {
            let over = tool_at(input.at).and_then(|(tool, place)| {
                let over = Rect::new(place.left, place.top, place.right, HEIGHT);
                Some((tool.tip()?, over))
            });
            let known = self.tip.map(|tip| (tip.text, tip.over));
            if let Some((text, over)) = over.filter(|over| Some(*over) != known) {
                let seen = self.tip.is_some_and(|tip| tip.shown.is_some());
                let at_once = seen || now <= self.tip_gone + SOON;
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
                self.tip_gone = now;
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

    fn hide_tip(&mut self, now: f64) {
        if self.tip.take().is_some_and(|tip| tip.shown.is_some()) {
            self.tip_gone = now;
        }
    }

    /// Draws the dropped list and the tip of a button over whatever is below the bar. The screen's
    /// corner is the origin.
    pub fn draw_over(&self, canvas: &mut Canvas, world: &World) {
        self.draw_list(canvas);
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
        self.draw_field(canvas, view);
    }

    fn handle(&mut self, input: &Input, _size: Size, world: &mut World) -> Answer {
        match input.event {
            // While a button is held or the list is down no tip shows, whatever the pointer passes.
            Event::Move | Event::Tick if self.held.is_none() && self.dropped.is_none() => {
                self.follow_tip(input);
            }
            _ => {}
        }
        if input.pressed() {
            return self.press(input, world);
        }
        if let Event::Key(key) = input.event {
            if !self.has_keyboard() {
                return self.key(key, input, world);
            }
        }
        let Some(session) = &mut world.session else {
            return Answer::Nothing;
        };
        let view = &mut session.view;
        match input.event {
            Event::Key(_) | Event::Text(_) => {
                self.in_field(input, view);
                view.remember(&mut world.settings);
            }
            Event::Move | Event::Release(_) if self.dragging || self.dropped.is_some() => {
                self.track(input, view);
                view.remember(&mut world.settings);
            }
            Event::Move => {
                if let Some((tool, inside)) = &mut self.held {
                    *inside = place_of(*tool).contains(input.at);
                }
            }
            _ if input.released() => {
                if let Some((tool, true)) = self.held.take() {
                    Self::push(tool, view);
                    view.remember(&mut world.settings);
                }
            }
            _ => {}
        }
        Answer::Nothing
    }

    /// What is typed goes into the field with the percentage while that is written in.
    fn has_keyboard(&self) -> bool {
        self.dropped.is_some() || self.field.as_ref().is_some_and(|written| written.focused)
    }

    /// The list that is down has the mouse wherever it is.
    fn captures(&self) -> bool {
        self.dropped.is_some()
    }

    /// What was written stays, shown from its start, and counts for nothing yet.
    fn blur(&mut self) {
        self.dropped = None;
        if let Some(written) = &mut self.field {
            (written.focused, written.first) = (false, 0);
        }
    }

    fn reply(&mut self, reply: Reply, world: &mut World) -> Answer {
        let (Some(tool), Some(session)) = (self.asked.take(), &mut world.session) else {
            return Answer::Nothing;
        };
        if let Reply::Number(line) = reply {
            self.choose(tool, usize::try_from(line).unwrap_or(0), &mut session.view);
        }
        session.view.remember(&mut world.settings);
        Answer::Nothing
    }
}

impl Toolbar {
    fn draw_field(&self, canvas: &mut Canvas, view: &View) {
        let (field, drop) = field_places();
        canvas.fill(field, HILITE);
        canvas.frame(field, TEXT);
        match &self.field {
            Some(written) => written.draw(canvas, field),
            None => {
                let text = format!("{}%", view.coverage_percent);
                canvas.text(field.left + 3, field.top + 3, &text, FONT, TEXT);
            }
        }
        arrow_button(canvas, drop, Arrow::Drop, false, false);
    }

    /// The dropped list, over whatever lies below the bar. The screen's corner is the origin.
    fn draw_list(&self, canvas: &mut Canvas) {
        let Some(dropped) = &self.dropped else {
            return;
        };
        let area = list_area().shift(dropped.origin.x, dropped.origin.y);
        canvas.fill(area, HILITE);
        canvas.frame(area, TEXT);
        let inside = area.grow(-1, -1);
        let line = FONT.height();
        let own = self.field.as_ref().and_then(|written| written.line);
        let taken = dropped.tracking.unwrap_or(own);
        for at in 0..LINES {
            let top = inside.top + line * i32::try_from(at).unwrap_or(0);
            if taken == Some(at) {
                canvas.fill(Rect::at(inside.left, top, inside.width(), line), ACTIVE);
            }
            canvas.text(inside.left + 2, top, &Field::line_text(at), FONT, TEXT);
        }
    }
}

/// Where the dropped list is, in the bar's own coordinates.
fn list_area() -> Rect {
    let (field, _) = field_places();
    let height = (i32::try_from(LINES).unwrap_or(10) + 1) * FONT.height() + 2;
    Rect::at(field.left + 8, field.bottom - 1, field.width() + 16, height)
}

fn list_line_at(at: Point) -> Option<usize> {
    let inside = list_area().grow(-1, -1);
    let line = usize::try_from((at.y - inside.top) / FONT.height()).ok()?;
    (inside.contains(at) && line < LINES).then_some(line)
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

    fn field(text: &str) -> Field {
        Field {
            text: text.chars().collect(),
            ..Field::default()
        }
    }

    #[test]
    fn a_percentage_is_digits_and_perhaps_the_sign() {
        assert_eq!(field("45%").percent(), 45);
        assert_eq!(field("45").percent(), 45);
        assert_eq!(field("1").percent(), 2);
        assert_eq!(field("250%").percent(), 100);
        assert_eq!(field("45 %").percent(), 2);
        assert_eq!(field("").percent(), 2);
    }

    #[test]
    fn the_field_scrolls_by_whole_letters_and_shows_whole_ones() {
        let inside = field_places().0.width() - 4;
        let mut written = Field::of(100);
        written.collapse();
        for digit in ['1', '2', '3'] {
            written.write(digit);
            written.reveal(inside);
        }
        let shown: String = written.text[written.shown(inside)].iter().collect();
        assert_eq!(shown, "%123", "the caret stays in sight");
        written.key(Key::Home, false);
        written.reveal(inside);
        let shown: String = written.text[written.shown(inside)].iter().collect();
        assert_eq!(
            shown, "100%",
            "and a letter that does not fit whole is not drawn"
        );
    }

    #[test]
    fn the_arrows_go_along_the_list_and_off_its_ends() {
        let mut written = Field::of(50);
        written.step(Key::Down);
        assert_eq!((written.line, written.percent()), (Some(6), 40));
        assert_eq!(written.range(), 0..3, "selected whole");
        written.write('5');
        assert_eq!(written.line, None, "what is typed leaves the list");
        written.step(Key::Down);
        assert_eq!(
            written.line,
            Some(5),
            "and goes back to the first line that begins so"
        );
        written.step(Key::PageDown);
        assert_eq!(written.percent(), 10);
        written.step(Key::Down);
        assert_eq!(
            (written.line, written.range()),
            (Some(9), 3..3),
            "at the end the selection goes"
        );
    }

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
