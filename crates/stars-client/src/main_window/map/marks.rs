//! The small pictures of the map, out of the original's sheets, at the size they have on a canvas.

use stars_formats::resources::{self, Name};

use crate::art::Art;
use crate::gfx::{Canvas, Image, Rect, Size, Stamp};

/// The sheet with the marks of planets, rings and arrows, the one with fleets in eight directions at
/// two sizes, and the one with the digits of ship counts.
const MARKS: &str = "ScannerBmp";
const FLEETS: u16 = 88;
const DIGITS: u16 = 249;

/// Whose something is, in the order of the sheet's colors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Whose {
    Mine,
    Others,
    Friends,
}

/// Which pixels of a cell are drawn.
#[derive(Clone, Copy)]
enum Shown {
    All,
    /// Those that are black in a cell of the same size elsewhere on the sheet.
    Masked(i32, i32),
    /// Those that are not black.
    Lit,
    /// Those that are black, in white: a shape to be drawn in any color.
    Dark,
}

pub struct Marks {
    /// The dot at every planet's place, and the mark of one nobody owns.
    pub place: Stamp,
    pub unowned: Stamp,
    pub planet: [Stamp; 3],
    /// The marks of a planet where the commanded object is: one for each owner, and nobody's.
    pub chosen: [Stamp; 3],
    pub chosen_unowned: Stamp,
    /// Rings around planets with fleets of the player, of others and of both.
    pub ring: [Stamp; 3],
    pub large_ring: [Stamp; 3],
    /// The arrows below the commanded object and below what else is selected.
    pub arrow: Stamp,
    pub small_arrow: Stamp,
    /// A fleet where the commanded object is: the player's own and another's.
    pub fleet_here: [Stamp; 2],
    pub wormhole: Stamp,
    /// Fleets by direction, 7 pixels large and 9.
    pub fleets: [Vec<Stamp>; 2],
    pub digits: Vec<Stamp>,
}

impl Marks {
    #[must_use]
    pub fn new(art: &Art, canvas: &Canvas) -> Option<Self> {
        let sheet = |name: Name| art.pack().bitmap(&name).ok();
        let marks = sheet(Name::Text(MARKS.to_string()))?;
        let (fleets, digits) = (sheet(Name::Id(FLEETS))?, sheet(Name::Id(DIGITS))?);
        let cut = |sheet: &resources::Image, x, y, width, height, shown| {
            let cell = cell(sheet, Rect::at(x, y, width, height), shown)?;
            Some(canvas.prepare(&cell, cell.area()))
        };
        let mark = |x, y, size, shown| cut(&marks, x, y, size, size, shown);
        let three = |x, step, size, shown| {
            Some([
                mark(x, 0, size, shown)?,
                mark(x, step, size, shown)?,
                mark(x, 2 * step, size, shown)?,
            ])
        };
        let directions = |x: i32, size: i32| {
            let cells = (0..8).map(|i| cut(&fleets, x, i * size, size, size, Shown::Dark));
            cells.collect::<Option<Vec<_>>>()
        };
        Some(Self {
            place: mark(11, 15, 3, Shown::All)?,
            unowned: mark(11, 18, 3, Shown::All)?,
            planet: three(11, 5, 5, Shown::All)?,
            chosen: three(0, 11, 11, Shown::Masked(0, 69))?,
            chosen_unowned: mark(0, 33, 11, Shown::Masked(0, 69))?,
            ring: three(16, 11, 11, Shown::Masked(16, 69))?,
            large_ring: three(29, 19, 19, Shown::Masked(29, 69))?,
            arrow: cut(&marks, 0, 57, 11, 12, Shown::Masked(0, 80))?,
            small_arrow: cut(&marks, 22, 49, 7, 8, Shown::Masked(22, 80))?,
            fleet_here: [mark(11, 36, 11, Shown::Lit)?, mark(11, 47, 11, Shown::Lit)?],
            wormhole: mark(0, 92, 9, Shown::Masked(9, 92))?,
            fleets: [directions(0, 7)?, directions(7, 9)?],
            digits: (0..10)
                .map(|digit| cut(&digits, digit * 4, 0, 4, 7, Shown::Dark))
                .collect::<Option<_>>()?,
        })
    }

    /// Whether they are as large as this canvas wants them.
    #[must_use]
    pub fn fit(&self, canvas: &Canvas) -> bool {
        self.place.fits(canvas)
    }
}

/// A cell of a sheet as a picture of its own, see-through where it is not drawn.
fn cell(sheet: &resources::Image, area: Rect, shown: Shown) -> Option<Image> {
    let pixel = |x: i32, y: i32| {
        let (x, y) = (u32::try_from(x).ok()?, u32::try_from(y).ok()?);
        sheet.pixel(x, y)
    };
    let spots = (area.top..area.bottom).flat_map(|y| (area.left..area.right).map(move |x| (x, y)));
    let pixels = spots.map(|(x, y)| {
        let (r, g, b, _) = pixel(x, y)?;
        let black = (r, g, b) == (0, 0, 0);
        Some(match shown {
            Shown::All => [r, g, b, 255],
            Shown::Masked(left, top) => {
                let mask = pixel(x - area.left + left, y - area.top + top)?;
                let drawn = (mask.0, mask.1, mask.2) == (0, 0, 0);
                [r, g, b, if drawn { 255 } else { 0 }]
            }
            Shown::Lit => [r, g, b, if black { 0 } else { 255 }],
            Shown::Dark => [255, 255, 255, if black { 255 } else { 0 }],
        })
    });
    let size = Size::new(area.width(), area.height());
    Image::new(size, pixels.collect::<Option<_>>()?)
}
