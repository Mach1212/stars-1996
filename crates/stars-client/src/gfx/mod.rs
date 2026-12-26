//! Drawing, in the original's pixels.
//!
//! Everything is placed on the 1024 by 768 screen the original is played on, and drawn onto as many real
//! pixels as there are: straight edges fall on whole ones, and slanted ones, curves and letters are
//! smoothed.

mod changes;
mod font;
mod image;
mod mix;
mod path;
mod quick;
mod widths;

use std::hash::Hash;

use ab_glyph_rasterizer::Rasterizer;

use self::changes::Marks;
pub use font::Font;
pub use image::Image;
pub use mix::Mix;
pub use path::Path;
pub use quick::{Disc, Stamp};

/// Colors that tell one way to recolor pictures from another.
const PROBES: [Color; 4] = [
    Color::BLACK,
    Color::WHITE,
    Color::LIGHT_GRAY,
    Color(200, 100, 50),
];

/// The screen the original is played on.
pub const SCREEN: Size = Size::new(1024, 768);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Color(pub u8, pub u8, pub u8);

impl Color {
    pub const BLACK: Self = Self(0, 0, 0);
    pub const WHITE: Self = Self(255, 255, 255);
    pub const RED: Self = Self(255, 0, 0);
    pub const GREEN: Self = Self(0, 255, 0);
    pub const BLUE: Self = Self(0, 0, 255);
    pub const YELLOW: Self = Self(255, 255, 0);
    pub const DARK_RED: Self = Self(127, 0, 0);
    pub const DARK_GREEN: Self = Self(0, 127, 0);
    pub const DARK_BLUE: Self = Self(0, 0, 127);
    pub const DARK_YELLOW: Self = Self(127, 127, 0);
    pub const PURPLE: Self = Self(127, 0, 127);
    pub const GRAY: Self = Self(128, 128, 128);
    pub const LIGHT_GRAY: Self = Self(192, 192, 192);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

impl Point {
    #[must_use]
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Size {
    pub width: i32,
    pub height: i32,
}

impl Size {
    #[must_use]
    pub const fn new(width: i32, height: i32) -> Self {
        Self { width, height }
    }
}

/// A rectangle without its right and bottom edges, like Windows' `RECT`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    #[must_use]
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    #[must_use]
    pub const fn at(left: i32, top: i32, width: i32, height: i32) -> Self {
        Self::new(left, top, left + width, top + height)
    }

    #[must_use]
    pub const fn width(self) -> i32 {
        self.right - self.left
    }

    #[must_use]
    pub const fn height(self) -> i32 {
        self.bottom - self.top
    }

    #[must_use]
    pub const fn center(self) -> Point {
        Point::new((self.left + self.right) / 2, (self.top + self.bottom) / 2)
    }

    #[must_use]
    pub const fn contains(self, p: Point) -> bool {
        p.x >= self.left && p.x < self.right && p.y >= self.top && p.y < self.bottom
    }

    /// Where a point is from its corner.
    #[must_use]
    pub const fn relative(self, p: Point) -> Point {
        Point::new(p.x - self.left, p.y - self.top)
    }

    #[must_use]
    pub const fn grow(self, dx: i32, dy: i32) -> Self {
        Self::new(
            self.left - dx,
            self.top - dy,
            self.right + dx,
            self.bottom + dy,
        )
    }

    #[must_use]
    pub const fn shift(self, dx: i32, dy: i32) -> Self {
        Self::new(
            self.left + dx,
            self.top + dy,
            self.right + dx,
            self.bottom + dy,
        )
    }

    #[must_use]
    pub fn intersect(self, other: Self) -> Self {
        Self::new(
            self.left.max(other.left),
            self.top.max(other.top),
            self.right.min(other.right),
            self.bottom.min(other.bottom),
        )
    }

    /// The smallest rectangle around both.
    #[must_use]
    pub fn around(self, other: Self) -> Self {
        Self::new(
            self.left.min(other.left),
            self.top.min(other.top),
            self.right.max(other.right),
            self.bottom.max(other.bottom),
        )
    }

    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.right <= self.left || self.bottom <= self.top
    }
}

/// An 8 by 8 brush: a bit of a row, the highest leftmost, takes `on` where it is set and `off`, or what
/// is there already, where it is not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Pattern {
    pub rows: [u8; 8],
    pub on: Color,
    pub off: Option<Color>,
}

impl Pattern {
    /// Every other pixel, beginning with the one at `first`.
    #[must_use]
    pub fn every_other(first: Point, on: Color) -> Self {
        let rows = if (first.x + first.y) % 2 == 0 {
            [0xAA, 0x55]
        } else {
            [0x55, 0xAA]
        };
        Self {
            rows: std::array::from_fn(|row| rows[row % 2]),
            on,
            off: None,
        }
    }
}

/// An 8 by 8 brush of any colors, row by row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Tile(pub [Color; 64]);

/// What a shape is filled with. A brush repeats from the origin of what is drawn, as Windows
/// repeats it from the corner of a window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Paint {
    Solid(Color),
    Pattern(Pattern),
    Tile(Tile),
}

impl From<Color> for Paint {
    fn from(color: Color) -> Self {
        Self::Solid(color)
    }
}

impl From<Pattern> for Paint {
    fn from(pattern: Pattern) -> Self {
        Self::Pattern(pattern)
    }
}

impl From<Tile> for Paint {
    fn from(tile: Tile) -> Self {
        Self::Tile(tile)
    }
}

/// What is drawn on.
pub struct Canvas {
    size: Size,
    pixels: Vec<u8>,
    scale: f32,
    origin: Point,
    /// In real pixels, as is everything a [`Path`] is turned into.
    clip: Rect,
    mix: Mix,
    fonts: font::Fonts,
    rasterizer: Rasterizer,
    /// What the screen shows.
    shown: Marks,
    /// What is drawn, while it is only listed.
    listed: Option<Marks>,
    /// Whether what is drawn belongs to a window that is not in use.
    idle: bool,
    /// The field that is written in, in real pixels.
    writing: Option<Rect>,
}

impl Canvas {
    /// A black screen of `width` real pixels and the height that goes with it.
    #[must_use]
    pub fn new(width: u32) -> Self {
        let mut canvas = Self {
            size: Size::default(),
            pixels: Vec::new(),
            scale: 1.0,
            origin: Point::default(),
            clip: Rect::default(),
            mix: Mix::default(),
            fonts: font::Fonts::default(),
            rasterizer: Rasterizer::new(0, 0),
            shown: Marks::default(),
            listed: None,
            idle: false,
            writing: None,
        };
        canvas.resize(width);
        canvas
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    pub fn resize(&mut self, width: u32) {
        let width = i32::try_from(width).unwrap_or(SCREEN.width).max(1);
        self.scale = width as f32 / SCREEN.width as f32;
        self.size = Size::new(width, (SCREEN.height as f32 * self.scale).round() as i32);
        self.clip = Rect::at(0, 0, self.size.width, self.size.height);
        self.pixels = [0, 0, 0, 255].repeat((self.size.width * self.size.height) as usize);
        self.shown = Marks::default();
    }

    /// Draws the screen anew, but only where it changes. Says where that was, in real pixels.
    pub fn redraw(&mut self, mut draw: impl FnMut(&mut Self)) -> Option<Rect> {
        self.listed = Some(Marks::default());
        self.writing = None;
        draw(self);
        let listed = self.listed.take().unwrap_or_default();
        let changed = self.shown.difference(&listed);
        self.shown = listed;
        let all = self.clip;
        self.clip = changed?.intersect(all);
        draw(self);
        Some(std::mem::replace(&mut self.clip, all))
    }

    /// Lists something instead of drawing it, if that is what is done now.
    fn lists(&mut self, what: impl Hash, area: Rect) -> bool {
        let Some(listed) = &mut self.listed else {
            return false;
        };
        let area = area.intersect(self.clip);
        if !area.is_empty() {
            listed.add((what, self.mix), area);
        }
        true
    }

    /// Draws where the next letter goes, within the field that is written in.
    pub fn caret(&mut self, area: Rect, paint: impl Into<Paint>) {
        // Only then is what is drawn within the whole field, and not within what changes of it.
        if self.listed.is_some() {
            self.writing = Some(self.clip);
        }
        self.fill(area, paint);
    }

    /// Where the field is that is written in, in real pixels, as of when the screen was drawn anew.
    #[must_use]
    pub fn writing(&self) -> Option<Rect> {
        self.writing
    }

    /// The size in real pixels.
    #[must_use]
    pub fn size(&self) -> Size {
        self.size
    }

    /// Where the origin of what is drawn is on the screen.
    #[must_use]
    pub fn origin(&self) -> Point {
        self.origin
    }

    /// Four bytes a pixel: red, green, blue and 255.
    #[must_use]
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    /// Draws within `area` only, with its corner as the origin.
    pub fn within<T>(&mut self, area: Rect, draw: impl FnOnce(&mut Self) -> T) -> T {
        let (origin, clip) = (self.origin, self.clip);
        self.clip = clip.intersect(self.real(area));
        self.origin = Point::new(origin.x + area.left, origin.y + area.top);
        let result = draw(self);
        (self.origin, self.clip) = (origin, clip);
        result
    }

    /// Draws within `area` only, from the same origin.
    pub fn clipped<T>(&mut self, area: Rect, draw: impl FnOnce(&mut Self) -> T) -> T {
        let clip = self.clip;
        self.clip = clip.intersect(self.real(area));
        let result = draw(self);
        self.clip = clip;
        result
    }

    /// Draws a window that is in use or, when `idle`, one that is not: Windows shows neither where
    /// the keyboard is in such a window nor which button Enter presses.
    pub fn idle<T>(&mut self, idle: bool, draw: impl FnOnce(&mut Self) -> T) -> T {
        let before = std::mem::replace(&mut self.idle, idle);
        let result = draw(self);
        self.idle = before;
        result
    }

    #[must_use]
    pub fn is_idle(&self) -> bool {
        self.idle
    }

    /// Draws so that every color goes together with the one under it as `mix` says.
    pub fn mixing<T>(&mut self, mix: Mix, draw: impl FnOnce(&mut Self) -> T) -> T {
        let before = std::mem::replace(&mut self.mix, mix);
        let result = draw(self);
        self.mix = before;
        result
    }

    pub fn fill(&mut self, area: Rect, paint: impl Into<Paint>) {
        let real = self.real(area).intersect(self.clip);
        let paint = paint.into();
        if real.is_empty() || self.lists(paint, real) {
            return;
        }
        match paint {
            Paint::Solid(color) if self.mix != Mix::Over => {
                for y in real.top..real.bottom {
                    for x in real.left..real.right {
                        self.blend(x, y, color, 1.0);
                    }
                }
            }
            Paint::Solid(Color(r, g, b)) => {
                for y in real.top..real.bottom {
                    let row = self.index(real.left, y)..self.index(real.right, y);
                    for pixel in self.pixels[row].as_chunks_mut().0 {
                        *pixel = [r, g, b, 255];
                    }
                }
            }
            paint => {
                for y in real.top..real.bottom {
                    for x in real.left..real.right {
                        if let Some(color) = self.sample(&paint, x, y) {
                            self.blend(x, y, color, 1.0);
                        }
                    }
                }
            }
        }
    }

    /// The edge of a rectangle, a pixel wide and inside it.
    pub fn frame(&mut self, area: Rect, paint: impl Into<Paint>) {
        let paint = paint.into();
        let Rect {
            left,
            top,
            right,
            bottom,
        } = area;
        self.fill(Rect::new(left, top, right, top + 1), paint);
        self.fill(Rect::new(left, bottom - 1, right, bottom), paint);
        self.fill(Rect::new(left, top + 1, left + 1, bottom - 1), paint);
        self.fill(Rect::new(right - 1, top + 1, right, bottom - 1), paint);
    }

    /// Every other pixel, counted from the corner of the screen wherever the window is: what the
    /// game's own brush of dots gives.
    #[must_use]
    pub fn screen_dots(&self, on: Color) -> Pattern {
        Pattern::every_other(Point::new(-self.origin.x, -self.origin.y), on)
    }

    /// The dotted rectangle around what has the keyboard as Windows draws it: every other pixel of
    /// its edge, counted from the `corner` of its control, and none at its own corners.
    pub fn dotted_frame(&mut self, area: Rect, corner: Point, color: Color) {
        let dots = Pattern::every_other(Point::new(corner.x + 1, corner.y), color);
        self.on_edge(area, |canvas| canvas.fill(area, dots));
    }

    /// Draws four times, each time only on one side of the edge of `area`, which is a pixel wide
    /// and has no corners.
    pub fn on_edge(&mut self, area: Rect, draw: impl Fn(&mut Self)) {
        let Rect {
            left,
            top,
            right,
            bottom,
        } = area;
        for side in [
            Rect::new(left + 1, top, right - 1, top + 1),
            Rect::new(left + 1, bottom - 1, right - 1, bottom),
            Rect::new(left, top + 1, left + 1, bottom - 1),
            Rect::new(right - 1, top + 1, right, bottom - 1),
        ] {
            self.clipped(side, &draw);
        }
    }

    /// A line a pixel wide from the middle of one pixel to the middle of another, both included.
    #[allow(clippy::cast_precision_loss)]
    pub fn line(&mut self, from: Point, to: Point, color: Color) {
        if from.x == to.x || from.y == to.y {
            let area = Rect::new(
                from.x.min(to.x),
                from.y.min(to.y),
                from.x.max(to.x) + 1,
                from.y.max(to.y) + 1,
            );
            self.fill(area, color);
            return;
        }
        let middle = |p: Point| (p.x as f32 + 0.5, p.y as f32 + 0.5);
        self.fill_path(&Path::line(middle(from), middle(to), 1.0), color);
    }

    pub fn fill_ellipse(&mut self, area: Rect, paint: impl Into<Paint>) {
        self.fill_path(&Path::ellipse(area), paint);
    }

    /// The edge of an ellipse, a pixel wide and inside `area`.
    pub fn ellipse(&mut self, area: Rect, color: Color) {
        self.fill_path(&Path::ring(area, 1.0), color);
    }

    pub fn fill_polygon(&mut self, points: &[Point], paint: impl Into<Paint>) {
        self.fill_path(&Path::polygon(points), paint);
    }

    /// Fills a path given in the original's pixels.
    #[allow(clippy::cast_precision_loss)]
    pub fn fill_path(&mut self, path: &Path, paint: impl Into<Paint>) {
        let (scale, origin) = (self.scale, self.origin);
        let real =
            path.map(|(x, y)| ((x + origin.x as f32) * scale, (y + origin.y as f32) * scale));
        self.fill_real(&real, paint.into());
    }

    /// Writes from `x` on, with the top of the line at `y`, and says how wide it was.
    pub fn text(&mut self, x: i32, y: i32, text: &str, font: Font, paint: impl Into<Paint>) -> i32 {
        let paint = paint.into();
        let mut at = x;
        for letter in text.chars() {
            let advance = font.letter_width(letter);
            self.letter(at, y, letter, font, paint);
            at += advance;
        }
        at - x
    }

    /// A brush laid from the screen's corner, as Windows lays all of them, instead of from the
    /// place that is drawn in.
    #[must_use]
    #[allow(clippy::cast_sign_loss)]
    pub fn from_screen(&self, pattern: Pattern) -> Pattern {
        let [right, down] = [self.origin.x, self.origin.y].map(|at| at.rem_euclid(8) as usize);
        let row = |at: usize| pattern.rows[(at + down) % 8].rotate_left(right as u32);
        Pattern {
            rows: std::array::from_fn(row),
            ..pattern
        }
    }

    pub fn text_centered(
        &mut self,
        x: i32,
        y: i32,
        text: &str,
        font: Font,
        paint: impl Into<Paint>,
    ) {
        self.text(x - font.width(text) / 2, y, text, font, paint);
    }

    /// Writes so that the text ends at `x`.
    pub fn text_right(&mut self, x: i32, y: i32, text: &str, font: Font, paint: impl Into<Paint>) {
        self.text(x - font.width(text), y, text, font, paint);
    }

    /// Writes in the middle of `area`.
    pub fn text_in(&mut self, area: Rect, text: &str, font: Font, paint: impl Into<Paint>) {
        let x = area.left + (area.width() - font.width(text)) / 2;
        let y = area.top + (area.height() - font.height()) / 2;
        self.text(x, y, text, font, paint);
    }

    /// Writes at an angle, in degrees against the clock, with the line's top left corner at `at`.
    #[allow(clippy::cast_precision_loss)]
    pub fn text_turned(&mut self, at: Point, text: &str, font: Font, degrees: f32, color: Color) {
        let (sin, cos) = degrees.to_radians().sin_cos();
        let mut along = 0;
        for letter in text.chars() {
            let start = along as f32;
            along += font.letter_width(letter);
            let outline = self.fonts.outline(font, letter);
            let turned = outline.map(|(x, y)| {
                let x = x + start;
                (
                    at.x as f32 + x * cos + y * sin,
                    at.y as f32 - x * sin + y * cos,
                )
            });
            self.fill_path(&turned, color);
        }
    }

    /// Writes a font's letters `scale` times as large, from the top left corner of the line, and
    /// says how wide it came.
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    pub fn text_scaled(
        &mut self,
        at: Point,
        text: &str,
        font: Font,
        scale: f32,
        color: Color,
    ) -> i32 {
        let mut along = 0;
        for letter in text.chars() {
            let outline = self.fonts.outline(font, letter);
            let start = (at.x + along) as f32;
            let grown = outline.map(|(x, y)| (start + x * scale, at.y as f32 + y * scale));
            self.fill_path(&grown, color);
            along += Self::scaled_letter(letter, font, scale);
        }
        along
    }

    /// How wide a text comes out of [`Self::text_scaled`]: each letter's width grown and rounded.
    pub fn scaled_width(&self, text: &str, font: Font, scale: f32) -> i32 {
        text.chars()
            .map(|letter| Self::scaled_letter(letter, font, scale))
            .sum()
    }

    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    fn scaled_letter(letter: char, font: Font, scale: f32) -> i32 {
        (font.letter_width(letter) as f32 * scale).round() as i32
    }

    /// Draws the `from` part of an image into `to`, smoothed.
    pub fn image(&mut self, image: &Image, from: Rect, to: Rect) {
        self.image_with(image, from, to, |color| color);
    }

    /// Like [`Self::image`], with every color looked up first.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        clippy::cast_sign_loss
    )]
    pub fn image_with(
        &mut self,
        image: &Image,
        from: Rect,
        to: Rect,
        recolor: impl Fn(Color) -> Color,
    ) {
        let real = self.real(to);
        let shown = real.intersect(self.clip);
        if from.is_empty() || real.is_empty() {
            return;
        }
        // The places count unclipped, because they stretch the picture.
        let what = (image.id(), from, real, PROBES.map(&recolor));
        if self.lists(what, real) {
            return;
        }
        let ratio = (
            from.width() as f32 / real.width() as f32,
            from.height() as f32 / real.height() as f32,
        );
        for y in shown.top..shown.bottom {
            let v = ((y - real.top) as f32 + 0.5) * ratio.1;
            for x in shown.left..shown.right {
                let u = ((x - real.left) as f32 + 0.5) * ratio.0;
                let (color, share) = image.smooth(from, u, v);
                if share > 0.0 {
                    self.blend(x, y, recolor(color), share);
                }
            }
        }
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    fn real(&self, area: Rect) -> Rect {
        let x = |x: i32| ((x + self.origin.x) as f32 * self.scale).round() as i32;
        let y = |y: i32| ((y + self.origin.y) as f32 * self.scale).round() as i32;
        Rect::new(x(area.left), y(area.top), x(area.right), y(area.bottom))
    }

    #[allow(clippy::cast_sign_loss)]
    fn index(&self, x: i32, y: i32) -> usize {
        (y * self.size.width + x) as usize * 4
    }

    /// The color of a brush at a real pixel, counted from the origin.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        clippy::cast_sign_loss
    )]
    fn sample(&self, paint: &Paint, x: i32, y: i32) -> Option<Color> {
        let (column, row) = (
            usize::from(self.cell(x, self.origin.x)),
            usize::from(self.cell(y, self.origin.y)),
        );
        match paint {
            Paint::Solid(color) => Some(*color),
            Paint::Pattern(pattern) => {
                if pattern.rows[row] & (0x80 >> column) != 0 {
                    Some(pattern.on)
                } else {
                    pattern.off
                }
            }
            Paint::Tile(tile) => Some(tile.0[row * 8 + column]),
        }
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn blend(&mut self, x: i32, y: i32, color: Color, share: f32) {
        let at = self.index(x, y);
        let Color(r, g, b) = match self.mix {
            Mix::Over => color,
            mix => {
                let under = &self.pixels[at..at + 3];
                mix.of(color, Color(under[0], under[1], under[2]))
            }
        };
        let share = (share.clamp(0.0, 1.0) * 256.0) as i32;
        for (under, over) in self.pixels[at..at + 3].iter_mut().zip([r, g, b]) {
            let there = i32::from(*under);
            *under = (there + (((i32::from(over) - there) * share) >> 8)) as u8;
        }
    }

    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        clippy::cast_sign_loss
    )]
    fn fill_real(&mut self, path: &Path, paint: Paint) {
        let Some((least, most)) = path.bounds() else {
            return;
        };
        let bounds = Rect::new(
            least.0.floor() as i32,
            least.1.floor() as i32,
            most.0.ceil() as i32,
            most.1.ceil() as i32,
        );
        let shown = bounds.intersect(self.clip);
        if shown.is_empty() {
            return;
        }
        if self.listed.is_some() {
            self.lists((path, paint), bounds);
            return;
        }
        // What lies to the left still counts, because a row is filled from left to right.
        let area = Rect::new(shown.left, shown.top, shown.right, shown.bottom);
        let (width, height) = (area.width() as usize, area.height() as usize);
        let mut rasterizer = std::mem::replace(&mut self.rasterizer, Rasterizer::new(0, 0));
        rasterizer.reset(width, height);
        path.lines(|from, to| {
            let limit = |p: (f32, f32)| {
                ab_glyph_rasterizer::point(
                    (p.0 - area.left as f32).clamp(0.0, width as f32),
                    p.1 - area.top as f32,
                )
            };
            for (from, to) in path::cut(from, to, area.left as f32, area.right as f32) {
                rasterizer.draw_line(limit(from), limit(to));
            }
        });
        rasterizer.for_each_pixel_2d(|x, y, share| {
            if share > 0.004 {
                let (x, y) = (area.left + x as i32, area.top + y as i32);
                if let Some(color) = self.sample(&paint, x, y) {
                    self.blend(x, y, color, share);
                }
            }
        });
        self.rasterizer = rasterizer;
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    fn letter(&mut self, x: i32, y: i32, letter: char, font: Font, paint: Paint) {
        let left = (x + self.origin.x) as f32 * self.scale;
        let base = ((y + self.origin.y + font.baseline()) as f32 * self.scale).round() as i32;
        let mut fonts = std::mem::take(&mut self.fonts);
        let left_part = left.fract().to_bits();
        let glyph = fonts.glyph(font, letter, self.scale, left.fract());
        let (left, top) = (left.floor() as i32 + glyph.left, base + glyph.top);
        if self.listed.is_some() {
            let height = glyph.shares.len() / glyph.width.max(1);
            let area = Rect::at(left, top, glyph.width as i32, height as i32);
            self.fonts = fonts;
            self.lists((letter, font, paint, left_part), area);
            return;
        }
        for (row, shares) in glyph.shares.chunks_exact(glyph.width.max(1)).enumerate() {
            let y = top + row as i32;
            if y < self.clip.top || y >= self.clip.bottom {
                continue;
            }
            for (column, share) in shares.iter().enumerate() {
                let x = left + column as i32;
                if *share == 0 || x < self.clip.left || x >= self.clip.right {
                    continue;
                }
                if let Some(color) = self.sample(&paint, x, y) {
                    self.blend(x, y, color, f32::from(*share) / 255.0);
                }
            }
        }
        self.fonts = fonts;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene(canvas: &mut Canvas, name: &str, at: i32) {
        canvas.fill(
            Rect::at(0, 0, SCREEN.width, SCREEN.height),
            Color::LIGHT_GRAY,
        );
        canvas.fill_ellipse(Rect::at(100, 100, 300, 200), Color::RED);
        canvas.text(150, 180, name, Font::System, Color::BLUE);
        canvas.within(Rect::at(at, 220, 80, 40), |canvas| {
            canvas.fill(Rect::at(-10, -10, 200, 200), Color::YELLOW);
            canvas.line(Point::new(0, 0), Point::new(70, 35), Color::BLACK);
        });
    }

    #[test]
    fn drawing_only_what_changed_gives_the_same_picture() {
        let mut parts = Canvas::new(1300);
        for (name, at) in [("Rim", 200), ("Rim", 200), ("Rigel", 200), ("Rigel", 260)] {
            let changed = parts.redraw(|canvas| scene(canvas, name, at));
            let mut whole = Canvas::new(1300);
            scene(&mut whole, name, at);
            assert!(parts.pixels() == whole.pixels(), "{name} {at} {changed:?}");
        }
        assert_eq!(parts.redraw(|canvas| scene(canvas, "Rigel", 260)), None);
        let small = parts.redraw(|canvas| scene(canvas, "Rigil", 260)).unwrap();
        assert!(small.width() < 20 && small.height() < 30, "{small:?}");
    }
}
