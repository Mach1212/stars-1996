//! Find: the planet or fleet of a name is selected on the map.

use crate::art::Art;
use crate::game::Game;
use crate::gfx::{Canvas, Point, Size};
use crate::guide;
use crate::input::Input;
use crate::view::Object;
use crate::win::form::{CANCEL, HELP, OK};
use crate::win::message::{Buttons, Icon, MessageBox};
use crate::win::{Act, Answer, Form, Reply, Window};
use crate::world::World;

const TEMPLATE: u16 = 4202;
const FIELD: u16 = 268;
/// `Sorry, can't find a planet or fleet by that name.`
const NOT_FOUND: u16 = 0x208;
const TOPIC: u32 = 1085;
const PLACE: &str = "FindDlg";
/// The most letters the original reads of the name.
const LIMIT: usize = 39;
/// What a fleet is called before its number.
const FLEET: &str = "Fleet";
/// The highest number a fleet can have.
const MOST_FLEETS: u16 = 512;

/// The number of a fleet as it may be typed, with or without `Fleet` and `#` before it. What comes
/// after the digits counts for nothing.
fn fleet_number(typed: &str) -> Option<u16> {
    let named = typed
        .get(..FLEET.len())
        .is_some_and(|word| word.eq_ignore_ascii_case(FLEET));
    // The original skips the word and whatever follows it, a blank or not.
    let rest = match named {
        true => typed.get(FLEET.len() + 1..).unwrap_or(""),
        false => typed,
    };
    let rest = rest.trim_start_matches(' ');
    let rest = rest.strip_prefix('#').unwrap_or(rest);
    let mut digits = rest
        .trim_start_matches(' ')
        .bytes()
        .take_while(u8::is_ascii_digit)
        .map(|digit| u16::from(digit - b'0'));
    let mut number = digits.next().filter(|first| *first > 0)?;
    for digit in digits {
        number = 10 * number + digit;
        if number > MOST_FLEETS {
            return None;
        }
    }
    Some(number)
}

/// What a name stands for, in the order the original looks: the planet of that name, the player's
/// fleet of that number, a fleet of that name, and last the first planet whose name begins so.
/// Capitals count for nothing.
fn find(game: &Game, art: &Art, typed: &str) -> Option<Object> {
    let count = i16::try_from(game.universe.planets.len()).unwrap_or(i16::MAX);
    let named = (0..count).find(|id| game.planet_name(*id).eq_ignore_ascii_case(typed));
    if let Some(id) = named {
        return Some(Object::Planet(id));
    }
    let own = |number: u16| (game.owner().cast_unsigned() & 0xf) << 9 | (number - 1);
    let numbered = fleet_number(typed).map(own);
    if let Some(fleet) = numbered.and_then(|word| game.fleet(word)) {
        return Some(Object::Fleet(fleet.word()));
    }
    let fleets = game.state.fleets.iter().map(|fleet| fleet.word());
    let named = |word: &u16| game.fleet_name(*word, art).eq_ignore_ascii_case(typed);
    if let Some(word) = fleets.clone().find(named) {
        return Some(Object::Fleet(word));
    }
    let begins = |id: &i16| {
        let start = game.planet_name(*id).get(..typed.len());
        start.is_some_and(|start| start.eq_ignore_ascii_case(typed))
    };
    (0..count).find(begins).map(Object::Planet)
}

pub struct FindDialog {
    form: Form,
    /// Whether the box that says nothing was found is open.
    told: bool,
}

impl FindDialog {
    /// Nothing when no game is open.
    #[must_use]
    pub fn new(world: &World) -> Option<Self> {
        world.session.as_ref()?;
        let mut form = Form::new(&world.art.pack().dialog(TEMPLATE).ok()?);
        form.limit(FIELD, LIMIT);
        form.focus(FIELD);
        Some(Self { form, told: false })
    }

    /// Selects what the name stands for and asks the map to show it. Whether there was something.
    fn select(&self, world: &mut World) -> bool {
        let Some(session) = &mut world.session else {
            return false;
        };
        let Some(found) = find(&session.game, &world.art, &self.form.text(FIELD)) else {
            return false;
        };
        session.view.selected = found;
        session.view.reveal = session.game.position_of(found);
        true
    }
}

impl Window for FindDialog {
    fn title(&self, world: &World) -> String {
        let dialog = world.art.pack().dialog(TEMPLATE);
        dialog.map_or_else(|_| String::new(), |d| d.caption)
    }

    fn size(&self) -> Size {
        self.form.size
    }

    fn place(&self, world: &World) -> Option<Point> {
        world.settings.place(PLACE)
    }

    fn moved(&mut self, corner: Point, world: &mut World) {
        world.settings.set_place(PLACE, corner);
    }

    fn draw(&mut self, canvas: &mut Canvas, _world: &World) {
        self.form.draw(canvas);
    }

    fn handle(&mut self, input: &Input, world: &mut World) -> Answer {
        let Some(Act { id, .. }) = self.form.handle(input) else {
            return Answer::Nothing;
        };
        match id {
            OK if self.select(world) => Answer::Close(Reply::Ok),
            OK => {
                self.told = true;
                let text = world.text(NOT_FOUND).to_string();
                MessageBox::new(text, Buttons::Ok)
                    .with_icon(Icon::Hand)
                    .open()
            }
            CANCEL => Answer::Close(Reply::Cancel),
            HELP => guide::open(world, Some(TOPIC)),
            _ => Answer::Nothing,
        }
    }

    fn reply(&mut self, _reply: Reply, _world: &mut World) -> Answer {
        if std::mem::take(&mut self.told) {
            self.form.focus(FIELD);
        }
        Answer::Nothing
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fleet_is_known_by_its_number_alone() {
        assert_eq!(fleet_number("Fleet #12"), Some(12));
        assert_eq!(fleet_number("fleet12"), Some(2));
        assert_eq!(fleet_number("fleet 12"), Some(12));
        assert_eq!(fleet_number("  # 7 and more"), Some(7));
        assert_eq!(fleet_number("512"), Some(512));
        assert_eq!(fleet_number("513"), None);
        assert_eq!(fleet_number("07"), None);
        assert_eq!(fleet_number("Fleet"), None);
        assert_eq!(fleet_number("Scout #3"), None);
    }
}
