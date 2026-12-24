//! Draws the screen of a player's turn after some things the player does, to compare it with the
//! original's.
//!
//! ```text
//! screen <folder with STARS.exe and STARS!.HLP> <game folder> <BASE> <player from 1> <out.png> [step]...
//! ```
//!
//! A step is `width:1600`, `click:x,y`, `double:x,y`, `right:x,y`, `press:x,y`, `move:x,y`,
//! `release:x,y`, `rpress:x,y`, `key:F7`, `key:ctrl+f`, `key:shift+n`, `text:words`, `wait:ms`,
//! `shot:file.png`, `orders:file.x` for the orders given so far, `set:Name=value` for a setting
//! `settings:file.txt` for all of them, and `lobby:file.json` to open the Multiplayer window as if
//! the server had sent that. A mouse step takes the keys held with it first, as in
//! `shift+ctrl+press:x,y`.
//!
//! A player of `0` starts at the title screen instead, with the folder's files in the game's folder,
//! and `save:folder` writes the game's folder out as it stands.
//!
//! `open:transfer,<fleet>,<target>` opens the cargo transfer of a fleet, by its owner and number in
//! one word, with a planet by its number, `f<fleet>`, `t<packet or salvage>` or `space`, and
//! `open:cargo,<planet>,<target>` that of a planet, `open:split,<fleet>` the split of a fleet,
//! `open:split,<fleet>,<fleet>` the ship transfer between two and `open:merge,<fleet>` the merge.
//! `splitall:<fleet>` splits a fleet into its ships, `command:<fleet>` takes command of one and
//! `command:?` says who is in command.

use std::path::Path;

use stars_client::art::Art;
use stars_client::dialogs::merge::MergeDialog;
use stars_client::dialogs::split::{split_all, SplitDialog};
use stars_client::dialogs::transfer::{targets, TransferDialog};
use stars_client::game::{Game, TurnFiles};
use stars_client::gfx::{Canvas, Point};
use stars_client::input::{Button, Event, Input, Key, Mods};
use stars_client::main_window::MainWindow;
use stars_client::multiplayer::MultiplayerWindow;
use stars_client::online::Line;
use stars_client::title::TitleScreen;
use stars_client::view::{Command, Object};
use stars_client::win::{Desk, Window};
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
            "open" => {
                let window = self.dialog(how)?;
                self.desk.open(window, &self.world);
            }
            "splitall" => split_all(&mut self.world, number(how)?),
            "command" => {
                let session = self.world.session.as_mut().ok_or("no game is open")?;
                match how {
                    "?" => println!("{:?}", session.view.command),
                    fleet => session.view.take_command(Command::Fleet(number(fleet)?)),
                }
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

    /// A dialog by its name and what it is about.
    fn dialog(&self, how: &str) -> Result<Box<dyn Window>, Failure> {
        let mut parts = how.split(',');
        let mut part = || parts.next().ok_or("a dialog is name,what,...");
        let window = match part()? {
            "transfer" => TransferDialog::new(&self.world, number(part()?)?, target(part()?)?),
            "cargo" => {
                let planet = i16::try_from(number(part()?)?)?;
                TransferDialog::of_planet(&self.world, planet, target(part()?)?)
            }
            "split" => {
                let (fleet, other) = (number(part()?)?, parts.next().map(number).transpose()?);
                return Ok(Box::new(
                    SplitDialog::new(&self.world, fleet, other).ok_or("that cannot be opened")?,
                ));
            }
            "merge" => {
                let dialog = MergeDialog::new(&self.world, number(part()?)?);
                return Ok(Box::new(dialog.ok_or("that cannot be opened")?));
            }
            name => return Err(format!("there is no dialog {name}").into()),
        };
        Ok(Box::new(window.ok_or("that cannot be opened")?))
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

/// A number, which may be written as `0x` and sixteens.
fn number(text: &str) -> Result<u16, Failure> {
    Ok(match text.strip_prefix("0x") {
        Some(digits) => u16::from_str_radix(digits, 16)?,
        None => text.parse()?,
    })
}

fn target(text: &str) -> Result<Object, Failure> {
    Ok(match (text, text.split_at_checked(1)) {
        ("space", _) => targets::DEEP_SPACE,
        (_, Some(("f", word))) => Object::Fleet(number(word)?),
        (_, Some(("t", word))) => Object::Thing(number(word)?),
        _ => Object::Planet(i16::try_from(number(text)?)?),
    })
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
