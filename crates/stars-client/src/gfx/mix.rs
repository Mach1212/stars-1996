//! Drawing that goes by what is already there.

use super::Color;

/// How a color goes together with the one it is drawn on.
///
/// The original's screen has 256 colors, of which the map uses the sixteen of VGA. There Windows puts
/// the numbers of two colors together bit by bit, and those sixteen have a bit each for red, green,
/// blue and brightness: a green line that is XORed onto a blue one comes out dark cyan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Mix {
    /// The color replaces the other.
    #[default]
    Over,
    /// What either of them has, as `SRCPAINT` does.
    Or,
    /// What only one of them has, as a pen with `R2_XORPEN` does.
    Xor,
}

/// The sixteen colors by their numbers.
const SIXTEEN: [Color; 16] = [
    Color::BLACK,
    Color::DARK_RED,
    Color::DARK_GREEN,
    Color::DARK_YELLOW,
    Color::DARK_BLUE,
    Color::PURPLE,
    Color(0, 127, 127),
    Color::LIGHT_GRAY,
    Color::GRAY,
    Color::RED,
    Color::GREEN,
    Color::YELLOW,
    Color::BLUE,
    Color(255, 0, 255),
    Color(0, 255, 255),
    Color::WHITE,
];

/// The number of the nearest of the sixteen colors.
fn number(Color(r, g, b): Color) -> usize {
    let has = |part: u8| usize::from(part > 63);
    let parts = has(r) | has(g) << 1 | has(b) << 2;
    let most = r.max(g).max(b);
    if most > 223 {
        parts | 8
    } else if parts == 7 && most < 160 {
        8
    } else {
        parts
    }
}

impl Mix {
    /// What `color` becomes where `under` is.
    #[must_use]
    pub fn of(self, color: Color, under: Color) -> Color {
        match self {
            Self::Over => color,
            Self::Or => SIXTEEN[number(color) | number(under)],
            Self::Xor => SIXTEEN[number(color) ^ number(under)],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_go_together_bit_by_bit() {
        assert_eq!(Mix::Xor.of(Color::GREEN, Color::BLUE), Color(0, 127, 127));
        assert_eq!(Mix::Xor.of(Color::GREEN, Color::DARK_RED), Color::YELLOW);
        assert_eq!(Mix::Xor.of(Color::GREEN, Color::BLACK), Color::GREEN);
        assert_eq!(Mix::Or.of(Color::RED, Color::BLUE), Color(255, 0, 255));
        assert_eq!(Mix::Over.of(Color::RED, Color::BLUE), Color::RED);
    }

    #[test]
    fn every_one_of_the_sixteen_has_its_number() {
        for (at, color) in SIXTEEN.iter().enumerate() {
            assert_eq!(number(*color), at);
        }
    }
}
