//! What all windows share.

use std::collections::BTreeMap;

use crate::art::Art;
use crate::game::Game;
use crate::gfx::{Point, Size};
use crate::view::View;

/// A game that is open, and what the player looks at in it.
pub struct Session {
    /// What the title of the main window calls the file.
    pub name: String,
    pub game: Game,
    pub view: View,
}

/// Something only the browser can do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Wish {
    /// Gives the player a file to keep.
    Download {
        name: String,
        kind: &'static str,
        bytes: Vec<u8>,
    },
}

/// What the player chose and wants to find again, as `STARS.INI` keeps it: texts by their names.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Settings(pub BTreeMap<String, String>);

impl Settings {
    #[must_use]
    pub fn get<T: std::str::FromStr>(&self, name: &str) -> Option<T> {
        self.0.get(name)?.parse().ok()
    }

    pub fn set(&mut self, name: &str, value: impl ToString) {
        self.0.insert(name.to_string(), value.to_string());
    }

    /// Where a window was left, and how big, as `STARS.INI` writes a window: a letter and the four
    /// corners in four characters each.
    #[must_use]
    pub fn window(&self, name: &str) -> Option<(Point, Size)> {
        let text = self.0.get(name)?;
        if text.len() != 17 {
            return None;
        }
        let field = |at: usize| -> Option<i32> {
            let digits = text.get(1 + at * 4..5 + at * 4)?;
            let value: i32 = digits.replace('-', "").parse().ok()?;
            Some(if digits.contains('-') { -value } else { value })
        };
        let (left, top, right, bottom) = (field(0)?, field(1)?, field(2)?, field(3)?);
        Some((Point::new(left, top), Size::new(right - left, bottom - top)))
    }

    pub fn keep_window(&mut self, name: &str, place: Point, size: Size) {
        let (right, bottom) = (place.x + size.width, place.y + size.height);
        let text = format!("M{:04}{:04}{:04}{:04}", place.x, place.y, right, bottom);
        self.set(name, text);
    }
}

pub struct World {
    pub art: Art,
    pub session: Option<Session>,
    pub settings: Settings,
    pub wishes: Vec<Wish>,
    /// Milliseconds on a clock that never goes back.
    pub now: f64,
}

impl World {
    #[must_use]
    pub fn new(art: Art) -> Self {
        Self {
            art,
            session: None,
            settings: Settings::default(),
            wishes: Vec::new(),
            now: 0.0,
        }
    }

    pub fn start(&mut self, name: String, game: Game) {
        let view = View::new(&game);
        self.session = Some(Session { name, game, view });
    }

    /// A text of the original by its number.
    #[must_use]
    pub fn text(&self, id: u16) -> &str {
        self.art.string(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_is_kept_as_the_settings_file_writes_one() {
        let mut settings = Settings::default();
        settings.set("ReportPlanWin", "M-001-00105990399");
        let (place, size) = settings.window("ReportPlanWin").unwrap();
        assert_eq!((place, size), (Point::new(-1, -1), Size::new(600, 400)));
        settings.keep_window("ReportPlanWin", Point::new(212, 184), size);
        assert_eq!(
            settings.get::<String>("ReportPlanWin").unwrap(),
            "M0212018408120584"
        );
        settings.set("ReportPlanWin", "M0212");
        assert!(settings.window("ReportPlanWin").is_none());
    }
}
