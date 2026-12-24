//! The walk of the Technology Browser.
//!
//! `BrowserDlg` (`10d8:1ed8`), reached with **F2**, shows one part at a time: a list of the kinds
//! of part, Prev and Next that go from part to part, and a box that keeps them to what the player
//! can build now. This is where it stands and where a press takes it; what it draws about a part
//! is the client's.
//!
//! See `docs/ui/technology-browser.md`.

use crate::components::slot;
use crate::parts::{availability, hidden, Availability, Builder};

/// The kinds of part in the order of the browser's list, below its first line, which stands for
/// all of them (`rggrbitBrParts`).
pub const KINDS: [u16; 16] = [
    slot::ARMOR,
    slot::BEAM,
    slot::BOMB,
    slot::SPECIAL_E,
    slot::ENGINE,
    slot::SPECIAL_M,
    slot::MINES,
    slot::MINING,
    slot::SPECIAL_SB,
    slot::PLANETARY,
    slot::SCANNER,
    slot::SHIELD,
    slot::HULL,
    slot::SB_HULL,
    slot::TERRA,
    slot::TORPEDO,
];

/// How many parts a press looks at before it gives up.
const TRIES: u32 = 351;
/// Where a walk backwards enters the kind before: past the last part of any kind, from where it
/// counts down to one there is.
const PAST_THE_LAST: u8 = 100;

/// Where the browser stands: on a kind of part and a number among them, which the original keeps
/// in a byte. A walk can leave it where the kind has no part, and then it shows none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    pub category: u16,
    pub item: u8,
    pub shown: bool,
}

impl Place {
    /// Where the browser opens: on the first armor.
    pub const FIRST: Self = Self {
        category: slot::ARMOR,
        item: 0,
        shown: true,
    };

    /// On a part somebody asked for, such as the one a message tells of.
    #[must_use]
    pub fn at(category: u16, item: usize) -> Self {
        Self {
            category,
            item: u8::try_from(item).unwrap_or(u8::MAX),
            shown: crate::parts::part(category, item).is_some(),
        }
    }

    /// The part it shows, if any.
    #[must_use]
    pub fn part(self) -> Option<(u16, usize)> {
        self.shown
            .then_some((self.category, usize::from(self.item)))
    }
}

/// A line of the list was chosen: the first part of its kind, or with `buildable_only` the first
/// the player can build. The first line, of all kinds, is the armors' too.
#[must_use]
pub fn choose(who: &Builder<'_>, line: usize, buildable_only: bool) -> Place {
    let category = KINDS[line.saturating_sub(1).min(KINDS.len() - 1)];
    let mut item = 0u8;
    loop {
        match availability(who, category, usize::from(item)) {
            Availability::Missing => {
                return Place {
                    category,
                    item,
                    shown: false,
                }
            }
            Availability::Available => break,
            _ if !buildable_only => break,
            _ => item = item.wrapping_add(1),
        }
    }
    Place {
        category,
        item,
        shown: true,
    }
}

/// Prev or Next was pressed. With `all`, the list's first line, the walk goes on into the next
/// kind and around; otherwise it stays within the kind it is in.
///
/// It stops at what the player can build, and without `buildable_only` at anything else but what
/// only the Mystery Trader has to give. A walk backwards enters a kind far past its last part and
/// counts down, and every number it tries is one of the [`TRIES`] a press has: with little to
/// build, Prev finds nothing where Next would have.
#[must_use]
pub fn step(
    who: &Builder<'_>,
    from: Place,
    all: bool,
    forward: bool,
    buildable_only: bool,
) -> Place {
    let Some(start) = KINDS.iter().position(|kind| *kind == from.category) else {
        return from;
    };
    let nothing = |kind: usize, item: u8| Place {
        category: KINDS[kind],
        item,
        shown: false,
    };
    let (mut kind, mut item, mut tries) = (start, from.item, 0);
    let mut found = Availability::Missing;
    loop {
        item = if forward {
            item.wrapping_add(1)
        } else {
            item.wrapping_sub(1)
        };
        if item == from.item && !all {
            break;
        }
        loop {
            if tries >= TRIES {
                return nothing(kind, item);
            }
            tries += 1;
            found = availability(who, KINDS[kind], usize::from(item));
            if found != Availability::Missing {
                break;
            }
            match (all, forward) {
                (true, true) => {
                    kind = (kind + 1) % KINDS.len();
                    item = 0;
                }
                (false, _) if item == 0 => return nothing(kind, item),
                (true, false) if item > PAST_THE_LAST => {
                    kind = (kind + KINDS.len() - 1) % KINDS.len();
                    item = PAST_THE_LAST;
                }
                (false, true) => item = 0,
                _ => break,
            }
        }
        let stops = match found {
            Availability::Available => true,
            Availability::Missing => false,
            _ if buildable_only => false,
            Availability::Forbidden => !hidden(who, KINDS[kind], usize::from(item)),
            _ => true,
        };
        if stops {
            break;
        }
    }
    if item == from.item && kind == start {
        // Around and back: it stays as it is when there is something to show.
        let here = availability(who, from.category, usize::from(item));
        let stays =
            !buildable_only || found == Availability::Available || here == Availability::Available;
        return if stays { from } else { nothing(kind, item) };
    }
    Place {
        category: KINDS[kind],
        item,
        shown: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::race::Race;

    fn builder(race: &Race, levels: [u8; 6]) -> Builder<'_> {
        Builder {
            race,
            levels,
            researching: 0,
            trader_parts: 0,
            starbase: false,
            tutorial: false,
            recycling: false,
        }
    }

    #[test]
    fn next_goes_through_every_part_but_the_traders_and_around() {
        let race = Race::humanoid();
        let who = builder(&race, [0; 6]);
        let mut place = Place::FIRST;
        let mut seen = vec![place];
        loop {
            place = step(&who, place, true, true, false);
            if place == Place::FIRST {
                break;
            }
            assert!(place.shown && !seen.contains(&place));
            seen.push(place);
        }
        // Twelve of the 239 parts are the Mystery Trader's.
        assert_eq!(seen.len(), 227);
        let kinds: Vec<u16> = seen.iter().map(|place| place.category).collect();
        let mut order = kinds.clone();
        order.dedup();
        assert_eq!(order, KINDS);
    }

    #[test]
    fn prev_enters_a_kind_at_its_last_part() {
        let race = Race::humanoid();
        let who = builder(&race, [0; 6]);
        let last = step(&who, Place::FIRST, true, false, false);
        assert_eq!(last, Place::at(slot::TORPEDO, 11));
        let within = step(&who, Place::FIRST, false, false, false);
        assert_eq!(within, Place::at(slot::ARMOR, 11));
        assert_eq!(step(&who, within, false, true, false), Place::FIRST);
    }

    #[test]
    fn prev_gives_up_where_next_finds_what_can_be_built() {
        let race = Race::humanoid();
        let who = builder(&race, [0; 6]);
        let next = step(&who, Place::FIRST, true, true, true);
        assert!(next.shown && next != Place::FIRST);
        let found = availability(&who, next.category, usize::from(next.item));
        assert_eq!(found, Availability::Available);
        // Backwards every kind costs a hundred tries and more, and few have anything to build.
        let mut place = Place::FIRST;
        let mut gave_up = false;
        for _ in 0..40 {
            place = step(&who, place, true, false, true);
            gave_up |= !place.shown;
        }
        assert!(gave_up);
    }

    #[test]
    fn a_line_of_the_list_shows_its_first_part_or_none() {
        let race = Race::humanoid();
        let who = builder(&race, [0; 6]);
        assert_eq!(choose(&who, 0, false), Place::FIRST);
        assert_eq!(choose(&who, 1, true), Place::FIRST);
        assert_eq!(choose(&who, 16, false), Place::at(slot::TORPEDO, 0));
        let orbital = choose(&who, 9, true);
        assert_eq!((orbital.category, orbital.shown), (slot::SPECIAL_SB, false));
        assert_eq!(
            usize::from(orbital.item),
            crate::components::SPECIALS_SB.len()
        );
    }
}
