//! Draws the screen of a player's turn after some things the player does, to compare it with the
//! original's.
//!
//! ```text
//! screen <folder with STARS.exe and STARS!.HLP> <game folder> <BASE> <player from 1> <out.png> [step]...
//! ```
//!
//! A step is `width:1600`, `click:x,y`, `double:x,y`, `right:x,y`, `press:x,y`, `move:x,y`,
//! `release:x,y`, `key:F7`, `key:ctrl+f`, `text:words`, `wait:ms`, `shot:file.png`, or `select:` with
//! `planet,7`, `fleet,0x1204`, `thing,0x2001` or `space,1200,1300` for what is selected on the map.
//! `pointer:x,y` prints the name of the pointer over a place.

use std::path::Path;

use stars_client::art::Art;
use stars_client::game::{Game, TurnFiles};
use stars_client::gfx::{Canvas, Point};
use stars_client::input::{Button, Event, Input, Key, Mods};
use stars_client::main_window::MainWindow;
use stars_client::view::Object;
use stars_client::win::Desk;
use stars_client::world::World;
use stars_formats::resources::pack::Pack;

type Failure = Box<dyn std::error::Error>;

fn main() -> Result<(), Failure> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [original, folder, base, player, out, steps @ ..] = args.as_slice() else {
        return Err(
            "usage: screen <original> <game folder> <BASE> <player> <out.png> [step]...".into(),
        );
    };
    let original = Path::new(original);
    let exe = std::fs::read(original.join("STARS.exe"))?;
    let pack = Pack::from_original(&exe, std::fs::read(original.join("STARS!.HLP"))?)?;
    let mut world = World::new(Art::new(pack));
    let read =
        |extension: &str| std::fs::read(Path::new(folder).join(format!("{base}.{extension}")));
    let (universe, turn) = (read("XY")?, read(&format!("M{player}"))?);
    let history = read(&format!("H{player}")).ok();
    let orders = read(&format!("X{player}")).ok();
    let game = Game::open(&TurnFiles {
        universe: &universe,
        turn: &turn,
        history: history.as_deref(),
        orders: orders.as_deref(),
    })?;
    world.start(format!("{base}.M{player}").to_lowercase(), game);
    let mut player = Player {
        desk: Desk::default(),
        world,
        at: Point::default(),
        canvas: Canvas::new(1024),
    };
    let window = Box::new(MainWindow::new(&player.world));
    player.desk.open(window, &player.world);
    for step in steps {
        player.step(step)?;
    }
    player.shot(out)
}

struct Player {
    desk: Desk,
    world: World,
    at: Point,
    canvas: Canvas,
}

impl Player {
    fn step(&mut self, step: &str) -> Result<(), Failure> {
        let (what, how) = step.split_once(':').ok_or("a step is what:how")?;
        let left = Button::Left;
        match what {
            "width" => self.canvas.resize(how.parse()?),
            "shot" => self.shot(how)?,
            "wait" => {
                let until = self.world.now + how.parse::<f64>()?;
                while self.world.now < until {
                    self.world.now += 50.0;
                    self.tell(Event::Tick, Mods::default());
                }
            }
            "text" => how.chars().for_each(|c| self.write(c)),
            "select" => self.select(how)?,
            "pointer" => {
                let (x, y) = how.split_once(',').ok_or("a place is x,y")?;
                let at = Point::new(x.parse()?, y.parse()?);
                let name = self.desk.pointer(at, &self.world).unwrap_or("arrow");
                println!("{how} {name}");
            }
            "key" => {
                let (mods, name) = how.rsplit_once('+').unwrap_or(("", how));
                let mods = Mods {
                    shift: mods.contains("shift"),
                    ctrl: mods.contains("ctrl"),
                    alt: mods.contains("alt"),
                };
                self.tell(Event::Key(key(name)?), mods);
            }
            _ => {
                let (x, y) = how.split_once(',').ok_or("a place is x,y")?;
                self.at = Point::new(x.parse()?, y.parse()?);
                self.tell(Event::Move, Mods::default());
                let events: &[Event] = match what {
                    "move" => &[],
                    "press" => &[Event::Press(left)],
                    "release" => &[Event::Release(left)],
                    "click" => &[Event::Press(left), Event::Release(left)],
                    "right" => &[Event::Press(Button::Right), Event::Release(Button::Right)],
                    "double" => &[
                        Event::Press(left),
                        Event::Release(left),
                        Event::Double(left),
                        Event::Release(left),
                    ],
                    _ => return Err(format!("there is no step {what}").into()),
                };
                for event in events {
                    self.tell(*event, Mods::default());
                }
            }
        }
        Ok(())
    }

    fn select(&mut self, what: &str) -> Result<(), Failure> {
        let number = |text: &str| match text.strip_prefix("0x") {
            Some(hex) => i32::from_str_radix(hex, 16),
            None => text.parse(),
        };
        let mut parts = what.split(',');
        let kind = parts.next().unwrap_or("");
        let numbers = parts.map(number).collect::<Result<Vec<i32>, _>>()?;
        let object = match (kind, numbers.as_slice()) {
            ("planet", [id]) => Object::Planet(i16::try_from(*id)?),
            ("fleet", [word]) => Object::Fleet(u16::try_from(*word)?),
            ("thing", [word]) => Object::Thing(u16::try_from(*word)?),
            ("space", [x, y]) => {
                let at = stars_core::movement::Point::new(i16::try_from(*x)?, i16::try_from(*y)?);
                Object::Space(at)
            }
            _ => return Err(format!("nothing to select is called {what}").into()),
        };
        if let Some(session) = &mut self.world.session {
            session.view.selected = object;
        }
        Ok(())
    }

    fn write(&mut self, letter: char) {
        self.tell(
            Event::Key(Key::Char(letter.to_ascii_lowercase())),
            Mods::default(),
        );
        self.tell(Event::Text(letter), Mods::default());
    }

    fn tell(&mut self, event: Event, mods: Mods) {
        let input = Input {
            event,
            at: self.at,
            screen: self.at,
            mods,
            now: self.world.now,
        };
        self.desk.handle(&input, &mut self.world);
    }

    fn shot(&mut self, path: &str) -> Result<(), Failure> {
        self.desk.draw(&mut self.canvas, &self.world);
        let size = self.canvas.size();
        let (width, height) = (size.width.try_into()?, size.height.try_into()?);
        let mut encoder = png::Encoder::new(std::fs::File::create(path)?, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .write_header()?
            .write_image_data(self.canvas.pixels())?;
        Ok(())
    }
}

fn key(name: &str) -> Result<Key, Failure> {
    Ok(match name {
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
        "Left" => Key::Left,
        "Right" => Key::Right,
        "Up" => Key::Up,
        "Down" => Key::Down,
        name if name.len() == 1 => Key::Char(name.chars().next().unwrap_or(' ')),
        name => match name.strip_prefix('F') {
            Some(number) => Key::F(number.parse()?),
            None => return Err(format!("there is no key {name}").into()),
        },
    })
}
