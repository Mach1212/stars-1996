//! Draws the screen of a player's turn after some things the player does, to compare it with the
//! original's.
//!
//! ```text
//! screen <folder with STARS.exe and STARS!.HLP> <game folder> <BASE> <player from 1> <out.png> [step]...
//! ```
//!
//! A step is `width:1600`, `click:x,y`, `double:x,y`, `right:x,y`, `press:x,y`, `move:x,y`,
//! `release:x,y`, `rpress:x,y`, `mpress:x,y`, `key:F7`, `key:ctrl+f`, `key:shift+n`, `text:words`,
//! `wait:ms`, `shot:file.png` (a file the game offers to download is written beside `out.png`, under
//! its own name), `vcr:N` to open the Battle VCR on battle `N`, `fleet:3` to take command of the
//! player's fleet of that number, `orders:file.x` for the orders given so far, `set:Name=value` for a
//! setting, `settings:file.txt` for all of them, and `lobby:file.json` to open the Multiplayer window
//! as if the server had sent that. A mouse step takes the keys held with it first, as in
//! `shift+ctrl+press:x,y`.
//!
//! `select:` with `planet,7`, `fleet,0x1204`, `thing,0x2001` or `space,1200,1300` says what is selected
//! on the map, and `pointer:x,y` prints the name of the pointer over a place.
//!
//! A player of `0` starts at the title screen instead, with the folder's files in the game's folder,
//! and `save:folder` writes the game's folder out as it stands.

use std::path::Path;

use stars_client::art::Art;
use stars_client::battle::BattleWindow;
use stars_client::game::{Game, TurnFiles};
use stars_client::gfx::{Canvas, Point};
use stars_client::input::{Button, Event, Input, Key, Mods};
use stars_client::main_window::MainWindow;
use stars_client::multiplayer::MultiplayerWindow;
use stars_client::online::Line;
use stars_client::title::TitleScreen;
use stars_client::view::{Command, Object};
use stars_client::win::{Desk, Window};
use stars_client::world::{Wish, World};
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
    let window: Box<dyn Window> = if player == "0" {
        for entry in std::fs::read_dir(folder)? {
            let path = entry?.path();
            if let (Some(name), Ok(bytes)) = (path.file_name(), std::fs::read(&path)) {
                world.files.write(&name.to_string_lossy(), bytes);
            }
        }
        Box::new(TitleScreen::new())
    } else {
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
        Box::new(MainWindow::new(&world))
    };
    let mut player = Player {
        desk: Desk::default(),
        world,
        at: Point::default(),
        canvas: Canvas::new(1024),
    };
    player.desk.open(window, &player.world);
    let folder = Path::new(out).parent().unwrap_or(Path::new("."));
    for step in steps {
        player.step(step)?;
        player.keep_downloads(folder)?;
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
            "save" => {
                std::fs::create_dir_all(how)?;
                for name in self.world.files.list() {
                    if let Some(bytes) = self.world.files.read(&name) {
                        std::fs::write(Path::new(how).join(name), bytes)?;
                    }
                }
            }
            "lobby" => {
                let lobby = serde_json::from_slice(&std::fs::read(how)?)?;
                self.world.online.lobby = Some(lobby);
                self.world.online.line = Line::Open;
                let window = Box::new(MultiplayerWindow::new(&self.world));
                self.desk.open(window, &self.world);
            }
            "orders" => {
                let session = self.world.session.as_ref().ok_or("no game is open")?;
                std::fs::write(how, session.game.orders_file(false)?)?;
            }
            "fleet" => {
                let session = self.world.session.as_mut().ok_or("no game is open")?;
                let number: u16 = how.parse()?;
                let mut fleets = session.game.own_fleets();
                let fleet = fleets.find(|f| f.id + 1 == number).ok_or("no such fleet")?;
                session.view.take_command(Command::Fleet(fleet.word()));
            }
            "set" => {
                let (name, value) = how.split_once('=').ok_or("a setting is Name=value")?;
                self.world.settings.set(name, value);
            }
            "settings" => {
                let lines = self.world.settings.values.iter();
                let lines: Vec<String> = lines
                    .map(|(name, value)| format!("{name}={value}"))
                    .collect();
                std::fs::write(how, lines.join("\n"))?;
            }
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
            "vcr" => {
                let window =
                    BattleWindow::new(&self.world, how.parse()?).ok_or("no such battle")?;
                self.desk.open(Box::new(window), &self.world);
            }
            "key" => {
                let split = how.rsplit_once('+').filter(|(_, name)| !name.is_empty());
                let (mods, name) = split.unwrap_or(("", how));
                let mods = Mods {
                    shift: mods.contains("shift"),
                    ctrl: mods.contains("ctrl"),
                    alt: mods.contains("alt"),
                };
                let key = key(name)?;
                let letter = match key {
                    Key::Char(letter) if !mods.ctrl && !mods.alt => Some(letter),
                    _ => None,
                };
                self.key(key, letter, mods);
            }
            _ => {
                let (held, what) = what.rsplit_once('+').unwrap_or(("", what));
                let mods = Mods {
                    shift: held.contains("shift"),
                    ctrl: held.contains("ctrl"),
                    alt: held.contains("alt"),
                };
                let (x, y) = how.split_once(',').ok_or("a place is x,y")?;
                self.at = Point::new(x.parse()?, y.parse()?);
                self.tell(Event::Move, mods);
                let events: &[Event] = match what {
                    "move" => &[],
                    "press" => &[Event::Press(left)],
                    "rpress" => &[Event::Press(Button::Right)],
                    "rrelease" => &[Event::Release(Button::Right)],
                    "mpress" => &[Event::Press(Button::Middle)],
                    "mrelease" => &[Event::Release(Button::Middle)],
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
                    self.tell(*event, mods);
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
        let key = Key::Char(letter.to_ascii_lowercase());
        self.key(key, Some(letter), Mods::default());
    }

    fn key(&mut self, key: Key, letter: Option<char>, mods: Mods) {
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

    /// Writes the files the game offered beside the picture, under their own names.
    fn keep_downloads(&mut self, folder: &Path) -> Result<(), Failure> {
        for wish in std::mem::take(&mut self.world.wishes) {
            if let Wish::Download { name, bytes, .. } = wish {
                std::fs::write(folder.join(name), bytes)?;
            }
        }
        Ok(())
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
        "Alt" => Key::Alt,
        "Space" => Key::Char(' '),
        name if name.len() == 1 => Key::Char(name.chars().next().unwrap_or(' ')),
        name => match name.strip_prefix('F') {
            Some(number) => Key::F(number.parse()?),
            None => return Err(format!("there is no key {name}").into()),
        },
    })
}
