//! The original's pictures, ready to be drawn.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use stars_formats::resources::art::{Cell, SYSTEM_COLOURED};
use stars_formats::resources::pack::Pack;
use stars_formats::resources::{self, Name};

use crate::gfx::{Canvas, Color, Image, Rect, Size};
use crate::win::look::FACE;

/// The pack, with the pictures that were drawn already.
pub struct Art {
    pack: Pack,
    images: RefCell<HashMap<Name, Rc<Image>>>,
}

impl Art {
    #[must_use]
    pub fn new(pack: Pack) -> Self {
        Self {
            pack,
            images: RefCell::default(),
        }
    }

    #[must_use]
    pub fn pack(&self) -> &Pack {
        &self.pack
    }

    #[must_use]
    pub fn string(&self, id: u16) -> &str {
        self.pack.string(id)
    }

    /// A picture by its name. One that the pack does not have is a single black pixel.
    #[must_use]
    pub fn image(&self, name: &Name) -> Rc<Image> {
        let mut images = self.images.borrow_mut();
        if let Some(image) = images.get(name) {
            return Rc::clone(image);
        }
        let Color(r, g, b) = FACE;
        let of_system = SYSTEM_COLOURED
            .iter()
            .filter(|(id, _)| Name::Id(*id) == *name);
        let colours: Vec<_> = of_system.map(|(_, entry)| (*entry, [r, g, b])).collect();
        let picture = match name {
            Name::Text(text) if text.to_ascii_lowercase().ends_with("ico") => self.pack.icon(text),
            _ => self.pack.bitmap_recoloured(name, &colours),
        };
        let image = Rc::new(picture.map_or_else(|_| nothing(), |picture| convert(&picture)));
        images.insert(name.clone(), Rc::clone(&image));
        image
    }

    /// Shows another picture in the place of one.
    pub fn replace(&self, name: Name, picture: &resources::Image) {
        let image = Rc::new(convert(picture));
        self.images.borrow_mut().insert(name, image);
    }

    /// Draws one picture of a sheet of them.
    pub fn draw(&self, canvas: &mut Canvas, cell: Cell, to: Rect) {
        let [x, y, width, height] =
            [cell.x, cell.y, cell.width, cell.height].map(|n| i32::try_from(n).unwrap_or(0));
        let image = self.image(&cell.name());
        canvas.image(&image, Rect::at(x, y, width, height), to);
    }
}

fn nothing() -> Image {
    Image::new(Size::new(1, 1), vec![[0, 0, 0, 255]]).expect("a pixel")
}

#[must_use]
pub fn convert(picture: &resources::Image) -> Image {
    let size = |n: u32| i32::try_from(n).unwrap_or(0);
    let (pixels, _) = picture.pixels.as_chunks::<4>();
    let size = Size::new(size(picture.width), size(picture.height));
    Image::new(size, pixels.to_vec()).unwrap_or_else(nothing)
}

/// The game's own pointers, by the numbers they have among the original's cursors.
pub mod pointer {
    /// The arrow with a question mark, over what says more when it is pressed.
    pub const HELP: &str = "264";
    /// The hand that takes something along.
    pub const HAND: &str = "265";
    /// Where what is dragged cannot go.
    pub const NO_WAY: &str = "121";
    pub const TRASH_CAN: &str = "122";
}
