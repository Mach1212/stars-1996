//! Shapes made of straight lines, curves among them in many short ones.

use super::{Point, Rect};

type Spot = (f32, f32);

/// Closed outlines. Where two overlap, one that runs the other way cuts a hole.
#[derive(Debug, Clone, Default)]
pub struct Path(Vec<Vec<Spot>>);

impl std::hash::Hash for Path {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        for (x, y) in self.0.iter().flatten() {
            (x.to_bits(), y.to_bits()).hash(state);
        }
    }
}

impl Path {
    #[must_use]
    pub fn new(outlines: Vec<Vec<Spot>>) -> Self {
        Self(outlines)
    }

    /// The polygon through the middles of these pixels.
    #[must_use]
    #[allow(clippy::cast_precision_loss)]
    pub fn polygon(points: &[Point]) -> Self {
        let middle = |p: &Point| (p.x as f32 + 0.5, p.y as f32 + 0.5);
        Self(vec![points.iter().map(middle).collect()])
    }

    #[must_use]
    pub fn line(from: Spot, to: Spot, width: f32) -> Self {
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        let length = dx.hypot(dy).max(f32::EPSILON);
        let (ux, uy) = (dx / length * width / 2.0, dy / length * width / 2.0);
        Self(vec![vec![
            (from.0 - ux + uy, from.1 - uy - ux),
            (to.0 + ux + uy, to.1 + uy - ux),
            (to.0 + ux - uy, to.1 + uy + ux),
            (from.0 - ux - uy, from.1 - uy + ux),
        ]])
    }

    #[must_use]
    pub fn ellipse(area: Rect) -> Self {
        Self(vec![oval(area, 0.0)])
    }

    #[must_use]
    pub fn ring(area: Rect, width: f32) -> Self {
        let mut hole = oval(area, width);
        hole.reverse();
        Self(vec![oval(area, 0.0), hole])
    }

    /// A slice of an ellipse between two angles, in degrees against the clock from the right.
    #[must_use]
    #[allow(clippy::cast_precision_loss)]
    pub fn slice(area: Rect, from: f32, to: f32) -> Self {
        let (cx, cy, rx, ry) = measure(area);
        let steps = 48;
        let mut outline = vec![(cx, cy)];
        outline.extend((0..=steps).map(|step| {
            let angle = (from + (to - from) * step as f32 / steps as f32).to_radians();
            (cx + rx * angle.cos(), cy - ry * angle.sin())
        }));
        Self(vec![outline])
    }

    #[must_use]
    pub fn map(&self, place: impl Fn(Spot) -> Spot) -> Self {
        let outlines = self.0.iter();
        Self(
            outlines
                .map(|o| o.iter().map(|p| place(*p)).collect())
                .collect(),
        )
    }

    pub(super) fn bounds(&self) -> Option<(Spot, Spot)> {
        let mut spots = self.0.iter().flatten().copied();
        let first = spots.next()?;
        Some(spots.fold((first, first), |(least, most), p| {
            (
                (least.0.min(p.0), least.1.min(p.1)),
                (most.0.max(p.0), most.1.max(p.1)),
            )
        }))
    }

    pub(super) fn lines(&self, mut draw: impl FnMut(Spot, Spot)) {
        for outline in &self.0 {
            let ends = outline.iter().skip(1).chain(outline.first());
            for (from, to) in outline.iter().zip(ends) {
                draw(*from, *to);
            }
        }
    }
}

#[allow(clippy::cast_precision_loss)]
fn measure(area: Rect) -> (f32, f32, f32, f32) {
    let (width, height) = (area.width() as f32 / 2.0, area.height() as f32 / 2.0);
    let (cx, cy) = (area.left as f32 + width, area.top as f32 + height);
    (cx, cy, width, height)
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)]
fn oval(area: Rect, inset: f32) -> Vec<Spot> {
    let (cx, cy, rx, ry) = measure(area);
    let (rx, ry) = ((rx - inset).max(0.0), (ry - inset).max(0.0));
    let steps = (rx.max(ry).sqrt() * 12.0).clamp(24.0, 360.0) as usize;
    let turn = std::f32::consts::TAU / steps as f32;
    let spot = |step| {
        let (sin, cos) = (step as f32 * turn).sin_cos();
        (cx + rx * cos, cy + ry * sin)
    };
    (0..steps).map(spot).collect()
}

/// Cuts a line where it crosses the sides of what is drawn on, so that the part beyond a side can be
/// moved onto it.
pub(super) fn cut(
    from: Spot,
    to: Spot,
    left: f32,
    right: f32,
) -> impl Iterator<Item = (Spot, Spot)> {
    let mut stops = [0.0, 1.0, 1.0, 1.0];
    let dx = to.0 - from.0;
    let mut count = 1;
    if dx != 0.0 {
        let mut at = [(left - from.0) / dx, (right - from.0) / dx];
        if at[0] > at[1] {
            at.swap(0, 1);
        }
        for t in at {
            if t > 0.0 && t < 1.0 {
                stops[count] = t;
                count += 1;
            }
        }
    }
    let spot = move |t: f32| (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
    (0..count).map(move |i| (spot(stops[i]), spot(stops[i + 1])))
}
