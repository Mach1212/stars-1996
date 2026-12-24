//! The small pictures the original draws through an outline: first the outline in black, then the
//! picture's own colors over it.

use stars_formats::resources::{self, Name};

use crate::art::Art;
use crate::gfx::{Canvas, Image, Point, Rect, Size};

/// The sheet with the pictures of the bar above a message, and the one with outlines.
const PICTURES: u16 = 134;
pub const OUTLINES: u16 = 199;

/// A picture cut from a sheet: where it is there, where its outline is in the other, and its size.
#[derive(Debug, Clone, Copy)]
pub struct Cut {
    pub picture: (u32, u32),
    pub outline: (u32, u32),
    pub size: (u32, u32),
}

const fn cut(picture: u32, outline: u32, width: u32, height: u32) -> Cut {
    Cut {
        picture: (0, picture),
        outline: (0, outline),
        size: (width, height),
    }
}

/// The box that says a kind of message is shown, and the one that says it is not.
const SHOWN: Cut = cut(0, 28, 15, 14);
const FILTERED: Cut = cut(14, 42, 14, 12);
/// The glass that shows the filtered messages too, and the one that hides them again.
const ALL: Cut = cut(26, 54, 15, 15);
const UNFILTERED: Cut = cut(41, 69, 15, 15);
/// The letter of a game with other people in it, which has no outline.
const LETTER: Rect = Rect::at(0, 56, 15, 9);

/// The pictures of the bar above a message.
pub struct Marks {
    shown: Image,
    filtered: Image,
    all: Image,
    unfiltered: Image,
}

impl Marks {
    #[must_use]
    pub fn new(art: &Art) -> Option<Self> {
        let pictures = art.pack().bitmap(&Name::Id(PICTURES)).ok()?;
        let outlines = art.pack().bitmap(&Name::Id(OUTLINES)).ok()?;
        let through = |cut| through(&pictures, &outlines, cut);
        Some(Self {
            shown: through(SHOWN)?,
            filtered: through(FILTERED)?,
            all: through(ALL)?,
            unfiltered: through(UNFILTERED)?,
        })
    }

    /// The box at the left: whether the kind of message is filtered.
    pub fn draw_filter(&self, canvas: &mut Canvas, at: Point, filtered: bool) {
        if filtered {
            draw(canvas, &self.filtered, Point::new(at.x - 1, at.y));
        } else {
            draw(canvas, &self.shown, Point::new(at.x, at.y - 3));
        }
    }

    /// The glass at the right: whether filtered messages are shown too.
    pub fn draw_glass(&self, canvas: &mut Canvas, at: Point, all: bool) {
        draw(canvas, if all { &self.all } else { &self.unfiltered }, at);
    }
}

pub fn draw_letter(canvas: &mut Canvas, art: &Art, at: Point) {
    let to = Rect::at(at.x, at.y, LETTER.width(), LETTER.height());
    canvas.fill(to.grow(1, 1), crate::gfx::Color::BLACK);
    canvas.image(&art.image(&Name::Id(PICTURES)), LETTER, to);
}

pub fn draw(canvas: &mut Canvas, image: &Image, at: Point) {
    let to = Rect::at(at.x, at.y, image.size.width, image.size.height);
    canvas.image(image, image.area(), to);
}

/// A picture as it comes out on the screen: its own pixels where the outline is black, and beside
/// that only its white ones, which stay white over anything.
#[must_use]
pub fn through(
    pictures: &resources::Image,
    outlines: &resources::Image,
    cut: Cut,
) -> Option<Image> {
    let (width, height) = cut.size;
    let mut pixels = Vec::new();
    for y in 0..height {
        for x in 0..width {
            let (r, g, b, _) = pictures.pixel(cut.picture.0 + x, cut.picture.1 + y)?;
            let outline = outlines.pixel(cut.outline.0 + x, cut.outline.1 + y)?;
            let inside = (outline.0, outline.1, outline.2) == (0, 0, 0);
            let white = (r, g, b) == (255, 255, 255);
            pixels.push([r, g, b, if inside || white { 255 } else { 0 }]);
        }
    }
    let size = Size::new(i32::try_from(width).ok()?, i32::try_from(height).ok()?);
    Image::new(size, pixels)
}
