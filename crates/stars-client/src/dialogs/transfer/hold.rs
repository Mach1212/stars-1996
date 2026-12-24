//! What the two sides of a cargo transfer hold, and what may pass between them.

use stars_core::orders::{CARGO_KINDS, COLONISTS, FUEL};

/// Ironium, boranium, germanium, colonists and fuel, as orders count them.
pub type Loads = [i32; CARGO_KINDS];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Holder {
    Planet,
    /// Deep space, where what was thrown away lies until the year ends.
    Space,
    /// A fleet with its tank and its hold. Only one whose ships are known gives or takes colonists.
    Fleet {
        tank: i32,
        hold: i32,
        known: bool,
    },
    /// A packet or salvage, which takes minerals up to its size.
    Shell(i32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Side {
    pub holder: Holder,
    pub has: Loads,
}

impl Side {
    /// How much of a kind it has to give.
    #[must_use]
    pub fn amount(&self, kind: usize) -> i32 {
        match self.holder {
            Holder::Planet | Holder::Space if kind == FUEL => 0,
            Holder::Shell(_) if kind >= COLONISTS => 0,
            _ => self.has[kind],
        }
    }

    /// How much more of a kind fits, which is less than nothing for a fleet with too much on board.
    fn room(&self, kind: usize) -> Option<i32> {
        let cargo: i32 = self.has[..FUEL].iter().sum();
        match self.holder {
            Holder::Planet | Holder::Space => None,
            Holder::Fleet { tank, .. } if kind == FUEL => Some(tank - self.has[FUEL]),
            Holder::Fleet { hold, .. } => Some(hold - cargo),
            Holder::Shell(size) => Some(size - self.has[..COLONISTS].iter().sum::<i32>()),
        }
    }

    /// Takes `change` of a kind, or gives it when that is below zero, and says how much it came to.
    pub fn change(&mut self, kind: usize, change: i32) -> i32 {
        let mut change = change.max(-self.has[kind]);
        match self.holder {
            Holder::Planet | Holder::Space if kind == FUEL => return 0,
            Holder::Shell(_) if kind >= COLONISTS => return 0,
            Holder::Fleet { known: false, .. } if kind == COLONISTS => change = 0,
            _ => {}
        }
        if let Some(room) = self.room(kind) {
            change = change.min(room);
        }
        self.has[kind] += change;
        change
    }
}

/// Moves up to `quantity` of a kind into the first side, or out of it when that is below zero, and
/// says how much the one that took it has more.
pub fn pass(sides: &mut [Side; 2], kind: usize, quantity: i32) -> i32 {
    let (giver, taker) = if quantity > 0 { (1, 0) } else { (0, 1) };
    let quantity = quantity.saturating_abs().min(sides[giver].amount(kind));
    if quantity == 0 {
        return 0;
    }
    let taken = sides[taker].change(kind, quantity);
    if taken != 0 {
        sides[giver].change(kind, -taken);
    }
    taken
}

/// Whether the arrow that moves a kind into `taker` has anything to do.
#[must_use]
pub fn can_pass(sides: &[Side; 2], kind: usize, taker: usize) -> bool {
    let left = sides[1 - taker].amount(kind);
    match sides[taker].holder {
        Holder::Planet if kind == FUEL => false,
        Holder::Fleet { .. } if left != 0 => sides[taker].room(kind) != Some(0),
        _ => left != 0,
    }
}

/// What a place in a gauge stands for: `at` pixels into one `width` wide that shows `full`.
#[must_use]
pub fn gauged(at: i32, width: i32, full: i32) -> i32 {
    at.wrapping_mul(full) / (width - 2).max(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use stars_core::orders::UNKNOWN_ROOM;

    const IRONIUM: usize = 0;

    fn fleet(has: Loads, tank: i32, hold: i32) -> Side {
        let known = true;
        Side {
            holder: Holder::Fleet { tank, hold, known },
            has,
        }
    }

    fn planet(has: Loads) -> Side {
        Side {
            holder: Holder::Planet,
            has,
        }
    }

    #[test]
    fn a_fleet_takes_what_fits_and_a_planet_gives_what_it_has() {
        let mut sides = [
            fleet([0, 0, 0, 90, 10], 100, 100),
            planet([7, 500, 0, 20, 0]),
        ];
        assert_eq!(pass(&mut sides, IRONIUM, 100), 7);
        assert_eq!(pass(&mut sides, 1, 100), 3);
        assert_eq!((sides[0].has, sides[1].has[1]), ([7, 3, 0, 90, 10], 497));
        assert_eq!(pass(&mut sides, COLONISTS, -1000), 90);
        assert_eq!(sides[1].has[COLONISTS], 110);
    }

    #[test]
    fn fuel_stays_off_planets_and_out_of_space() {
        let mut sides = [fleet([0, 0, 0, 0, 50], 100, 0), planet([0; 5])];
        assert_eq!(pass(&mut sides, FUEL, -10), 0);
        assert!(!can_pass(&sides, FUEL, 1));
        sides[1].holder = Holder::Space;
        assert_eq!(pass(&mut sides, FUEL, -10), 0);
        assert!(can_pass(&sides, FUEL, 1), "the arrow is there all the same");
    }

    #[test]
    fn a_fleet_of_unknown_ships_takes_minerals_but_no_colonists() {
        let known = false;
        let other = Holder::Fleet {
            tank: UNKNOWN_ROOM,
            hold: UNKNOWN_ROOM,
            known,
        };
        let mut sides = [
            fleet([10, 0, 0, 10, 10], 100, 100),
            Side {
                holder: other,
                has: [0; 5],
            },
        ];
        assert_eq!(pass(&mut sides, IRONIUM, -10), 10);
        assert_eq!(pass(&mut sides, FUEL, -10), 10);
        assert_eq!(pass(&mut sides, COLONISTS, -10), 0);
        assert!(can_pass(&sides, COLONISTS, 1));
        assert_eq!(sides[1].has, [10, 0, 0, 0, 10]);
    }

    #[test]
    fn a_packet_takes_back_minerals_up_to_its_size() {
        let mut sides = [
            fleet([0; 5], 0, 1000),
            Side {
                holder: Holder::Shell(60),
                has: [50, 5, 0, 0, 0],
            },
        ];
        assert_eq!(pass(&mut sides, IRONIUM, 50), 50);
        assert_eq!(pass(&mut sides, IRONIUM, -1000), 50);
        sides[0].has[COLONISTS] = 5;
        assert_eq!(pass(&mut sides, COLONISTS, -5), 0);
        sides[0].has[IRONIUM] = 30;
        assert_eq!(pass(&mut sides, IRONIUM, -30), 5);
        assert!(can_pass(&sides, IRONIUM, 1), "a full packet has its arrow");
    }

    #[test]
    fn arrows_are_dead_without_anything_to_give_or_room_to_take() {
        let sides = [fleet([5, 0, 0, 5, 0], 100, 10), planet([9, 0, 0, 9, 0])];
        assert!(!can_pass(&sides, IRONIUM, 0), "the hold is full");
        assert!(can_pass(&sides, IRONIUM, 1));
        assert!(!can_pass(&sides, 1, 1), "there is no boranium to put down");
    }

    #[test]
    fn a_gauge_is_read_from_its_frame_on() {
        assert_eq!(gauged(127, 129, 1100), 1100);
        assert_eq!(gauged(64, 129, 950), 478);
        assert_eq!(gauged(-3, 129, 950), -22);
    }
}
