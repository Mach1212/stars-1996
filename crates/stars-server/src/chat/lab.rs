//! A Stars! of the chatbot's own, to try things out in: the client without a screen, one for each
//! person who asks for a test. Nothing in it touches anyone's games.

use std::collections::HashMap;
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

use base64::prelude::BASE64_STANDARD;
use base64::Engine;
use serde::Deserialize;
use serde_json::{json, Value};
use stars_client::art::Art;
use stars_client::gfx::{Point, Rect, SCREEN};
use stars_client::headless::Headless;
use stars_client::input::{Button, Event, Key, Mods};
use stars_client::title::TitleScreen;
use stars_client::world::World;
use stars_formats::resources::pack::Pack;
use stars_protocol::Id;
use tokio::sync::{oneshot, OwnedMutexGuard};

use crate::pictures;

/// A test is thrown away when nobody used it for this long.
const IDLE: Duration = Duration::from_secs(10 * 60);
/// How many there are at the same time.
const MOST: usize = 12;
/// How long the game goes on after each action before it is looked at, in milliseconds.
const SETTLES: f64 = 300.0;
const MOST_LETTERS: usize = 200;

const FULL: &str = "Too many people are testing right now. Answer without testing, and say so.";
const BUSY: &str = "Your test Stars! is busy with this person's other question right now. Answer without testing, and say so.";
const START_FIRST: &str = "Start a test Stars! first with start_test_stars.";
const CLOSED: &str = "The test Stars! has closed. Start a new one with start_test_stars.";

/// A picture of the screen, as PNG in base64.
pub type Shot = String;

type Asked = (Action, oneshot::Sender<Shot>);

/// A test that runs.
struct Running {
    /// Takes what is to be done in it.
    sender: Sender<Asked>,
    thread: JoinHandle<()>,
}

/// Where a person's test is, if one runs.
type Bench = Arc<tokio::sync::Mutex<Option<Running>>>;

pub struct Lab {
    pack: Arc<Pack>,
    benches: Mutex<HashMap<Id, Bench>>,
}

/// The test of one answer, which no other answer uses meanwhile.
pub struct Test<'a> {
    lab: &'a Lab,
    who: &'a str,
    bench: Option<OwnedMutexGuard<Option<Running>>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Action {
    Look,
    Click(Point, Button, bool),
    Drag(Point, Point),
    Type(String),
    Key(Key, Mods),
    Wait(u8),
}

impl Lab {
    pub fn new(pack: Arc<Pack>) -> Self {
        Self {
            pack,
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

    fn bench(&self, who: &str) -> Result<OwnedMutexGuard<Option<Running>>, &'static str> {
        let mut benches = self.benches.lock().unwrap_or_else(PoisonError::into_inner);
        benches.retain(|_, bench| {
            // One that is locked is in use.
            bench
                .try_lock()
                .map_or(true, |test| test.as_ref().is_some_and(Running::goes_on))
        });
        if !benches.contains_key(who) && benches.len() >= MOST {
            return Err(FULL);
        }
        let bench = Arc::clone(benches.entry(who.to_string()).or_default());
        bench.try_lock_owned().map_err(|_| BUSY)
    }

    /// Starts one on a thread of its own, since the client stays on the thread it was made on.
    fn start(&self) -> Running {
        let (sender, asked) = channel::<Asked>();
        let pack = Arc::clone(&self.pack);
        let thread = std::thread::spawn(move || {
            let world = World::new(Art::new(Pack::clone(&pack)));
            let mut client = Headless::new(world, Box::new(TitleScreen::new()));
            while let Ok((action, answer)) = asked.recv_timeout(IDLE) {
                carry_out(&mut client, action);
                match pictures::png(client.draw(), Rect::new(0, 0, SCREEN.width, SCREEN.height)) {
                    // Whoever asked may be gone.
                    Ok(png) => drop(answer.send(BASE64_STANDARD.encode(png))),
                    Err(error) => tracing::error!("a test's screen: {error}"),
                }
            }
        });
        Running { sender, thread }
    }
}

impl Running {
    fn goes_on(&self) -> bool {
        !self.thread.is_finished()
    }

    async fn ask(&self, action: Action) -> Result<Shot, String> {
        let (answer, shot) = oneshot::channel();
        self.sender.send((action, answer)).map_err(|_| CLOSED)?;
        Ok(shot.await.map_err(|_| CLOSED)?)
    }
}

fn carry_out(client: &mut Headless, action: Action) {
    let left = Button::Left;
    let none = Mods::default();
    match action {
        Action::Look => {}
        Action::Click(at, button, false) => client.click(at, button, none),
        Action::Click(at, _, true) => client.double_click(at, none),
        Action::Drag(from, to) => {
            let middle = Point::new(i32::midpoint(from.x, to.x), i32::midpoint(from.y, to.y));
            client.mouse(from, &[Event::Press(left)], none);
            client.mouse(middle, &[], none);
            client.mouse(to, &[Event::Release(left)], none);
        }
        Action::Type(text) => client.write(&text),
        Action::Key(key, mods) => client.key(key, mods),
        Action::Wait(seconds) => client.wait(f64::from(seconds) * 1000.0),
    }
    client.wait(SETTLES);
    // There is no browser to grant them.
    client.world.wishes.clear();
}

impl Test<'_> {
    /// Carries out one call of a tool. Gives the screen after it, and what to say of it.
    pub async fn call(&mut self, name: &str, arguments: &str) -> Result<(Shot, String), String> {
        if name == "start_test_stars" {
            #[derive(Deserialize)]
            struct Start {
                fresh: bool,
            }
            let Start { fresh } = read(arguments)?;
            return self.begin(fresh).await;
        }
        let action = action(name, arguments)?;
        let test = self.bench.as_deref().and_then(Option::as_ref);
        let test = test.ok_or(START_FIRST)?;
        Ok((test.ask(action).await?, "The screen after it.".into()))
    }

    async fn begin(&mut self, fresh: bool) -> Result<(Shot, String), String> {
        if self.bench.is_none() {
            self.bench = Some(self.lab.bench(self.who)?);
        }
        let slot = self.bench.as_deref_mut().ok_or(CLOSED)?;
        let goes_on = !fresh && slot.as_ref().is_some_and(Running::goes_on);
        if !goes_on {
            *slot = Some(self.lab.start());
        }
        let shot = slot.as_ref().ok_or(CLOSED)?.ask(Action::Look).await?;
        let words = if goes_on {
            "This is the test Stars! you had, as you left it."
        } else {
            "A new test Stars! is up, without any files."
        };
        let (width, height) = (SCREEN.width, SCREEN.height);
        let words = format!("{words} Its screen is {width} by {height} pixels.");
        Ok((shot, words))
    }
}

fn read<T: serde::de::DeserializeOwned>(arguments: &str) -> Result<T, String> {
    serde_json::from_str(arguments).map_err(|error| error.to_string())
}

fn action(name: &str, arguments: &str) -> Result<Action, String> {
    #[derive(Deserialize)]
    struct Click {
        x: i32,
        y: i32,
        button: String,
        double: bool,
    }
    #[derive(Deserialize)]
    struct Drag {
        x: i32,
        y: i32,
        to_x: i32,
        to_y: i32,
    }
    #[derive(Deserialize)]
    struct Type {
        text: String,
    }
    #[derive(Deserialize)]
    struct Press {
        key: String,
        ctrl: bool,
        alt: bool,
        shift: bool,
    }
    #[derive(Deserialize)]
    struct Wait {
        seconds: u8,
    }
    let place = |x, y| {
        let inside = (0..SCREEN.width).contains(&x) && (0..SCREEN.height).contains(&y);
        let why = format!("{x}, {y} is not on the screen");
        inside.then_some(Point::new(x, y)).ok_or(why)
    };
    Ok(match name {
        "stars_screen" => Action::Look,
        "stars_click" => {
            let Click {
                x,
                y,
                button,
                double,
            } = read(arguments)?;
            let button = match button.as_str() {
                "right" => Button::Right,
                _ => Button::Left,
            };
            Action::Click(place(x, y)?, button, double)
        }
        "stars_drag" => {
            let Drag { x, y, to_x, to_y } = read(arguments)?;
            Action::Drag(place(x, y)?, place(to_x, to_y)?)
        }
        "stars_type" => {
            let Type { text } = read(arguments)?;
            let plain = |letter: char| letter == ' ' || letter.is_ascii_graphic();
            if text.len() > MOST_LETTERS || !text.chars().all(plain) {
                return Err("Type at most 200 plain letters, digits, spaces and signs".into());
            }
            Action::Type(text)
        }
        "stars_key" => {
            let Press {
                key,
                ctrl,
                alt,
                shift,
            } = read(arguments)?;
            let key = named_key(&key).ok_or("There is no such key")?;
            Action::Key(key, Mods { shift, ctrl, alt })
        }
        "stars_wait" => {
            let Wait { seconds } = read(arguments)?;
            Action::Wait(seconds.clamp(1, 60))
        }
        _ => return Err("There is no such tool".into()),
    })
}

fn named_key(name: &str) -> Option<Key> {
    Some(match name {
        "Enter" => Key::Enter,
        "Escape" => Key::Escape,
        "Tab" => Key::Tab,
        "Backspace" => Key::Backspace,
        "Delete" => Key::Delete,
        "Up" => Key::Up,
        "Down" => Key::Down,
        "Left" => Key::Left,
        "Right" => Key::Right,
        "PageUp" => Key::PageUp,
        "PageDown" => Key::PageDown,
        "Home" => Key::Home,
        "End" => Key::End,
        _ => {
            let mut letters = name.chars();
            match (letters.next()?, letters.as_str()) {
                (letter, "") => Key::Char(letter.to_ascii_lowercase()),
                ('F', number) => Key::F(number.parse().ok()?),
                _ => return None,
            }
        }
    })
}

/// What the model is told of the tools.
pub fn tools() -> Vec<Value> {
    let tool = |name: &str, about: &str, fields: Value| {
        let names: Vec<&String> = fields
            .as_object()
            .into_iter()
            .flatten()
            .map(|f| f.0)
            .collect();
        json!({
            "type": "function",
            "name": name,
            "description": about,
            "strict": true,
            "parameters": {
                "type": "object",
                "properties": fields,
                "required": names,
                "additionalProperties": false,
            },
        })
    };
    let (number, yes) = (json!({ "type": "integer" }), json!({ "type": "boolean" }));
    vec![
        tool(
            "start_test_stars",
            "Start a Stars! of your own to try something out in, at its title screen, or go back to \
             the one you had for this person (fresh: false). Returns its screen.",
            json!({ "fresh": yes }),
        ),
        tool(
            "stars_screen",
            "Look at the test Stars! again.",
            json!({}),
        ),
        tool(
            "stars_click",
            "Click in the test Stars! at pixel coordinates of its screen. Returns the screen after it.",
            json!({
                "x": number,
                "y": number,
                "button": { "type": "string", "enum": ["left", "right"] },
                "double": yes,
            }),
        ),
        tool(
            "stars_drag",
            "Drag with the left button held down, from one point of the screen to another. Returns \
             the screen after it.",
            json!({ "x": number, "y": number, "to_x": number, "to_y": number }),
        ),
        tool(
            "stars_type",
            "Type text where the keyboard focus of the test Stars! is: plain letters, digits, spaces \
             and signs, at most 200. Returns the screen after it.",
            json!({ "text": { "type": "string" } }),
        ),
        tool(
            "stars_key",
            "Press one key in the test Stars!, with Ctrl, Alt or Shift held if asked: a letter or \
             digit, F1 to F12, Enter, Escape, Tab, Backspace, Delete, Up, Down, Left, Right, PageUp, \
             PageDown, Home or End. Returns the screen after it.",
            json!({ "key": { "type": "string" }, "ctrl": yes, "alt": yes, "shift": yes }),
        ),
        tool(
            "stars_wait",
            "Let 1 to 60 seconds go by in the test Stars!, such as while a battle plays, then return \
             its screen.",
            json!({ "seconds": number }),
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_a_player_can_do_is_an_action() {
        let click = r#"{"x":1023,"y":0,"button":"left","double":true}"#;
        let there = Action::Click(Point::new(1023, 0), Button::Left, true);
        assert_eq!(action("stars_click", click), Ok(there));
        let outside = r#"{"x":1024,"y":0,"button":"left","double":false}"#;
        assert!(action("stars_click", outside).is_err());
        assert!(action("stars_type", r#"{"text":"two\nlines"}"#).is_err());
        let key = r#"{"key":"F9","ctrl":false,"alt":false,"shift":true}"#;
        let shift = Mods {
            shift: true,
            ..Mods::default()
        };
        assert_eq!(action("stars_key", key), Ok(Action::Key(Key::F(9), shift)));
        assert_eq!(named_key("N"), Some(Key::Char('n')));
        assert_eq!(named_key("Fx"), None);
    }
}
