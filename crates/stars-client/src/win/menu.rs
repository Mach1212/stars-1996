//! The menu bar and the menus that open from it, or anywhere else.

use super::look::{mark, marked_text, without_mark, ACTIVE, FACE, HILITE, TEXT};
use crate::gfx::{Canvas, Font, Paint, Pattern, Point, Rect, SCREEN};
use crate::input::{Button, Event, Input, Key};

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

    fn is_enabled(&self) -> bool {
        !matches!(self, Self::Command { enabled: false, .. })
    }

    /// Whether a letter stands for the line: the one marked in it, or its first when none is.
    fn answers(&self, letter: char) -> bool {
        let label = self.label();
        let first = || without_mark(label).chars().next();
        let own = mark(label).or_else(first);
        own.is_some_and(|own| own.to_ascii_lowercase() == letter)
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
    pub(super) corner: Point,
    /// The line in hand.
    selected: Option<usize>,
    child: Option<Box<Menu>>,
    /// Whether a button is down. The pointer takes the lines it passes only then: with the button
    /// up the original's menus stay as they are.
    held: bool,
    /// Whether the button went down on the title or the line it hangs from when it was open
    /// already: letting go there closes it.
    again: bool,
}

impl Menu {
    /// Opens a menu with its top left corner at a place, or as near to it as it fits, by a button
    /// that is still down.
    #[must_use]
    pub fn open(items: Vec<Item>, corner: Point) -> Self {
        let mut menu = Self {
            items,
            corner,
            selected: None,
            child: None,
            held: true,
            again: false,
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
        // Its shade: the edge of a light gray one that lies a pixel lower and to the right.
        canvas.fill(area.shift(1, 1), FACE);
        canvas.fill(area, HILITE);
        canvas.frame(area, TEXT);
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
            // A gray line is written in light gray, and in dots where the bar is on it.
            let paint = |at: Point| match (item.is_enabled(), self.selected == Some(i)) {
                (true, _) => Paint::Solid(TEXT),
                (false, false) => Paint::Solid(FACE),
                (false, true) => Paint::Pattern(Pattern::every_other(at, TEXT)),
            };
            let at = Point::new(area.left + INDENT, place.top);
            let color = paint(at);
            marked_text(canvas, at, item.label(), Font::System, color);
            let beside = paint(Point::new(shortcuts, at.y));
            canvas.text(shortcuts, at.y, item.shortcut(), Font::System, beside);
            if let Item::Command { checked: true, .. } | Item::Menu { checked: true, .. } = item {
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

    /// The line that answers to the mouse at a place. Windows 3.1 has each reach from the pixel after
    /// its first to the one after its last, and the frame below and at the left belong to none.
    fn line_at(&self, at: Point) -> Option<usize> {
        let area = self.area();
        let inside = Rect::new(area.left + 1, area.top + 1, area.right, area.bottom - 1);
        let row = (at.y - 1).max(inside.top);
        let mut places = self.places().filter(|_| inside.contains(at));
        places
            .find(|(_, place)| (place.top..place.bottom).contains(&row))
            .map(|(i, _)| i)
    }

    /// Whether a place is on the menu or on one that hangs from it.
    fn contains(&self, at: Point) -> bool {
        // Its shade is a part of its window.
        let area = self.area();
        let window = Rect::new(area.left, area.top, area.right + 1, area.bottom + 1);
        window.contains(at) || self.child.as_ref().is_some_and(|c| c.contains(at))
    }

    pub fn handle(&mut self, input: &Input) -> Outcome {
        match input.event {
            Event::Key(Key::Char(_)) if input.mods.ctrl => return Outcome::Open,
            Event::Key(key) => return self.key(key),
            Event::Press(_) | Event::Double(_) => self.held = true,
            // The button that is let go did not go down for the menu.
            Event::Release(_) if !self.held => return Outcome::Open,
            Event::Release(_) => self.held = false,
            Event::Move if self.held => {}
            _ => return Outcome::Open,
        }
        // A button that goes down or up beside the menu and what hangs from it puts it away.
        if input.event != Event::Move && !self.contains(input.at) {
            return Outcome::Closed;
        }
        self.point(input)
    }

    /// Takes the line under the pointer and opens the menu it holds, or chooses it when the button
    /// goes up there.
    fn point(&mut self, input: &Input) -> Outcome {
        let pressed = matches!(input.event, Event::Press(_) | Event::Double(_));
        let released = matches!(input.event, Event::Release(_));
        if let Some(child) = &mut self.child {
            // It lies over the arrow of the line it hangs from.
            if child.contains(input.at) {
                child.again &= !pressed;
                return child.point(input);
            }
            child.let_go();
        }
        let line = self.line_at(input.at);
        let on_rule = line.is_some_and(|i| self.items[i] == Item::Separator);
        let Some(i) = line.filter(|_| !on_rule) else {
            if self.child.is_none() || self.area().contains(input.at) {
                self.let_go();
            }
            // Between the lines the keys go on from the first one, on the frame from none.
            if released && on_rule {
                self.rest();
            }
            return Outcome::Open;
        };
        self.take(i);
        if let Some(child) = &mut self.child {
            child.again |= pressed;
            if released && child.again {
                self.child = None;
                return Outcome::Open;
            }
        }
        if released && self.items[i].is_enabled() {
            return self.enter();
        }
        self.unfold();
        Outcome::Open
    }

    fn let_go(&mut self) {
        (self.selected, self.child) = (None, None);
    }

    /// The button is up, and the keys go on from the first line when none is in hand.
    pub(super) fn rest(&mut self) {
        self.held = false;
        if self.selected.is_none() {
            self.step(true);
        }
    }

    /// Takes a line, which puts away the menu of the one before.
    fn take(&mut self, i: usize) {
        if self.selected != Some(i) {
            self.selected = Some(i);
            self.child = None;
        }
    }

    /// Takes the next line or the one before, around the ends and past what divides them.
    fn step(&mut self, down: bool) {
        let count = self.items.len();
        let next = (0..count).map(|step| match self.selected {
            at if down => (at.map_or(0, |i| i + 1) + step) % count,
            at => (at.unwrap_or(0) + count - 1 - step) % count,
        });
        let next = next.into_iter().find(|i| self.items[*i] != Item::Separator);
        if let Some(i) = next {
            self.take(i);
        }
    }

    /// Opens the menu that the line in hand holds.
    fn unfold(&mut self) {
        let Some(i) = self.selected.filter(|_| self.child.is_none()) else {
            return;
        };
        let Item::Menu { items, .. } = &self.items[i] else {
            return;
        };
        let place = self.places().nth(i).map(|(_, place)| place);
        let top = place.unwrap_or_default().top - 1;
        let corner = Point::new(self.area().right - 8, top);
        let mut child = Self::open(items.clone(), corner);
        // Where there is no room at the right, the child opens at the left instead.
        let width = child.area().width();
        if corner.x + width > SCREEN.width {
            child.corner.x = (self.area().left + 1 - width).max(0);
        }
        self.child = Some(Box::new(child));
    }

    /// Does what the line in hand says: chooses it, or goes to the first line of the menu it holds.
    /// One that is grayed puts the menu away.
    fn enter(&mut self) -> Outcome {
        let Some(i) = self.selected else {
            return Outcome::Open;
        };
        if let Item::Command { id, enabled, .. } = self.items[i] {
            return if enabled {
                Outcome::Chosen(id)
            } else {
                Outcome::Closed
            };
        }
        self.unfold();
        if let Some(child) = &mut self.child {
            child.rest();
        }
        Outcome::Open
    }

    /// Whether an arrow stays within the menus instead of going along the bar.
    fn keeps(&self, key: Key) -> bool {
        match (&self.child, key) {
            (Some(_), Key::Left) => true,
            (Some(child), _) => child.keeps(key),
            (None, Key::Right) => self
                .selected
                .is_some_and(|i| matches!(self.items[i], Item::Menu { .. })),
            _ => false,
        }
    }

    /// Takes the next line that answers to a letter, and does what it says when no other does.
    fn letter(&mut self, letter: char) -> Outcome {
        let count = self.items.len();
        let after = self.selected.map_or(0, |i| i + 1);
        let lines = (0..count).map(|step| (after + step) % count);
        let mut lines = lines.filter(|i| self.items[*i].answers(letter));
        let (next, others) = (lines.next(), lines.next().is_some());
        let Some(i) = next else {
            return Outcome::Open;
        };
        self.take(i);
        if others {
            Outcome::Open
        } else {
            self.enter()
        }
    }

    /// Keys are for the menu opened last, wherever the pointer is.
    fn key(&mut self, key: Key) -> Outcome {
        if let Some(child) = &mut self.child {
            if child.child.is_none() && matches!(key, Key::Escape | Key::Left) {
                self.child = None;
                return Outcome::Open;
            }
            return child.key(key);
        }
        match key {
            Key::Escape | Key::Alt | Key::F(10) => return Outcome::Closed,
            Key::Down => self.step(true),
            Key::Up => self.step(false),
            Key::Enter => return self.enter(),
            Key::Right if self.keeps(key) => return self.enter(),
            Key::Char(letter) => return self.letter(letter),
            _ => {}
        }
        Outcome::Open
    }
}

/// What the player has in hand of the bar.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
enum Hand {
    #[default]
    Nothing,
    /// A title whose menu is closed, from which the keys go on.
    Title(usize),
    Menu(usize, Menu),
}

/// The bar with the titles of the menus.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MenuBar {
    pub menus: Vec<(String, Vec<Item>)>,
    hand: Hand,
    /// Whether the last key was a letter for the menu: what it writes is then for nobody.
    took_letter: bool,
    /// A key went on from the bar to the window's system box, and opens its menu or does not.
    to_box: Option<bool>,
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

    /// Whether the last key went on to the system box of the window, and whether its menu opens.
    pub fn takes_to_box(&mut self) -> Option<bool> {
        self.to_box.take()
    }

    /// Comes from the system box to the first title or the last, and opens its menu or does not.
    pub fn enter(&mut self, last: bool, top: i32, opens: bool) {
        let at = if last {
            self.menus.len().saturating_sub(1)
        } else {
            0
        };
        if opens {
            self.open(at, top, true);
        } else {
            self.hand = Hand::Title(at);
        }
    }

    /// Whether a place is on its open menu or on its titles.
    pub fn covers(&self, at: Point, top: i32) -> bool {
        let on_menu = matches!(&self.hand, Hand::Menu(_, menu) if menu.contains(at));
        on_menu || (top..top + Self::HEIGHT).contains(&at.y)
    }

    /// Puts away what the player has in hand of it.
    pub fn close(&mut self) {
        self.hand = Hand::Nothing;
    }

    #[must_use]
    pub fn is_open(&self) -> bool {
        matches!(self.hand, Hand::Menu(..))
    }

    /// Whether a command can be chosen: no line with it is gray.
    #[must_use]
    pub fn is_enabled(&self, command: u16) -> bool {
        let mut items = self.menus.iter().flat_map(|(_, items)| items);
        !items
            .any(|item| matches!(item, Item::Command { id, enabled: false, .. } if *id == command))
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
            if matches!(self.hand, Hand::Title(at) | Hand::Menu(at, _) if at == i) {
                canvas.fill(place, ACTIVE);
            }
            let at = Point::new(place.left + TITLE_MARGIN, top);
            marked_text(canvas, at, &self.menus[i].0, Font::System, TEXT);
        }
    }

    pub fn draw_open(&self, canvas: &mut Canvas) {
        if let Hand::Menu(_, menu) = &self.hand {
            menu.draw(canvas);
        }
    }

    /// Opens the menu of a title, by a button that is still down or by a key.
    fn open(&mut self, i: usize, top: i32, by_key: bool) {
        let place = self.titles(top).nth(i).map(|(_, place)| place);
        let corner = place.map_or(Point::default(), |p| Point::new(p.left, p.bottom));
        let mut menu = Menu::open(self.menus[i].1.clone(), corner);
        if by_key {
            menu.rest();
        }
        self.hand = Hand::Menu(i, menu);
    }

    /// Lets go of the menu when something came of it.
    fn settle(&mut self, outcome: Outcome) -> Outcome {
        if outcome != Outcome::Open {
            self.hand = Hand::Nothing;
        }
        outcome
    }

    /// `None` when it was not meant for the menu, or not for it alone.
    pub fn handle(&mut self, input: &Input, top: i32) -> Option<Outcome> {
        // Only the left button is for the menu, and no letter with Ctrl: while it has the hand, the
        // others do nothing at all.
        let letter = matches!(input.event, Event::Key(Key::Char(_)));
        let others = [Button::Middle, Button::Right];
        if letter && input.mods.ctrl || others.into_iter().any(|b| input.is_about(b)) {
            return (self.hand != Hand::Nothing).then_some(Outcome::Open);
        }
        match input.event {
            Event::Press(_) | Event::Double(_) | Event::Release(_) | Event::Move => {
                self.point(input, top)
            }
            Event::Key(key) => {
                let outcome = self.key(key, input.mods.alt, top);
                let writes = matches!(key, Key::Char(_)) && !input.mods.alt && !input.mods.ctrl;
                self.took_letter = writes && outcome.is_some();
                outcome
            }
            Event::Text(_) => std::mem::take(&mut self.took_letter).then_some(Outcome::Open),
            _ => self.is_open().then_some(Outcome::Open),
        }
    }

    fn point(&mut self, input: &Input, top: i32) -> Option<Outcome> {
        let pressed = matches!(input.event, Event::Press(_) | Event::Double(_));
        // As of a line, what answers of a title lies a pixel further right and lower than its paint,
        // and the first begins at the edge of the screen.
        let at = Point::new((input.at.x - 1).max(0), input.at.y - 1);
        let title = self.titles(top).find(|(_, place)| place.contains(at));
        let title = title.map(|(i, _)| i);
        let Hand::Menu(at, menu) = &mut self.hand else {
            // A press lets go of a title the keys had, and opens another.
            let let_go = pressed.then(|| std::mem::take(&mut self.hand))?;
            let i = title.filter(|i| input.pressed() && let_go != Hand::Title(*i))?;
            self.open(i, top, false);
            return Some(Outcome::Open);
        };
        let beside = !menu.contains(input.at);
        // The menu lies over the last row that answers of its title.
        let Some(i) = title.filter(|_| beside) else {
            menu.again &= !pressed;
            // A press beside the menu puts it away and goes on to what is there.
            if pressed && beside {
                self.hand = Hand::Nothing;
                return None;
            }
            let outcome = menu.handle(input);
            return Some(self.settle(outcome));
        };
        if matches!(input.event, Event::Release(_)) {
            if menu.again {
                self.hand = Hand::Nothing;
            } else {
                menu.rest();
            }
        } else if i != *at && (pressed || menu.held) {
            // The pointer takes the next menu along only while it drags.
            self.open(i, top, false);
        } else if pressed || menu.held {
            menu.let_go();
            menu.held = true;
            // Of a double click the second press does not count: the menu stays.
            menu.again |= matches!(input.event, Event::Press(_));
        }
        Some(Outcome::Open)
    }

    fn go_to_box(&mut self, opens: bool) {
        self.hand = Hand::Nothing;
        self.to_box = Some(opens);
    }

    fn key(&mut self, key: Key, alt: bool, top: i32) -> Option<Outcome> {
        let count = self.menus.len();
        let titled = |letter| {
            let mut titles = self.menus.iter();
            titles.position(|(title, _)| mark(title) == Some(letter))
        };
        match (&mut self.hand, key) {
            (Hand::Nothing, Key::F(10)) => return None,
            // Alt alone goes into the bar and out of it, and with a letter to the title that has it.
            // F10 only goes out: outside of the menus it is a key of the game.
            (Hand::Nothing, Key::Alt) if count > 0 => self.hand = Hand::Title(0),
            (hand, Key::Alt | Key::F(10)) => *hand = Hand::Nothing,
            (hand, Key::Char(letter)) if alt => match titled(letter) {
                Some(i) => self.open(i, top, true),
                None if *hand == Hand::Nothing => return None,
                None => *hand = Hand::Nothing,
            },
            (Hand::Nothing, _) => return None,
            (Hand::Title(0), Key::Left) => self.go_to_box(false),
            (Hand::Title(at), Key::Right) if *at + 1 == count => self.go_to_box(false),
            (Hand::Title(_), Key::Char(' ')) => self.go_to_box(true),
            (Hand::Title(at), Key::Left) => *at -= 1,
            (Hand::Title(at), Key::Right) => *at += 1,
            (Hand::Title(at), Key::Down | Key::Up | Key::Enter) => {
                let at = *at;
                self.open(at, top, true);
            }
            (Hand::Title(_), Key::Char(letter)) => {
                if let Some(i) = titled(letter) {
                    self.open(i, top, true);
                }
            }
            (Hand::Title(_), Key::Escape) => self.hand = Hand::Nothing,
            (Hand::Title(_), _) => {}
            (Hand::Menu(at, menu), Key::Left | Key::Right) if !menu.keeps(key) => {
                let next = if key == Key::Left {
                    at.checked_sub(1)
                } else {
                    Some(*at + 1)
                };
                match next.filter(|next| *next < count) {
                    Some(next) => self.open(next, top, true),
                    None => self.go_to_box(true),
                }
            }
            // Out of a menu Escape goes back to its title.
            (Hand::Menu(at, menu), Key::Escape) if menu.child.is_none() => {
                self.hand = Hand::Title(*at);
            }
            (Hand::Menu(_, menu), _) => {
                let outcome = menu.key(key);
                return Some(self.settle(outcome));
            }
        }
        Some(Outcome::Open)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::{Button, Mods};

    const PRESS: Event = Event::Press(Button::Left);
    const RELEASE: Event = Event::Release(Button::Left);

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

    /// Presses a key while the pointer rests on the first title.
    fn key(bar: &mut MenuBar, key: Key) -> Option<Outcome> {
        bar.handle(&input(Event::Key(key), 5, 5), 0)
    }

    fn alt(bar: &mut MenuBar, letter: char) -> Option<Outcome> {
        let mut input = input(Event::Key(Key::Char(letter)), 5, 5);
        input.mods.alt = true;
        bar.handle(&input, 0)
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
        let relations = Item::Command {
            id: 13,
            text: commands[3].to_string(),
            enabled: false,
            checked: false,
        };
        let mut commands: Vec<Item> = (10..)
            .zip(commands)
            .map(|(id, text)| command(id, text))
            .collect();
        commands[3] = relations;
        MenuBar::new(vec![
            (
                "&View".to_string(),
                vec![command(1, "&Toolbar"), Item::Separator, zoom],
            ),
            ("&Commands".to_string(), commands),
        ])
    }

    #[test]
    fn a_menu_is_as_wide_as_the_originals() {
        let bar = bar();
        let commands = Menu::open(bar.menus[1].1.clone(), Point::default());
        assert_eq!(commands.area().width(), 184);
        let dump = Item::Menu {
            text: "&Dump to Text File".to_string(),
            items: Vec::new(),
            checked: false,
        };
        let report = vec![command(1, "&Score...\tF10"), dump];
        let report = Menu::open(report, Point::default());
        assert_eq!(report.area().width(), 193, "with room for the arrow");
    }

    #[test]
    fn it_opens_with_the_mouse_and_chooses_where_it_lets_go() {
        let mut bar = bar();
        assert_eq!(bar.handle(&input(PRESS, 5, 5), 0), Some(Outcome::Open));
        bar.handle(&input(Event::Move, 20, 25), 0);
        assert_eq!(
            bar.handle(&input(RELEASE, 20, 25), 0),
            Some(Outcome::Chosen(1))
        );
        assert!(!bar.is_open());
    }

    #[test]
    fn letting_go_beside_an_open_menu_closes_it() {
        let mut bar = bar();
        bar.handle(&input(PRESS, 5, 5), 0);
        let release = input(RELEASE, 500, 400);
        assert_eq!(bar.handle(&release, 0), Some(Outcome::Closed));
        assert!(!bar.is_open());
        alt(&mut bar, 'v');
        assert_eq!(bar.handle(&release, 0), Some(Outcome::Open));
        assert!(bar.is_open(), "the button did not go down for it");
    }

    #[test]
    fn letting_go_between_lines_takes_the_first_and_on_the_frame_none() {
        let lines = vec![command(1, "All"), Item::Separator, command(2, "Boot")];
        let let_go = |x, y| {
            let mut menu = Menu::open(lines.clone(), Point::default());
            assert_eq!(menu.handle(&input(RELEASE, x, y)), Outcome::Open);
            menu.selected
        };
        assert_eq!(let_go(0, 0), None);
        assert_eq!(let_go(20, 1 + LINE + 3), Some(0));
    }

    #[test]
    fn titles_and_lines_answer_a_pixel_beside_their_paint() {
        let mut bar = bar();
        let view = Font::System.width("View") + 2 * TITLE_MARGIN;
        for (x, y, open) in [
            (0, 5, true),
            (1, 0, false),
            (1, 1, true),
            (view, LINE, true),
        ] {
            bar.handle(&input(PRESS, x, y), 0);
            assert_eq!(bar.is_open(), open, "{x}, {y}");
            bar.close();
        }
        let menu = Menu::open(bar.menus[1].1.clone(), Point::new(100, 100));
        let right = menu.area().right - 1;
        let lines = [
            (101, 100, None),
            (101, 101, Some(0)),
            (right, 101 + LINE, Some(0)),
        ];
        for (x, y, line) in lines
            .into_iter()
            .chain([(101, 102 + LINE, Some(1)), (100, 110, None)])
        {
            assert_eq!(menu.line_at(Point::new(x, y)), line, "{x}, {y}");
        }
    }

    #[test]
    fn a_press_beside_an_open_menu_closes_it_and_goes_on() {
        let mut bar = bar();
        alt(&mut bar, 'v');
        assert_eq!(bar.handle(&input(PRESS, 500, 400), 0), None);
        assert!(!bar.is_open());
    }

    #[test]
    fn the_right_button_and_letters_with_ctrl_do_nothing_to_an_open_menu() {
        let mut bar = bar();
        let press = Event::Press(Button::Right);
        let mut ctrl = input(Event::Key(Key::Char('t')), 5, 5);
        ctrl.mods.ctrl = true;
        assert_eq!(bar.handle(&input(press, 5, 5), 0), None);
        assert_eq!(bar.handle(&ctrl, 0), None);
        bar.handle(&input(PRESS, 5, 5), 0);
        bar.handle(&input(RELEASE, 5, 5), 0);
        for input in [input(press, 500, 400), input(press, 20, 25), ctrl] {
            assert_eq!(bar.handle(&input, 0), Some(Outcome::Open));
            assert!(bar.is_open());
        }
    }

    #[test]
    fn the_pointer_takes_lines_and_titles_only_while_it_drags() {
        let mut bar = bar();
        let other = Font::System.width("View") + 2 * TITLE_MARGIN + 5;
        bar.handle(&input(PRESS, 5, 5), 0);
        bar.handle(&input(RELEASE, 5, 5), 0);
        bar.handle(&input(Event::Move, 20, 50), 0);
        bar.handle(&input(Event::Move, other, 5), 0);
        assert_eq!(key(&mut bar, Key::Enter), Some(Outcome::Chosen(1)));
        bar.handle(&input(PRESS, 5, 5), 0);
        bar.handle(&input(Event::Move, other, 5), 0);
        bar.handle(&input(RELEASE, other, 5), 0);
        assert_eq!(key(&mut bar, Key::Enter), Some(Outcome::Chosen(10)));
    }

    #[test]
    fn a_second_click_on_what_a_menu_hangs_from_closes_it() {
        let mut bar = bar();
        let click = |bar: &mut MenuBar, x, y| {
            bar.handle(&input(PRESS, x, y), 0);
            bar.handle(&input(RELEASE, x, y), 0);
        };
        click(&mut bar, 5, 5);
        let zoom = 18 + LINE + SEPARATOR + 9;
        click(&mut bar, 20, zoom);
        click(&mut bar, 20, zoom);
        key(&mut bar, Key::Up);
        assert_eq!(key(&mut bar, Key::Enter), Some(Outcome::Chosen(1)));
        click(&mut bar, 5, 5);
        bar.handle(&input(PRESS, 5, 5), 0);
        bar.handle(&input(Event::Move, 20, 25), 0);
        assert!(bar.is_open(), "until the button goes up");
        bar.handle(&input(RELEASE, 5, 5), 0);
        assert!(!bar.is_open());
        for event in [PRESS, RELEASE, Event::Double(Button::Left), RELEASE] {
            bar.handle(&input(event, 5, 5), 0);
        }
        assert!(bar.is_open(), "a double click opens it");
    }

    #[test]
    fn a_letter_takes_lines_in_turn_and_chooses_the_only_one() {
        let lines = ["All Designs", "Spore Cloud", "Scout"];
        let lines = (1..).zip(lines).map(|(id, text)| command(id, text));
        let mut menu = Menu::open(lines.collect(), Point::default());
        for taken in [1, 2, 1] {
            assert_eq!(menu.key(Key::Char('s')), Outcome::Open);
            assert_eq!(menu.selected, Some(taken));
        }
        assert_eq!(menu.key(Key::Char('a')), Outcome::Chosen(1));
    }

    #[test]
    fn keys_go_into_a_menu_and_out_again() {
        let mut bar = bar();
        alt(&mut bar, 'v');
        assert_eq!(key(&mut bar, Key::Char('z')), Some(Outcome::Open));
        key(&mut bar, Key::Down);
        assert_eq!(key(&mut bar, Key::Enter), Some(Outcome::Chosen(6)));
        assert_eq!(key(&mut bar, Key::Down), None);
        alt(&mut bar, 'v');
        assert_eq!(key(&mut bar, Key::F(10)), Some(Outcome::Open));
        assert!(!bar.is_open());
        assert_eq!(key(&mut bar, Key::F(10)), None);
    }

    #[test]
    fn keys_are_for_an_open_menu_while_the_pointer_rests_on_its_title() {
        let mut bar = bar();
        let commands = Font::System.width("View") + 2 * TITLE_MARGIN + 5;
        let at_title = |event| input(event, commands, 5);
        bar.handle(&at_title(PRESS), 0);
        bar.handle(&at_title(RELEASE), 0);
        bar.handle(&at_title(Event::Key(Key::Down)), 0);
        let enter = at_title(Event::Key(Key::Enter));
        assert_eq!(bar.handle(&enter, 0), Some(Outcome::Chosen(11)));
        bar.handle(&at_title(PRESS), 0);
        bar.handle(&at_title(RELEASE), 0);
        bar.handle(&at_title(Event::Key(Key::Escape)), 0);
        assert!(!bar.is_open());
        bar.handle(&at_title(Event::Key(Key::Escape)), 0);
        let research = at_title(Event::Key(Key::F(5)));
        assert_eq!(bar.handle(&research, 0), None, "the bar let go of the keys");
    }

    #[test]
    fn escape_goes_back_a_menu_at_a_time_and_last_to_the_title() {
        let mut bar = bar();
        alt(&mut bar, 'v');
        key(&mut bar, Key::Char('z'));
        key(&mut bar, Key::Escape);
        assert!(bar.is_open());
        key(&mut bar, Key::Escape);
        assert!(!bar.is_open());
        key(&mut bar, Key::Right);
        key(&mut bar, Key::Down);
        assert_eq!(key(&mut bar, Key::Enter), Some(Outcome::Chosen(10)));
        key(&mut bar, Key::Alt);
        key(&mut bar, Key::Escape);
        assert_eq!(key(&mut bar, Key::Down), None);
    }

    #[test]
    fn a_grayed_line_stays_under_a_click_and_closes_the_menu_for_a_key() {
        let mut bar = bar();
        let relations = Font::System.width("View") + 2 * TITLE_MARGIN + 30;
        alt(&mut bar, 'c');
        bar.handle(&input(PRESS, relations, 18 + 3 * LINE + 9), 0);
        let click = input(RELEASE, relations, 18 + 3 * LINE + 9);
        assert_eq!(bar.handle(&click, 0), Some(Outcome::Open));
        assert_eq!(key(&mut bar, Key::Enter), Some(Outcome::Closed));
        assert!(!bar.is_open());
    }

    #[test]
    fn beyond_its_ends_the_bar_goes_on_to_the_system_box() {
        for (keys, to_box) in [
            (vec![Key::Alt, Key::Left], Some(false)),
            (vec![Key::Alt, Key::Char(' ')], Some(true)),
            (vec![Key::Alt, Key::Down, Key::Left], Some(true)),
            (vec![Key::Alt, Key::Right], None),
        ] {
            let mut bar = bar();
            for one in &keys {
                key(&mut bar, *one);
            }
            assert_eq!(bar.takes_to_box(), to_box, "{keys:?}");
        }
        let mut bar = bar();
        bar.enter(true, 0, false);
        key(&mut bar, Key::Right);
        assert_eq!(bar.takes_to_box(), Some(false), "to the right of the last");
    }

    #[test]
    fn a_letter_for_the_menu_is_written_nowhere_else() {
        let mut bar = bar();
        let text = |bar: &mut MenuBar| bar.handle(&input(Event::Text('t'), 5, 5), 0);
        alt(&mut bar, 'v');
        assert_eq!(key(&mut bar, Key::Char('t')), Some(Outcome::Chosen(1)));
        assert_eq!(text(&mut bar), Some(Outcome::Open));
        assert_eq!(key(&mut bar, Key::Char('t')), None);
        assert_eq!(text(&mut bar), None);
    }
}
