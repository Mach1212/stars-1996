//! The original's fonts: its letters' widths, with letters drawn from free fonts of the same proportions.

use std::collections::HashMap;
use std::sync::OnceLock;

use ab_glyph_rasterizer::{point, Rasterizer};
use ttf_parser::{Face, OutlineBuilder};

use super::{widths, Path};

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
    /// Arial at a size the original's own tables do not have, as TrueType makes it at a height of its
    /// em in pixels.
    Arial {
        ppem: u8,
        bold: bool,
        italic: bool,
    },
}

struct Shape {
    /// The width of every letter of code page 1252 from the space up, or nothing when the face says.
    widths: Option<&'static [u8; 224]>,
    ascent: i32,
    height: i32,
    /// How high its capitals are, or nothing when the face's own size holds.
    capitals: Option<f32>,
    file: usize,
}

/// Arial's ascent, descent and the space between lines, in units of its em of 2048.
const ARIAL_ASCENT: i32 = 1854;
const ARIAL_DESCENT: i32 = 434;
const ARIAL_LEADING: i32 = 67;
const EM: i32 = 2048;

/// A length in units of the em, in whole pixels at a size.
const fn scaled(units: i32, ppem: u8) -> i32 {
    (units * ppem as i32 + EM / 2) / EM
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
            Self::Arial { ppem, bold, italic } => {
                // Arial's own table of heights gives it a pixel more at this size.
                let ascent = scaled(ARIAL_ASCENT, ppem) + (ppem == 19) as i32;
                let descent = scaled(ARIAL_DESCENT, ppem);
                return Shape {
                    widths: None,
                    ascent,
                    height: ascent + descent + self.leading(),
                    capitals: None,
                    file: (bold as usize) | (italic as usize) << 1,
                };
            }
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
            widths: Some(widths),
            ascent,
            height,
            capitals: Some(capitals),
            file,
        }
    }

    #[must_use]
    pub const fn height(self) -> i32 {
        self.shape().height
    }

    /// How much of the height only keeps the next line away.
    #[must_use]
    pub const fn leading(self) -> i32 {
        match self {
            // This size comes to just under half a pixel and has a whole one.
            Self::Arial { ppem: 15, .. } => 1,
            Self::Arial { ppem, .. } => scaled(ARIAL_LEADING, ppem),
            _ => 0,
        }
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
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    pub fn letter_width(self, letter: char) -> i32 {
        let shape = self.shape();
        if let (Some(widths), _) = (shape.widths, self) {
            let at = usize::from(code(letter).max(b' ') - b' ');
            return i32::from(widths[at]);
        }
        let Self::Arial { ppem, .. } = self else {
            return 0;
        };
        let face = face(shape.file);
        let glyph = face.glyph_index(letter).or_else(|| face.glyph_index('?'));
        let advance = glyph.and_then(|glyph| face.glyph_hor_advance(glyph));
        scaled(i32::from(advance.unwrap_or(0)), ppem)
    }

    #[must_use]
    pub fn width(self, text: &str) -> i32 {
        text.chars().map(|letter| self.letter_width(letter)).sum()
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

/// The free fonts, parsed once.
fn face(file: usize) -> &'static Face<'static> {
    static FACES: [OnceLock<Face<'static>>; 5] = [const { OnceLock::new() }; 5];
    FACES[file].get_or_init(|| Face::parse(FILES[file], 0).expect("a font of the program"))
}

impl Fonts {
    /// A letter's outline in the original's pixels, from the top left corner of its place.
    #[allow(clippy::cast_precision_loss)]
    pub fn outline(&self, font: Font, letter: char) -> Path {
        let shape = font.shape();
        let mut outline = Outline::default();
        let face = face(shape.file);
        let Some(glyph) = face.glyph_index(letter) else {
            return Path::default();
        };
        face.outline_glyph(glyph, &mut outline);
        let units = f32::from(face.units_per_em());
        let capitals = f32::from(face.capital_height().unwrap_or(1409));
        let size = match (shape.capitals, font) {
            (Some(wanted), _) => wanted / capitals,
            (None, Font::Arial { ppem, .. }) => f32::from(ppem) / units,
            (None, _) => 0.0,
        };
        // The free font's letter is stretched to the width the original's has.
        let advance = f32::from(face.glyph_hor_advance(glyph).unwrap_or(0)).max(1.0);
        let stretch = match shape.widths {
            Some(_) => (font.letter_width(letter) as f32 / (advance * size)).clamp(0.8, 1.15),
            None => 1.0,
        };
        let margin = (font.letter_width(letter) as f32 - advance * size * stretch) / 2.0;
        // Windows fits the letters of the small Arials to its pixels, which leaves them half a pixel
        // further left. The font of dialogs it makes bold by drawing it again a pixel further right.
        let moved = match font {
            Font::Dialog => 0.35,
            font if font.is_arial() && shape.widths.is_some() => -0.5,
            _ => 0.0,
        };
        let margin = margin + moved;
        debug_assert!(units > 0.0);
        let ascent = shape.ascent as f32;
        Path::new(outline.outlines).map(|(x, y)| (x * size * stretch + margin, ascent - y * size))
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
