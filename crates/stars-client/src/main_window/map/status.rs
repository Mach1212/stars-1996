//! The two lines below the map: what is selected, where it is and how far away.

use stars_core::movement::{distance, Point as Place};

use super::find::{self, Scan, FLEET, PLANET, THING, WAYPOINT};
use crate::art::Art;
use crate::game::Game;
use crate::gfx::{Canvas, Font, Rect};
use crate::view::{Command, Object, View};
use crate::win::look::{thin_frame, FACE, HILITE, TEXT};

const FONT: Font = Font::Arial8Bold;
const LINE: i32 = Font::Arial8.height() + 12;
pub const HEIGHT: i32 = 2 * LINE;
/// The pane has to be this wide for the number and the place to be told, and this wide for the
/// distance's unit to be written out.
const WIDE: i32 = 360;
const ROOMY: i32 = 350;
const DEEP_SPACE: u16 = 0x351;

/// What the lines tell.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Told {
    /// The number of a planet or of a waypoint.
    pub number: String,
    pub at: Option<Place>,
    pub name: String,
    /// How far it is from somewhere else, and from what if that is to be told.
    pub distance: Option<(Place, Option<String>)>,
}

impl Told {
    /// What is told of something found on the map: `number` is the planet's or the waypoint's.
    #[must_use]
    pub fn of(game: &Game, view: &View, art: &Art, scan: &Scan) -> Self {
        let number = if scan.class & PLANET != 0 {
            scan.planet.map(|id| format!("ID #{}", i32::from(id) + 1))
        } else if scan.class == WAYPOINT {
            scan.waypoint.map(|at| format!("WP #{at}"))
        } else {
            None
        };
        // A waypoint is called what lies at the selected place, whatever the waypoint lies at.
        let selected = find::selected(game, view);
        let named = match (scan.class, selected) {
            (WAYPOINT, Some(selected)) => selected.all,
            (class, _) => class,
        };
        let fleet = scan.fleet.and_then(|at| game.state.fleets.get(at));
        let name = if named & PLANET != 0 {
            scan.planet.map(|id| game.planet_name(id).to_string())
        } else if named & FLEET != 0 {
            fleet.map(|fleet| game.fleet_name(fleet.word(), art))
        } else if named & THING != 0 {
            scan.thing.map(|word| game.thing_name(word, art))
        } else {
            None
        };
        Self {
            number: number.unwrap_or_default(),
            at: (scan.class != 0).then_some(scan.at),
            name: name.unwrap_or_default(),
            distance: None,
        }
    }

    /// What is told while the mouse holds a waypoint or measures: of what is under the pointer, or
    /// of the place in space, and how far that is from somewhere.
    #[must_use]
    pub fn of_target(
        game: &Game,
        view: &View,
        art: &Art,
        (scan, at): (&Scan, Place),
        from: (Place, Option<String>),
    ) -> Self {
        let mut told = Self::of(game, view, art, scan);
        // The original names a waypoint by its own number, as if that were what is selected.
        let own = scan.waypoint.and_then(|stop| u16::try_from(stop).ok());
        let selected = find::selected(game, view).map_or(0, |selected| selected.all);
        match (scan.class, own) {
            (0, _) => told.name = art.string(DEEP_SPACE).to_string(),
            (WAYPOINT, Some(stop)) if selected & PLANET != 0 => {
                told.name = game.planet_name(stop.cast_signed()).to_string();
            }
            (WAYPOINT, Some(stop)) if selected & FLEET != 0 => {
                told.name = game.fleet_name(stop, art);
            }
            (WAYPOINT, Some(stop)) if selected & THING != 0 => {
                told.name = game.thing_name(stop, art);
            }
            _ => {}
        }
        told.at = Some(at);
        told.distance = Some(from);
        told
    }

    /// What is told of the selection: also how far it is from the commanded planet or fleet.
    #[must_use]
    pub fn of_selection(game: &Game, view: &View, art: &Art) -> Self {
        let Some(scan) = find::selected(game, view) else {
            return Self::default();
        };
        let mut told = Self::of(game, view, art, &scan);
        let object = match view.command {
            Command::Planet(id) => Object::Planet(id),
            Command::Fleet(word) => Object::Fleet(word),
        };
        if let Some(from) = find::commanded_place(game, view) {
            told.distance = Some((from, Some(game.place_name(object, art))));
        }
        told
    }
}

/// A distance as the original words it, with two digits after the point.
#[must_use]
#[allow(clippy::cast_possible_truncation)]
pub fn light_years(from: Place, to: Place, short: bool) -> String {
    let hundredths = (distance(from, to) * 100.0 + 0.5) as i64;
    let unit = if short { "ly" } else { "light years" };
    format!("{}.{:02} {unit}", hundredths / 100, hundredths % 100)
}

/// A field that lies a pixel deep in the bar, and what is written in it.
fn field(canvas: &mut Canvas, area: Rect, text: &str) {
    thin_frame(canvas, area, true);
    canvas.clipped(area.grow(-2, -2), |canvas| {
        canvas.text(area.left + 3, area.top + 2, text, FONT, TEXT);
    });
}

pub fn draw(canvas: &mut Canvas, area: Rect, told: &Told) {
    canvas.fill(area, FACE);
    canvas.fill(Rect::at(area.left, area.top, 1, area.height()), HILITE);
    canvas.fill(Rect::at(area.left, area.top, area.width(), 1), HILITE);
    let upper = Rect::new(
        area.left + 4,
        area.top + 4,
        area.right - 4,
        area.top + LINE - 4,
    );
    let mut left = upper.left;
    if area.width() >= WIDE {
        let place = |part: i16| if part > 0 { part } else { 0 };
        let (x, y) = told.at.map_or((0, 0), |at| (place(at.x), place(at.y)));
        let shown = |letter: &str, part: i16| match part {
            0 => String::new(),
            part => format!("{letter}: {part}"),
        };
        let fields = [
            ("ID #000", told.number.clone()),
            ("X: 8888", shown("X", x)),
            ("X: 8888", shown("Y", y)),
        ];
        for (widest, text) in fields {
            let width = FONT.width(widest) + 6;
            field(
                canvas,
                Rect::new(left, upper.top, left + width, upper.bottom),
                &text,
            );
            left += width + 4;
        }
    }
    field(
        canvas,
        Rect::new(left, upper.top, upper.right, upper.bottom),
        &told.name,
    );
    let far = told.at.zip(told.distance.as_ref());
    let far = far.filter(|(at, (from, _))| at != from);
    let text = far.map_or_else(String::new, |(at, (from, name))| {
        let length = light_years(*from, at, area.width() < ROOMY);
        match name {
            Some(name) => format!("{length} from {name}"),
            None => length,
        }
    });
    field(canvas, upper.shift(0, LINE), &text);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distances_have_two_digits_after_the_point() {
        let from = Place::new(1402, 1491);
        assert_eq!(
            light_years(from, Place::new(1550, 1626), false),
            "200.32 light years"
        );
        assert_eq!(light_years(from, Place::new(1405, 1491), true), "3.00 ly");
    }
}
