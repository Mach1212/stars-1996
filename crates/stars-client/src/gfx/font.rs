//! The original's fonts: its letters' widths, with letters drawn from free fonts of the same proportions.

use std::collections::HashMap;

use ab_glyph_rasterizer::{point, Rasterizer};
use ttf_parser::{Face, OutlineBuilder};

use super::{widths, Path, Size};

/// The fonts the original writes with, as Windows 3.11 gives them to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Font {
    /// The font of titles and menus.
    System,
    /// The font of dialogs, bold.
    Dialog,
    /// What a very small Arial comes out as.
    Tiny,
    Small,
    Arial8,
    Arial8Bold,
    Arial8Italic,
    Arial8BoldItalic,
    Arial10,
    Arial10Bold,
    Arial10Italic,
    Arial10BoldItalic,
}

struct Shape {
    /// The width of every letter of code page 1252 from the space up.
    widths: &'static [u8; 224],
    ascent: i32,
    height: i32,
    /// How high its capitals are.
    capitals: f32,
    file: usize,
}

const FILES: [&[u8]; 5] = [
    include_bytes!("../../fonts/Arimo-Regular.ttf"),
    include_bytes!("../../fonts/Arimo-Bold.ttf"),
    include_bytes!("../../fonts/Arimo-Italic.ttf"),
    include_bytes!("../../fonts/Arimo-BoldItalic.ttf"),
    include_bytes!("../../fonts/Tinos-Regular.ttf"),
];

impl Font {
    const fn shape(self) -> Shape {
        let (widths, ascent, height, capitals, file) = match self {
            Self::System => (&widths::SYSTEM, 13, 16, 10.0, 1),
            Self::Dialog => (&widths::DIALOG, 11, 13, 9.0, 1),
            Self::Tiny => (&widths::SERIF_6, 8, 10, 6.0, 4),
            Self::Small => (&widths::SERIF_7, 9, 11, 7.0, 4),
            Self::Arial8 => (&widths::ARIAL_8, 11, 14, 8.0, 0),
            Self::Arial8Bold => (&widths::ARIAL_BOLD_8, 11, 14, 8.0, 1),
            Self::Arial8Italic => (&widths::ARIAL_ITALIC_8, 11, 14, 8.0, 2),
            Self::Arial8BoldItalic => (&widths::ARIAL_BOLD_ITALIC_8, 11, 14, 8.0, 3),
            Self::Arial10 => (&widths::ARIAL_10, 13, 16, 9.0, 0),
            Self::Arial10Bold => (&widths::ARIAL_BOLD_10, 13, 16, 9.0, 1),
            Self::Arial10Italic => (&widths::ARIAL_ITALIC_10, 13, 16, 9.0, 2),
            Self::Arial10BoldItalic => (&widths::ARIAL_BOLD_ITALIC_10, 13, 16, 9.0, 3),
        };
        Shape {
            widths,
            ascent,
            height,
            capitals,
            file,
        }
    }

    #[must_use]
    pub const fn height(self) -> i32 {
        self.shape().height
    }

    const fn is_arial(self) -> bool {
        !matches!(self, Self::System | Self::Dialog | Self::Tiny | Self::Small)
    }

    /// How far below the top of a line its letters stand.
    #[must_use]
    pub const fn baseline(self) -> i32 {
        self.shape().ascent
    }

    #[must_use]
    pub fn letter_width(self, letter: char) -> i32 {
        let at = usize::from(code(letter).max(b' ') - b' ');
        i32::from(self.shape().widths[at])
    }

    #[must_use]
    pub fn width(self, text: &str) -> i32 {
        text.chars().map(|letter| self.letter_width(letter)).sum()
    }

    /// How wide and high a text is in letters of this font's face made any size: `em` pixels to
    /// the square the letters are drawn in.
    #[must_use]
    pub fn extent_at(self, text: &str, em: i32) -> Size {
        let Ok(face) = Face::parse(FILES[self.shape().file], 0) else {
            return Size::default();
        };
        let sized = Sized::new(&face, em);
        let width = text.chars().map(|letter| sized.advance(letter)).sum();
        Size::new(width, sized.ascent + sized.descent)
    }
}

/// A face at a size of its own, as Windows makes one of a font it can scale.
struct Sized<'a> {
    face: &'a Face<'a>,
    /// Pixels to a unit of the face.
    scale: f32,
    ascent: i32,
    descent: i32,
}

impl<'a> Sized<'a> {
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    fn new(face: &'a Face<'a>, em: i32) -> Self {
        let scale = em as f32 / f32::from(face.units_per_em());
        let pixels = |units: i16| (f32::from(units) * scale).abs() as i32;
        Self {
            face,
            scale,
            ascent: pixels(face.ascender()),
            descent: pixels(face.descender()),
        }
    }

    #[allow(clippy::cast_possible_truncation)]
    fn advance(&self, letter: char) -> i32 {
        let glyph = self.face.glyph_index(letter);
        let units = glyph.and_then(|glyph| self.face.glyph_hor_advance(glyph));
        (f32::from(units.unwrap_or(0)) * self.scale).round() as i32
    }
}

/// A character's number in Windows code page 1252, or that of a question mark.
fn code(letter: char) -> u8 {
    const FROM_128: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž',
        '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}',
        'ž', 'Ÿ',
    ];
    let place = FROM_128.iter().position(|c| *c == letter);
    if let Some(place) = place.and_then(|p| u8::try_from(p).ok()) {
        return 128 + place;
    }
    u8::try_from(u32::from(letter)).unwrap_or(b'?')
}

/// How much of each real pixel a letter covers, out of 255.
pub(super) struct Glyph {
    pub left: i32,
    pub top: i32,
    pub width: usize,
    pub shares: Vec<u8>,
}

/// Into how many places a real pixel is divided to put a letter where it belongs.
const PLACES: f32 = 4.0;

#[derive(PartialEq, Eq, Hash)]
struct Key {
    font: Font,
    letter: char,
    scale: u32,
    place: u8,
}

#[derive(Default)]
pub(super) struct Fonts {
    glyphs: HashMap<Key, Glyph>,
}

impl Fonts {
    /// A letter's outline in the original's pixels, from the top left corner of its place.
    #[allow(clippy::cast_precision_loss)]
    pub fn outline(&self, font: Font, letter: char) -> Path {
        let shape = font.shape();
        let mut outline = Outline::default();
        let Ok(face) = Face::parse(FILES[shape.file], 0) else {
            return Path::default();
        };
        let Some(glyph) = face.glyph_index(letter) else {
            return Path::default();
        };
        face.outline_glyph(glyph, &mut outline);
        let units = f32::from(face.units_per_em());
        let capitals = f32::from(face.capital_height().unwrap_or(1409));
        let size = shape.capitals / capitals;
        // The free font's letter is stretched to the width the original's has.
        let advance = f32::from(face.glyph_hor_advance(glyph).unwrap_or(0)).max(1.0);
        let stretch = (font.letter_width(letter) as f32 / (advance * size)).clamp(0.8, 1.15);
        let margin = (font.letter_width(letter) as f32 - advance * size * stretch) / 2.0;
        // Windows fits Arial's letters to its pixels, which leaves them half a pixel further left.
        let margin = margin - if font.is_arial() { 0.5 } else { 0.0 };
        debug_assert!(units > 0.0);
        let ascent = shape.ascent as f32;
        Path::new(outline.outlines).map(|(x, y)| (x * size * stretch + margin, ascent - y * size))
    }

    /// A letter's outline at a size of its own, from the top left corner of its place, and how far
    /// the next letter is. See [`Font::extent_at`].
    #[allow(clippy::cast_precision_loss)]
    pub fn outline_at(&self, font: Font, letter: char, em: i32) -> (Path, i32) {
        let mut outline = Outline::default();
        let Ok(face) = Face::parse(FILES[font.shape().file], 0) else {
            return (Path::default(), 0);
        };
        let sized = Sized::new(&face, em);
        if let Some(glyph) = face.glyph_index(letter) {
            face.outline_glyph(glyph, &mut outline);
        }
        let (scale, ascent) = (sized.scale, sized.ascent as f32);
        let path = Path::new(outline.outlines).map(|(x, y)| (x * scale, ascent - y * scale));
        (path, sized.advance(letter))
    }

    /// A letter as it covers real pixels, `fraction` of one to the right of where it starts.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        clippy::cast_sign_loss
    )]
    pub fn glyph(&mut self, font: Font, letter: char, scale: f32, fraction: f32) -> &Glyph {
        let place = (fraction * PLACES) as u8;
        let key = Key {
            font,
            letter,
            scale: scale.to_bits(),
            place,
        };
        if !self.glyphs.contains_key(&key) {
            let ascent = font.baseline() as f32;
            let shift = f32::from(place) / PLACES;
            let path = self
                .outline(font, letter)
                .map(|(x, y)| (x * scale + shift, (y - ascent) * scale));
            let glyph = rasterize(&path);
            self.glyphs.insert(
                Key {
                    font,
                    letter,
                    scale: scale.to_bits(),
                    place,
                },
                glyph,
            );
        }
        &self.glyphs[&key]
    }
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)]
fn rasterize(path: &Path) -> Glyph {
    let (least, most) = path.bounds().unwrap_or_default();
    let (left, top) = (least.0.floor(), least.1.floor());
    let width = (most.0.ceil() - left) as usize;
    let height = (most.1.ceil() - top) as usize;
    let mut rasterizer = Rasterizer::new(width, height);
    path.lines(|from, to| {
        rasterizer.draw_line(
            point(from.0 - left, from.1 - top),
            point(to.0 - left, to.1 - top),
        );
    });
    let mut shares = vec![0; width * height];
    rasterizer.for_each_pixel(|at, share| {
        shares[at] = (share.clamp(0.0, 1.0) * 255.0).round() as u8;
    });
    Glyph {
        left: left as i32,
        top: top as i32,
        width,
        shares,
    }
}

/// Takes a letter's outline from the font, curves as short lines.
#[derive(Default)]
struct Outline {
    outlines: Vec<Vec<(f32, f32)>>,
}

impl Outline {
    fn last(&self) -> (f32, f32) {
        let last = self.outlines.last().and_then(|o| o.last());
        last.copied().unwrap_or_default()
    }

    fn push(&mut self, spot: (f32, f32)) {
        if let Some(outline) = self.outlines.last_mut() {
            outline.push(spot);
        }
    }
}

impl OutlineBuilder for Outline {
    fn move_to(&mut self, x: f32, y: f32) {
        self.outlines.push(vec![(x, y)]);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.push((x, y));
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        const STEPS: u8 = 6;
        let start = self.last();
        for step in 1..=STEPS {
            let t = f32::from(step) / f32::from(STEPS);
            let mix = |a: f32, b: f32, c: f32| {
                (1.0 - t) * (1.0 - t) * a + 2.0 * (1.0 - t) * t * b + t * t * c
            };
            self.push((mix(start.0, x1, x), mix(start.1, y1, y)));
        }
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        const STEPS: u8 = 8;
        let start = self.last();
        for step in 1..=STEPS {
            let t = f32::from(step) / f32::from(STEPS);
            let s = 1.0 - t;
            let mix = |a: f32, b: f32, c: f32, d: f32| {
                s * s * s * a + 3.0 * s * s * t * b + 3.0 * s * t * t * c + t * t * t * d
            };
            self.push((mix(start.0, x1, x2, x), mix(start.1, y1, y2, y)));
        }
    }

    fn close(&mut self) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Measured on the original's screen, where a letter may end before its place does.
    #[test]
    fn texts_are_as_wide_as_the_originals() {
        assert_eq!(Font::System.width("Commands"), 73);
        assert_eq!(Font::Arial8Bold.width("Minerals On Hand"), 96);
        assert_eq!(
            Font::Arial8.width("Welcome to Stars! This tutorial will guide you"),
            214
        );
        assert_eq!(
            Font::Dialog.width("Please enter the serial number of your retail"),
            247
        );
        assert_eq!(Font::Tiny.width("Kalamazoo"), 40);
    }

    #[test]
    fn letters_have_their_place_in_the_code_page() {
        assert_eq!(code('A'), 65);
        assert_eq!(code('–'), 150);
        assert_eq!(code('é'), 233);
        assert_eq!(code('漢'), b'?');
    }
}
