//! Two Stars! of the chatbot's own, to try things out in, for each person who asks for it: the rebuild,
//! which is the client without a screen, and the original in DOSBox. Nothing in them touches anyone's
//! games.

use std::collections::HashMap;
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

use base64::prelude::BASE64_STANDARD;
use base64::Engine;
use stars_client::art::Art;
use stars_client::gfx::{Point, Rect, SCREEN};
use stars_client::headless::Headless;
use stars_client::input::{Button, Event, Mods};
use stars_client::title::TitleScreen;
use stars_client::world::World;
use stars_formats::resources::pack::Pack;
use stars_protocol::play::{Action, Files, Place, HEIGHT, WIDTH};
use stars_protocol::{Bytes, Id};
use tokio::sync::{oneshot, OwnedMutexGuard};

use super::dosbox::{Dosbox, DosboxError, Original};
use super::tools::{named_key, Call, What, Which};
use crate::pictures;

/// A test is thrown away when nobody used it for this long.
const IDLE: Duration = Duration::from_secs(10 * 60);
/// How many people have one at the same time.
const MOST: usize = 12;
/// How long the game goes on after each action before it is looked at, in milliseconds.
const SETTLES: f64 = 300.0;

const FULL: &str = "Too many people are testing right now. Answer without testing, and say so.";
const BUSY: &str = "Your test Stars! is busy with this person's other question right now. Answer without testing, and say so.";
const START_FIRST: &str = "Start it first with start_test_stars.";
const CLOSED: &str = "The test Stars! has closed. Start a new one with start_test_stars.";
const NO_ORIGINAL: &str = "There is no original here.";

const AFTER: &str = "The screen after it.";
const AS_LEFT: &str = "This is the test Stars! you had, as you left it.";
const NEW: &str = "A new test Stars! is up, without any files.";
const WITH_FILES: &str = "It is up anew, with the files of the other one";

/// What was seen of a call.
#[derive(Debug)]
pub struct Shown {
    pub which: Which,
    /// The screen, as PNG in base64.
    pub screen: String,
    /// What the model is told with it.
    pub words: String,
}

pub struct Lab {
    pack: Arc<Pack>,
    pub dosbox: Option<Dosbox>,
    benches: Mutex<HashMap<Id, Bench>>,
}

/// The tests of a person, as far as they run.
#[derive(Default)]
struct Tests {
    rebuild: Option<Rebuild>,
    original: Option<Original>,
}

type Bench = Arc<tokio::sync::Mutex<Tests>>;

impl Tests {
    /// Forgets the original when it does not answer any more. Gives what the model is told.
    fn lose_original(&mut self, error: &DosboxError) -> String {
        if let DosboxError::Said(_) = error {
            return error.words();
        }
        tracing::info!("the original in DOSBox is gone: {error}");
        self.original = None;
        CLOSED.to_string()
    }
}

/// The tests for one answer, which no other answer uses meanwhile.
pub struct Test<'a> {
    lab: &'a Lab,
    who: &'a str,
    bench: Option<OwnedMutexGuard<Tests>>,
}

impl Lab {
    pub fn new(pack: Arc<Pack>, dosbox: Option<Dosbox>) -> Self {
        Self {
            pack,
            dosbox,
            benches: Mutex::default(),
        }
    }

    pub fn test<'a>(&'a self, who: &'a str) -> Test<'a> {
        Test {
            lab: self,
            who,
            bench: None,
        }
    }

    fn bench(&self, who: &str) -> Result<OwnedMutexGuard<Tests>, &'static str> {
        let mut benches = self.benches.lock().unwrap_or_else(PoisonError::into_inner);
        benches.retain(|_, bench| {
            // One that is locked is in use.
            bench.try_lock().map_or(true, |tests| {
                tests.rebuild.as_ref().is_some_and(Rebuild::goes_on)
                    || tests.original.as_ref().is_some_and(Original::goes_on)
            })
        });
        if !benches.contains_key(who) && benches.len() >= MOST {
            return Err(FULL);
        }
        let bench = Arc::clone(benches.entry(who.to_string()).or_default());
        bench.try_lock_owned().map_err(|_| BUSY)
    }
}

impl Test<'_> {
    /// Carries out a call of the model.
    pub async fn call(&mut self, call: Call) -> Result<Shown, String> {
        let which = call.which;
        let (png, words) = match call.what {
            What::Start { fresh } => {
                let left = if fresh {
                    None
                } else {
                    self.act(which, Action::Look).await.ok()
                };
                match left {
                    Some(png) => (png, AS_LEFT.to_string()),
                    None => (self.start(which, Files::new()).await?, NEW.to_string()),
                }
            }
            What::TakeFiles => {
                let files = self.files(which.other()).await?;
                let names: Vec<&str> = files.keys().map(String::as_str).collect();
                let words = format!("{WITH_FILES}: {}.", names.join(", "));
                (self.start(which, files).await?, words)
            }
            What::Act(action) => (self.act(which, action).await?, AFTER.to_string()),
        };
        Ok(Shown {
            which,
            screen: BASE64_STANDARD.encode(png),
            words: format!("{words} Its screen is {WIDTH} by {HEIGHT} pixels."),
        })
    }

    fn tests(&mut self) -> Result<&mut Tests, String> {
        if self.bench.is_none() {
            self.bench = Some(self.lab.bench(self.who)?);
        }
        Ok(self.bench.as_deref_mut().ok_or(CLOSED)?)
    }

    /// Starts one anew with these files.
    async fn start(&mut self, which: Which, files: Files) -> Result<Vec<u8>, String> {
        let lab = self.lab;
        let tests = self.tests()?;
        match which {
            Which::Rebuild => {
                let pack = Arc::clone(&lab.pack);
                let rebuild = tests.rebuild.insert(Rebuild::start(pack, files));
                rebuild.act(Action::Look).await
            }
            Which::Original => {
                let dosbox = lab.dosbox.as_ref().ok_or(NO_ORIGINAL)?;
                let failed = |error: DosboxError| {
                    tracing::error!("the original in DOSBox: {error}");
                    error.words()
                };
                // The pod that is there does it again, unless it has ended.
                if let Some(original) = tests.original.as_mut().filter(|one| one.goes_on()) {
                    match dosbox.start(original, &files).await {
                        Ok(png) => return Ok(png),
                        Err(error @ DosboxError::Said(_)) => return Err(error.words()),
                        Err(error) => tracing::info!("the original from before: {error}"),
                    }
                }
                let original = dosbox.create().await.map_err(failed)?;
                let original = tests.original.insert(original);
                dosbox.start(original, &files).await.map_err(failed)
            }
        }
    }

    async fn act(&mut self, which: Which, action: Action) -> Result<Vec<u8>, String> {
        let lab = self.lab;
        let tests = self.tests()?;
        match which {
            Which::Rebuild => {
                let rebuild = tests.rebuild.as_ref().ok_or(START_FIRST)?;
                rebuild.act(action).await
            }
            Which::Original => {
                let dosbox = lab.dosbox.as_ref().ok_or(NO_ORIGINAL)?;
                let original = tests.original.as_mut().ok_or(START_FIRST)?;
                let png = dosbox.act(original, &action).await;
                png.map_err(|error| tests.lose_original(&error))
            }
        }
    }

    async fn files(&mut self, which: Which) -> Result<Files, String> {
        let lab = self.lab;
        let tests = self.tests()?;
        match which {
            Which::Rebuild => {
                let rebuild = tests.rebuild.as_ref().ok_or(START_FIRST)?;
                rebuild.ask(|client| kept(client)).await
            }
            Which::Original => {
                let dosbox = lab.dosbox.as_ref().ok_or(NO_ORIGINAL)?;
                let original = tests.original.as_mut().ok_or(START_FIRST)?;
                let files = dosbox.files(original).await;
                files.map_err(|error| tests.lose_original(&error))
            }
        }
    }
}

type Work = Box<dyn FnOnce(&mut Headless) + Send>;

/// A client that runs, on a thread of its own, since it stays on the one it was made on.
struct Rebuild {
    work: Sender<Work>,
    thread: JoinHandle<()>,
}

impl Rebuild {
    fn start(pack: Arc<Pack>, files: Files) -> Self {
        let (work, to_do) = channel::<Work>();
        let thread = std::thread::spawn(move || {
            let mut world = World::new(Art::new(Pack::clone(&pack)));
            for (name, Bytes(bytes)) in files {
                world.files.write(&name, bytes);
            }
            let mut client = Headless::new(world, Box::new(TitleScreen::new()));
            while let Ok(work) = to_do.recv_timeout(IDLE) {
                work(&mut client);
            }
        });
        Self { work, thread }
    }

    fn goes_on(&self) -> bool {
        !self.thread.is_finished()
    }

    async fn ask<T: Send + 'static>(
        &self,
        what: impl FnOnce(&mut Headless) -> T + Send + 'static,
    ) -> Result<T, String> {
        let (answer, result) = oneshot::channel();
        // Whoever asked may be gone.
        let work: Work = Box::new(move |client| drop(answer.send(what(client))));
        self.work.send(work).map_err(|_| CLOSED)?;
        Ok(result.await.map_err(|_| CLOSED)?)
    }

    async fn act(&self, action: Action) -> Result<Vec<u8>, String> {
        let png = self.ask(move |client| {
            carry_out(client, action);
            pictures::png(client.draw(), Rect::new(0, 0, SCREEN.width, SCREEN.height))
        });
        png.await?.map_err(|error| {
            tracing::error!("a test's screen: {error}");
            CLOSED.to_string()
        })
    }
}

fn kept(client: &Headless) -> Files {
    let files = &client.world.files;
    let names = files.list().into_iter();
    names
        .filter_map(|name| files.read(&name).map(|bytes| (name, Bytes(bytes))))
        .collect()
}

fn carry_out(client: &mut Headless, action: Action) {
    let point = |at: Place| Point::new(at.x, at.y);
    let none = Mods::default();
    match action {
        Action::Look => {}
        Action::Click {
            at, double: true, ..
        } => client.double_click(point(at), none),
        Action::Click { at, right, .. } => {
            let button = if right { Button::Right } else { Button::Left };
            client.click(point(at), button, none);
        }
        Action::Drag { from, to } => {
            let middle = Point::new(i32::midpoint(from.x, to.x), i32::midpoint(from.y, to.y));
            client.mouse(point(from), &[Event::Press(Button::Left)], none);
            client.mouse(middle, &[], none);
            client.mouse(point(to), &[Event::Release(Button::Left)], none);
        }
        Action::Type(text) => client.write(&text),
        Action::Key {
            key,
            ctrl,
            alt,
            shift,
        } => {
            if let Some(key) = named_key(&key) {
                client.key(key, Mods { shift, ctrl, alt });
            }
        }
        Action::Wait(seconds) => client.wait(f64::from(seconds) * 1000.0),
    }
    client.wait(SETTLES);
    // There is no browser to grant them.
    client.world.wishes.clear();
}
