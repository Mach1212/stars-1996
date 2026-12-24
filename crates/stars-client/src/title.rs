//! The title screen: the picture, the version below it, and the buttons at the bottom.

use stars_formats::resources::Name;

use crate::dialogs::file::{FileDialog, GAME_FILTERS};
use crate::dialogs::password::PasswordDialog;
use crate::files::{file_exists, is_race, open_file, recent_files, years_read, Opened};
use crate::gfx::{Canvas, Font, Point, Rect, Size, SCREEN};
use crate::input::{Event, Input, Key};
use crate::main_window::MainWindow;
use crate::multiplayer::MultiplayerWindow;
use crate::new_game::NewGameDialog;
use crate::win::look::{mark, push_button, State, FACE, HILITE};
use crate::win::message::MessageBox;
use crate::win::{Answer, Frame, Reply, Window};
use crate::world::World;

const SPLASH: u16 = 449;
const SPLASH_SIZE: Size = Size::new(800, 600);
const NEW_GAME: u16 = 0x1db;
const OPEN_GAME: u16 = 0x1dc;
const CONTINUE_GAME: u16 = 0x1dd;
const EXIT: u16 = 0x1de;
/// `Version %d.%02d%c`.
const VERSION: u16 = 0x227;
const EDITION: &str = "Retail Version (Do not distribute)";
/// A line of Arial 8 (`dyArial8`), which the original measures the screen with.
const LINE: i32 = 14;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Button {
    New,
    Open,
    Continue,
    Multiplayer,
    Exit,
}

impl Button {
    const ALL: [Self; 5] = [
        Self::New,
        Self::Open,
        Self::Continue,
        Self::Multiplayer,
        Self::Exit,
    ];

    fn label(self, world: &World) -> String {
        match self {
            Self::New => world.text(NEW_GAME).to_string(),
            Self::Open => world.text(OPEN_GAME).to_string(),
            Self::Continue => world.text(CONTINUE_GAME).to_string(),
            Self::Multiplayer => "&Multiplayer".to_string(),
            Self::Exit => world.text(EXIT).to_string(),
        }
    }
}

/// What the title screen is waiting for.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Asked {
    NewGame,
    File,
    Password(String),
}

#[derive(Default)]
pub struct TitleScreen {
    held: Option<(Button, bool)>,
    asked: Option<Asked>,
    /// Whether a game was open before. The original offers to go on only when it starts.
    after_game: bool,
    /// What the player is told as soon as it shows.
    news: Option<String>,
    /// Whether the player was told that the turn's file holds several years.
    noted: bool,
}

/// Where the buttons go: as wide as an eighth of the screen, in a row with equal gaps, a button's
/// height above the bottom.
fn places() -> [Rect; 5] {
    let count = i32::try_from(Button::ALL.len()).unwrap_or(5);
    let width = (SCREEN.width >> 3).max(120);
    let gap = (SCREEN.width - count * width) / count;
    let height = 5 * LINE / 2;
    let top = SCREEN.height - 2 * height;
    let mut places = [Rect::default(); 5];
    for (i, place) in places.iter_mut().enumerate() {
        let i = i32::try_from(i).unwrap_or(0);
        *place = Rect::at(gap / 2 + i * (width + gap), top, width, height);
    }
    places
}

impl TitleScreen {
    /// As the program starts.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// In place of a game, with what is to be said about that.
    #[must_use]
    pub fn after_game(news: Option<String>) -> Self {
        Self {
            after_game: true,
            news,
            ..Self::default()
        }
    }

    fn enabled(&self, button: Button, world: &World) -> bool {
        button != Button::Continue || self.last_file(world).is_some()
    }

    /// The file the last game was played from, when it is still there.
    fn last_file(&self, world: &World) -> Option<String> {
        let last = recent_files(world).into_iter().next()?;
        (!self.after_game && file_exists(world, &last)).then_some(last)
    }

    fn at(&self, point: Point, world: &World) -> Option<Button> {
        let mut hit = Button::ALL.into_iter().zip(places());
        let hit = hit.find(|(button, place)| place.contains(point) && self.enabled(*button, world));
        hit.map(|(button, _)| button)
    }

    fn press(&mut self, button: Button, world: &mut World) -> Answer {
        match button {
            Button::New => {
                self.asked = Some(Asked::NewGame);
                Answer::Open(Box::new(NewGameDialog::new(world)))
            }
            Button::Open => {
                self.asked = Some(Asked::File);
                FileDialog::open(world, &GAME_FILTERS, Point::default())
            }
            Button::Continue => match self.last_file(world) {
                Some(name) => self.open(&name, world),
                None => Answer::Nothing,
            },
            Button::Multiplayer => Answer::Open(Box::new(MultiplayerWindow::new(world))),
            Button::Exit => Answer::Nothing,
        }
    }

    fn open(&mut self, name: &str, world: &mut World) -> Answer {
        match open_file(world, name) {
            Ok(Opened::Turn) => self.enter(world),
            // A race opens over the title; the host's desktop takes its place.
            Ok(Opened::Window(window)) if is_race(name) => Answer::Open(window),
            Ok(Opened::Window(window)) => Answer::Replace(window),
            Ok(Opened::Locked(salt)) => {
                self.asked = Some(Asked::Password(name.to_string()));
                Answer::Open(Box::new(PasswordDialog::new(world, salt, Point::default())))
            }
            Err(message) => MessageBox::stop(message),
        }
    }

    /// Goes on to the turn that was opened.
    fn enter(&mut self, world: &World) -> Answer {
        match years_read(world).filter(|_| !self.noted) {
            Some(note) => {
                self.noted = true;
                note
            }
            None => Answer::Replace(Box::new(MainWindow::new(world))),
        }
    }
}

/// `Version 2.60i`
#[must_use]
pub fn version(world: &World) -> String {
    let format = world.text(VERSION);
    format
        .replacen("%d", "2", 1)
        .replacen("%02d", "60", 1)
        .replacen("%c", "i", 1)
}

impl Window for TitleScreen {
    fn frame(&self) -> Frame {
        Frame::Bare
    }

    fn title(&self, _world: &World) -> String {
        "Stars!".to_string()
    }

    fn size(&self) -> Size {
        SCREEN
    }

    fn is_modal(&self) -> bool {
        false
    }

    fn draw(&mut self, canvas: &mut Canvas, world: &World) {
        let picture = world.art.image(&Name::Id(SPLASH));
        let whole = Rect::at(0, 0, SPLASH_SIZE.width, SPLASH_SIZE.height);
        canvas.image(&picture, whole, Rect::at(0, 0, SCREEN.width, SCREEN.height));
        let places = places();
        let font = Font::Arial10Bold;
        let band = 3 * LINE / 2;
        let top = places[0].top - 9 * LINE / 2 + (band - font.height()) / 2;
        canvas.text_centered(SCREEN.width / 2, top, &version(world), font, FACE);
        canvas.text_centered(SCREEN.width / 2, top + band, EDITION, font, FACE);
        for (button, place) in Button::ALL.into_iter().zip(places) {
            let state = State {
                down: self.held == Some((button, true)),
                disabled: !self.enabled(button, world),
                ..State::default()
            };
            push_button(
                canvas,
                place,
                &button.label(world),
                Font::System,
                state,
                HILITE,
            );
        }
    }

    fn handle(&mut self, input: &Input, world: &mut World) -> Answer {
        match input.event {
            Event::Press(_) | Event::Double(_) => {
                if input.pressed() {
                    self.held = self.at(input.at, world).map(|button| (button, true));
                }
            }
            Event::Move => {
                if let Some((button, _)) = self.held {
                    self.held = Some((button, self.at(input.at, world) == Some(button)));
                }
            }
            Event::Release(_) => {
                if let Some((button, true)) = self.held.take() {
                    return self.press(button, world);
                }
            }
            Event::Tick => {
                let news = self.news.take();
                return news.map_or(Answer::Nothing, MessageBox::stop);
            }
            Event::Key(Key::Char(letter)) if input.mods.alt || input.mods.ctrl => {
                let shortcut = |button: &Button| match (input.mods.ctrl, button) {
                    (true, Button::New) => letter == 'n',
                    (true, Button::Open) => letter == 'o',
                    (true, _) => false,
                    (false, button) => mark(&button.label(world)) == Some(letter),
                };
                let chosen = Button::ALL.into_iter().find(shortcut);
                if let Some(button) = chosen.filter(|b| self.enabled(*b, world)) {
                    return self.press(button, world);
                }
            }
            _ => {}
        }
        Answer::Nothing
    }

    fn reply(&mut self, reply: Reply, world: &mut World) -> Answer {
        if world.session.is_some() {
            return self.enter(world);
        }
        match (self.asked.take(), reply) {
            (Some(Asked::NewGame), Reply::Text(name)) => {
                Answer::Replace(Box::new(MainWindow::opening(world, name)))
            }
            (Some(Asked::File), Reply::Text(name)) | (Some(Asked::Password(name)), Reply::Ok) => {
                self.open(&name, world)
            }
            _ => Answer::Nothing,
        }
    }
}
