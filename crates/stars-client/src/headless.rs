//! The client without a screen, for programs that work it and look at what it shows.

use crate::gfx::{Canvas, Point, Rect};
use crate::input::{Button, Event, Input, Key, Mods};
use crate::win::{Desk, Window};
use crate::world::World;

/// How often the clock ticks, in milliseconds.
const TICK: f64 = 50.0;

pub struct Headless {
    pub world: World,
    desk: Desk,
    canvas: Canvas,
    at: Point,
}

impl Headless {
    #[must_use]
    pub fn new(world: World, window: Box<dyn Window>) -> Self {
        let mut headless = Self {
            world,
            desk: Desk::default(),
            canvas: Canvas::new(1024),
            at: Point::default(),
        };
        headless.open(window);
        headless
    }

    pub fn open(&mut self, window: Box<dyn Window>) {
        self.desk.open(window, &self.world);
    }

    /// How many pixels wide the screen is.
    pub fn resize(&mut self, width: u32) {
        self.canvas.resize(width);
    }

    /// Moves the pointer to a place, where these happen one after the other.
    pub fn mouse(&mut self, at: Point, events: &[Event], mods: Mods) {
        self.at = at;
        self.tell(Event::Move, mods);
        for event in events {
            self.tell(*event, mods);
        }
    }

    pub fn click(&mut self, at: Point, button: Button, mods: Mods) {
        self.mouse(at, &[Event::Press(button), Event::Release(button)], mods);
    }

    pub fn double_click(&mut self, at: Point, mods: Mods) {
        let (press, release) = (Event::Press(Button::Left), Event::Release(Button::Left));
        let double = Event::Double(Button::Left);
        self.mouse(at, &[press, release, double, release], mods);
    }

    pub fn key(&mut self, key: Key, mods: Mods) {
        let letter = match key {
            Key::Char(letter) if !mods.ctrl && !mods.alt => Some(letter),
            _ => None,
        };
        self.press(key, letter, mods);
    }

    /// Types a text, letter by letter.
    pub fn write(&mut self, text: &str) {
        for letter in text.chars() {
            let key = Key::Char(letter.to_ascii_lowercase());
            self.press(key, Some(letter), Mods::default());
        }
    }

    /// Lets time go by, in milliseconds.
    pub fn wait(&mut self, time: f64) {
        let until = self.world.now + time;
        while self.world.now < until {
            self.world.now += TICK;
            self.tell(Event::Tick, Mods::default());
        }
    }

    /// The name of the pointer over a place, or nothing for the arrow.
    #[must_use]
    pub fn pointer(&self, at: Point) -> Option<&'static str> {
        self.desk.pointer(at, &self.world)
    }

    /// Where the window on top is.
    #[must_use]
    pub fn window(&self) -> Option<Rect> {
        self.desk.top()
    }

    /// The screen as it is now.
    pub fn draw(&mut self) -> &Canvas {
        self.desk.draw(&mut self.canvas, &self.world);
        &self.canvas
    }

    fn press(&mut self, key: Key, letter: Option<char>, mods: Mods) {
        let input = self.input(Event::Key(key), mods);
        self.desk.key(&input, letter, &mut self.world);
    }

    fn tell(&mut self, event: Event, mods: Mods) {
        let input = self.input(event, mods);
        self.desk.handle(&input, &mut self.world);
    }

    fn input(&self, event: Event, mods: Mods) -> Input {
        Input {
            event,
            at: self.at,
            screen: self.at,
            mods,
            now: self.world.now,
        }
    }
}
