//! What the model can do in a test Stars!, be it the rebuild or the original: both have the same screen,
//! and take the same.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use stars_client::input::Key;
use stars_protocol::play::{Action, Place, HEIGHT, KEYS, WIDTH};

const MOST_LETTERS: usize = 200;
const LONGEST_WAIT: u8 = 60;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Which {
    /// The game of this website.
    #[default]
    Rebuild,
    /// The one of 1996, in DOSBox.
    Original,
}

impl Which {
    pub fn other(self) -> Self {
        match self {
            Self::Rebuild => Self::Original,
            Self::Original => Self::Rebuild,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum What {
    Start {
        fresh: bool,
    },
    /// Starts it with the files of the other one.
    TakeFiles,
    Act(Action),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call {
    pub which: Which,
    pub what: What,
}

impl Call {
    /// Reads a call of the model. Gives what the model is told when it makes no sense.
    pub fn read(name: &str, arguments: &str) -> Result<Self, String> {
        #[derive(Deserialize)]
        struct Game {
            /// Left out where there is only one.
            #[serde(default)]
            game: Which,
        }
        let Game { game } = read(arguments)?;
        let what = match name {
            "start_test_stars" => {
                #[derive(Deserialize)]
                struct Start {
                    fresh: bool,
                }
                let Start { fresh } = read(arguments)?;
                What::Start { fresh }
            }
            "take_game_files" => What::TakeFiles,
            _ => What::Act(action(name, arguments)?),
        };
        Ok(Self { which: game, what })
    }

    /// What the page says meanwhile.
    pub fn status(&self) -> &'static str {
        match (self.which, &self.what) {
            (Which::Rebuild, _) => "Trying it out in a test Stars!…",
            (Which::Original, What::Act(_)) => "Trying it out in the original in DOSBox…",
            (Which::Original, _) => "Starting the original in DOSBox…",
        }
    }
}

fn read<T: DeserializeOwned>(arguments: &str) -> Result<T, String> {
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
        let inside = (0..WIDTH).contains(&x) && (0..HEIGHT).contains(&y);
        let why = format!("{x}, {y} is not on the screen");
        inside.then_some(Place { x, y }).ok_or(why)
    };
    Ok(match name {
        "stars_screen" => Action::Look,
        "stars_click" => {
            let click: Click = read(arguments)?;
            Action::Click {
                at: place(click.x, click.y)?,
                right: click.button == "right",
                double: click.double,
            }
        }
        "stars_drag" => {
            let Drag { x, y, to_x, to_y } = read(arguments)?;
            Action::Drag {
                from: place(x, y)?,
                to: place(to_x, to_y)?,
            }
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
            named_key(&key).ok_or("There is no such key")?;
            Action::Key {
                key,
                ctrl,
                alt,
                shift,
            }
        }
        "stars_wait" => {
            let Wait { seconds } = read(arguments)?;
            Action::Wait(seconds.clamp(1, LONGEST_WAIT))
        }
        _ => return Err("There is no such tool".into()),
    })
}

/// The key of the client that has one of the names of [`Action::Key`].
pub fn named_key(name: &str) -> Option<Key> {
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
                (letter, "") if letter == ' ' || letter.is_ascii_graphic() => {
                    Key::Char(letter.to_ascii_lowercase())
                }
                ('F', number) => {
                    let number = number.parse().ok()?;
                    (1..=12).contains(&number).then_some(Key::F(number))?
                }
                _ => return None,
            }
        }
    })
}

/// What the model is told of the tools, with those for the original if there is one.
pub fn tools(original: bool) -> Vec<Value> {
    let tool = |name: &str, about: &str, mut fields: Value| {
        if original {
            fields["game"] = json!({
                "type": "string",
                "enum": ["rebuild", "original"],
                "description": "Which Stars!: the rebuild of this website, or the original in DOSBox.",
            });
        }
        let names: Vec<&String> = fields
            .as_object()
            .into_iter()
            .flatten()
            .map(|field| field.0)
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
    let keys = format!(
        "Press one key in the test Stars!, with Ctrl, Alt or Shift held if asked: a letter, digit or \
         sign, F1 to F12, {}. Returns the screen after it.",
        KEYS.join(", ")
    );
    let mut tools = vec![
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
        tool("stars_key", &keys, json!({ "key": { "type": "string" }, "ctrl": yes, "alt": yes, "shift": yes })),
        tool(
            "stars_wait",
            "Let 1 to 60 seconds go by in the test Stars!, such as while a battle plays or a year is \
             generated, then return its screen.",
            json!({ "seconds": number }),
        ),
    ];
    if original {
        tools.push(tool(
            "take_game_files",
            "Start this Stars! anew with a copy of all files of the other one, in place of its own, so \
             that both have the same games and races. Returns its title screen, where Open Game leads \
             to them.",
            json!({}),
        ));
    }
    tools
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_a_player_can_do_is_an_action() {
        let act = |name: &str, arguments: &str| match Call::read(name, arguments)?.what {
            What::Act(action) => Ok(action),
            other => Err(format!("{other:?}")),
        };
        let click = r#"{"x":1023,"y":0,"button":"left","double":true}"#;
        let there = Action::Click {
            at: Place { x: 1023, y: 0 },
            right: false,
            double: true,
        };
        assert_eq!(act("stars_click", click), Ok(there));
        let outside = r#"{"x":1024,"y":0,"button":"left","double":false}"#;
        assert!(act("stars_click", outside).is_err());
        assert!(act("stars_type", r#"{"text":"two\nlines"}"#).is_err());
        assert!(act(
            "stars_key",
            r#"{"key":"F13","ctrl":false,"alt":false,"shift":false}"#
        )
        .is_err());
        assert_eq!(named_key("N"), Some(Key::Char('n')));
        assert_eq!(named_key("Fx"), None);
        assert!(KEYS.iter().all(|name| named_key(name).is_some()));
    }

    #[test]
    fn a_call_says_which_game_it_is_for() {
        let read = |arguments| Call::read("start_test_stars", arguments).unwrap();
        assert_eq!(read(r#"{"fresh":true}"#).which, Which::Rebuild);
        assert_eq!(
            read(r#"{"fresh":true,"game":"original"}"#),
            Call {
                which: Which::Original,
                what: What::Start { fresh: true },
            }
        );
    }
}
