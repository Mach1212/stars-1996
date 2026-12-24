//! Finding out what changed on the screen since it was drawn last.

use std::hash::{DefaultHasher, Hash, Hasher};

use super::Rect;

/// One thing that is drawn: what it is, as a hash, and where.
type Mark = (u64, Rect);

/// Everything that is drawn, in order.
#[derive(Default)]
pub(super) struct Marks(Vec<Mark>);

impl Marks {
    pub fn add(&mut self, what: impl Hash, area: Rect) {
        let mut hasher = DefaultHasher::new();
        what.hash(&mut hasher);
        (area.left, area.top, area.right, area.bottom).hash(&mut hasher);
        self.0.push((hasher.finish(), area));
    }

    /// The part of the screen where the other marks differ from these.
    pub fn difference(&self, other: &Self) -> Option<Rect> {
        let (a, b) = (&self.0, &other.0);
        let same = |pairs: &mut dyn Iterator<Item = (&Mark, &Mark)>| {
            pairs.take_while(|(x, y)| x == y).count()
        };
        let head = same(&mut a.iter().zip(b));
        let (a, b) = (&a[head..], &b[head..]);
        let tail = same(&mut a.iter().rev().zip(b.iter().rev()));
        let changed = a[..a.len() - tail].iter().chain(&b[..b.len() - tail]);
        changed.map(|(_, area)| *area).reduce(|a, b| {
            Rect::new(
                a.left.min(b.left),
                a.top.min(b.top),
                a.right.max(b.right),
                a.bottom.max(b.bottom),
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn marks(all: &[(&str, i32)]) -> Marks {
        let mut marks = Marks::default();
        for (what, at) in all {
            marks.add(what, Rect::at(*at, 0, 10, 10));
        }
        marks
    }

    #[test]
    fn only_what_is_new_or_gone_counts() {
        let before = marks(&[("a", 0), ("b", 20), ("c", 40)]);
        assert_eq!(
            before.difference(&marks(&[("a", 0), ("b", 20), ("c", 40)])),
            None
        );
        let other = marks(&[("a", 0), ("B", 20), ("c", 40)]);
        assert_eq!(before.difference(&other), Some(Rect::at(20, 0, 10, 10)));
        let moved = marks(&[("a", 0), ("b", 30), ("c", 40)]);
        assert_eq!(before.difference(&moved), Some(Rect::at(20, 0, 20, 10)));
        let less = marks(&[("a", 0), ("b", 20)]);
        assert_eq!(before.difference(&less), Some(Rect::at(40, 0, 10, 10)));
    }
}
