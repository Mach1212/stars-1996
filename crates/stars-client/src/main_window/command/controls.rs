//! The controls on the tiles, as Windows 3.11 and the game draw them there.

use crate::gfx::{Canvas, Color, Font, Paint, Pattern, Point, Rect, Size, SCREEN};
use crate::input::{Button, Event, Input, Key};
use crate::win::look::{
    arrow_button, marked_text, raise, without_mark, Arrow, ACTIVE, BAR, FACE, HILITE, SHADOW, TEXT,
};
use crate::win::scroll::Scroll;
use crate::win::{Answer, Frame, Reply, Window};
use crate::world::World;

pub const LINE: i32 = Font::Arial8.height();
pub const BOLD: Font = Font::Arial8Bold;
pub const PLAIN: Font = Font::Arial8;
/// How high the buttons of the tiles are.
pub const BUTTON: i32 = 3 * LINE / 2;
/// How high a list that drops down is while closed: one whose items the game draws, and any other.
pub const DROP: i32 = 22;
pub const PLAIN_DROP: i32 = 21;
/// How high an item is that the game draws itself.
pub const ITEM: i32 = LINE + 2;

/// The colors of ironium, boranium, germanium, colonists and fuel.
pub const CARGO: [Color; 5] = [
    Color::BLUE,
    Color::DARK_GREEN,
    Color::YELLOW,
    Color::WHITE,
    Color::RED,
];

/// What the dots around what has the keyboard come out as on the color of what is selected.
const FOCUS_ON_SELECTED: Color = Color(255, 251, 240);

/// The dots Windows frames what has the keyboard with in a control of its own: every other
/// pixel, counted from the control's corner, the second one first.
fn own_dots(control: Rect, color: Color) -> Pattern {
    Pattern::every_other(Point::new(control.left + 1, control.top), color)
}

/// How the mouse holds a button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Press {
    pub down: bool,
    /// The mouse went down on it and has not been let go.
    pub held: bool,
}

/// The dotted frame around what has the keyboard. Its corners are drawn twice and so not at all.
pub fn focus_dots(canvas: &mut Canvas, area: Rect, dots: Pattern) {
    let Rect {
        left,
        top,
        right,
        bottom,
    } = area;
    canvas.fill(Rect::new(left + 1, top, right - 1, top + 1), dots);
    canvas.fill(Rect::new(left + 1, bottom - 1, right - 1, bottom), dots);
    canvas.fill(Rect::new(left, top + 1, left + 1, bottom - 1), dots);
    canvas.fill(Rect::new(right - 1, top + 1, right, bottom - 1), dots);
}

/// A push button of Windows with the pane's font. The pane is white behind its corners.
pub fn push_button(canvas: &mut Canvas, area: Rect, label: &str, enabled: bool, press: Press) {
    let Rect {
        left,
        top,
        right,
        bottom,
    } = area;
    canvas.fill(area, HILITE);
    canvas.fill(Rect::new(left + 1, top, right - 1, top + 1), TEXT);
    canvas.fill(Rect::new(left + 1, bottom - 1, right - 1, bottom), TEXT);
    canvas.fill(Rect::new(left, top + 1, left + 1, bottom - 1), TEXT);
    canvas.fill(Rect::new(right - 1, top + 1, right, bottom - 1), TEXT);
    let inner = area.grow(-1, -1);
    if press.down {
        canvas.fill(inner, FACE);
        canvas.fill(Rect::at(inner.left, inner.top, inner.width(), 1), SHADOW);
        canvas.fill(Rect::at(inner.left, inner.top, 1, inner.height()), SHADOW);
    } else {
        raise(canvas, inner, 2, 2);
    }
    let shift = i32::from(press.down);
    let width = BOLD.width(&without_mark(label));
    let at = Point::new(
        left + (area.width() - width - 2) / 2 + shift,
        top + (area.height() - LINE + 1) / 2 + shift,
    );
    let paint = if enabled {
        Paint::Solid(TEXT)
    } else {
        Paint::Pattern(Pattern::every_other(at, TEXT))
    };
    marked_text(canvas, at, label, BOLD, paint);
    if press.held {
        let around = Rect::new(at.x - 2, at.y - 1, at.x + width + 2, at.y + LINE - 1);
        let dots = own_dots(area, SHADOW);
        focus_dots(canvas, around, dots);
    }
}

/// The frame that follows the pointer while a tile is dragged: two pixels of every other dot.
pub fn drag_frame(canvas: &mut Canvas, area: Rect) {
    let dots = canvas.screen_dots(TEXT);
    let Rect {
        left,
        top,
        right,
        bottom,
    } = area;
    canvas.fill(Rect::new(left, top, right, top + 2), dots);
    canvas.fill(Rect::new(left, bottom - 2, right, bottom), dots);
    canvas.fill(Rect::new(left, top + 2, left + 2, bottom - 2), dots);
    canvas.fill(Rect::new(right - 2, top + 2, right, bottom - 2), dots);
}

/// A bold name at the left of a line.
pub fn label(canvas: &mut Canvas, x: i32, y: i32, text: &str) {
    canvas.text(x, y, text, BOLD, TEXT);
}

/// A figure that ends at `right`. One wider than `room` loses its start.
pub fn figure(canvas: &mut Canvas, right: i32, y: i32, text: &str, room: i32) {
    colored_figure(canvas, right, y, text, room, TEXT);
}

pub fn colored_figure(
    canvas: &mut Canvas,
    right: i32,
    y: i32,
    text: &str,
    room: i32,
    color: Color,
) {
    let place = Rect::new(right - room.max(0), y, right, y + LINE);
    canvas.clipped(place, |canvas| {
        canvas.text_right(right, y, text, PLAIN, color);
    });
}

/// The light line that divides a tile.
pub fn rule(canvas: &mut Canvas, tile: Rect, y: i32) {
    canvas.fill(Rect::at(tile.left, y, tile.width(), 1), HILITE);
}

/// A bar of parts in their colors, `total` long, with a text over it when that fits.
pub fn gauge(canvas: &mut Canvas, area: Rect, parts: &[(i32, Color)], total: i32, text: &str) {
    canvas.frame(area, TEXT);
    let inner = area.grow(-1, -1);
    canvas.fill(inner, FACE);
    // Above ten million the original counts in thousands, to stay within its numbers.
    let unit = if total >= 10_000_000 { 1000 } else { 1 };
    let (total, mut sum, mut left) = (i64::from(total / unit), 0, inner.left);
    for (amount, color) in parts {
        if total <= 0 {
            break;
        }
        sum += i64::from(amount / unit);
        let reach = i64::from(inner.width()) * sum / total;
        let right = (inner.left + i32::try_from(reach).unwrap_or(i32::MAX - inner.left))
            .clamp(left, inner.right);
        canvas.fill(Rect::new(left, inner.top, right, inner.bottom), *color);
        left = right;
    }
    if BOLD.width(text) < area.width() - 3 {
        canvas.text_in(area, text, BOLD, TEXT);
    }
}

/// The square with a blue diamond that stands for a menu.
pub fn diamond(canvas: &mut Canvas, area: Rect) {
    let middle = area.left + area.width() / 2;
    let (first, last) = (area.top + 1, area.bottom - 2);
    for step in 0..=(last - first) / 2 {
        for y in [first + step, last - step] {
            canvas.fill(Rect::at(middle - 1 - step, y, 2, 1), HILITE);
        }
    }
    canvas.fill(Rect::at(middle, area.top, 1, 1), SHADOW);
    canvas.fill(Rect::at(middle, area.bottom - 1, 1, 1), SHADOW);
    for step in 0..=(last - first) / 2 {
        for y in [first + step, last - step] {
            canvas.fill(Rect::at(middle + step, y, 2, 1), SHADOW);
        }
    }
    let (first, last) = (area.top + 4, area.bottom - 5);
    for step in 0..=(last - first) / 2 {
        for y in [first + step, last - step] {
            canvas.fill(Rect::at(middle - step, y, 2 * step + 1, 1), Color::BLUE);
        }
    }
}

/// A box to check with its label, as Windows draws one on the gray of the pane.
pub fn check_box(canvas: &mut Canvas, at: Point, text: &str, checked: bool, press: Press) {
    let mark = Rect::at(at.x, at.y, 13, 13);
    canvas.frame(mark, TEXT);
    if press.down {
        canvas.frame(mark.grow(-1, -1), TEXT);
    }
    if checked {
        let last = Point::new(mark.right - 1, mark.bottom - 1);
        canvas.line(Point::new(mark.left, mark.top), last, TEXT);
        canvas.line(
            Point::new(mark.left, mark.bottom - 1),
            Point::new(mark.right - 1, mark.top),
            TEXT,
        );
    }
    let width = canvas.text(at.x + 17, at.y + 1, text, BOLD, TEXT);
    if press.held {
        let around = Rect::at(at.x + 16, at.y, width + 2, LINE);
        let dots = own_dots(mark, SHADOW);
        focus_dots(canvas, around, dots);
    }
}

/// An item of a list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub text: String,
    /// What stands at its right end.
    pub figure: String,
    pub color: Color,
    pub italic: bool,
    /// How much of it is red from the left, in percent: the damage of ships.
    pub damage: i32,
}

impl Item {
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        Self::colored(text, TEXT)
    }

    #[must_use]
    pub fn colored(text: impl Into<String>, color: Color) -> Self {
        Self {
            text: text.into(),
            figure: String::new(),
            color,
            italic: false,
            damage: 0,
        }
    }
}

/// The font of a list and how high its items are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    /// A list of Windows: bold, with what is selected in the color of the system.
    System,
    /// A list of bold items that the game draws: what is selected takes its color as its ground.
    Bold,
    /// The same in the plain font.
    Plain,
}

impl Style {
    #[must_use]
    pub const fn line(self) -> i32 {
        match self {
            Self::System => LINE,
            Self::Bold | Self::Plain => ITEM,
        }
    }

    const fn font(self, italic: bool) -> Font {
        match (self, italic) {
            (Self::Plain, false) => PLAIN,
            (Self::Plain, true) => Font::Arial8BoldItalic,
            _ => BOLD,
        }
    }
}

/// Draws an item of a list into its line.
pub fn draw_item(canvas: &mut Canvas, place: Rect, item: &Item, style: Style, selected: bool) {
    let (ground, color, at) = match (style, selected) {
        (Style::System, true) => (ACTIVE, TEXT, Point::new(place.left + 2, place.top)),
        (Style::System, false) => (HILITE, item.color, Point::new(place.left + 2, place.top)),
        (_, true) => (
            item.color,
            HILITE,
            Point::new(place.left + 2, place.top + 1),
        ),
        (_, false) => (
            HILITE,
            item.color,
            Point::new(place.left + 2, place.top + 1),
        ),
    };
    canvas.fill(place, ground);
    if item.damage > 0 {
        let width = place.width() * item.damage.min(100) / 100;
        canvas.fill(
            Rect::at(place.left, place.top, width, place.height()),
            Color::RED,
        );
    }
    let font = style.font(item.italic);
    let room = place.right - 2 - at.x;
    let fits = |count: &usize| {
        let start: String = item.text.chars().take(*count).collect();
        font.width(&start) <= room
    };
    let count = (0..=item.text.chars().count()).rev().find(fits);
    let shown: String = item.text.chars().take(count.unwrap_or(0)).collect();
    canvas.text(at.x, at.y, &shown, font, color);
    canvas.text_right(
        place.right - 2,
        at.y,
        &item.figure,
        style.font(false),
        color,
    );
}

/// How a list stands in its frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListLook {
    pub style: Style,
    pub selected: Option<usize>,
    /// Whether the list has the keyboard, which shows on what is selected.
    pub focused: bool,
    /// Which item shows the keyboard while none is selected.
    pub caret: usize,
    /// Whether its scroll bar shows even when there is nothing to scroll.
    pub always_bar: bool,
}

/// Where the scroll bar of a list is, if it has one.
#[must_use]
pub fn list_bar(area: Rect, scroll: &Scroll, always: bool) -> Option<Rect> {
    (always || scroll.furthest() > 0)
        .then(|| Rect::new(area.right - BAR, area.top, area.right, area.bottom))
}

/// The item of a list at a place.
#[must_use]
pub fn list_item_at(
    area: Rect,
    scroll: &Scroll,
    look: ListLook,
    count: usize,
    at: Point,
) -> Option<usize> {
    let bar = list_bar(area, scroll, look.always_bar);
    let inside = area.grow(-1, -1).contains(at) && bar.is_none_or(|bar| !bar.contains(at));
    let line = (at.y - area.top - 1).div_euclid(look.style.line());
    let index = usize::try_from(scroll.at + line).ok()?;
    (inside && index < count).then_some(index)
}

/// The item of a list at the height of a place, for a pointer that goes anywhere while the list
/// holds the mouse: above the list it is the first item that shows, below the items the last.
#[must_use]
pub fn list_item_level(
    area: Rect,
    scroll: &Scroll,
    look: ListLook,
    count: usize,
    at: Point,
) -> Option<usize> {
    let line = (at.y - area.top - 1).div_euclid(look.style.line());
    let last = i32::try_from(count).ok()?.min(scroll.at + scroll.shown) - 1;
    let index = (scroll.at + line).clamp(scroll.at, last.max(scroll.at));
    usize::try_from(index).ok().filter(|index| *index < count)
}

pub fn draw_list(canvas: &mut Canvas, area: Rect, items: &[Item], scroll: &Scroll, look: ListLook) {
    canvas.fill(area, HILITE);
    canvas.frame(area, TEXT);
    let bar = list_bar(area, scroll, look.always_bar);
    let right = bar.map_or(area.right - 1, |bar| bar.left);
    let inside = Rect::new(area.left + 1, area.top + 1, right, area.bottom - 1);
    let line = look.style.line();
    let first = usize::try_from(scroll.at).unwrap_or(0);
    canvas.clipped(inside, |canvas| {
        for (row, (index, item)) in (0..).zip(items.iter().enumerate().skip(first)) {
            let top = inside.top + row * line;
            if top >= inside.bottom {
                break;
            }
            let place = Rect::new(inside.left, top, inside.right, top + line);
            let selected = look.selected == Some(index);
            draw_item(canvas, place, item, look.style, selected);
            if selected && look.focused && look.style == Style::System {
                let dots = own_dots(area, FOCUS_ON_SELECTED);
                focus_dots(canvas, place, dots);
            } else if selected && look.focused {
                let Color(r, g, b) = item.color;
                focus_dots_whole(canvas, place, Color(!r, !g, !b));
            } else if look.focused && look.selected.is_none() && index == look.caret {
                focus_dots_whole(canvas, place, TEXT);
            }
        }
    });
    match bar {
        Some(bar) if scroll.furthest() > 0 => scroll.draw(canvas, bar),
        Some(bar) => idle_bar(canvas, bar),
        None => {}
    }
}

/// A scroll bar with nothing to scroll: the white of the list shows between its arrows.
fn idle_bar(canvas: &mut Canvas, bar: Rect) {
    canvas.fill(bar, HILITE);
    canvas.frame(bar, TEXT);
    let up = Rect::new(bar.left, bar.top, bar.right, bar.top + BAR);
    let down = Rect::new(bar.left, bar.bottom - BAR, bar.right, bar.bottom);
    arrow_button(canvas, up, Arrow::Up, false, true);
    arrow_button(canvas, down, Arrow::Down, false, true);
}

/// How many items of a list show at once.
#[must_use]
pub fn list_rows(area: Rect, style: Style) -> i32 {
    (area.height() - 2) / style.line()
}

/// The field of a list that drops down, with what is chosen in it.
pub fn drop_field(canvas: &mut Canvas, area: Rect, item: Option<&Item>, style: Style, focus: bool) {
    canvas.fill(area, HILITE);
    canvas.frame(area, TEXT);
    let button = Rect::new(area.right - BAR, area.top, area.right, area.bottom);
    arrow_button(canvas, button, Arrow::Drop, false, false);
    let Some(item) = item else { return };
    let chosen = Rect::new(
        area.left + 2,
        area.top + 2,
        button.left - 1,
        area.bottom - 2,
    );
    if style == Style::System {
        if focus {
            canvas.fill(chosen, ACTIVE);
            let dots = own_dots(area, TEXT);
            focus_dots(canvas, chosen, dots);
        }
        canvas.clipped(chosen, |canvas| {
            canvas.text(area.left + 3, area.top + 3, &item.text, BOLD, item.color);
        });
        return;
    }
    let place = chosen.grow(-1, -1);
    if focus {
        canvas.fill(chosen, ACTIVE);
        canvas.clipped(place, |canvas| draw_item(canvas, place, item, style, true));
        focus_dots_whole(canvas, place, ACTIVE);
    } else {
        canvas.clipped(place, |canvas| draw_item(canvas, place, item, style, false));
    }
}

/// A dotted frame with its corners, where it is drawn in one go.
fn focus_dots_whole(canvas: &mut Canvas, area: Rect, color: Color) {
    let dots = canvas.screen_dots(color);
    canvas.fill(Rect::at(area.left, area.top, area.width(), 1), dots);
    canvas.fill(Rect::at(area.left, area.bottom - 1, area.width(), 1), dots);
    canvas.fill(Rect::at(area.left, area.top, 1, area.height()), dots);
    canvas.fill(Rect::at(area.right - 1, area.top, 1, area.height()), dots);
}

/// Where a key takes the choice in a list of `count` items of which `page` show, if anywhere.
#[must_use]
pub fn moved_by(key: Key, at: Option<usize>, count: usize, page: i32) -> Option<usize> {
    let last = count.checked_sub(1)?;
    let page = usize::try_from(page - 1).unwrap_or(1).max(1);
    let next = match (key, at) {
        (Key::Up | Key::Left, Some(at)) => at.saturating_sub(1),
        (Key::Down | Key::Right, Some(at)) => at + 1,
        (Key::PageUp, Some(at)) => at.saturating_sub(page),
        (Key::PageDown, Some(at)) => at + page,
        (Key::End, _) => last,
        (Key::Up | Key::Left | Key::Down | Key::Right | Key::PageUp | Key::PageDown, None)
        | (Key::Home, _) => 0,
        _ => return None,
    };
    Some(next.min(last))
}

/// Where a key or a letter takes the choice in a list. A letter goes to the next item that
/// begins with it, after the chosen one and then from the top, as lists of Windows do.
#[must_use]
pub fn key_choice(key: Key, items: &[Item], at: Option<usize>, page: i32) -> Option<usize> {
    let Key::Char(letter) = key else {
        return moved_by(key, at, items.len(), page);
    };
    let begins = |index: &usize| {
        let first = items[*index].text.chars().next();
        first.is_some_and(|first| first.eq_ignore_ascii_case(&letter))
    };
    let from = at.map_or(0, |at| at + 1).min(items.len());
    (from..items.len()).chain(0..from).find(begins)
}

/// How many items the list of a closed field shows once it drops down. `full` is how high the
/// original makes the list with its field.
#[must_use]
pub fn drop_rows(field: Rect, full: i32, style: Style) -> i32 {
    ((full - field.height() + 1 - 2) / style.line()).max(1)
}

/// The keys the window takes before a control sees them, but for those it leaves all keys to.
#[must_use]
pub fn window_takes(key: Key) -> bool {
    matches!(
        key,
        Key::Backspace
            | Key::Delete
            | Key::Up
            | Key::Down
            | Key::Home
            | Key::End
            | Key::Char('0'..='9' | ',' | '.' | '<' | '>' | '[' | ']' | '{' | '}')
    )
}

/// Whether a key opens the menu or stands for one of its lines.
fn for_menu(input: &Input) -> bool {
    match input.event {
        Event::Key(Key::F(_) | Key::Alt) => true,
        Event::Key(_) => input.mods.alt || input.mods.ctrl,
        _ => false,
    }
}

/// What an open list tells as it closes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chose {
    /// An item, by the mouse.
    Item(usize),
    /// An item, by a key: the list is to open again, showing from the second number on.
    Kept(usize, i32),
    /// Nothing: a button of the mouse went down beside the list, at this place on the screen.
    /// What is there takes the press, as if the list had not been in the way.
    Beside(Point, Button),
}

/// A reply is one number. Above an item chosen by a key is the first item that showed, counted
/// from one; a press beside the list is below zero, with its place and its button.
const STAYS_OPEN: i32 = 1 << 16;
const ACROSS: i32 = 1 << 12;

impl Chose {
    fn reply(self) -> Reply {
        let number = |count: usize| i32::try_from(count).unwrap_or(0);
        Reply::Number(match self {
            Self::Item(item) => number(item),
            Self::Kept(item, top) => number(item) + (top + 1) * STAYS_OPEN,
            Self::Beside(at, button) => {
                let right = i32::from(button == Button::Right);
                let (x, y) = (at.x.clamp(0, ACROSS - 1), at.y.clamp(0, ACROSS - 1));
                -1 - (x + ACROSS * (y + ACROSS * right))
            }
        })
    }

    #[must_use]
    pub fn of(reply: i32) -> Self {
        if reply < 0 {
            let packed = -1 - reply;
            let at = Point::new(packed % ACROSS, packed / ACROSS % ACROSS);
            let button = match packed / (ACROSS * ACROSS) {
                0 => Button::Left,
                _ => Button::Right,
            };
            return Self::Beside(at, button);
        }
        let item = usize::try_from(reply % STAYS_OPEN).unwrap_or(0);
        match reply / STAYS_OPEN {
            0 => Self::Item(item),
            top => Self::Kept(item, top - 1),
        }
    }
}

/// The list of a field that dropped down. It covers the screen so that a press anywhere reaches
/// it, and replies with what [`Chose::of`] reads.
pub struct DropList {
    area: Rect,
    items: Vec<Item>,
    style: Style,
    selected: Option<usize>,
    scroll: Scroll,
    /// A button of the mouse is down, so that the pointer chooses as it moves.
    tracking: bool,
    /// The item the held mouse is level with, and whether the pointer is on it: only there is it
    /// chosen when the button comes up.
    tracked: Option<(usize, bool)>,
    /// A key chose in it, which shows on the item chosen.
    keyed: bool,
    /// The window takes its keys before the list, as it does over the battle plans.
    window_first: bool,
}

impl DropList {
    /// `field` is where the closed list is on the screen, and `full` how high the original makes
    /// the list with its field. `again` is the first item to show when the list opens anew after
    /// a key chose; else the mouse opened it and holds it. With `window_first` the keys of
    /// [`window_takes`] are not for the list.
    #[must_use]
    pub fn answer(
        field: Rect,
        full: i32,
        items: Vec<Item>,
        (style, selected): (Style, Option<usize>),
        again: Option<i32>,
        window_first: bool,
    ) -> Answer {
        let rows = drop_rows(field, full, style);
        let height = rows * style.line() + 2;
        let below = field.bottom - 1;
        let top = if below + height > SCREEN.height {
            field.top + 1 - height
        } else {
            below
        };
        let mut scroll = Scroll::default();
        scroll.shown = rows;
        scroll.total = i32::try_from(items.len()).unwrap_or(i32::MAX);
        let chosen = selected.and_then(|at| i32::try_from(at).ok());
        // A list opens with what is chosen at its top, as far as it can be scrolled.
        scroll.go(again.or(chosen).unwrap_or(0));
        Answer::Open(Box::new(Self {
            area: Rect::at(field.left, top, field.width(), height),
            items,
            style,
            selected,
            scroll,
            tracking: again.is_none(),
            tracked: None,
            keyed: again.is_some(),
            window_first,
        }))
    }

    fn look(&self) -> ListLook {
        let (selected, caret) = match self.tracked {
            Some((item, on_it)) => (on_it.then_some(item), item),
            None => (self.selected, 0),
        };
        ListLook {
            style: self.style,
            selected,
            focused: self.keyed || self.tracked.is_some(),
            caret,
            always_bar: false,
        }
    }

    /// Follows the held mouse, once it has been in the list.
    fn track(&mut self, input: &Input) {
        if self.tracked.is_none() && !self.area.contains(input.at) {
            return;
        }
        self.scroll.roll(input, self.area);
        let count = self.items.len();
        let level = list_item_level(self.area, &self.scroll, self.look(), count, input.at);
        self.tracked = level.map(|item| (item, self.item_at(input.at).is_some()));
    }

    fn item_at(&self, at: Point) -> Option<usize> {
        list_item_at(self.area, &self.scroll, self.look(), self.items.len(), at)
    }

    /// What a key answers: the item it chose, with the first item to show so that the chosen
    /// one is in sight.
    fn key(&self, key: Key) -> Answer {
        let next = key_choice(key, &self.items, self.selected, self.scroll.shown);
        let Some(next) = next.filter(|next| Some(*next) != self.selected) else {
            return Answer::Nothing;
        };
        let row = i32::try_from(next).unwrap_or(0);
        let top = self
            .scroll
            .at
            .clamp(row - self.scroll.shown + 1, row)
            .max(0);
        Answer::Close(Chose::Kept(next, top).reply())
    }
}

impl Window for DropList {
    fn frame(&self) -> Frame {
        Frame::Bare
    }

    fn title(&self, _world: &World) -> String {
        String::new()
    }

    fn size(&self) -> Size {
        SCREEN
    }

    fn activates(&self) -> bool {
        false
    }

    fn passes_keys(&self, input: &Input) -> bool {
        match input.event {
            // The map reads these wherever the keyboard is.
            Event::Key(Key::Char('v')) | Event::Text('+' | '-' | 'v' | 'V') => true,
            Event::Key(key) => for_menu(input) || self.window_first && window_takes(key),
            _ => false,
        }
    }

    fn draw(&mut self, canvas: &mut Canvas, _world: &World) {
        draw_list(canvas, self.area, &self.items, &self.scroll, self.look());
    }

    fn handle(&mut self, input: &Input, _world: &mut World) -> Answer {
        let bar = list_bar(self.area, &self.scroll, false);
        if let Some(bar) = bar {
            let on_bar = bar.contains(input.at) && input.pressed();
            if on_bar || self.scroll.is_held() {
                self.scroll.handle(input, bar);
                return Answer::Nothing;
            }
        }
        match input.event {
            Event::Press(button) | Event::Double(button) if !self.area.contains(input.at) => {
                return Answer::Close(Chose::Beside(input.screen, button).reply());
            }
            Event::Press(_) | Event::Double(_) => {
                self.tracking = true;
                self.track(input);
            }
            Event::Move | Event::Tick if self.tracking => self.track(input),
            Event::Release(_) if self.tracking => {
                self.tracking = false;
                self.track(input);
                return match self.tracked {
                    Some((item, true)) => Answer::Close(Chose::Item(item).reply()),
                    Some((_, false)) => Answer::Close(Reply::Cancel),
                    None => Answer::Nothing,
                };
            }
            // Escape and Enter do not close the list of a field that is not in a dialog.
            Event::Key(Key::Escape | Key::Enter) => {}
            // Saving the turn takes the keyboard from nobody, so the list stays open.
            Event::Key(Key::Char('s')) if input.mods.ctrl => {}
            // The menu takes its keys as what lies beside the list takes a press. The corner of the
            // screen is no part of the pane.
            _ if for_menu(input) => {
                return Answer::Close(Chose::Beside(Point::default(), Button::Left).reply());
            }
            Event::Key(key) if !self.passes_keys(input) => return self.key(key),
            _ => {}
        }
        Answer::Nothing
    }
}

/// The field a number of up to four digits is written in.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NumberField {
    digits: String,
    /// Where the next digit goes, and where what is selected ends.
    caret: usize,
    anchor: usize,
}

impl NumberField {
    const LONGEST: usize = 4;
    /// How far inside the field its digits begin.
    const INSET: i32 = 3;

    #[must_use]
    pub fn value(&self) -> i32 {
        self.digits.parse().unwrap_or(0)
    }

    /// Writes a number into the field, as when it comes to stand for another order.
    pub fn set(&mut self, value: i32) {
        self.digits = value.to_string();
        (self.caret, self.anchor) = (0, 0);
    }

    fn selected(&self) -> std::ops::Range<usize> {
        self.caret.min(self.anchor)..self.caret.max(self.anchor)
    }

    fn width_to(&self, end: usize) -> i32 {
        BOLD.width(&self.digits[..end.min(self.digits.len())])
    }

    /// The gap between two digits that is nearest to a place across the field.
    fn gap_at(&self, x: i32) -> usize {
        let x = x - Self::INSET;
        let middle = |digit: usize| (self.width_to(digit) + self.width_to(digit + 1)) / 2;
        let before = |digit: &usize| middle(*digit) <= x;
        (0..self.digits.len()).take_while(before).count()
    }

    /// The mouse went down at a place across the field.
    pub fn press(&mut self, x: i32) {
        self.caret = self.gap_at(x);
        self.anchor = self.caret;
    }

    /// The mouse moved with its button down: what lies between is selected.
    pub fn drag(&mut self, x: i32) {
        self.caret = self.gap_at(x);
    }

    pub fn select_all(&mut self) {
        (self.anchor, self.caret) = (0, self.digits.len());
    }

    fn remove_selected(&mut self) -> bool {
        let selected = self.selected();
        let any = !selected.is_empty();
        (self.caret, self.anchor) = (selected.start, selected.start);
        self.digits.replace_range(selected, "");
        any
    }

    /// Takes a letter that was typed: only digits are written. Whether what is written changed.
    pub fn write(&mut self, letter: char) -> bool {
        if !letter.is_ascii_digit() {
            return false;
        }
        let removed = self.remove_selected();
        if self.digits.len() >= Self::LONGEST {
            return removed;
        }
        self.digits.insert(self.caret, letter);
        self.caret += 1;
        self.anchor = self.caret;
        true
    }

    /// Takes a key. Whether what is written changed.
    pub fn key(&mut self, key: Key, shift: bool) -> bool {
        let last = self.digits.len();
        let changed = match key {
            Key::Backspace | Key::Delete if !self.selected().is_empty() => {
                return self.remove_selected();
            }
            Key::Backspace if self.caret > 0 => {
                self.caret -= 1;
                self.digits.remove(self.caret);
                true
            }
            Key::Delete if self.caret < last => {
                self.digits.remove(self.caret);
                true
            }
            Key::Left | Key::Up => {
                self.caret = self.caret.saturating_sub(1);
                false
            }
            Key::Right | Key::Down => {
                self.caret = (self.caret + 1).min(last);
                false
            }
            Key::Home => {
                self.caret = 0;
                false
            }
            Key::End => {
                self.caret = last;
                false
            }
            _ => return false,
        };
        if changed || !shift {
            self.anchor = self.caret;
        }
        changed
    }

    /// Draws the field. `focused` says whether it has the keyboard, and `caret` whether the line
    /// that marks where digits go shows at this moment.
    pub fn draw(
        &self,
        canvas: &mut Canvas,
        area: Rect,
        enabled: bool,
        (focused, caret): (bool, bool),
    ) {
        canvas.fill(area, HILITE);
        canvas.frame(area, TEXT);
        let (x, y) = (area.left + Self::INSET, area.top + 3);
        let selected = self.selected();
        if focused && !selected.is_empty() {
            let from = x + self.width_to(selected.start);
            let to = x + self.width_to(selected.end);
            canvas.fill(Rect::new(from, y, to, y + LINE), ACTIVE);
        }
        let color = if enabled { TEXT } else { FACE };
        canvas.text(x, y, &self.digits, BOLD, color);
        if focused && caret {
            canvas.fill(Rect::at(x + self.width_to(self.caret), y, 1, LINE), TEXT);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_is_written_where_the_caret_is() {
        let mut field = NumberField::default();
        field.set(0);
        // What is there stays unless it is selected: the caret is before it at first.
        for letter in "15a0".chars() {
            field.write(letter);
        }
        assert_eq!(field.value(), 1500);
        assert!(!field.write('7'), "four digits are all it takes");
        field.key(Key::End, false);
        assert!(field.key(Key::Backspace, false));
        assert_eq!(field.value(), 150);
        field.select_all();
        assert!(field.write('7'));
        assert_eq!(field.value(), 7);
        field.key(Key::Left, true);
        assert!(field.key(Key::Delete, false));
        assert_eq!(field.value(), 0);
        assert!(!field.key(Key::Delete, false));
    }

    #[test]
    fn a_press_puts_the_caret_between_digits() {
        let mut field = NumberField::default();
        field.set(150);
        let wide = BOLD.width("1");
        field.press(NumberField::INSET + wide + 1);
        field.write('9');
        assert_eq!(field.value(), 1950);
        field.press(1000);
        field.drag(0);
        field.write('4');
        assert_eq!(field.value(), 4);
    }

    #[test]
    fn keys_choose_in_a_list() {
        let items: Vec<Item> = ["(none)", "Transport", "Colonize", "Route", "Transfer"]
            .into_iter()
            .map(Item::new)
            .collect();
        let choice = |key, at| key_choice(key, &items, at, 3);
        assert_eq!(choice(Key::Down, Some(1)), Some(2));
        assert_eq!(choice(Key::Down, Some(4)), Some(4));
        assert_eq!(choice(Key::PageDown, Some(1)), Some(3));
        assert_eq!(choice(Key::Home, Some(3)), Some(0));
        assert_eq!(choice(Key::Up, None), Some(0));
        // A letter goes on to the next item that begins with it, and around.
        assert_eq!(choice(Key::Char('t'), Some(1)), Some(4));
        assert_eq!(choice(Key::Char('t'), Some(4)), Some(1));
        assert_eq!(choice(Key::Char('x'), Some(1)), None);
        assert_eq!(choice(Key::Escape, Some(1)), None);
    }

    #[test]
    fn what_a_list_tells_survives_its_reply() {
        let told = [
            Chose::Item(7),
            Chose::Kept(7, 2),
            Chose::Kept(0, 0),
            Chose::Beside(Point::new(146, 108), Button::Left),
            Chose::Beside(Point::new(0, 0), Button::Right),
        ];
        for chose in told {
            let Reply::Number(number) = chose.reply() else {
                panic!("a list replies with a number");
            };
            assert_eq!(Chose::of(number), chose);
        }
    }

    #[test]
    fn a_list_tells_its_items_apart() {
        let area = Rect::at(8, 254, 182, 58);
        let mut scroll = Scroll::default();
        (scroll.at, scroll.shown, scroll.total) = (1, 4, 6);
        let look = ListLook {
            style: Style::System,
            selected: None,
            focused: false,
            caret: 0,
            always_bar: true,
        };
        let item = |x, y| list_item_at(area, &scroll, look, 6, Point::new(x, y));
        assert_eq!(item(20, 255), Some(1));
        assert_eq!(item(20, 310), Some(4));
        assert_eq!(item(180, 260), None, "the scroll bar is no item");
        assert_eq!(list_rows(area, Style::System), 4);
    }
}
