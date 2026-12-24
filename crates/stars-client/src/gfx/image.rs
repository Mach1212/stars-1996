//! Pictures.

use std::sync::atomic::{AtomicU64, Ordering};

use super::{Color, Rect, Size};

/// A picture, four bytes a pixel: red, green, blue and how much of it covers what is below.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    pub size: Size,
    pixels: Vec<[u8; 4]>,
    id: Id,
}

/// Tells pictures apart without looking at them. It does not count when two are compared.
#[derive(Debug, Clone, Copy)]
struct Id(u64);

impl Id {
    fn new() -> Self {
        static LAST: AtomicU64 = AtomicU64::new(0);
        Self(LAST.fetch_add(1, Ordering::Relaxed))
    }
}

impl PartialEq for Id {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for Id {}

impl Image {
    /// `None` when there are not as many pixels as the size says.
    #[must_use]
    pub fn new(size: Size, pixels: Vec<[u8; 4]>) -> Option<Self> {
        let count = usize::try_from(size.width).ok()? * usize::try_from(size.height).ok()?;
        (count == pixels.len()).then(|| Self {
            size,
            pixels,
            id: Id::new(),
        })
    }

    #[must_use]
    pub const fn area(&self) -> Rect {
        Rect::at(0, 0, self.size.width, self.size.height)
    }

    /// The same picture with one color see-through.
    #[must_use]
    pub fn without(mut self, Color(r, g, b): Color) -> Self {
        for pixel in &mut self.pixels {
            if pixel[..3] == [r, g, b] {
                pixel[3] = 0;
            }
        }
        self.id = Id::new();
        self
    }

    #[must_use]
    pub(super) const fn id(&self) -> u64 {
        self.id.0
    }

    #[allow(clippy::cast_sign_loss)]
    fn pixel(&self, x: i32, y: i32) -> [f32; 4] {
        let at =
            y.clamp(0, self.size.height - 1) * self.size.width + x.clamp(0, self.size.width - 1);
        self.pixels[at as usize].map(f32::from)
    }

    /// The color at a spot within a part of the picture, mixed from the pixels around it that are in
    /// that part, and how much it covers.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        clippy::cast_sign_loss
    )]
    pub(super) fn smooth(&self, part: Rect, u: f32, v: f32) -> (Color, f32) {
        let (u, v) = (u - 0.5, v - 0.5);
        let (x, y) = (u.floor(), v.floor());
        let (fx, fy) = (u - x, v - y);
        let (x, y) = (part.left + x as i32, part.top + y as i32);
        let near = |x: i32, y: i32| {
            self.pixel(
                x.clamp(part.left, part.right - 1),
                y.clamp(part.top, part.bottom - 1),
            )
        };
        let corners = [
            (near(x, y), (1.0 - fx) * (1.0 - fy)),
            (near(x + 1, y), fx * (1.0 - fy)),
            (near(x, y + 1), (1.0 - fx) * fy),
            (near(x + 1, y + 1), fx * fy),
        ];
        let covered: f32 = corners.iter().map(|(p, share)| p[3] * share).sum();
        if covered <= 0.0 {
            return (Color::BLACK, 0.0);
        }
        let mix = |channel: usize| {
            let sum: f32 = corners.iter().map(|(p, s)| p[channel] * p[3] * s).sum();
            (sum / covered).round() as u8
        };
        (Color(mix(0), mix(1), mix(2)), covered / 255.0)
    }
}
