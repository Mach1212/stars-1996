//! What shows only as long as a mouse button is held, and menus that open at the pointer.

use super::desk::{Answer, Frame, Reply, Window};
use super::look::TEXT;
use super::menu::{Item, Menu, Outcome};
use super::text::lines;
use crate::gfx::{Canvas, Color, Font, Point, Rect, Size, SCREEN};
use crate::input::{Button, Event, Input, Key};
use crate::tutorial::Deed;
use crate::world::World;

type Draw = Box<dyn FnMut(&mut Canvas, &World)>;

/// What a note writes into two numbers that all the original's notes share: whether each is other
/// than nought, or nothing where the note leaves it as it was. See [`World::note_left`].
pub type Left = [Option<bool>; 2];

/// A note above and to the left of the pointer, gone when the button is let go, or with Escape
/// where no dialog is open.
pub struct Popup {
    pointer: Point,
    size: Size,
    paper: Color,
    draw: Draw,
    left: Left,
    /// Whether a dialog is open under it, whose own loop reads Escape: the key closes the note and
    /// the dialog both.
    in_dialog: bool,
}

impl Popup {
    /// `pointer` is on the screen ([`Input::screen`]), `size` is with the border, and `draw` draws from
    /// the corner within the border.
    #[must_use]
    pub fn answer(
        pointer: Point,
        size: Size,
        paper: Color,
        draw: impl FnMut(&mut Canvas, &World) + 'static,
    ) -> Answer {
        Self::leaving([None; 2], pointer, size, paper, draw)
    }

    /// The same for a note that writes into the shared numbers.
    #[must_use]
    pub fn leaving(
        left: Left,
        pointer: Point,
        size: Size,
        paper: Color,
        draw: impl FnMut(&mut Canvas, &World) + 'static,
    ) -> Answer {
        Answer::Open(Box::new(Self {
            pointer,
            size,
            paper,
            draw: Box::new(draw),
            left,
            in_dialog: false,
        }))
    }

    /// A note that says something on white, in lines no wider than `width` less its margins.
    #[must_use]
    pub fn text(pointer: Point, text: &str, width: i32) -> Answer {
        let font = Font::Arial8;
        let lines = lines(text, font, width - 8);
        let widest = lines.iter().map(|line| font.width(line)).max();
        let count = i32::try_from(lines.len()).unwrap_or(1);
        let size = Size::new(widest.unwrap_or(0) + 10, count * font.height() + 6);
        Self::answer(pointer, size, Color::WHITE, move |canvas, _| {
            for (i, line) in (0..).zip(&lines) {
                canvas.text(4, 2 + i * font.height(), line, font, TEXT);
            }
        })
    }
}

impl Window for Popup {
    fn frame(&self) -> Frame {
        Frame::Bare
    }

    fn title(&self, _world: &World) -> String {
        String::new()
    }

    fn size(&self) -> Size {
        self.size
    }

    fn place(&self, _world: &World) -> Option<Point> {
        let Size { width, height } = self.size;
        Some(Point::new(self.pointer.x - width, self.pointer.y - height))
    }

    /// Escape goes on to a dialog under the note, which it closes too.
    fn passes_keys(&self, input: &Input) -> bool {
        self.in_dialog && input.event == Event::Key(Key::Escape)
    }

    fn draw(&mut self, canvas: &mut Canvas, world: &World) {
        let area = Rect::at(0, 0, self.size.width, self.size.height);
        canvas.fill(area, self.paper);
        canvas.frame(area, TEXT);
        canvas.within(area.grow(-1, -1), |canvas| (self.draw)(canvas, world));
    }

    fn handle(&mut self, input: &Input, world: &mut World) -> Answer {
        for (kept, left) in world.note_left.iter_mut().zip(self.left) {
            *kept = left.unwrap_or(*kept);
        }
        self.in_dialog = world.in_dialog;
        if !matches!(input.event, Event::Release(_) | Event::Key(Key::Escape)) {
            return Answer::Nothing;
        }
        world.tutorial.did(Deed::PopupClosed);
        Answer::Close(Reply::Ok)
    }
}

/// A menu at the pointer. It replies with the number of what was chosen, or [`Reply::Cancel`].
pub struct PopupMenu {
    menu: Menu,
    /// The button of the mouse it is for: the one that opened it, which is the first to go up, and
    /// the left one when a key did. The right button does nothing to a menu that is for the left.
    opened_by: Option<Button>,
}

impl PopupMenu {
    /// Opens it under the button of the mouse that was pressed for it.
    #[must_use]
    pub fn answer(items: Vec<Item>, at: Point) -> Answer {
        Answer::Open(Box::new(Self::new(items, at)))
    }

    /// Opens it for a key.
    #[must_use]
    pub fn for_key(items: Vec<Item>, at: Point) -> Answer {
        Self::at_rest(items, at, Button::Left)
    }

    /// Opens it with its first line in hand and no button of the mouse down for it. The original has
    /// that for a menu of the right button which the left one opens too.
    #[must_use]
    pub fn at_rest(items: Vec<Item>, at: Point, button: Button) -> Answer {
        let mut menu = Self::new(items, at);
        menu.menu.rest();
        menu.opened_by = Some(button);
        Answer::Open(Box::new(menu))
    }

    /// Where it has no room at the right, it lies at the left of the place.
    fn new(items: Vec<Item>, at: Point) -> Self {
        let mut menu = Menu::open(items, at);
        let width = menu.area().width();
        if at.x + width > SCREEN.width {
            menu.corner.x = (at.x + 1 - width).max(0);
        }
        Self {
            menu,
            opened_by: None,
        }
    }
}

impl Window for PopupMenu {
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

    /// One that the right button opened keeps the press that closes it, as in the original.
    fn passes_press(&self) -> bool {
        self.opened_by != Some(Button::Right)
    }

    fn draw(&mut self, canvas: &mut Canvas, _world: &World) {
        self.menu.draw(canvas);
    }

    fn handle(&mut self, input: &Input, _world: &mut World) -> Answer {
        if let Event::Release(button) = input.event {
            self.opened_by.get_or_insert(button);
        }
        if self.opened_by == Some(Button::Left) && input.is_about(Button::Right) {
            return Answer::Nothing;
        }
        match self.menu.handle(input) {
            Outcome::Open => Answer::Nothing,
            Outcome::Closed => Answer::Close(Reply::Cancel),
            Outcome::Chosen(id) => Answer::Close(Reply::Number(i32::from(id))),
        }
    }
}
