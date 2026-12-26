//! The client in a web page. `web/main.js` hands it what the player does and shows what it draws.

use js_sys::{Object, Reflect, Uint8Array, Uint8ClampedArray};
use stars_client::art::Art;
use stars_client::gfx::{Canvas, Point, SCREEN};
use stars_client::input::{Button, Event, Input, Key, Mods};
use stars_client::multiplayer::MultiplayerWindow;
use stars_client::online::{Line, Link};
use stars_client::title::TitleScreen;
use stars_client::win::Desk;
use stars_client::world::{Wish, World};
use stars_formats::resources::pack::Pack;
use stars_formats::resources::{Image, Name};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct App {
    desk: Desk,
    world: World,
    canvas: Canvas,
    at: Point,
    mods: Mods,
    /// Whether something may have changed since the screen was drawn.
    stale: bool,
}

/// Rows of the screen.
#[wasm_bindgen(getter_with_clone)]
pub struct Changed {
    pub top: i32,
    /// Four bytes a pixel.
    pub pixels: Uint8ClampedArray,
}

/// A file of the player's.
#[wasm_bindgen(getter_with_clone)]
pub struct Kept {
    pub name: String,
    /// Nothing when it was removed.
    pub bytes: Option<Vec<u8>>,
}

/// A picture for the pointer.
#[wasm_bindgen(getter_with_clone)]
pub struct Cursor {
    pub width: u32,
    pub height: u32,
    /// Four bytes a pixel.
    pub pixels: Vec<u8>,
    pub hot_x: u16,
    pub hot_y: u16,
}

#[wasm_bindgen]
impl App {
    /// Starts from the pack the server made of the original.
    #[wasm_bindgen(constructor)]
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub fn new(pack: &[u8]) -> Result<Self, JsError> {
        console_error_panic_hook::set_once();
        let mut world = World::new(Art::new(Pack::from_bytes(pack)?));
        // The low bits change fastest.
        world.chance = js_sys::Date::now() as u64 as u32;
        let mut desk = Desk::default();
        desk.open(Box::new(TitleScreen::new()), &world);
        Ok(Self {
            desk,
            world,
            canvas: Canvas::new(1024),
            at: Point::default(),
            mods: Mods::default(),
            stale: true,
        })
    }

    /// How many real pixels wide the screen is.
    pub fn resize(&mut self, width: u32) {
        self.canvas.resize(width);
        self.stale = true;
    }

    /// Gives back a file the browser kept from the last visit.
    pub fn put_file(&mut self, name: &str, bytes: Vec<u8>) {
        self.world.files.write(name, bytes);
        self.world.files.changed();
    }

    /// The files written or removed since this was last asked.
    pub fn changed_files(&mut self) -> Vec<Kept> {
        let names = self.world.files.changed();
        let kept = names.into_iter().map(|name| Kept {
            bytes: self.world.files.read(&name),
            name,
        });
        kept.collect()
    }

    /// Gives back the settings the browser kept from the last visit.
    pub fn put_settings(&mut self, settings: &str) -> Result<(), JsError> {
        self.world.settings.values = serde_json::from_str(settings)?;
        Ok(())
    }

    /// The settings, if any were set since this was last asked.
    pub fn changed_settings(&mut self) -> Result<Option<String>, JsError> {
        // A page can be closed or loaded again at any time.
        self.world.keep_place();
        let settings = &mut self.world.settings;
        let changed = settings.changed();
        Ok(changed
            .then(|| serde_json::to_string(&settings.values))
            .transpose()?)
    }

    /// The pointer went to a place, in pixels of the canvas.
    pub fn moved(&mut self, x: f64, y: f64, now: f64) {
        self.at = self.place(x, y);
        self.tell(Event::Move, now);
    }

    /// `button` is 0 for the left one, 1 for the middle one and 2 for the right one, `count` 2 for a
    /// double click.
    pub fn pressed(&mut self, button: u8, count: u32, now: f64) {
        let button = mouse_button(button);
        let event = if count.is_multiple_of(2) && count > 0 {
            Event::Double(button)
        } else {
            Event::Press(button)
        };
        self.tell(event, now);
    }

    pub fn released(&mut self, button: u8, now: f64) {
        self.tell(Event::Release(mouse_button(button)), now);
    }

    /// `notches` of the wheel, those away from the player above zero.
    pub fn wheel(&mut self, notches: i32, now: f64) {
        self.tell(Event::Wheel(notches), now);
    }

    pub fn modifiers(&mut self, shift: bool, ctrl: bool, alt: bool) {
        self.mods = Mods { shift, ctrl, alt };
    }

    /// A key by the name the browser gives it. Whether the client has a use for such a key.
    pub fn key(&mut self, name: &str, now: f64) -> bool {
        let Some(key) = key(name) else {
            return false;
        };
        let mut letters = name.chars();
        let letter = match (letters.next(), letters.next()) {
            (Some(letter), None) if !self.mods.ctrl && !self.mods.alt => Some(letter),
            _ => None,
        };
        let input = self.input(Event::Key(key), now);
        self.desk.key(&input, letter, &mut self.world);
        self.stale = true;
        true
    }

    /// Writes a text as if it was typed. Only fields of several lines take its line breaks.
    pub fn paste(&mut self, text: &str, now: f64) {
        for letter in text.chars().filter(|l| *l == '\n' || !l.is_control()) {
            self.tell(Event::Text(letter), now);
        }
    }

    pub fn tick(&mut self, now: f64) {
        self.tell(Event::Tick, now);
    }

    /// Draws what has changed on the screen, and gives the rows it is in.
    #[allow(clippy::cast_sign_loss)]
    pub fn draw(&mut self) -> Option<Changed> {
        if !std::mem::take(&mut self.stale) {
            return None;
        }
        let (desk, world) = (&mut self.desk, &self.world);
        let changed = self.canvas.redraw(|canvas| desk.draw(canvas, world))?;
        let row = |y: i32| (y * self.canvas.size().width * 4) as usize;
        let rows = &self.canvas.pixels()[row(changed.top)..row(changed.bottom)];
        Some(Changed {
            top: changed.top,
            pixels: Uint8ClampedArray::from(rows),
        })
    }

    /// Where the field is that is written in, in pixels of the canvas: left, top, right and bottom.
    pub fn writing(&self) -> Option<Vec<i32>> {
        let area = self.canvas.writing()?;
        Some(vec![area.left, area.top, area.right, area.bottom])
    }

    /// How things stand with the server: `none`, `signed_out`, `connecting` or `open`.
    pub fn set_line(&mut self, line: &str) {
        self.world.online.set_line(match line {
            "signed_out" => Line::SignedOut,
            "connecting" => Line::Connecting,
            "open" => Line::Open,
            _ => Line::None,
        });
    }

    /// Where the Discord server is.
    pub fn set_discord(&mut self, url: Option<String>) {
        self.world.online.discord = url;
    }

    /// A message from the server.
    pub fn hear(&mut self, message: &str) -> Result<(), JsError> {
        self.world.online.hear(serde_json::from_str(message)?);
        self.stale = true;
        Ok(())
    }

    /// The messages for the server.
    pub fn letters(&mut self) -> Result<Vec<String>, JsError> {
        let letters = self.world.online.letters();
        let texts = letters.iter().map(serde_json::to_string);
        Ok(texts.collect::<Result<_, _>>()?)
    }

    /// Goes where a link leads: `join` with the code of a game, or `play` with its id.
    pub fn follow(&mut self, what: &str, which: String) {
        self.world.online.link = match what {
            "join" => Some(Link::Join(which)),
            "play" => Some(Link::Play(which)),
            _ => None,
        };
        self.open_multiplayer();
    }

    /// Shows another picture in the place of a bitmap of the original, four bytes a pixel.
    pub fn set_picture(&mut self, bitmap: u16, width: u32, height: u32, pixels: Vec<u8>) {
        let picture = Image {
            width,
            height,
            pixels,
        };
        self.world.art.replace(Name::Id(bitmap), &picture);
        self.stale = true;
    }

    pub fn open_multiplayer(&mut self) {
        let window = Box::new(MultiplayerWindow::new(&self.world));
        self.desk.open(window, &self.world);
        self.stale = true;
    }

    /// What the client wants of the page: objects with what it is as `wish`.
    pub fn wishes(&mut self) -> Vec<Object> {
        std::mem::take(&mut self.world.wishes)
            .into_iter()
            .map(object)
            .collect()
    }

    /// The name of the pointer where it is now, or nothing for the arrow.
    pub fn pointer(&self) -> Option<String> {
        self.desk.pointer(self.at, &self.world).map(str::to_string)
    }

    pub fn cursor(&self, name: &str) -> Option<Cursor> {
        // The original's own pointers have numbers, the ones it shares with others names.
        let name = name
            .parse()
            .map_or_else(|_| Name::Text(name.to_string()), Name::Id);
        let cursor = self.world.art.pack().cursor(&name).ok()?;
        Some(Cursor {
            width: cursor.image.width,
            height: cursor.image.height,
            pixels: cursor.image.pixels,
            hot_x: cursor.hot.0,
            hot_y: cursor.hot.1,
        })
    }
}

impl App {
    #[allow(clippy::cast_possible_truncation)]
    fn place(&self, x: f64, y: f64) -> Point {
        let scale = f64::from(SCREEN.width) / f64::from(self.canvas.size().width);
        Point::new((x * scale).floor() as i32, (y * scale).floor() as i32)
    }

    fn tell(&mut self, event: Event, now: f64) {
        let input = self.input(event, now);
        self.desk.handle(&input, &mut self.world);
        self.stale = true;
    }

    fn input(&mut self, event: Event, now: f64) -> Input {
        self.world.now = now;
        Input {
            event,
            at: self.at,
            screen: self.at,
            mods: self.mods,
            now,
        }
    }
}

fn mouse_button(number: u8) -> Button {
    match number {
        1 => Button::Middle,
        2 => Button::Right,
        _ => Button::Left,
    }
}

fn object(wish: Wish) -> Object {
    let object = Object::new();
    let set = |name: &str, value: JsValue| {
        // Setting a property of a new object cannot fail.
        let _ = Reflect::set(&object, &name.into(), &value);
    };
    let (name, text) = match wish {
        Wish::Download { name, kind, bytes } => {
            set("name", name.into());
            set("kind", kind.into());
            set("bytes", Uint8Array::from(bytes.as_slice()).into());
            ("download", None)
        }
        Wish::SignIn => ("sign_in", None),
        Wish::SignOut => ("sign_out", None),
        Wish::ManageAccount => ("manage_account", None),
        Wish::Visit(url) => ("visit", Some(url)),
        Wish::Copy(text) => ("copy", Some(text)),
        Wish::CopyLink(path) => ("copy_link", Some(path)),
        Wish::Paste => ("paste", None),
        Wish::Beep => ("beep", None),
    };
    set("wish", name.into());
    if let Some(text) = text {
        set("text", text.into());
    }
    object
}

fn key(name: &str) -> Option<Key> {
    Some(match name {
        "Enter" => Key::Enter,
        "Escape" => Key::Escape,
        "Tab" => Key::Tab,
        "Backspace" => Key::Backspace,
        "Delete" => Key::Delete,
        "Insert" => Key::Insert,
        "Home" => Key::Home,
        "End" => Key::End,
        "PageUp" => Key::PageUp,
        "PageDown" => Key::PageDown,
        "ArrowLeft" => Key::Left,
        "ArrowRight" => Key::Right,
        "ArrowUp" => Key::Up,
        "ArrowDown" => Key::Down,
        "Alt" => Key::Alt,
        _ => {
            let mut letters = name.chars();
            let letter = letters.next()?;
            if letters.next().is_none() {
                return Some(Key::Char(letter.to_ascii_lowercase()));
            }
            return name.strip_prefix('F')?.parse().ok().map(Key::F);
        }
    })
}
