//! The word across a message of a filtered kind, from corner to corner.

use crate::gfx::{Canvas, Font, Point, Rect};
use crate::win::look::HILITE;

const WORD: &str = "FILTERED";
/// How much of the box stays free around the word.
const MARGIN: i32 = 8;
/// How far Arial's letters stand above their line and hang below it, in the units of which its
/// square has 2048. Windows cuts both down to whole pixels.
const ASCENT: i32 = 1854;
const DESCENT: i32 = 434;
const EM: i32 = 2048;

/// `a * b / c`, rounded as Windows rounds it.
fn scaled(a: i32, b: i32, c: i32) -> i32 {
    let (product, half) = (i64::from(a) * i64::from(b), i64::from(c) / 2);
    let rounded = if product < 0 {
        (product - half) / i64::from(c)
    } else {
        (product + half) / i64::from(c)
    };
    i32::try_from(rounded).unwrap_or(0)
}

/// Bold Arial with `em` pixels to the square its letters are drawn in.
fn font(em: i32) -> Font {
    Font::Arial {
        ppem: u8::try_from(em).unwrap_or(u8::MAX),
        bold: true,
        italic: false,
    }
}

/// How high the original takes the letters of a size to be: a ninth more than their square.
fn line(em: i32) -> i32 {
    scaled(111, em, 100)
}

/// The size of letters and the tilt, in tenths of a degree, with which the word fills a box, and
/// where it starts. The original tries sizes from the largest down, each time by what was too much.
#[allow(clippy::cast_possible_truncation)]
fn fit(area: Rect) -> Option<(i32, i32, Point)> {
    let (width, height) = (area.width(), area.height());
    if width < 10 || height < 10 {
        return None;
    }
    let mut em = width.max(height);
    while em >= 5 {
        if height < line(em) {
            em -= ((line(em) - height) / 2).max(2);
            continue;
        }
        let angle = f64::from(height - line(em)).atan2(f64::from(width));
        let tilt = (angle.to_degrees() * 10.0 + 0.5) as i32;
        let (sin, cos) = angle.sin_cos();
        let high = ASCENT * em / EM + DESCENT * em / EM;
        let (long, high) = (f64::from(font(em).width(WORD)), f64::from(high));
        let across = (cos * long + sin * high) as i32;
        let down = (sin * long + cos * high) as i32;
        if across + MARGIN <= width && down + MARGIN <= height {
            let left = (width - across) / 2 + area.left;
            let top = area.bottom - (height - down) / 2 - (cos * high) as i32;
            return Some((em, tilt, Point::new(left, top)));
        }
        let smaller = |room: i32, taken: i32| {
            if taken + MARGIN > room {
                scaled(scaled(em, room, taken + MARGIN), 100, 111)
            } else {
                1000
            }
        };
        let next = smaller(width, across).min(smaller(height, down));
        em -= (em - next).max(2) + 1;
    }
    None
}

#[allow(clippy::cast_precision_loss)]
pub fn draw(canvas: &mut Canvas, area: Rect) {
    if let Some((em, tilt, at)) = fit(area) {
        canvas.text_turned(at, WORD, font(em), tilt as f32 / 10.0, HILITE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Measured on the original's screen, in a pane as large as it opens.
    #[test]
    fn the_word_fits_its_box() {
        let fitted = fit(Rect::new(8, 35, 340, 102));
        assert_eq!(fitted, Some((40, 40, Point::new(75, 54))));
        assert_eq!(fit(Rect::at(0, 0, 9, 50)), None);
    }
}
