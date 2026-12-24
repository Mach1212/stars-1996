//! What becomes of a component dragged over the design: the rules of `IDropPart`.

use stars_core::components::{slot, Hull};
use stars_core::design::{DesignSlot, ShipDesign};

use crate::input::Mods;

/// Where a drag started.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    List,
    Slot(usize),
}

/// Where the pointer is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Slot(usize),
    /// The left half of the window, where the parts list is: off the design.
    Away,
    Elsewhere,
}

/// What a drop does, or would do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Placed,
    Removed,
    /// Back where it came from.
    Same,
    Refused,
    Nothing,
}

/// A component on its way, and how many of it: one unless Shift or Ctrl is held at the drop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Carried {
    pub category: u16,
    pub item: u8,
    pub count: u8,
    pub from: Source,
}

impl Carried {
    /// How many go along with Shift or Ctrl held: four, or as many as the slot takes.
    #[must_use]
    pub fn with_mods(self, mods: Mods) -> Self {
        let count = match (self.from, mods.ctrl, mods.shift) {
            (Source::List, true, _) => 100,
            (Source::Slot(_), true, _) => self.count,
            (Source::List, _, true) => 4,
            (Source::Slot(_), _, true) => self.count.min(4),
            (Source::List, ..) => self.count,
            (Source::Slot(_), ..) => 1,
        };
        Self { count, ..self }
    }
}

/// Which slot of a hull takes the pointer, which half of the window it is in otherwise.
#[must_use]
pub fn target(slots: &[crate::gfx::Rect], at: crate::gfx::Point, width: i32) -> Target {
    match slots.iter().position(|area| area.contains(at)) {
        Some(i) => Target::Slot(i),
        None if at.x < width / 2 => Target::Away,
        None => Target::Elsewhere,
    }
}

/// Drops `carried` on `target`, changing the design when `modify` says so, and says what came
/// of it. An engine slot takes all or nothing.
pub fn drop(
    design: &mut ShipDesign,
    hull: &Hull,
    carried: Carried,
    target: Target,
    modify: bool,
) -> Outcome {
    let mut count = carried.count;
    let engine_slot = |i: usize| hull.slots[i].allowed & slot::ENGINE != 0;
    let to = match target {
        Target::Slot(to) => to,
        Target::Away => {
            let Source::Slot(from) = carried.from else {
                return Outcome::Removed;
            };
            if modify {
                if engine_slot(from) {
                    count = 100;
                }
                let fitted = &mut design.slots[from];
                fitted.count = fitted.count.saturating_sub(count);
            }
            return Outcome::Removed;
        }
        Target::Elsewhere => return Outcome::Nothing,
    };
    if engine_slot(to) {
        count = 100;
    }
    if carried.from == Source::Slot(to) {
        return Outcome::Same;
    }
    let (allowed, capacity) = (hull.slots[to].allowed, hull.slots[to].capacity);
    let fitted = design.slots[to];
    let full = fitted.count >= capacity;
    let other =
        fitted.count > 0 && (fitted.category != carried.category || fitted.item != carried.item);
    let unfit = fitted.count == 0 && carried.category & allowed == 0;
    if full || other || unfit {
        return Outcome::Refused;
    }
    if modify {
        let now = fitted.count.saturating_add(count).min(capacity);
        if let Source::Slot(from) = carried.from {
            design.slots[from].count -= now - fitted.count;
        }
        design.slots[to] = DesignSlot {
            category: carried.category,
            item: carried.item,
            count: now,
        };
    }
    Outcome::Placed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hull::bare_design;

    /// A Destroyer: engine, beam, beam, armor, general purpose, mechanical, electrical.
    fn destroyer() -> (&'static Hull, ShipDesign) {
        let hull = stars_core::components::hull(6).unwrap();
        (hull, bare_design(hull))
    }

    fn carried(category: u16, item: u8, count: u8, from: Source) -> Carried {
        Carried {
            category,
            item,
            count,
            from,
        }
    }

    #[test]
    fn an_engine_slot_takes_all_or_nothing() {
        let (hull, mut design) = destroyer();
        let engine = carried(slot::ENGINE, 2, 1, Source::List);
        assert_eq!(
            drop(&mut design, hull, engine, Target::Slot(0), true),
            Outcome::Placed
        );
        assert_eq!(design.slots[0].count, hull.slots[0].capacity);
        let other = carried(slot::ENGINE, 3, 1, Source::List);
        assert_eq!(
            drop(&mut design, hull, other, Target::Slot(0), true),
            Outcome::Refused
        );
        let away = carried(slot::ENGINE, 2, 1, Source::Slot(0));
        assert_eq!(
            drop(&mut design, hull, away, Target::Away, true),
            Outcome::Removed
        );
        assert_eq!(design.slots[0].count, 0);
    }

    #[test]
    fn stacks_grow_only_with_the_same_part_and_move_between_slots() {
        let (hull, mut design) = destroyer();
        let weapon = slot::BEAM | slot::TORPEDO;
        let beam = carried(slot::BEAM, 1, 1, Source::List);
        let into = |slot| {
            hull.slots
                .iter()
                .position(|s| s.allowed == weapon && slot == 0)
        };
        let first = into(0).unwrap();
        assert_eq!(
            drop(&mut design, hull, beam, Target::Slot(first), true),
            Outcome::Placed
        );
        let mods = Mods {
            shift: true,
            ..Mods::default()
        };
        let four = beam.with_mods(mods);
        assert_eq!(four.count, 4);
        drop(&mut design, hull, four, Target::Slot(first), true);
        assert_eq!(design.slots[first].count, hull.slots[first].capacity.min(5));
        let torpedo = carried(slot::TORPEDO, 0, 1, Source::List);
        assert_eq!(
            drop(&mut design, hull, torpedo, Target::Slot(first), true),
            Outcome::Refused
        );
        let armor = carried(slot::ARMOR, 0, 1, Source::List);
        assert_eq!(
            drop(&mut design, hull, armor, Target::Slot(first), true),
            Outcome::Refused
        );
        let second = first + 1;
        let moved = carried(slot::BEAM, 1, 1, Source::Slot(first)).with_mods(Mods::default());
        assert_eq!(
            drop(&mut design, hull, moved, Target::Slot(second), true),
            Outcome::Placed
        );
        assert_eq!(
            (design.slots[first].count, design.slots[second].count),
            (hull.slots[first].capacity.min(5) - 1, 1)
        );
        assert_eq!(
            drop(&mut design, hull, moved, Target::Slot(first), false),
            Outcome::Same
        );
    }
}
