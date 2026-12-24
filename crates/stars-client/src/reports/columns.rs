//! What the four reports have in common: their columns, how wide each is, and what a cell holds.

use crate::gfx::{Canvas, Color, Font, Rect};
use crate::win::look::TEXT;

/// Which report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Planets,
    Fleets,
    /// The fleets of everybody else.
    Others,
    Battles,
}

/// The first header of each report; the others follow it in the string table.
const PLANET_HEADERS: u16 = 0x448;
const FLEET_HEADERS: u16 = 0x461;
const OTHER_HEADERS: u16 = 0x46d;
const BATTLE_HEADERS: u16 = 0x479;
/// The widest value of a column, where the header is not the widest thing in it.
const WIDEST_VALUE: u16 = 0x457;
const WIDEST_RESOURCES: u16 = 0x459;
/// The title of each report, with the count of what it shows.
const PLANETS_TITLE: u16 = 0x488;
const FLEETS_TITLE: u16 = 0x489;
const OTHERS_TITLE: u16 = 0x48a;
const BATTLES_TITLE: u16 = 0x48b;

/// The ink of the three minerals, colonists and fuel, in that order.
pub const MINERAL_INK: [Color; 5] = [
    Color::BLUE,
    Color::DARK_GREEN,
    Color::YELLOW,
    Color::WHITE,
    Color::RED,
];
/// The ink of what is selected, over what the player can staff, or the next best thing.
pub const SELECTED: Color = Color::DARK_RED;
pub const OVER: Color = Color::RED;
pub const AT_MOST: Color = Color::DARK_GREEN;
pub const POOR: Color = Color::DARK_YELLOW;
pub const WAITING: Color = Color::DARK_RED;

impl Kind {
    pub const ALL: [Self; 4] = [Self::Planets, Self::Fleets, Self::Others, Self::Battles];

    /// The number of the original's menu line.
    #[must_use]
    pub const fn command(self) -> u16 {
        match self {
            Self::Planets => 2301,
            Self::Fleets => 2303,
            Self::Others => 2304,
            Self::Battles => 2305,
        }
    }

    /// The report a menu line opens.
    #[must_use]
    pub fn of_command(command: u16) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.command() == command)
    }

    /// The report F3 goes on to from this one.
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Planets => Self::Fleets,
            Self::Fleets => Self::Others,
            Self::Others | Self::Battles => Self::Battles,
        }
    }

    #[must_use]
    pub const fn columns(self) -> usize {
        match self {
            Self::Planets | Self::Battles => 15,
            Self::Fleets | Self::Others => 12,
        }
    }

    /// The name of a column, by its number in the string table.
    #[must_use]
    pub fn header(self, column: usize) -> u16 {
        let first = match self {
            Self::Planets => PLANET_HEADERS,
            Self::Fleets => FLEET_HEADERS,
            Self::Others => OTHER_HEADERS,
            Self::Battles => BATTLE_HEADERS,
        };
        first + u16::try_from(column).unwrap_or(0)
    }

    /// The string that titles the window, with the count of what it shows.
    #[must_use]
    pub const fn title(self) -> u16 {
        match self {
            Self::Planets => PLANETS_TITLE,
            Self::Fleets => FLEETS_TITLE,
            Self::Others => OTHERS_TITLE,
            Self::Battles => BATTLES_TITLE,
        }
    }

    /// The part of a setting's name that is this report's.
    #[must_use]
    pub const fn setting(self) -> &'static str {
        match self {
            Self::Planets => "Plan",
            Self::Fleets => "Fleet",
            Self::Others => "EFleet",
            Self::Battles => "Btl",
        }
    }

    /// How many minerals a column that sorts by one of them offers: the three, and colonists in a
    /// fleet's hold.
    #[must_use]
    pub const fn minerals(self, column: usize) -> Option<usize> {
        match (self, column) {
            (Self::Planets, 9..=11) => Some(3),
            (Self::Fleets, 7) => Some(4),
            _ => None,
        }
    }

    /// How wide a column is, from its header: an even number of pixels.
    #[must_use]
    pub fn width(self, column: usize, text: &dyn Fn(u16) -> String) -> i32 {
        let font = Font::Arial8Bold;
        let digit = font.width("8");
        let title = font.width(&text(self.header(column)));
        let widest = |id: u16| font.width(&text(id));
        let dx = match (self, column) {
            (Self::Planets, 0) => title * 2,
            (Self::Planets, 1 | 13 | 14) => title.max(15 * digit),
            (Self::Planets, 3) => title.max(digit * 4 + 2),
            (Self::Planets, 4) => title.max(widest(WIDEST_VALUE)),
            (Self::Planets, 5) => 3 * title + 20,
            (Self::Planets, 6 | 7) => title.max(5 * digit),
            (Self::Planets, 9) => title.max(14 * digit),
            (Self::Planets, 10 | 11) => title.max(11 * digit),
            (Self::Planets, 12) => title.max(widest(WIDEST_RESOURCES)),
            (Self::Fleets | Self::Others | Self::Battles, 2) | (Self::Battles, 0) => {
                title * 2 + title / 2
            }
            (Self::Fleets, 0 | 1 | 3 | 8 | 10 | 11) | (Self::Others, 1 | 5) => title * 2,
            (Self::Fleets, 4) => title * 2 - digit,
            (Self::Fleets, 5) => title * 4 + title / 2,
            (Self::Fleets, 6) => title.max(5 * digit),
            (Self::Fleets, 7) => title.max(19 * digit),
            (Self::Others, 0) => title * 3,
            _ => title,
        };
        (dx + 5 + 1) / 2 * 2
    }
}

/// Where a text of a cell stands: so far from the cell's left edge, from its right, or in its middle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum At {
    Left(i32),
    Right(i32),
    Middle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Right,
    Center,
}

/// A piece of text in a cell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Text {
    pub at: At,
    pub align: Align,
    pub text: String,
    pub color: Color,
    pub italic: bool,
    /// How far short of the cell's right edge the text is cut.
    pub cut: i32,
}

/// What a cell shows: texts, and the small squares beside a planet's name that tell of its starbase.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Cell {
    pub texts: Vec<Text>,
    pub bars: Vec<Color>,
}

impl Cell {
    #[must_use]
    pub fn text(at: At, align: Align, text: impl Into<String>, color: Color) -> Self {
        Self::default().and(at, align, text, color)
    }

    /// From the left edge.
    #[must_use]
    pub fn left(text: impl Into<String>, color: Color) -> Self {
        Self::text(At::Left(0), Align::Left, text, color)
    }

    /// Ending at the right edge.
    #[must_use]
    pub fn right(text: impl Into<String>, color: Color) -> Self {
        Self::text(At::Right(0), Align::Right, text, color)
    }

    /// Ending `inset` short of the right edge.
    #[must_use]
    pub fn right_by(inset: i32, text: impl Into<String>, color: Color) -> Self {
        Self::text(At::Right(inset), Align::Right, text, color)
    }

    #[must_use]
    pub fn centered(text: impl Into<String>) -> Self {
        Self::text(At::Middle, Align::Center, text, TEXT)
    }

    #[must_use]
    pub fn and(mut self, at: At, align: Align, text: impl Into<String>, color: Color) -> Self {
        self.texts.push(Text {
            at,
            align,
            text: text.into(),
            color,
            italic: false,
            cut: 0,
        });
        self
    }

    /// A count the way the reports write one: `k` from ten thousand, `M` from a million, and
    /// `-- ` for one that is not known.
    #[must_use]
    pub fn count(at: At, value: i64, color: Color) -> Self {
        Self::text(at, Align::Right, count_text(value), color)
    }

    /// Figures ending `step` apart, the first at `first` from the left.
    #[must_use]
    pub fn counts(first: i32, step: i32, values: &[(i64, Color)]) -> Self {
        let mut cell = Self::default();
        for (i, (value, color)) in values.iter().enumerate() {
            let x = first + step * i32::try_from(i).unwrap_or(0);
            cell = cell.and(At::Left(x), Align::Right, count_text(*value), *color);
        }
        cell
    }

    pub fn draw(&self, canvas: &mut Canvas, area: Rect) {
        for text in &self.texts {
            let font = if text.italic {
                Font::Arial8BoldItalic
            } else {
                Font::Arial8Bold
            };
            let x = match text.at {
                At::Left(dx) => area.left + dx,
                At::Right(dx) => area.right - dx,
                At::Middle => area.left + area.width() / 2,
            };
            let x = match text.align {
                Align::Left => x,
                Align::Right => x - font.width(&text.text),
                Align::Center => x - font.width(&text.text) / 2,
            };
            let within = Rect::new(area.left, area.top, area.right - text.cut, area.bottom);
            canvas.clipped(within, |canvas| {
                canvas.text(x, area.top, &text.text, font, text.color);
            });
        }
        let side = area.height() / 3 - 1;
        for (i, color) in self.bars.iter().enumerate() {
            let top = area.top + (side + 1) * i32::try_from(i).unwrap_or(0);
            canvas.fill(Rect::at(area.right - side, top, side, side), *color);
        }
    }
}

/// `-- `, which the reports write where there is nothing.
pub const NOTHING: &str = "-- ";

/// A count as the reports shorten it: `k` from ten thousand, `M` from a million, at most three
/// figures, and [`NOTHING`] below zero.
#[must_use]
pub fn count_text(value: i64) -> String {
    if value < 0 {
        return NOTHING.to_string();
    }
    if value >= 1_000_000 {
        return format!("{}M", ((value + 500_000) / 1_000_000).min(999));
    }
    if value >= 10_000 {
        return format!("{}k", ((value + 500) / 1000).min(999));
    }
    value.to_string()
}

/// A number with commas every three figures.
#[must_use]
pub fn with_commas(value: i64) -> String {
    let digits = value.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    if value < 0 {
        out.insert(0, '-');
    }
    out
}

/// What a row sorts by in one column.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Key {
    Number(i64),
    /// Compared byte by byte, as `strcmp` does.
    Text(String),
    /// What there is none of sorts after everything.
    None,
}

impl Key {
    #[must_use]
    pub fn compare(&self, other: &Self) -> std::cmp::Ordering {
        use std::cmp::Ordering::{Equal, Greater, Less};
        match (self, other) {
            (Self::None, Self::None) => Equal,
            (Self::None, _) => Greater,
            (_, Self::None) => Less,
            (Self::Number(a), Self::Number(b)) => a.cmp(b),
            (Self::Text(a), Self::Text(b)) => a.as_bytes().cmp(b.as_bytes()),
            (Self::Number(_), Self::Text(_)) => Less,
            (Self::Text(_), Self::Number(_)) => Greater,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_are_shortened_like_the_originals() {
        assert_eq!(count_text(9999), "9999");
        assert_eq!(count_text(10_000), "10k");
        assert_eq!(count_text(10_499), "10k");
        assert_eq!(count_text(10_500), "11k");
        assert_eq!(count_text(999_999), "999k");
        assert_eq!(count_text(1_500_000), "2M");
        assert_eq!(count_text(-1), NOTHING);
        assert_eq!(with_commas(146_200), "146,200");
        assert_eq!(with_commas(-1234), "-1,234");
    }

    #[test]
    fn widths_come_out_even_and_from_the_header() {
        let text = |id: u16| match id {
            0x448 => "Planet Name".to_string(),
            0x44b => "Cap".to_string(),
            _ => String::new(),
        };
        let name = Kind::Planets.width(0, &text);
        assert_eq!(name % 2, 0);
        assert_eq!(
            name,
            (Font::Arial8Bold.width("Planet Name") * 2 + 6) / 2 * 2
        );
        let cap = Kind::Planets.width(3, &text);
        assert_eq!(cap, (Font::Arial8Bold.width("8") * 4 + 2 + 6) / 2 * 2);
    }
}
