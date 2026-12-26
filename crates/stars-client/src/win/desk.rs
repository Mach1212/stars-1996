//! The windows on the screen, one above the other.

use stars_formats::resources::Name;

use super::look::{raise, ACTIVE, FACE, HILITE, SHADOW, TEXT};
use super::menu::{Item, Menu, MenuBar, Outcome};
use super::text::lines;
use crate::gfx::{Canvas, Color, Font, Mix, Paint, Pattern, Point, Rect, Size, SCREEN};
use crate::input::{Button, Event, Input, Key, Mods};
use crate::world::World;

/// What is around a window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Frame {
    /// Nothing: a pop-up, or what fills the screen.
    Bare,
    /// A bar with its title along the top of the screen, which the window fills.
    Main,
    Dialog,
    /// That of a dialog without the box for its menu: the player cannot close it.
    Fixed,
    /// A frame to change the size with, and buttons to make it as large as it gets.
    Sizable,
}

/// What a window tells the one below it as it closes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    Ok,
    Cancel,
    Yes,
    No,
    Text(String),
    Number(i32),
    /// The bytes of a file.
    File(Vec<u8>),
}

/// What comes of something the player did in a window.
pub enum Answer {
    Nothing,
    Open(Box<dyn Window>),
    Close(Reply),
    /// Closes the window and opens another in its place.
    Replace(Box<dyn Window>),
    /// Brings the one window of this name ([`Window::only_one`]) to the front, to be used.
    Front(&'static str),
    /// Has the window that opened this one look at once at what was left for it in the world, as it
    /// does when time goes by.
    Wake,
}

/// A dialog the original's reports ask about before a click on a row of theirs does anything.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Busy {
    /// The production queue of a planet.
    Production,
    /// Cargo or ships between two.
    Transfer,
}

/// A window. All places are relative to the corner of what is inside its frame.
pub trait Window {
    fn frame(&self) -> Frame {
        Frame::Dialog
    }

    fn title(&self, world: &World) -> String;

    fn size(&self) -> Size;

    /// Where its frame opens, or nothing for the middle of the screen.
    fn place(&self, _world: &World) -> Option<Point> {
        None
    }

    /// Draws what lies above every other window, as an open menu of its bar does.
    fn draw_above(&self, _canvas: &mut Canvas) {}

    /// Its menu bar, if it has one, and how far down that is.
    fn menu_bar(&mut self) -> Option<(&mut MenuBar, i32)> {
        None
    }

    /// Whether nothing below it can be used while it is open.
    fn is_modal(&self) -> bool {
        true
    }

    /// Whether the window it was opened from looks inactive then. Only menus and lists leave it as it is.
    fn activates(&self) -> bool {
        true
    }

    /// Whether it lies above every other window, as the tutor does, and can be used while a modal one is
    /// open below it. What it opens stays on top with it.
    fn stays_on_top(&self) -> bool {
        false
    }

    /// The smallest its frame may be made.
    fn least(&self) -> Size {
        Size::new(120, 80)
    }

    /// Whether a [`Frame::Sizable`] window has the buttons that make it as small and as large as it
    /// gets: a dialog that can only be dragged larger has none.
    fn has_size_buttons(&self) -> bool {
        true
    }

    /// Whether its system menu has Close, and a double click on its box closes it: a message box
    /// with no Cancel has neither, as Windows has it.
    fn closes(&self) -> bool {
        true
    }

    /// What Close of the system menu does: what Escape does in the window, unless it says otherwise.
    fn shut(&mut self, input: &Input, world: &mut World) -> Answer {
        let escape = Input {
            event: Event::Key(Key::Escape),
            ..*input
        };
        self.handle(&escape, world)
    }

    /// Draws its icon, 32 pixels square, when it is made one.
    fn draw_icon(&self, canvas: &mut Canvas, area: Rect, world: &World) {
        let icon = world.art.image(&Name::Text("StarsIco".to_string()));
        canvas.image(&icon, Rect::at(0, 0, ICON, ICON), area);
    }

    /// A name shared by windows of which only one may be open: opening another closes the one
    /// before.
    fn only_one(&self) -> Option<&'static str> {
        None
    }

    /// Whether it has the mouse wherever the pointer is, and draws below and right of its frame:
    /// a dialog does while one of its lists is dropped down.
    fn captures(&self) -> bool {
        false
    }

    /// Whether it can be used while a dialog is open that it did not open itself: Windows keeps
    /// the player from no more than a dialog's owner, and the original's own windows beside its
    /// main one have that for their owner too.
    fn beside_dialogs(&self) -> bool {
        false
    }

    /// Another window is in use from now on. When this one is again, the keyboard is with the
    /// window itself, unless it is a dialog, which gives it back to the control that had it.
    fn left(&mut self) {}

    /// Whether a press that closes it is for what lies under the pointer too.
    fn passes_press(&self) -> bool {
        !self.activates()
    }

    /// Whether a key it has no use for goes on to the window it lies on, as the keys of the
    /// original's menu work over its reports. A dialog that keeps the player from what is below it
    /// never passes any on.
    fn passes_keys(&self, _input: &Input) -> bool {
        false
    }

    /// What the player is busy with in it, if the reports ask about that.
    fn busy(&self) -> Option<Busy> {
        None
    }

    /// Whether time goes on for it under a window it opened that keeps the player from it, as the
    /// recording of a battle plays on under a note.
    fn plays_on(&self) -> bool {
        false
    }

    fn draw(&mut self, canvas: &mut Canvas, world: &World);

    fn handle(&mut self, input: &Input, world: &mut World) -> Answer;

    /// A window that this one opened has closed.
    fn reply(&mut self, _reply: Reply, _world: &mut World) -> Answer {
        Answer::Nothing
    }

    /// The name of the pointer over a place, or nothing for the arrow.
    fn pointer(&self, _at: Point, _world: &World) -> Option<&'static str> {
        None
    }

    /// The player gave a [`Frame::Sizable`] window another size.
    fn resize(&mut self, _size: Size) {}

    /// Where its frame was left, for the next time.
    fn moved(&mut self, _corner: Point, _world: &mut World) {}
}

const TITLE: i32 = 18;
/// An icon's picture is this wide and high; Windows lays icons out in cells this wide along the foot of
/// the screen, the picture this far above it, its title under the picture and no wider than the cell.
const ICON: i32 = 32;
const CELL: i32 = 75;
const ICON_ABOVE_FOOT: i32 = 72;
/// Windows writes icon titles in Helv 8, regular, thirteen pixels a line.
const TITLE_FONT: Font = Font::Arial8;
const TITLE_LINE: i32 = 13;
/// How far an arrow key moves or sizes a window.
const STEP: i32 = 9;
/// The colour of the desktop of the original's Windows, which the title of an icon stands on.
const DESKTOP: Color = Color(162, 162, 166);

/// The lines of the system menu, numbered as only the desk sees them.
const RESTORE: u16 = 1;
const MOVE: u16 = 2;
const SIZE: u16 = 3;
const MINIMIZE: u16 = 4;
const MAXIMIZE: u16 = 5;
const CLOSE: u16 = 6;
const SWITCH_TO: u16 = 7;

impl Frame {
    /// How much it adds at the left and right, at the top, and below.
    #[must_use]
    pub const fn margins(self) -> (i32, i32, i32) {
        match self {
            Self::Bare | Self::Main => (0, 0, 0),
            Self::Dialog | Self::Fixed => (5, TITLE + 6, 5),
            Self::Sizable => (4, TITLE + 5, 4),
        }
    }
}

struct Open {
    window: Box<dyn Window>,
    /// Tells it from every other window there was, and the same of the one that opened it, which
    /// hears of its end.
    number: u32,
    opener: Option<u32>,
    corner: Point,
    /// What a [`Frame::Sizable`] window was before it was made as large as it gets.
    before: Option<(Point, Size)>,
    /// The window in use when this modal one opened, to go back to, by its number.
    came_from: Option<u32>,
    /// Lies above the windows that do not stay on top: it stays on top itself, or was opened for one
    /// that does, and goes on lying over it when it is raised again.
    on_top: bool,
    /// Where the corner of its picture is as an icon, while it is one.
    icon: Option<Point>,
}

/// The system menu of a window, by its number. After Escape the box stays in hand, pressed, until
/// another key or a press, as Windows leaves the title of a menu.
struct SystemMenu {
    number: u32,
    menu: Option<Menu>,
}

/// A window being moved or sized by the keys: its frame's outline as it would be, and which of its
/// sides the keys move when it is sized, left, top, right, bottom, once a key has chosen them.
struct Moving {
    number: u32,
    outline: Rect,
    sizing: Option<[bool; 4]>,
    /// Whether a key was pressed since: the title follows the pointer only then.
    keyed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Held {
    /// Inside the window at this place in the stack.
    Inside(usize),
    /// By its title, this far from its corner.
    Title(Point),
    /// By an edge or a corner: which sides follow the pointer, left, top, right, bottom, and how
    /// far from them it was taken hold of.
    Edge([bool; 4], Point),
    /// A button of the title, and whether the pointer is on it: it is down only then.
    Button(FrameButton, bool),
    /// An icon, this far from its corner, and whether it has moved: its menu opens only if not.
    Icon(Point, bool),
}

/// What a button at the right of a title shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Glyph {
    Down,
    Up,
    /// Both: the window is as large as it gets, and the button puts it back.
    Both,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FrameButton {
    System,
    Smaller,
    Larger,
}

/// All windows, the first at the bottom, those that stay on top last.
#[derive(Default)]
pub struct Desk {
    windows: Vec<Open>,
    held: Option<Held>,
    /// The window pressed last, or opened last among those that are not modal.
    used: usize,
    /// How many windows were opened so far.
    opened: u32,
    system: Option<SystemMenu>,
    moving: Option<Moving>,
}

impl Open {
    fn area(&self) -> Rect {
        let (side, top, bottom) = self.window.frame().margins();
        let size = self.window.size();
        Rect::at(
            self.corner.x,
            self.corner.y,
            size.width + 2 * side,
            size.height + top + bottom,
        )
    }

    fn inside(&self) -> Rect {
        let (side, top, bottom) = self.window.frame().margins();
        let area = self.area();
        Rect::new(
            area.left + side,
            area.top + top,
            area.right - side,
            area.bottom - bottom,
        )
    }

    fn title(&self) -> Rect {
        let inside = self.inside();
        let top = inside.top - TITLE - 1;
        Rect::new(inside.left, top, inside.right, top + TITLE)
    }

    /// Where its picture stands as an icon.
    fn icon_area(&self) -> Option<Rect> {
        self.icon.map(|spot| Rect::at(spot.x, spot.y, ICON, ICON))
    }

    /// The lines of its title under the icon, as Windows breaks them.
    fn icon_title(&self, world: &World) -> Vec<String> {
        lines(&self.window.title(world), TITLE_FONT, CELL)
    }

    /// The box its title stands in under the icon, as wide as the widest line and a little more.
    fn icon_title_area(&self, world: &World) -> Option<Rect> {
        let picture = self.icon_area()?;
        let lines = self.icon_title(world);
        let widest = lines.iter().map(|line| TITLE_FONT.width(line)).max();
        let count = i32::try_from(lines.len()).unwrap_or(1);
        let middle = picture.left + picture.width() / 2 + 1;
        let top = picture.bottom + 4;
        let widest = widest.unwrap_or(0);
        Some(Rect::new(
            middle - widest / 2,
            top,
            middle + (widest + 1) / 2 + 2,
            top + count * TITLE_LINE,
        ))
    }

    /// What of the screen is its own: its frame, or its icon with the title under it.
    fn footprint(&self, world: &World) -> Rect {
        match (self.icon_area(), self.icon_title_area(world)) {
            (Some(picture), Some(title)) => picture.around(title),
            _ => self.area(),
        }
    }

    /// The lines of its system menu, grayed as Windows grays them for a window as it stands.
    fn system_items(&self) -> Vec<Item> {
        let line = |id, text: &str, enabled| Item::Command {
            id,
            text: text.to_string(),
            enabled,
            checked: false,
        };
        let frame = self.window.frame();
        if matches!(frame, Frame::Dialog) {
            let mut items = vec![line(MOVE, "&Move", true)];
            if self.window.closes() {
                items.push(line(CLOSE, "&Close\tAlt+F4", true));
            }
            return items;
        }
        let (iconic, zoomed) = (self.icon.is_some(), self.before.is_some());
        let main = frame == Frame::Main;
        // The main window fills the screen as the original's does, so it is as large as it gets.
        let largest = main || zoomed;
        vec![
            line(RESTORE, "&Restore", largest || iconic),
            line(MOVE, "&Move", !largest),
            line(SIZE, "&Size", !largest && !iconic),
            line(MINIMIZE, "Mi&nimize", !iconic),
            line(MAXIMIZE, "Ma&ximize", !largest),
            Item::Separator,
            line(CLOSE, "&Close\tAlt+F4", true),
            Item::Separator,
            line(SWITCH_TO, "Switch &To...\tCtrl+Esc", false),
        ]
    }

    fn button(&self, button: FrameButton) -> Option<Rect> {
        let title = self.title();
        let (left, right) = (title.left, title.right);
        match (button, self.window.frame()) {
            (FrameButton::System, Frame::Main) => Some(Rect::at(0, 0, TITLE, TITLE)),
            (_, Frame::Bare | Frame::Main | Frame::Fixed) => None,
            (FrameButton::System, Frame::Dialog) => {
                Some(Rect::at(left + 1, title.top, TITLE, TITLE))
            }
            (FrameButton::System, Frame::Sizable) => Some(Rect::at(left, title.top, TITLE, TITLE)),
            (_, Frame::Dialog) => None,
            (_, Frame::Sizable) if !self.window.has_size_buttons() => None,
            (FrameButton::Smaller, Frame::Sizable) => {
                Some(Rect::at(right - 2 * TITLE - 1, title.top, TITLE, TITLE))
            }
            (FrameButton::Larger, Frame::Sizable) => {
                Some(Rect::at(right - TITLE, title.top, TITLE, TITLE))
            }
        }
    }

    /// Whether a place is on its title, but on none of the buttons there.
    fn is_title(&self, at: Point) -> bool {
        let buttons = [
            FrameButton::System,
            FrameButton::Smaller,
            FrameButton::Larger,
        ];
        let on = |button| self.button(button).is_some_and(|area| area.contains(at));
        let title = match self.window.frame() {
            Frame::Main => at.y < TITLE,
            _ => self.title().contains(at),
        };
        title && !buttons.into_iter().any(on)
    }

    fn draw_frame(&self, canvas: &mut Canvas, world: &World, active: bool, held: Option<Held>) {
        let bar = if active { ACTIVE } else { HILITE };
        let (area, inside, title) = (self.area(), self.inside(), self.title());
        match self.window.frame() {
            Frame::Bare => return,
            Frame::Main => {
                let in_hand = held == Some(Held::Button(FrameButton::System, true));
                return main_title(canvas, &self.window.title(world), active, in_hand);
            }
            Frame::Dialog | Frame::Fixed => {
                canvas.fill(area, bar);
                canvas.frame(area, TEXT);
                canvas.fill(
                    Rect::new(title.left, title.top - 1, title.right, title.top),
                    HILITE,
                );
                let (left, right) = (title.left, title.right);
                canvas.fill(
                    Rect::new(left, title.top, left + 1, title.bottom + 1),
                    HILITE,
                );
                canvas.fill(
                    Rect::new(right - 1, title.top, right, title.bottom + 1),
                    HILITE,
                );
                canvas.fill(
                    Rect::new(left + 1, title.bottom, right - 1, title.bottom + 1),
                    TEXT,
                );
            }
            Frame::Sizable => {
                canvas.fill(area, FACE);
                canvas.frame(area, TEXT);
                canvas.frame(area.grow(-3, -3), TEXT);
                let notch = 22;
                for x in [area.left + notch, area.right - notch - 1] {
                    canvas.fill(Rect::at(x, area.top + 1, 1, 2), TEXT);
                    canvas.fill(Rect::at(x, area.bottom - 3, 1, 2), TEXT);
                }
                for y in [area.top + notch, area.bottom - notch - 1] {
                    canvas.fill(Rect::at(area.left + 1, y, 2, 1), TEXT);
                    canvas.fill(Rect::at(area.right - 3, y, 2, 1), TEXT);
                }
                canvas.fill(title, bar);
                let line = Rect::new(inside.left, title.bottom, inside.right, title.bottom + 1);
                canvas.fill(line, TEXT);
            }
        }
        canvas.fill(inside, FACE);
        let mut writing = title;
        if let Some(system) = self.button(FrameButton::System) {
            let in_hand = held == Some(Held::Button(FrameButton::System, true));
            system_box(canvas, system, in_hand);
            let right = Rect::at(system.right, title.top, 1, TITLE);
            canvas.fill(right, TEXT);
            writing.left = right.right;
        }
        let larger = if self.before.is_some() {
            Glyph::Both
        } else {
            Glyph::Up
        };
        for (button, glyph) in [
            (FrameButton::Smaller, Glyph::Down),
            (FrameButton::Larger, larger),
        ] {
            if let Some(place) = self.button(button) {
                canvas.fill(Rect::at(place.left - 1, place.top, 1, TITLE), TEXT);
                let down = held == Some(Held::Button(button, true));
                title_button(canvas, place, glyph, down);
                if button == FrameButton::Smaller {
                    writing.right = place.left - 1;
                }
            }
        }
        // The last pixel before a dialog's frame is its light line, which Windows leaves out when
        // it centers the title.
        let mut middle = writing;
        if matches!(self.window.frame(), Frame::Dialog | Frame::Fixed) {
            middle.right -= 1;
        }
        let text = self.window.title(world);
        canvas.clipped(writing, |canvas| write_title(canvas, middle, &text));
    }
}

/// A button at the right of a title, with arrows without a shaft. Held down it is flat, dark
/// along its top and left, and what it shows stands a pixel further right and two lower.
fn title_button(canvas: &mut Canvas, place: Rect, glyph: Glyph, down: bool) {
    if down {
        canvas.fill(place, FACE);
        canvas.fill(Rect::at(place.left, place.top, place.width(), 1), SHADOW);
        canvas.fill(Rect::at(place.left, place.top, 1, place.height()), SHADOW);
    } else {
        raise(canvas, place, 1, 2);
    }
    // Where the tips of the arrows are: of the one that points up, and of the one that points down.
    let (up, down_tip) = match glyph {
        Glyph::Up => (Some(6), None),
        Glyph::Down => (None, Some(10)),
        Glyph::Both => (Some(4), Some(13)),
    };
    let (x, y) = if down {
        (place.left + 9, place.top + 2)
    } else {
        (place.left + 8, place.top)
    };
    for row in 0..4 {
        let lines = [up.map(|tip| tip + row), down_tip.map(|tip| tip - row)];
        for line in lines.into_iter().flatten() {
            canvas.fill(Rect::at(x - row, y + line, 1 + 2 * row, 1), TEXT);
        }
    }
}

impl Desk {
    /// Puts a window on top of the others, below those that stay on top.
    pub fn open(&mut self, window: Box<dyn Window>, world: &World) {
        self.open_from(window, world, None);
    }

    /// Opens a window for the one at `from`, which it stays on top with if that one does, in place of
    /// one that may not be open beside it.
    fn open_from(&mut self, window: Box<dyn Window>, world: &World, mut from: Option<usize>) {
        let before = self.windows.get(self.used).map(|open| open.number);
        self.opened += 1;
        let opener = from.map(|at| self.windows[at].number);
        if let Some(name) = window.only_one() {
            let same = |open: &Open| open.window.only_one() == Some(name);
            while let Some(at) = self.windows.iter().position(same) {
                self.take(at);
                from = from.filter(|from| *from != at);
                from = from.map(|from| if from > at { from - 1 } else { from });
            }
        }
        let place = window.place(world);
        let opener_on_top = from.is_some_and(|at| self.windows[at].on_top);
        let mut open = Open {
            on_top: window.stays_on_top() || opener_on_top,
            window,
            number: self.opened,
            opener,
            corner: Point::default(),
            before: None,
            came_from: None,
            icon: None,
        };
        let area = open.area();
        let middle = Point::new(
            (SCREEN.width - area.width()) / 2,
            (SCREEN.height - area.height()) / 2,
        );
        let corner = place.unwrap_or(middle);
        open.corner = Point::new(
            corner.x.min(SCREEN.width - area.width()).max(0),
            corner.y.min(SCREEN.height - area.height()).max(0),
        );
        self.held = None;
        let (modal, activates) = (open.window.is_modal(), open.window.activates());
        let at = self.put(open);
        if modal {
            self.windows[at].came_from = Some(self.windows[self.used].number);
        }
        if activates {
            self.turn_to(at, before);
        }
    }

    /// Has a window in use, and tells the one of number `before` that was until now.
    fn turn_to(&mut self, at: usize, before: Option<u32>) {
        self.used = at;
        if before != Some(self.windows[at].number) {
            let mut windows = self.windows.iter_mut();
            if let Some(open) = windows.find(|open| Some(open.number) == before) {
                open.window.left();
            }
        }
    }

    /// Puts a window above the others of its kind and says where it went.
    fn put(&mut self, open: Open) -> usize {
        let first_on_top = self.windows.iter().position(|open| open.on_top);
        let at = if open.on_top {
            self.windows.len()
        } else {
            first_on_top.unwrap_or(self.windows.len())
        };
        if self.used >= at && !self.windows.is_empty() {
            self.used += 1;
        }
        self.windows.insert(at, open);
        at
    }

    /// Takes a window out, leaving in use the one it came from, or the one that opened it, as
    /// Windows gives the use to a window's owner.
    fn take(&mut self, at: usize) -> Open {
        let open = self.windows.remove(at);
        let numbered = |number: Option<u32>| {
            let mut windows = self.windows.iter();
            windows.position(|other| Some(other.number) == number)
        };
        let owner = numbered(open.opener).filter(|at| self.windows[*at].window.activates());
        // A dialog leaves its owner in use. A menu, a list or a window of one that never is in
        // use changed nothing about which window was.
        let back = match (open.window.is_modal(), open.window.activates()) {
            (true, true) => owner.or_else(|| numbered(open.came_from)),
            (true, false) => numbered(open.came_from),
            (false, _) => None,
        };
        self.used = match back {
            Some(to) => to,
            None if self.used > at => self.used - 1,
            None if self.used == at => self.opener(&open, at).unwrap_or(0),
            None => self.used,
        };
        open
    }

    /// Where the window is that opened another, if it is still open: for one that the page opened
    /// itself, the window below where that was.
    fn opener(&self, opened: &Open, at: usize) -> Option<usize> {
        match opened.opener {
            Some(opener) => self.windows.iter().position(|open| open.number == opener),
            None => at.checked_sub(1),
        }
    }

    /// Whether a window keeps the player from one below it. A menu, a list or a note has the
    /// mouse and the keys to itself; a dialog leaves a window to them that can be used beside
    /// dialogs and did not open this one.
    fn blocks(&self, above: usize, below: usize) -> bool {
        let (by, of) = (&self.windows[above], &self.windows[below]);
        let dialog = by.window.frame() != Frame::Bare;
        let beside = of.window.beside_dialogs() && by.opener != Some(of.number);
        by.window.is_modal() && !(dialog && beside)
    }

    /// The highest window that keeps the player from another, if any does.
    fn blocker(&self, of: usize) -> Option<usize> {
        let above = of + 1..self.windows.len();
        above.rev().find(|by| self.blocks(*by, of))
    }

    /// Whether a dialog is open: in the original such a one reads the mouse and the keys in a loop
    /// of its own, and the keys of the game do nothing.
    fn in_dialog(&self) -> bool {
        let dialog = |open: &Open| open.window.is_modal() && open.window.frame() != Frame::Bare;
        self.windows.iter().any(dialog)
    }

    fn is_busy(&self, with: Busy) -> bool {
        let mut windows = self.windows.iter();
        windows.any(|open| open.window.busy() == Some(with))
    }

    /// The window whose title shows that it is in use: the one pressed last, unless a modal one has
    /// opened above it that takes that look.
    fn active(&self) -> usize {
        let used = self.used.min(self.windows.len().saturating_sub(1));
        match self.blocker(used) {
            Some(by) if self.windows[by].window.activates() => by,
            _ => used,
        }
    }

    /// The window that keys and a button let go are for: the one pressed last, unless a modal one
    /// has opened above it. A menu or a list is such a one, whatever the window below looks like.
    fn hears(&self) -> usize {
        let used = self.used.min(self.windows.len().saturating_sub(1));
        self.blocker(used).unwrap_or(used)
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.windows.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.windows.is_empty()
    }

    /// Where the window on top is.
    #[must_use]
    pub fn top(&self) -> Option<Rect> {
        self.windows.last().map(Open::area)
    }

    /// Closes every window but the lowest ones.
    pub fn keep(&mut self, count: usize) {
        while self.windows.len() > count {
            self.take(self.windows.len() - 1);
        }
        self.held = None;
    }

    pub fn draw(&mut self, canvas: &mut Canvas, world: &World) {
        let top = self.windows.len().saturating_sub(1);
        let active = self.active();
        let in_hand = self.system.as_ref().map(|s| s.number);
        for (i, open) in self.windows.iter_mut().enumerate() {
            if open.icon.is_some() {
                open.draw_icon(canvas, world, i == active);
                continue;
            }
            let mut held = self.held.filter(|_| i == top);
            if in_hand == Some(open.number) {
                held = Some(Held::Button(FrameButton::System, true));
            }
            open.draw_frame(canvas, world, i == active, held);
            let mut inside = open.inside();
            if open.window.captures() {
                (inside.right, inside.bottom) = (SCREEN.width, SCREEN.height);
            }
            // A menu or a list never is the window in use, and looks no different for it.
            let idle = i != active && open.window.activates();
            canvas.idle(idle, |canvas| {
                canvas.within(inside, |canvas| open.window.draw(canvas, world));
            });
        }
        for open in self.windows.iter().filter(|open| open.icon.is_none()) {
            let corner = open.inside();
            let inside = Rect::new(corner.left, corner.top, SCREEN.width, SCREEN.height);
            canvas.within(inside, |canvas| open.window.draw_above(canvas));
        }
        if let Some(menu) = self.system.as_ref().and_then(|s| s.menu.as_ref()) {
            menu.draw(canvas);
        }
        if let Some(moving) = &self.moving {
            // Windows draws the outline of a window being sized as thick as a sizable frame's border.
            let thick = if moving.sizing.is_some() { 3 } else { 1 };
            draw_outline(canvas, moving.outline, thick);
        }
    }

    #[must_use]
    pub fn pointer(&self, at: Point, world: &World) -> Option<&'static str> {
        if let Some(moving) = &self.moving {
            return Some(match moving.sizing {
                None | Some([false, false, false, false]) => "move",
                Some([_, true, false, false] | [_, false, false, true]) => "ns-resize",
                Some([true, false, _, false] | [false, false, true, false]) => "ew-resize",
                Some([true, true, _, _] | [_, _, true, true]) => "nwse-resize",
                Some(_) => "nesw-resize",
            });
        }
        if self.system.is_some() {
            return None;
        }
        let over = self.under(at, world)?;
        let open = &self.windows[over];
        let inside = open.inside();
        if open.icon.is_none() && inside.contains(at) {
            return open.window.pointer(inside.relative(at), world);
        }
        None
    }

    /// The window under a place, if it can be used.
    fn under(&self, at: Point, world: &World) -> Option<usize> {
        let mut windows = self.windows.iter();
        let over = windows.rposition(|open| open.footprint(world).contains(at))?;
        self.blocker(over).is_none().then_some(over)
    }

    /// Where the next icon goes: into the first cell along the foot of the screen that has none.
    fn free_spot(&self) -> Point {
        let top = SCREEN.height - ICON_ABOVE_FOOT;
        let mut spots = (0..).map(|cell| Point::new(cell * CELL + (CELL - ICON) / 2, top));
        let taken = |spot: &Point| self.windows.iter().any(|open| open.icon == Some(*spot));
        spots.find(|spot| !taken(spot)).unwrap_or_default()
    }

    /// Puts away the menu of a window's bar for a press beside it, which is for the window there.
    fn close_bar(&mut self, at: usize, press: Point) {
        let open = &mut self.windows[at];
        let inside = open.inside();
        let press = Point::new(press.x - inside.left, press.y - inside.top);
        if let Some((bar, top)) = open.window.menu_bar() {
            if !bar.covers(press, top) {
                bar.close();
            }
        }
    }

    /// Goes on from the system box in hand to the bar of its window, if that has one.
    fn go_to_bar(&mut self, key: Key) -> bool {
        let Some(system) = &self.system else {
            return false;
        };
        let (number, opens) = (system.number, system.menu.is_some());
        let mut windows = self.windows.iter_mut();
        let open = windows.find(|open| open.number == number);
        let Some((bar, top)) = open.and_then(|open| open.window.menu_bar()) else {
            return false;
        };
        bar.enter(key == Key::Left, top, opens);
        self.system = None;
        true
    }

    /// Opens the system menu of a window, under its box or above its icon, by the mouse or by a key.
    fn open_system(&mut self, at: usize, by_key: bool) {
        let open = &self.windows[at];
        let items = open.system_items();
        let corner = match (open.icon_area(), open.button(FrameButton::System)) {
            // Windows puts an icon's menu four pixels in from the picture's left edge.
            (Some(picture), _) => {
                let height = Menu::open(items.clone(), Point::default()).area().height();
                Point::new(picture.left + 4, picture.top - height)
            }
            (None, Some(system)) => Point::new(system.left, system.bottom),
            (None, None) => return,
        };
        let mut menu = Menu::open(items, corner);
        if by_key {
            menu.rest();
        }
        self.system = Some(SystemMenu {
            number: open.number,
            menu: Some(menu),
        });
    }

    /// Does what a line of the system menu says for the window it belongs to.
    fn act(&mut self, number: u32, line: u16, input: &Input, world: &mut World) {
        let Some(at) = self.windows.iter().position(|open| open.number == number) else {
            return;
        };
        let open = &mut self.windows[at];
        match line {
            RESTORE if open.icon.is_some() => self.restore(at),
            RESTORE if open.before.is_some() => open.zoom(),
            MOVE | SIZE if open.icon.is_none() => {
                self.moving = Some(Moving {
                    number,
                    outline: open.area(),
                    sizing: (line == SIZE).then_some([false; 4]),
                    keyed: false,
                });
            }
            MINIMIZE if open.window.frame() == Frame::Sizable => self.minimize(at),
            MAXIMIZE if open.icon.is_some() => {
                self.restore(at);
                if self.windows[at].before.is_none() {
                    self.windows[at].zoom();
                }
            }
            MAXIMIZE if open.window.frame() == Frame::Sizable && open.before.is_none() => {
                open.zoom();
            }
            CLOSE => {
                let answer = open.window.shut(input, world);
                self.follow(at, answer, world);
            }
            _ => {}
        }
    }

    /// Makes a window an icon, which leaves the window that opened it in use, as Windows does.
    fn minimize(&mut self, at: usize) {
        let spot = self.free_spot();
        let open = &mut self.windows[at];
        open.icon = Some(spot);
        self.held = None;
        if self.used == at {
            self.used = self.opener(&self.windows[at], at).unwrap_or(0);
        }
    }

    /// Opens an icon's window again, in front.
    fn restore(&mut self, at: usize) {
        let mut open = self.take(at);
        open.icon = None;
        self.used = self.put(open);
    }

    /// A key went down that writes `letter`, if it writes anything. When a window opens or closes for
    /// the key, the letter has served: the window in use then never hears of it.
    pub fn key(&mut self, input: &Input, letter: Option<char>, world: &mut World) {
        let before = (self.opened, self.windows.len());
        self.handle(input, world);
        if let (Some(letter), true) = (letter, before == (self.opened, self.windows.len())) {
            let event = Event::Text(letter);
            self.handle(&Input { event, ..*input }, world);
        }
    }

    /// Hands something the player did to the window it is meant for.
    pub fn handle(&mut self, input: &Input, world: &mut World) {
        let before = (self.opened, self.windows.len());
        self.hand_on(input, world);
        // When windows came or went, Windows tells what now lies under the pointer of it: a menu takes
        // that line, and the toolbar shows its tip.
        if input.event != Event::Move && before != (self.opened, self.windows.len()) {
            let event = Event::Move;
            self.hand_on(&Input { event, ..*input }, world);
        }
    }

    fn hand_on(&mut self, input: &Input, world: &mut World) {
        world.in_dialog = self.in_dialog();
        world.producing = self.is_busy(Busy::Production);
        world.transferring = self.is_busy(Busy::Transfer);
        if let Some(held) = self.held {
            self.go_on(held, input, world);
            return;
        }
        if self.moving.is_some() && input.event != Event::Tick {
            self.move_by(input, world);
            return;
        }
        if let Event::Key(key @ (Key::Left | Key::Right)) = input.event {
            if self.go_to_bar(key) {
                return;
            }
        }
        if let Some(system) = &mut self.system {
            // The button coming up on the box or the icon that opened the menu leaves it open for the
            // keys; a press there puts it away.
            let owner = self
                .windows
                .iter()
                .find(|open| open.number == system.number);
            let box_or_icon = owner.and_then(|open| {
                open.icon_area()
                    .map(|picture| picture.around(open.icon_title_area(world).unwrap_or(picture)))
                    .or_else(|| open.button(FrameButton::System))
            });
            let on_box = box_or_icon.is_some_and(|area| area.contains(input.at));
            let iconic = owner.is_some_and(|open| open.icon.is_some());
            let closes = owner.is_some_and(|open| open.window.closes());
            let outcome = match (&mut system.menu, input.event) {
                // The menu came with the first click of two.
                (Some(_), Event::Double(Button::Left)) if on_box && iconic => {
                    Outcome::Chosen(RESTORE)
                }
                (Some(_), Event::Double(Button::Left)) if on_box && closes => {
                    Outcome::Chosen(CLOSE)
                }
                _ if input.is_about(Button::Right) || input.is_middle() => Outcome::Open,
                (Some(menu), Event::Release(_)) if on_box => {
                    menu.rest();
                    Outcome::Open
                }
                (Some(_), Event::Press(_) | Event::Double(_)) if on_box => Outcome::Closed,
                (Some(menu), Event::Key(Key::Escape)) => {
                    if menu.handle(input) == Outcome::Closed {
                        system.menu = None;
                    }
                    Outcome::Open
                }
                (Some(menu), _) => menu.handle(input),
                // The box in hand: these keys open the menu or let go of it, and no other does anything.
                (None, Event::Key(key)) => {
                    if matches!(key, Key::Enter | Key::Down | Key::Up | Key::Char(' ')) {
                        let number = system.number;
                        self.system = None;
                        let at = self.windows.iter().position(|o| o.number == number);
                        if let Some(at) = at {
                            self.open_system(at, true);
                        }
                        return;
                    }
                    match key {
                        Key::Escape | Key::Alt | Key::F(10) => Outcome::Closed,
                        _ => Outcome::Open,
                    }
                }
                // With the box in hand and the menu away, a press is a new one: it is heard below.
                (None, Event::Press(_) | Event::Double(_)) => {
                    self.system = None;
                    return self.handle(input, world);
                }
                (None, _) => Outcome::Open,
            };
            match outcome {
                Outcome::Open => return,
                Outcome::Closed => self.system = None,
                Outcome::Chosen(line) => {
                    let number = system.number;
                    self.system = None;
                    self.act(number, line, input, world);
                }
            }
            if input.event != Event::Tick {
                return;
            }
        }
        if input.event == Event::Tick {
            self.tick(input, world);
            return;
        }
        if self.windows.is_empty() {
            return;
        }
        let mut at = self.hears();
        if input.mods.alt {
            match input.event {
                Event::Key(Key::Char(' ')) => return self.open_system(at, true),
                Event::Key(Key::F(4)) if self.windows[at].window.closes() => {
                    let answer = self.windows[at].window.shut(input, world);
                    return self.follow(at, answer, world);
                }
                _ => {}
            }
        }
        // In a window without a menu bar Alt takes its system box in hand, and so does F10 while a
        // dialog keeps that from the game.
        let in_dialog = self.in_dialog();
        let open = &mut self.windows[at];
        let barless = matches!(open.window.frame(), Frame::Dialog | Frame::Sizable)
            && open.window.menu_bar().is_none()
            && open.icon.is_none();
        let takes = match input.event {
            Event::Key(Key::Alt) => true,
            Event::Key(Key::F(10)) => in_dialog,
            _ => false,
        };
        if takes && barless && open.button(FrameButton::System).is_some() {
            self.system = Some(SystemMenu {
                number: open.number,
                menu: None,
            });
            return;
        }
        let pointed = matches!(
            input.event,
            Event::Press(_) | Event::Double(_) | Event::Wheel(_) | Event::Move
        );
        let pressed = matches!(input.event, Event::Press(_) | Event::Double(_));
        let there = self.under(input.at, world).unwrap_or(at);
        if pressed && there != at {
            self.close_bar(at, input.at);
        }
        let captured = self.windows[at].window.captures();
        if pointed && !captured {
            at = there;
        }
        // A click on an icon opens its menu and makes it the window in use; a second one opens the
        // window again, and the held mouse moves the icon. An icon has no keyboard: the keys go to the
        // window below it.
        if self.windows[at].icon.is_some() && !pointed {
            if let Some(below) = (0..at).rev().find(|i| self.windows[*i].icon.is_none()) {
                self.tell(below, input, world);
            }
            return;
        }
        if self.windows[at].icon.is_some() {
            if pressed {
                let before = self.windows.get(self.used).map(|open| open.number);
                let raised = self.take(at);
                let at = self.put(raised);
                self.turn_to(at, before);
                let picture = self.windows[at].icon_area().unwrap_or_default();
                if input.event == Event::Double(Button::Left) {
                    self.restore(at);
                } else if input.pressed() {
                    let from = Point::new(input.at.x - picture.left, input.at.y - picture.top);
                    self.held = Some(Held::Icon(from, false));
                }
            }
            return;
        }
        // The right button on a title does nothing, not even turn to the window.
        if pressed && !input.pressed() && self.windows[at].is_title(input.at) {
            return;
        }
        // What fills the screen stays below the windows that lie on it.
        let frame = self.windows[at].window.frame();
        let sits_below = matches!(frame, Frame::Bare | Frame::Main);
        let before = self.windows.get(self.used).map(|open| open.number);
        if pressed && !sits_below {
            let raised = self.take(at);
            at = self.put(raised);
        }
        if pressed && self.windows[at].window.activates() {
            self.turn_to(at, before);
        }
        let open = &self.windows[at];
        let inside = open.inside();
        let passes = pressed && open.window.passes_press() || open.window.passes_keys(input);
        let goes_on = open.window.is_modal() && passes;
        let count = self.windows.len();
        let main_box = open.window.frame() == Frame::Main
            && open
                .button(FrameButton::System)
                .is_some_and(|b| b.contains(input.at));
        if pressed && main_box {
            self.press_frame(at, input, world);
        } else if !pointed || captured || inside.contains(input.at) {
            if pressed {
                self.held = Some(Held::Inside(at));
            }
            let key = matches!(input.event, Event::Key(_) | Event::Text(_));
            let mut at = at;
            while !self.tell(at, input, world) && key && at > 0 {
                let open = &self.windows[at].window;
                let dialog = open.is_modal() && open.activates();
                if dialog || !open.passes_keys(input) {
                    break;
                }
                // Beside a dialog nothing reads the keys of the game.
                if open.beside_dialogs() && world.in_dialog {
                    break;
                }
                at -= 1;
            }
        } else if input.pressed() {
            self.press_frame(at, input, world);
        }
        // A press closes a menu or a list only beside it, and can be for what lies there too. So is a key
        // that closed a list and that the list passes on.
        if goes_on && self.windows.len() < count {
            self.hand_on(input, world);
        }
    }

    /// Tells all windows that time goes by, down to one that keeps the player from those below,
    /// and the one that opened that one if it [plays on](Window::plays_on).
    fn tick(&mut self, input: &Input, world: &mut World) {
        for at in (0..self.windows.len()).rev() {
            let (count, modal) = (self.windows.len(), self.windows[at].window.is_modal());
            self.tell(at, input, world);
            if self.windows.len() != count {
                return;
            }
            if modal {
                let owner = self.opener(&self.windows[at], at);
                if let Some(owner) = owner.filter(|at| self.windows[*at].window.plays_on()) {
                    self.tell(owner, input, world);
                }
                return;
            }
        }
    }

    fn press_frame(&mut self, at: usize, input: &Input, world: &mut World) {
        let open = &self.windows[at];
        let all = [
            FrameButton::System,
            FrameButton::Smaller,
            FrameButton::Larger,
        ];
        let hit = |b: &FrameButton| open.button(*b).is_some_and(|p| p.contains(input.at));
        if let Some(button) = all.into_iter().find(hit) {
            match button {
                FrameButton::System if input.event == Event::Double(Button::Left) => {
                    if open.window.closes() {
                        let answer = self.windows[at].window.shut(input, world);
                        self.follow(at, answer, world);
                    }
                }
                FrameButton::System => self.open_system(at, false),
                _ => self.held = Some(Held::Button(button, true)),
            }
            return;
        }
        let area = open.area();
        let sizable = open.window.frame() == Frame::Sizable;
        if open.title().contains(input.at) {
            // A second click on the title does what the button at its right does, and a window as
            // large as it gets is not moved.
            if sizable && input.event == Event::Double(Button::Left) {
                self.windows[at].zoom();
            } else if open.before.is_none() {
                let from = Point::new(input.at.x - area.left, input.at.y - area.top);
                self.held = Some(Held::Title(from));
            }
        } else if sizable && area.contains(input.at) {
            let near = 22;
            let sides = [
                input.at.x < area.left + near,
                input.at.y < area.top + near,
                input.at.x >= area.right - near,
                input.at.y >= area.bottom - near,
            ];
            let on = [
                input.at.x < area.left + 4,
                input.at.y < area.top + 4,
                input.at.x >= area.right - 4,
                input.at.y >= area.bottom - 4,
            ];
            // Near a corner both of its sides move.
            let (across, down) = (on[0] || on[2], on[1] || on[3]);
            let moving = [
                on[0] || (down && sides[0]),
                on[1] || (across && sides[1]),
                on[2] || (down && sides[2]),
                on[3] || (across && sides[3]),
            ];
            let grab = Point::new(
                if moving[0] {
                    area.left - input.at.x
                } else {
                    area.right - input.at.x
                },
                if moving[1] {
                    area.top - input.at.y
                } else {
                    area.bottom - input.at.y
                },
            );
            self.held = Some(Held::Edge(moving, grab));
        }
    }

    fn go_on(&mut self, held: Held, input: &Input, world: &mut World) {
        let released = matches!(input.event, Event::Release(_));
        if released {
            self.held = None;
        }
        let Some(at) = self.windows.len().checked_sub(1) else {
            return;
        };
        let open = &mut self.windows[at];
        match held {
            Held::Inside(pressed) => {
                self.tell(pressed.min(at), input, world);
            }
            Held::Title(from) => {
                open.corner = Point::new(
                    input.at.x - from.x,
                    (input.at.y - from.y).clamp(0, SCREEN.height - TITLE),
                );
                if released {
                    let corner = open.corner;
                    open.window.moved(corner, world);
                }
            }
            Held::Edge([left, top, right, bottom], grab) => {
                let area = open.area();
                let least = open.window.least();
                let (x, y) = (input.at.x + grab.x, input.at.y + grab.y);
                let moved = Rect::new(
                    if left {
                        x.min(area.right - least.width)
                    } else {
                        area.left
                    },
                    if top {
                        y.min(area.bottom - least.height)
                    } else {
                        area.top
                    },
                    if right {
                        x.max(area.left + least.width)
                    } else {
                        area.right
                    },
                    if bottom {
                        y.max(area.top + least.height)
                    } else {
                        area.bottom
                    },
                );
                open.fit(moved);
                if released {
                    let corner = open.corner;
                    open.window.moved(corner, world);
                }
            }
            Held::Icon(from, moved) => {
                let spot = Point::new(input.at.x - from.x, input.at.y - from.y);
                let moved = moved || open.icon != Some(spot);
                if moved {
                    open.icon = Some(spot);
                }
                if !released {
                    self.held = Some(Held::Icon(from, moved));
                } else if moved {
                    // Windows sets it down a pixel further.
                    open.icon = Some(Point::new(spot.x + 1, spot.y + 1));
                } else {
                    self.open_system(at, true);
                }
            }
            Held::Button(button, _) => {
                let on = open.button(button).is_some_and(|p| p.contains(input.at));
                if !released {
                    self.held = Some(Held::Button(button, on));
                } else if on {
                    match (button, open.before.is_some()) {
                        (FrameButton::Larger, _) | (FrameButton::Smaller, true) => open.zoom(),
                        (FrameButton::Smaller, false) => self.minimize(at),
                        (FrameButton::System, _) => {}
                    }
                }
            }
        }
    }

    /// Moves or sizes the window the keys took hold of: an arrow moves the outline a step, or picks
    /// the side it sizes by the first time; the pointer moves it too; Enter settles it and Escape
    /// leaves the window as it was.
    fn move_by(&mut self, input: &Input, world: &mut World) {
        let Some(moving) = &mut self.moving else {
            return;
        };
        let Some(at) = self.windows.iter().position(|o| o.number == moving.number) else {
            self.moving = None;
            return;
        };
        let least = self.windows[at].window.least();
        let (mut dx, mut dy) = (0, 0);
        let mut settles = false;
        moving.keyed |= matches!(input.event, Event::Key(_));
        match input.event {
            Event::Key(Key::Escape) => {
                self.moving = None;
                return;
            }
            Event::Key(Key::Enter) | Event::Press(_) => settles = true,
            Event::Key(Key::Left) => dx = -STEP,
            Event::Key(Key::Right) => dx = STEP,
            Event::Key(Key::Up) => dy = -STEP,
            Event::Key(Key::Down) => dy = STEP,
            Event::Move => {
                // Windows puts the pointer on the middle of the title with every key, or on the sides
                // that the keys chose, which follow it from there.
                let outline = moving.outline;
                let title = Point::new(outline.center().x, outline.top + TITLE / 2 + 4);
                let on = match moving.sizing {
                    None if moving.keyed => title,
                    None => input.at,
                    Some([left, top, right, bottom]) => Point::new(
                        match (left, right) {
                            (true, _) => outline.left,
                            (_, true) => outline.right,
                            _ => input.at.x,
                        },
                        match (top, bottom) {
                            (true, _) => outline.top,
                            (_, true) => outline.bottom,
                            _ => input.at.y,
                        },
                    ),
                };
                (dx, dy) = (input.at.x - on.x, input.at.y - on.y);
            }
            _ => return,
        }
        let outline = &mut moving.outline;
        match &mut moving.sizing {
            None => {
                let y = (outline.top + dy).clamp(0, SCREEN.height - TITLE);
                *outline = Rect::at(outline.left + dx, y, outline.width(), outline.height());
            }
            Some(sides) => {
                if dx != 0 && !sides[0] && !sides[2] {
                    sides[usize::from(dx > 0) * 2] = true;
                    dx = 0;
                }
                if dy != 0 && !sides[1] && !sides[3] {
                    sides[1 + usize::from(dy > 0) * 2] = true;
                    dy = 0;
                }
                if sides[0] {
                    outline.left = (outline.left + dx).min(outline.right - least.width);
                }
                if sides[2] {
                    outline.right = (outline.right + dx).max(outline.left + least.width);
                }
                if sides[1] {
                    outline.top = (outline.top + dy).min(outline.bottom - least.height);
                }
                if sides[3] {
                    outline.bottom = (outline.bottom + dy).max(outline.top + least.height);
                }
            }
        }
        if settles {
            let (outline, sizing) = (*outline, moving.sizing.is_some());
            self.moving = None;
            let open = &mut self.windows[at];
            if sizing {
                open.fit(outline);
            } else {
                open.corner = Point::new(outline.left, outline.top);
            }
            let corner = open.corner;
            open.window.moved(corner, world);
        }
    }

    /// Says whether the window made anything of it.
    fn tell(&mut self, at: usize, input: &Input, world: &mut World) -> bool {
        let open = &mut self.windows[at];
        // The controls and menus of Windows leave the middle button alone.
        if input.is_middle() && open.window.frame() != Frame::Main {
            return false;
        }
        let inside = open.inside();
        let corner = Point::new(inside.left, inside.top);
        let number = open.number;
        let answer = open.window.handle(&input.relative_to(corner), world);
        let to_box = open
            .window
            .menu_bar()
            .and_then(|(bar, _)| bar.takes_to_box());
        let heard = !matches!(answer, Answer::Nothing);
        self.follow(at, answer, world);
        if let Some(opens) = to_box {
            self.system = Some(SystemMenu { number, menu: None });
            if opens {
                self.open_system(at, true);
            }
        }
        self.settle_on_top(number);
        heard
    }

    /// Moves a window that changed its mind about staying on top to among the others of its kind.
    fn settle_on_top(&mut self, number: u32) {
        let Some(at) = self.windows.iter().position(|open| open.number == number) else {
            return;
        };
        let open = &self.windows[at];
        let opener = self.windows.iter().find(|o| Some(o.number) == open.opener);
        let wants = open.window.stays_on_top() || opener.is_some_and(|o| o.on_top);
        if wants == open.on_top {
            return;
        }
        let used = self.windows.get(self.used).map(|open| open.number);
        let mut moved = self.windows.remove(at);
        moved.on_top = wants;
        let first_on_top = self.windows.iter().position(|open| open.on_top);
        let to = if wants {
            self.windows.len()
        } else {
            first_on_top.unwrap_or(self.windows.len())
        };
        self.windows.insert(to, moved);
        let used = self
            .windows
            .iter()
            .position(|open| Some(open.number) == used);
        self.used = used.unwrap_or(0);
    }

    fn follow(&mut self, at: usize, answer: Answer, world: &mut World) {
        match answer {
            Answer::Nothing => {}
            Answer::Open(window) => self.open_from(window, world, Some(at)),
            Answer::Replace(window) => {
                let replaced = self.take(at);
                let from = self.opener(&replaced, at);
                self.open_from(window, world, from);
            }
            Answer::Front(name) => {
                let named = |open: &Open| open.window.only_one() == Some(name);
                if let Some(at) = self.windows.iter().position(named) {
                    self.restore(at);
                    self.held = None;
                }
            }
            Answer::Close(reply) => {
                let closed = self.take(at);
                self.held = None;
                if let Some(at) = self.opener(&closed, at) {
                    let answer = self.windows[at].window.reply(reply, world);
                    self.follow(at, answer, world);
                }
            }
            Answer::Wake => {
                if let Some(owner) = self.opener(&self.windows[at], at) {
                    let tick = Input {
                        event: Event::Tick,
                        at: Point::default(),
                        screen: Point::default(),
                        mods: Mods::default(),
                        now: world.now,
                    };
                    self.tell(owner, &tick, world);
                }
            }
        }
    }
}

/// The frame a window would have, as Windows shows it while it is moved or sized: a line of every
/// other dot, `thick` pixels wide, inverting what it lies on.
fn draw_outline(canvas: &mut Canvas, outline: Rect, thick: i32) {
    let Rect {
        left,
        top,
        right,
        bottom,
    } = outline;
    let edges = [
        Rect::new(left, top, right, top + thick),
        Rect::new(left, bottom - thick, right, bottom),
        Rect::new(left, top + thick, left + thick, bottom - thick),
        Rect::new(right - thick, top + thick, right, bottom - thick),
    ];
    canvas.mixing(Mix::Xor, |canvas| {
        for edge in edges {
            // Windows' lattice here has its dots where x + y is odd.
            let dots = canvas.from_screen(Pattern::every_other(Point::new(1, 0), HILITE));
            canvas.fill(edge, Paint::Pattern(dots));
        }
    });
}

impl Open {
    /// Draws the window as an icon: its picture over the foot of the screen and its title under it,
    /// on the ground of the screen, or lit when it is the window in use.
    fn draw_icon(&mut self, canvas: &mut Canvas, world: &World, active: bool) {
        let (Some(picture), Some(title)) = (self.icon_area(), self.icon_title_area(world)) else {
            return;
        };
        self.window.draw_icon(canvas, picture, world);
        canvas.fill(title, if active { ACTIVE } else { DESKTOP });
        let middle = picture.left + picture.width() / 2 + 1;
        for (i, line) in (0..).zip(self.icon_title(world)) {
            let x = middle + 1 - TITLE_FONT.width(&line) / 2;
            canvas.text(x, title.top + i * TITLE_LINE, &line, TITLE_FONT, TEXT);
        }
    }

    /// Makes the window as large as it gets, or puts it back as it was before.
    fn zoom(&mut self) {
        if let Some((corner, size)) = self.before.take() {
            self.corner = corner;
            self.window.resize(size);
            return;
        }
        self.before = Some((self.corner, self.window.size()));
        // As large as it gets, the frame lies off the screen.
        let (side, _, _) = self.window.frame().margins();
        self.fit(Rect::new(
            -side,
            -side,
            SCREEN.width + side,
            SCREEN.height + side,
        ));
    }

    fn fit(&mut self, area: Rect) {
        let (side, top, bottom) = self.window.frame().margins();
        self.corner = Point::new(area.left, area.top);
        self.window.resize(Size::new(
            area.width() - 2 * side,
            area.height() - top - bottom,
        ));
    }
}

/// The box at the left of a title, with its dash; inverted while its menu is in hand, as Windows
/// shows it.
fn system_box(canvas: &mut Canvas, system: Rect, in_hand: bool) {
    let (ground, light, dark) = if in_hand {
        (SHADOW, HILITE, HILITE)
    } else {
        (FACE, HILITE, SHADOW)
    };
    canvas.fill(system, ground);
    let dash = Rect::at(system.left + 2, system.top + 7, 13, 3);
    canvas.fill(dash.shift(1, 1), dark);
    canvas.fill(dash, light);
    canvas.frame(dash, TEXT);
}

/// The bar of a window that fills the screen, with its title and the buttons beside it.
fn main_title(canvas: &mut Canvas, text: &str, active: bool, box_in_hand: bool) {
    let bar = Rect::at(0, 0, SCREEN.width, TITLE);
    canvas.fill(bar, if active { ACTIVE } else { HILITE });
    canvas.fill(Rect::at(0, TITLE, SCREEN.width, 1), TEXT);
    system_box(canvas, Rect::at(0, 0, TITLE, TITLE), box_in_hand);
    canvas.fill(Rect::at(TITLE, 0, 1, TITLE), TEXT);
    let [smaller, larger] =
        [2 * TITLE + 1, TITLE].map(|x| Rect::at(SCREEN.width - x, 0, TITLE, TITLE));
    for place in [smaller, larger] {
        canvas.fill(Rect::at(place.left - 1, 0, 1, TITLE), TEXT);
    }
    title_button(canvas, smaller, Glyph::Down, false);
    title_button(canvas, larger, Glyph::Both, false);
    let writing = Rect::new(TITLE + 1, 0, smaller.left - 1, TITLE);
    write_title(canvas, writing, text);
}

/// Two hyphens join to one line in Windows' font of titles.
fn write_title(canvas: &mut Canvas, area: Rect, title: &str) {
    let title = title.replace("--", "\u{2013}");
    canvas.text_in(area, &title, Font::System, TEXT);
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use stars_formats::resources::pack::Pack;

    use super::*;
    use crate::art::Art;
    use crate::input::Mods;

    /// Writes down what it is told; closes when told Escape, and opens a modal "panic" on a double click.
    /// A "menu" covers the screen and closes when it is pressed.
    struct Note {
        name: &'static str,
        modal: bool,
        on_top: bool,
        heard: Rc<RefCell<Vec<&'static str>>>,
    }

    impl Window for Note {
        fn frame(&self) -> Frame {
            match self.name {
                "main" => Frame::Main,
                "menu" | "list" => Frame::Bare,
                "report" => Frame::Sizable,
                _ => Frame::Dialog,
            }
        }

        fn title(&self, _world: &World) -> String {
            self.name.to_string()
        }

        fn size(&self) -> Size {
            match self.name {
                "main" | "menu" | "list" => SCREEN,
                "dialog" => Size::new(300, 200),
                _ => Size::new(200, 100),
            }
        }

        fn is_modal(&self) -> bool {
            self.modal
        }

        fn stays_on_top(&self) -> bool {
            self.on_top
        }

        fn activates(&self) -> bool {
            self.name == "guide" || (!self.on_top && !matches!(self.name, "menu" | "list"))
        }

        fn captures(&self) -> bool {
            self.name == "dropped"
        }

        fn place(&self, _world: &World) -> Option<Point> {
            (self.name == "browser").then_some(Point::new(500, 300))
        }

        fn beside_dialogs(&self) -> bool {
            self.name == "browser"
        }

        fn plays_on(&self) -> bool {
            self.name == "recording"
        }

        fn passes_keys(&self, _input: &Input) -> bool {
            matches!(self.name, "browser" | "list")
        }

        fn left(&mut self) {
            self.heard.borrow_mut().push("left");
            self.heard.borrow_mut().push(self.name);
        }

        fn draw(&mut self, _canvas: &mut Canvas, _world: &World) {}

        fn reply(&mut self, _reply: Reply, _world: &mut World) -> Answer {
            self.heard.borrow_mut().push("reply");
            self.heard.borrow_mut().push(self.name);
            Answer::Nothing
        }

        fn handle(&mut self, input: &Input, _world: &mut World) -> Answer {
            self.heard.borrow_mut().push(self.name);
            match input.event {
                Event::Key(Key::Escape) => Answer::Close(Reply::Cancel),
                Event::Key(Key::F(9)) if self.name == "guide" => {
                    self.on_top = !self.on_top;
                    Answer::Nothing
                }
                Event::Press(_) if self.name == "menu" => Answer::Close(Reply::Cancel),
                Event::Key(Key::F(_)) if self.name == "list" => Answer::Close(Reply::Cancel),
                Event::Key(Key::F(3)) if self.name == "main" => Answer::Open(Box::new(Sheet {
                    size: Size::new(300, 200),
                    heard: Rc::clone(&self.heard),
                })),
                Event::Double(_) => Answer::Open(Box::new(Note {
                    name: "panic",
                    modal: true,
                    on_top: false,
                    heard: Rc::clone(&self.heard),
                })),
                _ => Answer::Nothing,
            }
        }
    }

    /// A window with a frame to change its size by, used beside dialogs as a report is. The right
    /// button in it wakes the window that opened it.
    struct Sheet {
        size: Size,
        heard: Rc<RefCell<Vec<&'static str>>>,
    }

    impl Window for Sheet {
        fn frame(&self) -> Frame {
            Frame::Sizable
        }

        fn title(&self, _world: &World) -> String {
            "sheet".to_string()
        }

        fn size(&self) -> Size {
            self.size
        }

        fn place(&self, _world: &World) -> Option<Point> {
            Some(Point::new(600, 100))
        }

        fn is_modal(&self) -> bool {
            false
        }

        fn beside_dialogs(&self) -> bool {
            true
        }

        fn draw(&mut self, _canvas: &mut Canvas, _world: &World) {}

        fn handle(&mut self, input: &Input, _world: &mut World) -> Answer {
            self.heard.borrow_mut().push("sheet");
            match input.event {
                Event::Press(Button::Right) => Answer::Wake,
                _ => Answer::Nothing,
            }
        }

        fn resize(&mut self, size: Size) {
            self.size = size;
        }
    }

    fn input(event: Event, at: Point) -> Input {
        Input {
            event,
            at,
            screen: at,
            mods: Mods::default(),
            now: 0.0,
        }
    }

    /// A desk with a main window and a sheet it opened, and what the windows hear of an event.
    fn desk_with_sheet() -> (
        Desk,
        World,
        impl FnMut(&mut Desk, &mut World, Event, Point) -> String,
    ) {
        let world = World::new(Art::new(Pack::default()));
        let mut desk = Desk::default();
        let heard = Rc::new(RefCell::new(Vec::new()));
        let main = Note {
            name: "main",
            modal: false,
            on_top: false,
            heard: Rc::clone(&heard),
        };
        desk.open(Box::new(main), &world);
        let tell = move |desk: &mut Desk, world: &mut World, event, at| {
            heard.borrow_mut().clear();
            desk.handle(&input(event, at), world);
            heard.borrow().join(" ")
        };
        (desk, world, tell)
    }

    #[test]
    fn the_window_pressed_last_gets_the_keys_and_all_get_the_time() {
        let mut world = World::new(Art::new(Pack::default()));
        let mut desk = Desk::default();
        let heard = Rc::new(RefCell::new(Vec::new()));
        let open = |desk: &mut Desk, world: &World, name, modal| {
            let heard = Rc::clone(&heard);
            let on_top = false;
            desk.open(
                Box::new(Note {
                    name,
                    modal,
                    on_top,
                    heard,
                }),
                world,
            );
        };
        let tell = |desk: &mut Desk, world: &mut World, event, at| {
            heard.borrow_mut().clear();
            desk.handle(&input(event, at), world);
            heard.borrow().join(" ")
        };
        let (corner, middle) = (Point::new(5, 300), Point::new(512, 384));
        let key = Event::Key(Key::F(4));
        open(&mut desk, &world, "main", false);
        open(&mut desk, &world, "tutor", false);
        assert_eq!(tell(&mut desk, &mut world, key, corner), "tutor");
        assert_eq!(
            tell(&mut desk, &mut world, Event::Tick, corner),
            "tutor main"
        );
        tell(&mut desk, &mut world, Event::Press(Button::Left), corner);
        tell(&mut desk, &mut world, Event::Release(Button::Left), corner);
        assert_eq!(tell(&mut desk, &mut world, key, corner), "main");
        assert_eq!(desk.active(), 0);
        open(&mut desk, &world, "dialog", true);
        assert_eq!(desk.active(), 2);
        assert_eq!(tell(&mut desk, &mut world, Event::Tick, corner), "dialog");
        desk.keep(2);
        assert_eq!(desk.active(), 0, "back to where the dialog came from");
        tell(&mut desk, &mut world, Event::Press(Button::Left), middle);
        assert_eq!(desk.active(), 1);
    }

    /// An open list leaves some keys to the window below: it stays open for one and closes for
    /// another, and the window hears either once.
    #[test]
    fn keys_a_list_passes_on_reach_the_window_below_once() {
        let mut world = World::new(Art::new(Pack::default()));
        let mut desk = Desk::default();
        let heard = Rc::new(RefCell::new(Vec::new()));
        for (name, modal) in [("main", false), ("list", true)] {
            let note = Note {
                name,
                modal,
                on_top: false,
                heard: Rc::clone(&heard),
            };
            desk.open(Box::new(note), &world);
        }
        let keys = [
            (Key::Down, "list main", 2),
            (Key::F(4), "list reply main main main", 1),
        ];
        for (key, who, left) in keys {
            heard.borrow_mut().clear();
            desk.handle(&input(Event::Key(key), Point::default()), &mut world);
            assert_eq!((heard.borrow().join(" ").as_str(), desk.len()), (who, left));
        }
    }

    #[test]
    fn a_window_answers_the_one_that_opened_it_whatever_lies_between() {
        let mut world = World::new(Art::new(Pack::default()));
        let mut desk = Desk::default();
        let heard = Rc::new(RefCell::new(Vec::new()));
        for name in ["main", "report"] {
            let note = Note {
                name,
                modal: false,
                on_top: false,
                heard: Rc::clone(&heard),
            };
            desk.open(Box::new(note), &world);
        }
        let corner = Point::new(5, 300);
        for event in [
            Event::Double(Button::Left),
            Event::Release(Button::Left),
            Event::Key(Key::Escape),
        ] {
            heard.borrow_mut().clear();
            desk.handle(&input(event, corner), &mut world);
        }
        assert_eq!(heard.borrow().join(" "), "panic reply main main");
    }

    #[test]
    fn a_window_beside_the_main_one_is_used_while_a_dialog_is_open() {
        let mut world = World::new(Art::new(Pack::default()));
        let mut desk = Desk::default();
        let heard = Rc::new(RefCell::new(Vec::new()));
        for name in ["main", "browser"] {
            let note = Note {
                name,
                modal: false,
                on_top: false,
                heard: Rc::clone(&heard),
            };
            desk.open(Box::new(note), &world);
        }
        let mut tell = |desk: &mut Desk, event, at| {
            heard.borrow_mut().clear();
            desk.handle(&input(event, at), &mut world);
            heard.borrow().join(" ")
        };
        // Where only the main window is, only the dialog it opens, and only the browser.
        let (main, dialog, browser) = (
            Point::new(5, 300),
            Point::new(450, 400),
            Point::new(650, 400),
        );
        let (press, release) = (Event::Press(Button::Left), Event::Release(Button::Left));
        let key = Event::Key(Key::F(4));
        assert_eq!(
            tell(&mut desk, Event::Double(Button::Left), main),
            "left browser main left main",
            "each is told as another is used instead"
        );
        tell(&mut desk, release, main);
        assert_eq!(tell(&mut desk, key, main), "panic");
        assert_eq!(
            tell(&mut desk, press, main),
            "",
            "the dialog's owner hears nothing"
        );
        tell(&mut desk, release, main);
        assert_eq!(tell(&mut desk, press, browser), "left panic browser");
        tell(&mut desk, release, browser);
        assert_eq!(desk.active(), 2, "it lies above the dialog now");
        assert_eq!(tell(&mut desk, key, main), "browser", "and no key goes on");
        assert_eq!(tell(&mut desk, press, dialog), "left browser panic");
        tell(&mut desk, release, dialog);
        let escape = Event::Key(Key::Escape);
        assert_eq!(tell(&mut desk, escape, main), "panic reply main main");
        tell(&mut desk, press, browser);
        tell(&mut desk, release, browser);
        assert_eq!(
            tell(&mut desk, key, main),
            "browser main",
            "without a dialog one does"
        );
    }

    #[test]
    fn a_menu_gets_keys_and_releases_while_the_window_below_looks_in_use() {
        let mut world = World::new(Art::new(Pack::default()));
        let mut desk = Desk::default();
        let heard = Rc::new(RefCell::new(Vec::new()));
        for (name, modal) in [("main", false), ("menu", true)] {
            let note = Note {
                name,
                modal,
                on_top: false,
                heard: Rc::clone(&heard),
            };
            desk.open(Box::new(note), &world);
        }
        assert_eq!(desk.active(), 0);
        assert!(heard.borrow().is_empty(), "the window was not left for it");
        for (event, hears) in [
            (Event::Release(Button::Right), "menu"),
            (Event::Key(Key::Down), "menu"),
            (Event::Press(Button::Middle), ""),
            (Event::Release(Button::Middle), ""),
            (Event::Press(Button::Left), "menu reply main main main"),
            (Event::Release(Button::Left), "main"),
            (Event::Press(Button::Middle), "main"),
            (Event::Release(Button::Middle), "main"),
        ] {
            heard.borrow_mut().clear();
            desk.handle(&input(event, Point::new(5, 300)), &mut world);
            assert_eq!(heard.borrow().join(" "), hears, "{event:?}");
        }
    }

    #[test]
    fn a_letter_that_closes_a_window_is_not_written_in_the_one_below() {
        let mut world = World::new(Art::new(Pack::default()));
        let mut desk = Desk::default();
        let heard = Rc::new(RefCell::new(Vec::new()));
        for (name, modal) in [("main", false), ("dialog", true)] {
            let note = Note {
                name,
                modal,
                on_top: false,
                heard: Rc::clone(&heard),
            };
            desk.open(Box::new(note), &world);
        }
        for (key, hears) in [
            (Key::Char('a'), "dialog dialog"),
            (Key::Escape, "dialog reply main main"),
            (Key::Char('a'), "main main"),
        ] {
            heard.borrow_mut().clear();
            let input = input(Event::Key(key), Point::new(5, 300));
            desk.key(&input, Some('a'), &mut world);
            assert_eq!(heard.borrow().join(" "), hears, "{key:?}");
        }
    }

    #[test]
    fn a_dialog_with_a_list_dropped_hears_the_mouse_beyond_its_frame() {
        let mut world = World::new(Art::new(Pack::default()));
        let mut desk = Desk::default();
        let heard = Rc::new(RefCell::new(Vec::new()));
        let open = |desk: &mut Desk, world: &World, name| {
            let (modal, on_top, heard) = (true, false, Rc::clone(&heard));
            desk.open(
                Box::new(Note {
                    name,
                    modal,
                    on_top,
                    heard,
                }),
                world,
            );
        };
        let press = |desk: &mut Desk, world: &mut World| {
            heard.borrow_mut().clear();
            let corner = Point::new(5, 300);
            desk.handle(&input(Event::Press(Button::Left), corner), world);
            heard.borrow().join(" ")
        };
        open(&mut desk, &world, "main");
        open(&mut desk, &world, "dialog");
        assert_eq!(press(&mut desk, &mut world), "");
        desk.keep(1);
        open(&mut desk, &world, "dropped");
        assert_eq!(press(&mut desk, &mut world), "dropped");
    }

    #[test]
    fn a_window_that_starts_staying_on_top_rises_and_one_that_stops_is_covered() {
        let mut world = World::new(Art::new(Pack::default()));
        let mut desk = Desk::default();
        let heard = Rc::new(RefCell::new(Vec::new()));
        for name in ["main", "guide", "browser"] {
            let heard = Rc::clone(&heard);
            let note = Note {
                name,
                modal: false,
                on_top: false,
                heard,
            };
            desk.open(Box::new(note), &world);
        }
        let titles = |desk: &Desk, world: &World| {
            let names: Vec<String> = desk.windows.iter().map(|o| o.window.title(world)).collect();
            names.join(" ")
        };
        let click = |desk: &mut Desk, world: &mut World, at| {
            desk.handle(&input(Event::Press(Button::Left), at), world);
            desk.handle(&input(Event::Release(Button::Left), at), world);
        };
        let (on_guide, on_browser) = (Point::new(420, 420), Point::new(650, 350));
        let toggle = Event::Key(Key::F(9));
        click(&mut desk, &mut world, on_guide);
        assert_eq!(titles(&desk, &world), "main browser guide");
        desk.handle(&input(toggle, on_guide), &mut world);
        click(&mut desk, &mut world, on_browser);
        assert_eq!(
            titles(&desk, &world),
            "main browser guide",
            "the guide stays above the browser pressed last"
        );
        click(&mut desk, &mut world, on_guide);
        desk.handle(&input(toggle, on_guide), &mut world);
        click(&mut desk, &mut world, on_browser);
        assert_eq!(
            titles(&desk, &world),
            "main guide browser",
            "no longer on top, it is covered"
        );
    }

    #[test]
    fn a_window_that_stays_on_top_is_used_over_a_modal_one() {
        let mut world = World::new(Art::new(Pack::default()));
        let mut desk = Desk::default();
        let heard = Rc::new(RefCell::new(Vec::new()));
        let open = |desk: &mut Desk, world: &World, name, modal, on_top| {
            let heard = Rc::clone(&heard);
            desk.open(
                Box::new(Note {
                    name,
                    modal,
                    on_top,
                    heard,
                }),
                world,
            );
        };
        let tell = |desk: &mut Desk, world: &mut World, event, at| {
            heard.borrow_mut().clear();
            desk.handle(&input(event, at), world);
            heard.borrow().join(" ")
        };
        let titles = |desk: &Desk, world: &World| {
            let names: Vec<String> = desk.windows.iter().map(|o| o.window.title(world)).collect();
            names.join(" ")
        };
        let (corner, middle, edge) = (
            Point::new(5, 300),
            Point::new(512, 384),
            Point::new(380, 300),
        );
        let (press, release) = (Event::Press(Button::Left), Event::Release(Button::Left));
        let key = Event::Key(Key::F(4));
        open(&mut desk, &world, "main", false, false);
        open(&mut desk, &world, "tutor", false, true);
        assert_eq!(
            tell(&mut desk, &mut world, key, corner),
            "main",
            "the tutor leaves the keys"
        );
        open(&mut desk, &world, "dialog", true, false);
        assert_eq!(
            titles(&desk, &world),
            "main dialog tutor",
            "the tutor stays on top"
        );
        assert_eq!(desk.active(), 1, "the dialog is in use as it opens");
        assert_eq!(
            tell(&mut desk, &mut world, Event::Tick, corner),
            "tutor dialog"
        );
        assert_eq!(tell(&mut desk, &mut world, key, corner), "dialog");
        tell(&mut desk, &mut world, press, middle);
        assert_eq!(tell(&mut desk, &mut world, release, middle), "tutor");
        assert_eq!(tell(&mut desk, &mut world, key, middle), "dialog");
        assert_eq!(
            tell(&mut desk, &mut world, press, corner),
            "",
            "what lies below the dialog hears nothing"
        );
        tell(&mut desk, &mut world, release, corner);
        tell(&mut desk, &mut world, Event::Double(Button::Left), middle);
        tell(&mut desk, &mut world, release, middle);
        assert_eq!(titles(&desk, &world), "main dialog tutor panic");
        assert_eq!(tell(&mut desk, &mut world, key, middle), "panic");
        tell(&mut desk, &mut world, press, middle);
        tell(&mut desk, &mut world, release, middle);
        assert_eq!(
            titles(&desk, &world),
            "main dialog tutor panic",
            "pressed, what the tutor opened stays over it"
        );
        assert_eq!(
            tell(&mut desk, &mut world, Event::Key(Key::Escape), middle),
            "panic reply tutor tutor",
            "and answers to the tutor"
        );
        assert_eq!(tell(&mut desk, &mut world, key, middle), "dialog");
        tell(&mut desk, &mut world, press, edge);
        tell(&mut desk, &mut world, release, edge);
        tell(&mut desk, &mut world, Event::Key(Key::Escape), edge);
        assert_eq!(titles(&desk, &world), "main tutor");
        assert_eq!(tell(&mut desk, &mut world, key, corner), "main");
    }

    #[test]
    fn time_goes_on_under_what_a_window_that_plays_on_opened() {
        let mut world = World::new(Art::new(Pack::default()));
        let mut desk = Desk::default();
        let heard = Rc::new(RefCell::new(Vec::new()));
        for name in ["main", "recording"] {
            let note = Note {
                name,
                modal: true,
                on_top: false,
                heard: Rc::clone(&heard),
            };
            desk.open(Box::new(note), &world);
        }
        let middle = Point::new(512, 384);
        desk.handle(&input(Event::Double(Button::Left), middle), &mut world);
        desk.handle(&input(Event::Release(Button::Left), middle), &mut world);
        heard.borrow_mut().clear();
        desk.handle(&input(Event::Tick, middle), &mut world);
        assert_eq!(heard.borrow().join(" "), "panic recording");
    }

    #[test]
    fn a_window_wakes_the_one_that_opened_it_at_once_under_a_dialog() {
        let (mut desk, mut world, mut tell) = desk_with_sheet();
        let (corner, in_sheet) = (Point::new(5, 300), Point::new(800, 200));
        tell(&mut desk, &mut world, Event::Key(Key::F(3)), corner);
        tell(&mut desk, &mut world, Event::Double(Button::Left), corner);
        tell(&mut desk, &mut world, Event::Release(Button::Left), corner);
        assert_eq!(desk.len(), 3, "the main window has a dialog open");
        let right = Event::Press(Button::Right);
        let heard = tell(&mut desk, &mut world, right, in_sheet);
        assert_eq!(heard, "left panic sheet main");
    }

    #[test]
    fn a_window_that_opens_under_the_pointer_hears_of_it_at_once() {
        let (mut desk, mut world, mut tell) = desk_with_sheet();
        let middle = Point::new(SCREEN.width / 2, SCREEN.height / 2);
        let heard = tell(&mut desk, &mut world, Event::Double(Button::Left), middle);
        assert_eq!(heard, "main left main panic");
    }

    #[test]
    fn a_second_click_on_its_title_makes_a_window_as_large_as_it_gets_and_back() {
        let (mut desk, mut world, mut tell) = desk_with_sheet();
        tell(
            &mut desk,
            &mut world,
            Event::Key(Key::F(3)),
            Point::default(),
        );
        let (press, release) = (Event::Press(Button::Left), Event::Release(Button::Left));
        let again = Event::Double(Button::Left);
        let before = desk.windows[1].area();
        let all = Rect::new(-4, -4, SCREEN.width + 4, SCREEN.height + 4);
        let (title, top) = (Point::new(700, 110), Point::new(500, 9));
        tell(&mut desk, &mut world, again, title);
        tell(&mut desk, &mut world, release, title);
        assert_eq!(desk.windows[1].area(), all);
        tell(&mut desk, &mut world, press, top);
        tell(&mut desk, &mut world, Event::Move, Point::new(520, 60));
        tell(&mut desk, &mut world, release, Point::new(520, 60));
        assert_eq!(desk.windows[1].area(), all, "it is not moved by its title");
        tell(&mut desk, &mut world, again, top);
        assert_eq!(desk.windows[1].area(), before);
    }

    /// A desk with a main window and a window of the name over it.
    fn desk_with(name: &'static str, modal: bool) -> (Desk, World, Rc<RefCell<Vec<&'static str>>>) {
        let world = World::new(Art::new(Pack::default()));
        let mut desk = Desk::default();
        let heard = Rc::new(RefCell::new(Vec::new()));
        for (name, modal) in [("main", false), (name, modal)] {
            let heard = Rc::clone(&heard);
            let note = Note {
                name,
                modal,
                on_top: false,
                heard,
            };
            desk.open(Box::new(note), &world);
        }
        (desk, world, heard)
    }

    fn click(desk: &mut Desk, world: &mut World, at: Point) {
        desk.handle(&input(Event::Press(Button::Left), at), world);
        desk.handle(&input(Event::Release(Button::Left), at), world);
    }

    #[test]
    fn the_press_that_closes_a_menu_is_for_the_window_below_unless_the_right_button_opened_it() {
        use super::super::popup::PopupMenu;
        // One "main" more is the press itself.
        for (button, heard) in [
            (Button::Left, "reply main main main"),
            (Button::Right, "reply main main"),
        ] {
            let (mut desk, mut world, mut tell) = desk_with_sheet();
            let line = Item::Command {
                id: 1,
                text: "Line".to_string(),
                enabled: true,
                checked: false,
            };
            let Answer::Open(menu) = PopupMenu::at_rest(vec![line], Point::new(100, 100), button)
            else {
                panic!("a menu opens");
            };
            desk.open(menu, &world);
            let said = tell(
                &mut desk,
                &mut world,
                Event::Press(Button::Left),
                Point::new(5, 300),
            );
            assert_eq!((desk.len(), said.as_str()), (1, heard), "{button:?}");
        }
    }

    #[test]
    fn the_box_of_a_dialog_opens_its_menu_whose_close_closes_it() {
        let (mut desk, mut world, _) = desk_with("dialog", true);
        let open = &desk.windows[1];
        let system = open
            .button(FrameButton::System)
            .expect("a dialog has a box");
        let middle = Point::new(system.left + 9, system.top + 9);
        click(&mut desk, &mut world, middle);
        let in_hand = desk
            .system
            .as_ref()
            .expect("the box is in hand after the button comes up");
        let menu = in_hand.menu.as_ref().expect("and its menu is open");
        assert_eq!(menu.area().left, system.left);
        assert_eq!(menu.area().top, system.bottom);
        desk.handle(&input(Event::Key(Key::Escape), middle), &mut world);
        let in_hand = desk.system.as_ref().expect("Escape leaves the box in hand");
        assert!(in_hand.menu.is_none(), "with the menu put away");
        assert_eq!(desk.len(), 2);
        desk.handle(&input(Event::Key(Key::Escape), middle), &mut world);
        assert!(desk.system.is_none(), "and again lets go of the box");
        for key in [Key::F(10), Key::Right, Key::F(2)] {
            desk.handle(&input(Event::Key(key), middle), &mut world);
            assert!(desk.system.is_some(), "{key:?} leaves the box in hand");
        }
        desk.handle(&input(Event::Key(Key::Enter), middle), &mut world);
        assert!(
            desk.system.as_ref().is_some_and(|s| s.menu.is_some()),
            "Enter opens it again"
        );
        desk.handle(&input(Event::Key(Key::Char('c')), middle), &mut world);
        assert!(desk.system.is_none());
        assert_eq!(desk.len(), 1, "Close did what Escape does in the dialog");
    }

    #[test]
    fn the_arrow_down_makes_an_icon_that_a_second_click_opens_again() {
        let (mut desk, mut world, _) = desk_with("report", false);
        let smaller = desk.windows[1]
            .button(FrameButton::Smaller)
            .expect("a sizable window has the button");
        let on_it = Point::new(smaller.left + 5, smaller.top + 5);
        click(&mut desk, &mut world, on_it);
        assert!(desk.windows[1].icon.is_some());
        assert_eq!(desk.used, 0, "the main window is in use again");
        let picture = desk.windows[1].icon_area().expect("an icon has a place");
        assert_eq!(
            (picture.left, picture.bottom),
            (21, SCREEN.height - ICON_ABOVE_FOOT + ICON)
        );
        let on_icon = Point::new(picture.left + 10, picture.top + 10);
        assert_eq!(desk.under(on_icon, &world), Some(1));
        click(&mut desk, &mut world, on_icon);
        assert!(desk.system.is_some(), "a click on the icon opens its menu");
        desk.handle(&input(Event::Key(Key::Escape), on_icon), &mut world);
        desk.handle(&input(Event::Key(Key::Escape), on_icon), &mut world);
        let away = Point::new(on_icon.x + 300, on_icon.y - 400);
        desk.handle(&input(Event::Press(Button::Left), on_icon), &mut world);
        desk.handle(&input(Event::Move, away), &mut world);
        desk.handle(&input(Event::Release(Button::Left), away), &mut world);
        assert!(
            desk.system.is_none(),
            "an icon that was moved opens no menu"
        );
        let there = Point::new(picture.left + 301, picture.top - 399);
        assert_eq!(desk.windows[1].icon, Some(there));
        click(&mut desk, &mut world, away);
        desk.handle(&input(Event::Double(Button::Left), away), &mut world);
        desk.handle(&input(Event::Release(Button::Left), away), &mut world);
        assert_eq!(desk.windows[1].icon, None);
        assert_eq!(desk.used, 1);
    }

    #[test]
    fn the_keys_move_a_window_nine_pixels_a_step_until_enter_and_not_at_all_after_escape() {
        let (mut desk, mut world, _) = desk_with("dialog", true);
        let before = desk.windows[1].corner;
        let anywhere = Point::new(10, 10);
        let key = |desk: &mut Desk, world: &mut World, key, alt| {
            let mut input = input(Event::Key(key), anywhere);
            input.mods.alt = alt;
            desk.handle(&input, world);
        };
        key(&mut desk, &mut world, Key::Char(' '), true);
        assert!(desk.system.is_some(), "Alt+Space opens the menu");
        key(&mut desk, &mut world, Key::Char('m'), false);
        assert!(desk.moving.is_some());
        for k in [Key::Right, Key::Right, Key::Down] {
            key(&mut desk, &mut world, k, false);
        }
        key(&mut desk, &mut world, Key::Enter, false);
        assert_eq!(
            desk.windows[1].corner,
            Point::new(before.x + 18, before.y + 9)
        );
        key(&mut desk, &mut world, Key::Char(' '), true);
        key(&mut desk, &mut world, Key::Char('m'), false);
        key(&mut desk, &mut world, Key::Left, false);
        key(&mut desk, &mut world, Key::Escape, false);
        assert!(desk.moving.is_none());
        assert_eq!(
            desk.windows[1].corner,
            Point::new(before.x + 18, before.y + 9)
        );
    }

    #[test]
    fn escape_over_a_note_closes_the_dialog_under_it_too() {
        let (mut desk, mut world, _) = desk_with("dialog", true);
        let Answer::Open(note) =
            super::super::popup::Popup::text(Point::new(400, 400), "a note", 100)
        else {
            panic!("a note opens");
        };
        desk.open(note, &world);
        assert_eq!(desk.len(), 3);
        let anywhere = Point::new(10, 10);
        desk.handle(&input(Event::Tick, anywhere), &mut world);
        desk.handle(&input(Event::Key(Key::Escape), anywhere), &mut world);
        assert_eq!(desk.len(), 1, "the note and the dialog are gone");
    }

    #[test]
    fn a_message_box_without_cancel_minds_neither_escape_nor_a_double_click_on_its_box() {
        use super::super::message::{Buttons, Icon, MessageBox};
        let (mut desk, mut world, _) = desk_with("dialog", true);
        let anywhere = Point::new(10, 10);
        for (buttons, closes) in [(Buttons::Ok, false), (Buttons::OkCancel, true)] {
            let Answer::Open(message) = MessageBox::new(Icon::Information, "Said.", buttons).open()
            else {
                panic!("a box opens");
            };
            desk.open(message, &world);
            assert_eq!(
                desk.windows[2].system_items().len(),
                1 + usize::from(closes)
            );
            desk.handle(&input(Event::Key(Key::Escape), anywhere), &mut world);
            assert_eq!(
                desk.len() == 2,
                closes,
                "Escape closes only with a Cancel button"
            );
            if closes {
                continue;
            }
            let system = desk.windows[2].button(FrameButton::System).expect("a box");
            let on_it = Point::new(system.left + 9, system.top + 9);
            desk.handle(&input(Event::Double(Button::Left), on_it), &mut world);
            desk.handle(&input(Event::Release(Button::Left), on_it), &mut world);
            assert_eq!(desk.len(), 3, "a double click on the box closes nothing");
            desk.handle(&input(Event::Key(Key::Enter), anywhere), &mut world);
            assert_eq!(desk.len(), 2);
        }
    }
}
