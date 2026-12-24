//! Shapes that are drawn in great numbers, put straight onto the pixels.

use std::hash::{DefaultHasher, Hash, Hasher};

use super::{Canvas, Color, Image, Mix, Paint, Point, Rect, Size};

/// The circle that fills a square, as Windows' `Ellipse` does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Disc(pub Rect);

impl Disc {
    /// A circle around the middle of a pixel that reaches `radius` pixels to every side of it.
    #[must_use]
    pub const fn around(center: Point, radius: i32) -> Self {
        let size = 2 * radius + 1;
        Self(Rect::at(center.x - radius, center.y - radius, size, size))
    }
}

/// A part of a picture at the size it has on one canvas, ready to be drawn many times.
#[derive(Debug, Clone, PartialEq)]
pub struct Stamp {
    size: Size,
    pixels: Vec<[u8; 4]>,
    scale: f32,
    /// Tells it from every other one that looks different.
    id: u64,
}

/// A round shape in real pixels: the middle and the radius.
type Round = (f32, f32, f32);

/// A row of real pixels being filled, where a pixel may be covered in several parts.
struct Row<'a> {
    canvas: &'a mut Canvas,
    paint: Paint,
    y: i32,
    /// The pattern's column of every real pixel from the left of what is drawn on.
    columns: &'a [u8],
    part: Option<(i32, f32)>,
}

impl Row<'_> {
    /// Covers `share` of every pixel from one edge to another, and less of those the edges cut.
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    fn cover(&mut self, from: f32, to: f32, share: f32) {
        let (first, last) = (from.floor() as i32, to.floor() as i32);
        if first == last {
            self.add(first, share * (to - from));
            return;
        }
        self.add(first, share * ((first + 1) as f32 - from));
        self.flush();
        self.run(first + 1, last, share);
        self.add(last, share * (to - last as f32));
    }

    fn add(&mut self, x: i32, share: f32) {
        match &mut self.part {
            Some((at, sum)) if *at == x => *sum += share,
            _ => {
                self.flush();
                self.part = Some((x, share));
            }
        }
    }

    fn flush(&mut self) {
        if let Some((x, share)) = self.part.take() {
            self.run(x, x + 1, share);
        }
    }

    #[allow(clippy::cast_sign_loss)]
    fn run(&mut self, from: i32, to: i32, share: f32) {
        let clip = self.canvas.clip;
        let (from, to, y) = (from.max(clip.left), to.min(clip.right), self.y);
        if from >= to || share < 0.004 {
            return;
        }
        match self.paint {
            Paint::Solid(Color(r, g, b)) if share > 0.996 && self.canvas.mix == Mix::Over => {
                let row = self.canvas.index(from, y)..self.canvas.index(to, y);
                for pixel in self.canvas.pixels[row].as_chunks_mut().0 {
                    *pixel = [r, g, b, 255];
                }
            }
            Paint::Solid(color) => {
                for x in from..to {
                    self.canvas.blend(x, y, color, share);
                }
            }
            Paint::Pattern(pattern) => {
                let bits = pattern.rows[usize::from(self.canvas.cell(y, self.canvas.origin.y))];
                for x in from..to {
                    let set = bits & (0x80 >> self.columns[x as usize]) != 0;
                    if let Some(color) = if set { Some(pattern.on) } else { pattern.off } {
                        self.canvas.blend(x, y, color, share);
                    }
                }
            }
            Paint::Tile(tile) => {
                let row = usize::from(self.canvas.cell(y, self.canvas.origin.y)) * 8;
                for x in from..to {
                    let color = tile.0[row + usize::from(self.columns[x as usize])];
                    self.canvas.blend(x, y, color, share);
                }
            }
        }
    }
}

impl Canvas {
    /// How many real pixels one of the original's is wide.
    #[must_use]
    pub fn scale(&self) -> f32 {
        self.scale
    }

    /// Which of a brush's eight rows or columns a real pixel shows, counted from the origin.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        clippy::cast_sign_loss
    )]
    pub(super) fn cell(&self, at: i32, from: i32) -> u8 {
        (((at as f32 + 0.5) / self.scale) as i32 - from).rem_euclid(8) as u8
    }

    /// Fills circles as one area: where they overlap nothing is painted twice, and many large ones
    /// take no longer than what they cover together.
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    pub fn fill_discs(&mut self, discs: &[Disc], paint: impl Into<Paint>) {
        let (scale, origin, clip) = (self.scale, self.origin, self.clip);
        let paint = paint.into();
        let middle =
            |from: i32, to: i32, origin: i32| ((from + to) as f32 / 2.0 + origin as f32) * scale;
        let round = |Disc(square): &Disc| {
            let radius = square.width() as f32 / 2.0 * scale;
            let (x, y) = (
                middle(square.left, square.right, origin.x),
                middle(square.top, square.bottom, origin.y),
            );
            let shown = x + radius > clip.left as f32
                && x - radius < clip.right as f32
                && y + radius > clip.top as f32
                && y - radius < clip.bottom as f32;
            (shown && !square.is_empty()).then_some((x, y, radius))
        };
        let mut rounds: Vec<Round> = discs.iter().filter_map(round).collect();
        if self.listed.is_some() {
            let around = rounds.iter().map(|(x, y, radius)| {
                Rect::new(
                    (x - radius).floor() as i32,
                    (y - radius).floor() as i32,
                    (x + radius).ceil() as i32,
                    (y + radius).ceil() as i32,
                )
            });
            if let Some(all) = around.reduce(Rect::around) {
                let bits = |(x, y, radius): &Round| [x.to_bits(), y.to_bits(), radius.to_bits()];
                let what: Vec<_> = rounds.iter().map(bits).collect();
                self.lists((what, paint), all);
            }
            return;
        }
        rounds.sort_by(|a, b| (a.1 - a.2).total_cmp(&(b.1 - b.2)));
        let Some(first) = rounds.first() else { return };
        let top = ((first.1 - first.2).floor() as i32).max(clip.top);
        let columns: Vec<u8> = (0..self.size.width)
            .map(|x| self.cell(x, origin.x))
            .collect();
        let (mut next, mut live) = (0, Vec::<Round>::new());
        let (mut spans, mut edges) = (Vec::new(), Vec::new());
        for y in top..clip.bottom {
            while next < rounds.len() && rounds[next].1 - rounds[next].2 < (y + 1) as f32 {
                live.push(rounds[next]);
                next += 1;
            }
            live.retain(|(_, at, radius)| at + radius > y as f32);
            if live.is_empty() && next == rounds.len() {
                break;
            }
            edges.clear();
            // Two lines through every row of pixels smooth what lies nearly level.
            for line in [0.25, 0.75] {
                cut(&live, y as f32 + line, &mut spans, &mut edges);
            }
            edges.sort_by(|a: &(f32, f32), b| a.0.total_cmp(&b.0));
            let mut row = Row {
                canvas: self,
                paint,
                y,
                columns: &columns,
                part: None,
            };
            let (mut share, mut from) = (0.0, 0.0);
            for (x, change) in &edges {
                if share > 0.0 && *x > from {
                    row.cover(from, *x, share);
                }
                (share, from) = (share + change, *x);
            }
            row.flush();
        }
    }

    /// A line as Windows draws it with a pen a pixel wide: from one pixel up to another, which is
    /// left out.
    #[allow(clippy::cast_precision_loss)]
    pub fn line_up_to(&mut self, from: Point, to: Point, color: Color) {
        let (dx, dy) = (to.x - from.x, to.y - from.y);
        let steps = dx.abs().max(dy.abs());
        if steps == 0 {
            return;
        }
        let short = (steps - 1) as f32 / steps as f32;
        let start = (from.x as f32 + 0.5, from.y as f32 + 0.5);
        let end = (start.0 + dx as f32 * short, start.1 + dy as f32 * short);
        self.stroke(start, end, color);
    }

    /// A line a pixel wide from one spot to another, with square ends half a pixel beyond them. It
    /// takes as long as it is, and not as much as the area it spans.
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    pub fn stroke(&mut self, from: (f32, f32), to: (f32, f32), color: Color) {
        let (scale, origin, clip) = (self.scale, self.origin, self.clip);
        let real =
            |(x, y): (f32, f32)| ((x + origin.x as f32) * scale, (y + origin.y as f32) * scale);
        let (from, to) = (real(from), real(to));
        if self.listed.is_some() {
            let reach = scale.ceil();
            let around = Rect::new(
                (from.0.min(to.0) - reach).floor() as i32,
                (from.1.min(to.1) - reach).floor() as i32,
                (from.0.max(to.0) + reach).ceil() as i32,
                (from.1.max(to.1) + reach).ceil() as i32,
            );
            let ends = [from.0, from.1, to.0, to.1].map(f32::to_bits);
            self.lists((ends, color), around);
            return;
        }
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        let length = dx.hypot(dy);
        let (ux, uy) = if length > 0.0 {
            (dx / length * scale / 2.0, dy / length * scale / 2.0)
        } else {
            (scale / 2.0, 0.0)
        };
        let steep = uy.abs() > ux.abs();
        // Along the line's longer side, and across it.
        let turned = |(x, y): (f32, f32)| if steep { (y, x) } else { (x, y) };
        let (mut a, mut b) = (
            turned((from.0 - ux, from.1 - uy)),
            turned((to.0 + ux, to.1 + uy)),
        );
        if a.0 > b.0 {
            std::mem::swap(&mut a, &mut b);
        }
        let slope = (b.1 - a.1) / (b.0 - a.0);
        let thick = scale * slope.hypot(1.0);
        let (along, across) = if steep {
            ((clip.top, clip.bottom), (clip.left, clip.right))
        } else {
            ((clip.left, clip.right), (clip.top, clip.bottom))
        };
        let first = (a.0.floor() as i32).max(along.0);
        let last = (b.0.ceil() as i32).min(along.1);
        for step in first..last {
            let (start, end) = ((step as f32).max(a.0), ((step + 1) as f32).min(b.0));
            let middle = a.1 + ((start + end) / 2.0 - a.0) * slope;
            let (top, bottom) = (middle - thick / 2.0, middle + thick / 2.0);
            let mut at = (top.floor() as i32).max(across.0);
            while (at as f32) < bottom && at < across.1 {
                let share = (bottom.min((at + 1) as f32) - top.max(at as f32)) * (end - start);
                if share > 0.004 {
                    let (x, y) = if steep { (at, step) } else { (step, at) };
                    self.blend(x, y, color, share);
                }
                at += 1;
            }
        }
    }

    /// Makes a part of a picture ready for [`Self::stamp`], smoothed to the size it has here.
    #[must_use]
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        clippy::cast_sign_loss
    )]
    pub fn prepare(&self, image: &Image, from: Rect) -> Stamp {
        let real = |length: i32| ((length as f32 * self.scale).round() as i32).max(1);
        let size = Size::new(real(from.width()), real(from.height()));
        let ratio = (
            from.width() as f32 / size.width as f32,
            from.height() as f32 / size.height as f32,
        );
        let spots = (0..size.height).flat_map(|y| (0..size.width).map(move |x| (x, y)));
        let pixel = |(x, y): (i32, i32)| {
            let (u, v) = ((x as f32 + 0.5) * ratio.0, (y as f32 + 0.5) * ratio.1);
            let (Color(r, g, b), share) = image.smooth(from, u, v);
            [r, g, b, (share * 255.0).round() as u8]
        };
        let pixels: Vec<[u8; 4]> = spots.map(pixel).collect();
        let mut hasher = DefaultHasher::new();
        (size.width, &pixels).hash(&mut hasher);
        Stamp {
            size,
            pixels,
            scale: self.scale,
            id: hasher.finish(),
        }
    }

    /// Draws what [`Self::prepare`] made with its corner at a place, in one color if `tint` names one.
    /// One made for another size of the canvas is not drawn.
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    pub fn stamp(&mut self, stamp: &Stamp, at: Point, tint: Option<Color>) {
        if stamp.scale.to_bits() != self.scale.to_bits() {
            return;
        }
        let real = |at: i32, origin: i32| ((at + origin) as f32 * self.scale).round() as i32;
        let corner = Point::new(real(at.x, self.origin.x), real(at.y, self.origin.y));
        let area = Rect::at(corner.x, corner.y, stamp.size.width, stamp.size.height);
        let shown = area.intersect(self.clip);
        if shown.is_empty() || self.lists((stamp.id, tint), area) {
            return;
        }
        let rows = stamp
            .pixels
            .chunks_exact(stamp.size.width.unsigned_abs() as usize);
        for (y, row) in (area.top..shown.bottom).zip(rows) {
            if y < shown.top {
                continue;
            }
            for (x, [r, g, b, cover]) in (area.left..shown.right).zip(row) {
                if *cover > 0 && x >= shown.left {
                    let color = tint.unwrap_or(Color(*r, *g, *b));
                    self.blend(x, y, color, f32::from(*cover) / 255.0);
                }
            }
        }
    }
}

impl Stamp {
    /// Whether it was made for a canvas of this size.
    #[must_use]
    pub fn fits(&self, canvas: &Canvas) -> bool {
        self.scale.to_bits() == canvas.scale.to_bits()
    }
}

/// Where a level line cuts the circles: each stretch it runs inside them adds half a row at its start
/// and takes it away at its end.
fn cut(rounds: &[Round], y: f32, spans: &mut Vec<(f32, f32)>, edges: &mut Vec<(f32, f32)>) {
    spans.clear();
    for (x, middle, radius) in rounds {
        let reach = radius * radius - (y - middle) * (y - middle);
        if reach > 0.0 {
            let reach = reach.sqrt();
            spans.push((x - reach, x + reach));
        }
    }
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut open: Option<(f32, f32)> = None;
    for span in spans.iter() {
        match &mut open {
            Some((_, end)) if span.0 <= *end => *end = end.max(span.1),
            _ => {
                edges.extend(
                    open.iter()
                        .flat_map(|(from, to)| [(*from, 0.5), (*to, -0.5)]),
                );
                open = Some(*span);
            }
        }
    }
    edges.extend(
        open.iter()
            .flat_map(|(from, to)| [(*from, 0.5), (*to, -0.5)]),
    );
}
