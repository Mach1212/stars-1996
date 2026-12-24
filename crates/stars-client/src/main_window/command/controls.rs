//! The controls on the tiles, as Windows 3.11 and the game draw them there.

use crate::gfx::{Canvas, Color, Font, Paint, Pattern, Point, Rect, Size, SCREEN};
use crate::input::{Event, Input, Key};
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

/// Every other pixel of the screen, the way Windows draws the frame of what has the keyboard:
/// those whose place across and down add up to an even number, or the others.
const fn dotted(on: Color, odd: bool) -> Pattern {
    let rows = if odd {
        [0x55, 0xAA, 0x55, 0xAA, 0x55, 0xAA, 0x55, 0xAA]
    } else {
        [0xAA, 0x55, 0xAA, 0x55, 0xAA, 0x55, 0xAA, 0x55]
    };
    Pattern {
        rows,
        on,
        off: None,
    }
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
        Paint::Pattern(canvas.grayed(at, TEXT))
    };
    marked_text(canvas, at, label, BOLD, paint);
    if press.held {
        let around = Rect::new(at.x - 2, at.y - 1, at.x + width + 2, at.y + LINE - 1);
        focus_dots(canvas, around, dotted(SHADOW, false));
    }
}

/// The frame that follows the pointer while a tile is dragged: two pixels of every other dot.
pub fn drag_frame(canvas: &mut Canvas, area: Rect) {
    let dots = dotted(TEXT, false);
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
        focus_dots(canvas, around, dotted(SHADOW, false));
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
            (Self::Plain, true) => Font::Arial8Italic,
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
                focus_dots(canvas, place, dotted(FOCUS_ON_SELECTED, true));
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
            focus_dots(canvas, chosen, dotted(TEXT, false));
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
    let dots = dotted(color, false);
    canvas.fill(Rect::at(area.left, area.top, area.width(), 1), dots);
    canvas.fill(Rect::at(area.left, area.bottom - 1, area.width(), 1), dots);
    canvas.fill(Rect::at(area.left, area.top, 1, area.height()), dots);
    canvas.fill(Rect::at(area.right - 1, area.top, 1, area.height()), dots);
}

/// The list of a field that dropped down. It covers the screen so that a press anywhere reaches
/// it, and replies with the number of the item chosen or [`Reply::Cancel`].
pub struct DropList {
    area: Rect,
    items: Vec<Item>,
    style: Style,
    selected: Option<usize>,
    scroll: Scroll,
    /// A button of the mouse is down, so that the pointer chooses as it moves.
    tracking: bool,
}

impl DropList {
    /// `field` is where the closed list is on the screen, and `full` how high the original makes
    /// the list with its field.
    #[must_use]
    pub fn answer(
        field: Rect,
        full: i32,
        items: Vec<Item>,
        style: Style,
        selected: Option<usize>,
    ) -> Answer {
        let line = style.line();
        let rows = ((full - field.height() + 1 - 2) / line).max(1);
        let height = rows * line + 2;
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
        scroll.go(chosen.map_or(0, |at| at - rows + 1));
        Answer::Open(Box::new(Self {
            area: Rect::at(field.left, top, field.width(), height),
            items,
            style,
            selected,
            scroll,
            tracking: true,
        }))
    }

    fn look(&self) -> ListLook {
        ListLook {
            style: self.style,
            selected: self.selected,
            focused: false,
            always_bar: false,
        }
    }

    fn item_at(&self, at: Point) -> Option<usize> {
        list_item_at(self.area, &self.scroll, self.look(), self.items.len(), at)
    }

    fn step(&mut self, key: Key) {
        let Some(last) = self.items.len().checked_sub(1) else {
            return;
        };
        let page = usize::try_from(self.scroll.shown - 1).unwrap_or(1).max(1);
        let at = self.selected.unwrap_or(0);
        let next = match key {
            Key::Up | Key::Left => at.saturating_sub(1),
            Key::Down | Key::Right if self.selected.is_none() => 0,
            Key::Down | Key::Right => at + 1,
            Key::PageUp => at.saturating_sub(page),
            Key::PageDown => at + page,
            Key::Home => 0,
            Key::End => last,
            _ => return,
        };
        let next = next.min(last);
        self.selected = Some(next);
        let row = i32::try_from(next).unwrap_or(0);
        let least = row - self.scroll.shown + 1;
        self.scroll.go(self.scroll.at.clamp(least.min(row), row));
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
            Event::Press(_) | Event::Double(_) if !self.area.contains(input.at) => {
                return Answer::Close(Reply::Cancel);
            }
            Event::Press(_) | Event::Double(_) => {
                self.tracking = true;
                self.selected = self.item_at(input.at).or(self.selected);
            }
            Event::Move if self.tracking => {
                self.selected = self.item_at(input.at).or(self.selected);
            }
            Event::Release(_) => {
                self.tracking = false;
                if let Some(item) = self.item_at(input.at) {
                    return Answer::Close(Reply::Number(i32::try_from(item).unwrap_or(0)));
                }
            }
            Event::Key(Key::Escape) => return Answer::Close(Reply::Cancel),
            Event::Key(Key::Enter) => {
                let chosen = self.selected.and_then(|at| i32::try_from(at).ok());
                return Answer::Close(chosen.map_or(Reply::Cancel, Reply::Number));
            }
            Event::Key(key) => self.step(key),
            _ => {}
        }
        Answer::Nothing
    }
}

/// The field a number of up to four digits is written in.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NumberField {
    pub digits: String,
}

impl NumberField {
    const LONGEST: usize = 4;

    #[must_use]
    pub fn value(&self) -> i32 {
        self.digits.parse().unwrap_or(0)
    }

    pub fn set(&mut self, value: i32) {
        self.digits = value.to_string();
    }

    /// Takes a key. Whether what is written changed.
    pub fn write(&mut self, event: Event) -> bool {
        match event {
            Event::Text(digit) if digit.is_ascii_digit() && self.digits.len() < Self::LONGEST => {
                self.digits.push(digit);
                true
            }
            Event::Key(Key::Backspace) => self.digits.pop().is_some(),
            _ => false,
        }
    }

    pub fn draw(&self, canvas: &mut Canvas, area: Rect, enabled: bool, focused: bool) {
        canvas.fill(area, HILITE);
        canvas.frame(area, TEXT);
        let (x, y) = (area.left + 3, area.top + 3);
        let color = if enabled { TEXT } else { FACE };
        let width = canvas.text(x, y, &self.digits, BOLD, color);
        if focused {
            canvas.fill(Rect::at(x + width, y, 1, LINE), TEXT);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_takes_four_digits() {
        let mut field = NumberField::default();
        for letter in "12a345".chars() {
            field.write(Event::Text(letter));
        }
        assert_eq!(field.value(), 1234);
        assert!(field.write(Event::Key(Key::Backspace)));
        assert_eq!(field.value(), 123);
        field.set(0);
        field.write(Event::Key(Key::Backspace));
        assert!(!field.write(Event::Key(Key::Backspace)));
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
            always_bar: true,
        };
        let item = |x, y| list_item_at(area, &scroll, look, 6, Point::new(x, y));
        assert_eq!(item(20, 255), Some(1));
        assert_eq!(item(20, 310), Some(4));
        assert_eq!(item(180, 260), None, "the scroll bar is no item");
        assert_eq!(list_rows(area, Style::System), 4);
    }
}
