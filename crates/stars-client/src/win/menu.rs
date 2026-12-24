//! The menu bar and the menus that open from it, or anywhere else.

use super::look::{mark, marked_text, without_mark, ACTIVE, FACE, HILITE, TEXT};
use crate::gfx::{Canvas, Font, Paint, Pattern, Point, Rect, SCREEN};
use crate::input::{Event, Input, Key};

const LINE: i32 = 18;
const SEPARATOR: i32 = 7;
/// How far a text is from the left edge of its menu, and from the edges of its title.
const INDENT: i32 = 16;
const TITLE_MARGIN: i32 = 8;
/// What a line that opens a menu keeps free for its arrow.
const ARROW: i32 = 16;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    Command {
        id: u16,
        /// With what is written at the right, such as `F4`, after a tab.
        text: String,
        enabled: bool,
        checked: bool,
    },
    Separator,
    Menu {
        text: String,
        items: Vec<Item>,
        checked: bool,
    },
}

impl Item {
    fn height(&self) -> i32 {
        match self {
            Self::Separator => SEPARATOR,
            _ => LINE,
        }
    }

    fn label(&self) -> &str {
        match self {
            Self::Command { text, .. } | Self::Menu { text, .. } => {
                text.split('\t').next().unwrap_or(text)
            }
            Self::Separator => "",
        }
    }

    fn shortcut(&self) -> &str {
        match self {
            Self::Command { text, .. } => text.split_once('\t').map_or("", |(_, right)| right),
            _ => "",
        }
    }
}

/// What a menu makes of something the player did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// It stays open.
    Open,
    Closed,
    Chosen(u16),
}

/// An open menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Menu {
    items: Vec<Item>,
    corner: Point,
    selected: Option<usize>,
    child: Option<Box<Menu>>,
    /// Whether a button of the mouse is held: only then do the lines follow the pointer.
    pub(super) held: bool,
}

impl Menu {
    /// Opens a menu with its top left corner at a place, or as near to it as it fits.
    #[must_use]
    pub fn open(items: Vec<Item>, corner: Point) -> Self {
        let mut menu = Self {
            items,
            corner,
            selected: None,
            child: None,
            held: false,
        };
        let area = menu.area();
        menu.corner.x = corner.x.min(SCREEN.width - area.width()).max(0);
        menu.corner.y = corner.y.min(SCREEN.height - area.height()).max(0);
        menu
    }

    fn columns(&self) -> (i32, i32) {
        let width = |text: &str| Font::System.width(&without_mark(text));
        let labels = self.items.iter().map(|item| match item {
            Item::Menu { .. } => width(item.label()) + ARROW,
            _ => width(item.label()),
        });
        let shortcuts = self.items.iter().map(|item| width(item.shortcut()));
        let shortcuts = shortcuts.max().unwrap_or(0);
        // Only a menu that names keys leaves room between the two columns.
        let gap = if shortcuts > 0 { 8 } else { 0 };
        let left = INDENT + labels.max().unwrap_or(0) + gap;
        (left, left + shortcuts)
    }

    #[must_use]
    pub fn area(&self) -> Rect {
        let height: i32 = self.items.iter().map(Item::height).sum();
        let width = self.columns().1 + INDENT - 1;
        Rect::at(self.corner.x, self.corner.y, width, height + 2)
    }

    fn places(&self) -> impl Iterator<Item = (usize, Rect)> + '_ {
        let area = self.area();
        let mut top = area.top + 1;
        self.items.iter().enumerate().map(move |(i, item)| {
            let place = Rect::new(area.left + 1, top, area.right - 1, top + item.height());
            top = place.bottom;
            (i, place)
        })
    }

    pub fn draw(&self, canvas: &mut Canvas) {
        let area = self.area();
        canvas.fill(area, HILITE);
        canvas.frame(area, TEXT);
        // Windows lays a pale line beside the frame, to the right and below.
        canvas.fill(Rect::at(area.right, area.top + 1, 1, area.height()), FACE);
        canvas.fill(Rect::at(area.left + 1, area.bottom, area.width(), 1), FACE);
        let shortcuts = area.left + self.columns().0;
        for (i, place) in self.places() {
            let item = &self.items[i];
            if *item == Item::Separator {
                canvas.fill(Rect::at(place.left, place.top + 3, place.width(), 1), TEXT);
                continue;
            }
            if self.selected == Some(i) {
                canvas.fill(place, ACTIVE);
            }
            let (enabled, checked) = match item {
                Item::Command {
                    enabled, checked, ..
                } => (*enabled, *checked),
                Item::Menu { checked, .. } => (true, *checked),
                Item::Separator => (true, false),
            };
            let at = Point::new(area.left + INDENT, place.top);
            // A gray line is written in light gray, and in dots where the bar is on it.
            let color = match (enabled, self.selected == Some(i)) {
                (true, _) => Paint::Solid(TEXT),
                (false, false) => Paint::Solid(FACE),
                (false, true) => Pattern::every_other(at, TEXT).into(),
            };
            marked_text(canvas, at, item.label(), Font::System, color);
            canvas.text(shortcuts, at.y, item.shortcut(), Font::System, color);
            if checked {
                let (x, y) = (area.left + 5, place.top + 3);
                let tick = [(0, 5), (1, 5), (3, 8), (7, 0), (8, 1), (4, 9), (3, 9)];
                let tick = tick.map(|(dx, dy)| Point::new(x + dx, y + dy));
                canvas.fill_polygon(&tick, color);
            }
            if matches!(item, Item::Menu { .. }) {
                let (x, y) = (area.right - 8, place.top + 5);
                for i in 0..4 {
                    canvas.fill(Rect::new(x + i, y + i, x + i + 1, y + 9 - i), color);
                }
                canvas.fill(Rect::at(x + 4, y + 4, 1, 1), color);
            }
        }
        if let Some(child) = &self.child {
            child.draw(canvas);
        }
    }

    fn contains(&self, at: Point) -> bool {
        self.area().contains(at) || self.child.as_ref().is_some_and(|c| c.contains(at))
    }

    pub fn handle(&mut self, input: &Input) -> Outcome {
        match input.event {
            Event::Move if !self.held => return Outcome::Open,
            Event::Press(_) | Event::Double(_) => self.held = true,
            Event::Release(_) => {
                self.held = false;
                // Letting a button go beside the menu and what hangs from it puts it away.
                if !self.contains(input.at) {
                    return Outcome::Closed;
                }
            }
            _ => {}
        }
        self.hear(input)
    }

    /// Goes to the first line, as a menu does that no button of the mouse opened.
    pub(super) fn start(&mut self) {
        self.select(None);
        self.key(Key::Down);
    }

    fn hear(&mut self, input: &Input) -> Outcome {
        if self.child.is_some() {
            let own = self.places().find(|(_, place)| place.contains(input.at));
            let outside = own.is_none_or(|(i, _)| self.selected == Some(i));
            let on_line = own.is_some_and(|(i, _)| self.selected == Some(i));
            let below = self.child.as_ref().is_some_and(|c| c.contains(input.at));
            let by_mouse = !matches!(input.event, Event::Key(_));
            if on_line && !below && by_mouse {
                // Letting the mouse go on the line a menu hangs from goes to that menu's first line.
                let child = self.child.as_mut().filter(|child| child.selected.is_none());
                if let Some(child) = child.filter(|_| matches!(input.event, Event::Release(_))) {
                    child.key(Key::Down);
                }
                return Outcome::Open;
            }
            let on_frame = self.area().contains(input.at);
            let child = self.child.as_mut().filter(|_| outside);
            if let Some(child) = child {
                // A button on the line that opened the child leaves it open.
                let button = matches!(
                    input.event,
                    Event::Press(_) | Event::Double(_) | Event::Release(_)
                );
                if own.is_some() && button {
                    return Outcome::Open;
                }
                let back = Event::Key(Key::Left);
                if input.event == back && child.child.is_none() {
                    self.child = None;
                    return Outcome::Open;
                }
                match child.hear(input) {
                    Outcome::Closed if input.event == Event::Key(Key::Escape) => {
                        self.child = None;
                        return Outcome::Open;
                    }
                    Outcome::Closed if on_frame && matches!(input.event, Event::Release(_)) => {
                        return Outcome::Open;
                    }
                    outcome => return outcome,
                }
            }
        }
        match input.event {
            Event::Move | Event::Press(_) | Event::Double(_) => {
                let hit = self.places().find(|(_, place)| place.contains(input.at));
                if let Some((i, _)) = hit {
                    self.select(Some(i));
                } else if input.event != Event::Move {
                    return Outcome::Closed;
                } else if self.child.is_none() {
                    self.selected = None;
                }
                Outcome::Open
            }
            Event::Release(_) => {
                let hit = self.places().find(|(_, place)| place.contains(input.at));
                match hit {
                    Some((i, _)) => self.choose(i),
                    None if self.area().contains(input.at) => Outcome::Open,
                    // Away from the menu the button lets go of it.
                    None => Outcome::Closed,
                }
            }
            Event::Key(key) => self.key(key),
            _ => Outcome::Open,
        }
    }

    fn select(&mut self, item: Option<usize>) {
        if self.selected == item {
            return;
        }
        self.selected = item.filter(|i| self.items[*i] != Item::Separator);
        self.child = None;
        let Some(i) = self.selected else { return };
        if let Item::Menu { items, .. } = &self.items[i] {
            let place = self
                .places()
                .find(|(at, _)| *at == i)
                .map(|(_, place)| place);
            let place = place.unwrap_or_default();
            let corner = Point::new(self.area().right - 8, place.top - 1);
            let mut child = Self::open(items.clone(), corner);
            // Where there is no room at the right, the child opens at the left instead.
            let width = child.area().width();
            if corner.x + width > SCREEN.width {
                child.corner.x = (self.area().left + 1 - width).max(0);
            }
            self.child = Some(Box::new(child));
        }
    }

    fn choose(&mut self, i: usize) -> Outcome {
        match &self.items[i] {
            Item::Command {
                id, enabled: true, ..
            } => Outcome::Chosen(*id),
            _ => {
                self.select(Some(i));
                Outcome::Open
            }
        }
    }

    fn key(&mut self, key: Key) -> Outcome {
        let count = self.items.len();
        let choosable = |i: &usize| self.items[*i] != Item::Separator;
        match key {
            Key::Escape => return Outcome::Closed,
            Key::Down => {
                let start = self.selected.map_or(0, |i| i + 1);
                let next = (0..count)
                    .map(|step| (start + step) % count)
                    .find(choosable);
                self.select(next);
            }
            Key::Up => {
                let start = self.selected.unwrap_or(0) + count - 1;
                let next = (0..count).map(|s| (start - s) % count).find(choosable);
                self.select(next);
            }
            Key::Enter | Key::Right => {
                if let Some(i) = self.selected {
                    if key == Key::Enter || self.child.is_some() {
                        return self.choose(i);
                    }
                }
            }
            Key::Char(letter) => {
                let marked = |item: &Item| mark(item.label()) == Some(letter);
                if let Some(i) = self.items.iter().position(marked) {
                    return self.choose(i);
                }
            }
            _ => {}
        }
        Outcome::Open
    }
}

/// The bar with the titles of the menus.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MenuBar {
    pub menus: Vec<(String, Vec<Item>)>,
    open: Option<(usize, Menu)>,
    /// Whether the title of the open menu was pressed again: letting go there closes it.
    again: bool,
}

impl MenuBar {
    pub const HEIGHT: i32 = 19;

    #[must_use]
    pub fn new(menus: Vec<(String, Vec<Item>)>) -> Self {
        Self {
            menus,
            ..Self::default()
        }
    }

    #[must_use]
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// Whether a command can be chosen: no line with it is gray.
    #[must_use]
    pub fn is_enabled(&self, command: u16) -> bool {
        let mut items = self.menus.iter().flat_map(|(_, items)| items);
        !items
            .any(|item| matches!(item, Item::Command { id, enabled: false, .. } if *id == command))
    }

    pub fn close(&mut self) {
        self.open = None;
    }

    fn titles(&self, top: i32) -> impl Iterator<Item = (usize, Rect)> + '_ {
        let mut left = 0;
        self.menus.iter().enumerate().map(move |(i, (title, _))| {
            let width = Font::System.width(&without_mark(title)) + 2 * TITLE_MARGIN;
            let place = Rect::at(left, top, width, LINE);
            left += width;
            (i, place)
        })
    }

    pub fn draw(&self, canvas: &mut Canvas, top: i32) {
        let bar = Rect::at(0, top, SCREEN.width, LINE);
        canvas.fill(bar, HILITE);
        canvas.fill(Rect::at(0, bar.bottom, SCREEN.width, 1), TEXT);
        for (i, place) in self.titles(top) {
            if self.open.as_ref().is_some_and(|(open, _)| *open == i) {
                canvas.fill(place, ACTIVE);
            }
            let at = Point::new(place.left + TITLE_MARGIN, top);
            marked_text(canvas, at, &self.menus[i].0, Font::System, TEXT);
        }
    }

    pub fn draw_open(&self, canvas: &mut Canvas) {
        if let Some((_, menu)) = &self.open {
            menu.draw(canvas);
        }
    }

    /// Opens the menu of a title, for a button of the mouse that is held or for a key.
    fn open(&mut self, i: usize, top: i32, held: bool) {
        let place = self.titles(top).find(|(at, _)| *at == i).map(|(_, p)| p);
        let corner = place.map_or(Point::default(), |p| Point::new(p.left, p.bottom));
        let mut menu = Menu::open(self.menus[i].1.clone(), corner);
        menu.held = held;
        if !held {
            menu.start();
        }
        (self.open, self.again) = (Some((i, menu)), false);
    }

    /// `None` when it was not meant for the menu.
    pub fn handle(&mut self, input: &Input, top: i32) -> Option<Outcome> {
        let title = self.titles(top).find(|(_, place)| place.contains(input.at));
        let title = title.map(|(i, _)| i);
        let count = self.menus.len();
        let Some((at, menu)) = &mut self.open else {
            if let (true, Some(i)) = (input.pressed(), title) {
                self.open(i, top, true);
                return Some(Outcome::Open);
            }
            if let (Event::Key(Key::Char(letter)), true) = (input.event, input.mods.alt) {
                let marked = |(title, _): &(String, Vec<Item>)| mark(title) == Some(letter);
                if let Some(i) = self.menus.iter().position(marked) {
                    self.open(i, top, false);
                    return Some(Outcome::Open);
                }
            }
            return None;
        };
        let at = *at;
        if input.event == Event::Move && title != Some(at) {
            self.again = false;
        }
        if let Some(i) = title.filter(|_| !menu.contains(input.at)) {
            match input.event {
                Event::Press(_) | Event::Double(_) if i == at => {
                    menu.select(None);
                    (menu.held, self.again) = (true, true);
                }
                Event::Press(_) | Event::Double(_) => self.open(i, top, true),
                Event::Move if menu.held && i != at => self.open(i, top, true),
                Event::Move if menu.held => menu.select(None),
                Event::Release(_) if self.again => self.open = None,
                Event::Release(_) => {
                    menu.held = false;
                    menu.start();
                }
                _ => {}
            }
            return Some(Outcome::Open);
        }
        if menu.child.is_none() {
            let step = match input.event {
                Event::Key(Key::Left) => Some(count - 1),
                Event::Key(Key::Right) => Some(1),
                _ => None,
            };
            if let Some(step) = step {
                self.open((at + step) % count, top, false);
                return Some(Outcome::Open);
            }
        }
        let outcome = menu.handle(input);
        if outcome != Outcome::Open {
            self.open = None;
        }
        // A press beside the menu closes it, and is for what lies there.
        (outcome != Outcome::Closed || !input.pressed()).then_some(outcome)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::{Button, Mods};

    fn command(id: u16, text: &str) -> Item {
        Item::Command {
            id,
            text: text.to_string(),
            enabled: true,
            checked: false,
        }
    }

    fn input(event: Event, x: i32, y: i32) -> Input {
        Input {
            event,
            at: Point::new(x, y),
            screen: Point::new(x, y),
            mods: Mods::default(),
            now: 0.0,
        }
    }

    fn bar() -> MenuBar {
        let zoom = Item::Menu {
            text: "&Zoom".to_string(),
            checked: false,
            items: vec![command(5, "25%"), command(6, "50%")],
        };
        let commands = [
            "&Ship Design...\tF4",
            "&Research...\tF5",
            "&Battle Plans...\tF6",
            "&Player Relations...\tF7",
            "&Change Password...",
        ];
        MenuBar {
            menus: vec![
                (
                    "&View".to_string(),
                    vec![command(1, "&Toolbar"), Item::Separator, zoom],
                ),
                (
                    "&Commands".to_string(),
                    (10..)
                        .zip(commands)
                        .map(|(id, text)| command(id, text))
                        .collect(),
                ),
            ],
            ..MenuBar::default()
        }
    }

    #[test]
    fn a_menu_is_as_wide_as_the_originals() {
        let mut bar = bar();
        bar.open(1, 0, false);
        let (_, menu) = bar.open.unwrap();
        assert_eq!(menu.area().width(), 184);
    }

    #[test]
    fn it_opens_with_the_mouse_and_chooses_where_it_lets_go() {
        let mut bar = bar();
        let press = Event::Press(Button::Left);
        assert_eq!(bar.handle(&input(press, 5, 5), 0), Some(Outcome::Open));
        bar.handle(&input(Event::Move, 20, 25), 0);
        let release = Event::Release(Button::Left);
        assert_eq!(
            bar.handle(&input(release, 20, 25), 0),
            Some(Outcome::Chosen(1))
        );
        assert!(!bar.is_open());
    }

    #[test]
    fn lines_follow_the_pointer_only_while_a_button_is_held() {
        let mut bar = bar();
        let (press, release) = (Event::Press(Button::Left), Event::Release(Button::Left));
        let selected = |bar: &MenuBar| bar.open.as_ref().map(|(i, menu)| (*i, menu.selected));
        bar.handle(&input(press, 5, 5), 0);
        assert_eq!(selected(&bar), Some((0, None)));
        bar.handle(&input(release, 5, 5), 0);
        assert_eq!(selected(&bar), Some((0, Some(0))), "a click starts it");
        bar.handle(&input(Event::Move, 20, 50), 0);
        bar.handle(&input(Event::Move, 60, 5), 0);
        assert_eq!(selected(&bar), Some((0, Some(0))));
        bar.handle(&input(press, 20, 50), 0);
        assert_eq!(selected(&bar), Some((0, Some(2))));
        bar.handle(&input(Event::Move, 5, 5), 0);
        assert_eq!(selected(&bar), Some((0, None)));
        bar.handle(&input(Event::Move, 60, 5), 0);
        assert_eq!(selected(&bar), Some((1, None)));
        bar.handle(&input(release, 60, 5), 0);
        bar.handle(&input(press, 60, 5), 0);
        assert_eq!(selected(&bar), Some((1, None)), "pressed again");
        bar.handle(&input(release, 60, 5), 0);
        assert!(!bar.is_open());
    }

    #[test]
    fn a_press_beside_an_open_menu_is_for_what_lies_there() {
        let mut bar = bar();
        let press = Event::Press(Button::Left);
        bar.handle(&input(press, 5, 5), 0);
        bar.handle(&input(Event::Release(Button::Left), 5, 5), 0);
        assert_eq!(bar.handle(&input(press, 500, 400), 0), None);
        assert!(!bar.is_open());
    }

    #[test]
    fn letting_go_beside_an_open_menu_closes_it() {
        let mut bar = bar();
        bar.handle(&input(Event::Press(Button::Left), 5, 5), 0);
        let release = Event::Release(Button::Left);
        assert_eq!(bar.handle(&input(release, 5, 5), 0), Some(Outcome::Open));
        assert_eq!(
            bar.handle(&input(release, 500, 400), 0),
            Some(Outcome::Closed)
        );
        assert!(!bar.is_open());
    }

    #[test]
    fn keys_go_into_a_menu_and_out_again() {
        let mut bar = bar();
        let mut alt = input(Event::Key(Key::Char('v')), 0, 300);
        alt.mods.alt = true;
        bar.handle(&alt, 0);
        let key = |key| input(Event::Key(key), 0, 300);
        assert_eq!(bar.handle(&key(Key::Char('z')), 0), Some(Outcome::Open));
        bar.handle(&key(Key::Down), 0);
        bar.handle(&key(Key::Down), 0);
        assert_eq!(bar.handle(&key(Key::Enter), 0), Some(Outcome::Chosen(6)));
        assert_eq!(bar.handle(&key(Key::Down), 0), None);
    }
}
