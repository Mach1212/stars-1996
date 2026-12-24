//! Research: technology levels, what each level costs, and the annual advance.
//!
//! Source: `GetTechLevelCost` (`10d8:1dba`) and `UpdateResearchStatus`
//! (`10b8:80fe`) in `stars.2.7j.exe`, cross-checked against the reconstructed
//! NB09 C (`research.c`, `turn2.c`) and `MANUAL.PDF` pp. 8-5..8-6. Full
//! derivation in `docs/formulas/research.md`.

use crate::race::{lrt, Prt, Race, RaceStat};

/// The six technology fields, in the order they are stored.
pub const TECH_FIELDS: usize = 6;

/// The highest technology level the game allows.
pub const MAX_TECH_LEVEL: u8 = 26;

/// A technology field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum TechField {
    /// Energy.
    Energy = 0,
    /// Weapons.
    Weapons = 1,
    /// Propulsion.
    Propulsion = 2,
    /// Construction.
    Construction = 3,
    /// Electronics.
    Electronics = 4,
    /// Biotechnology.
    Biotechnology = 5,
}

impl TechField {
    /// The six fields, in the order the game lists them — which is also the
    /// order the Research dialog's radio buttons and the six research levels
    /// are in.
    pub const ALL: [TechField; TECH_FIELDS] = [
        TechField::Energy,
        TechField::Weapons,
        TechField::Propulsion,
        TechField::Construction,
        TechField::Electronics,
        TechField::Biotechnology,
    ];

    /// What the game calls it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            TechField::Energy => "Energy",
            TechField::Weapons => "Weapons",
            TechField::Propulsion => "Propulsion",
            TechField::Construction => "Construction",
            TechField::Electronics => "Electronics",
            TechField::Biotechnology => "Biotechnology",
        }
    }

    /// The short form the Technology Status box uses — `Ener:`, `Weap:` and
    /// so on (strings 91 to 96).
    #[must_use]
    pub fn short_name(self) -> &'static str {
        match self {
            TechField::Energy => "Ener",
            TechField::Weapons => "Weap",
            TechField::Propulsion => "Prop",
            TechField::Construction => "Const",
            TechField::Electronics => "Elect",
            TechField::Biotechnology => "Bio",
        }
    }
}

/// Base resource cost of reaching each technology level, before the
/// per-field and whole-empire adjustments.
///
/// Verified byte-for-byte against `rglTechCost` at `10d8:1d4e` in our binary.
/// The manual describes it as "increasing in a Fibonacci type series"
/// (p. 8-5), which holds up to about level 12 before the series flattens.
pub const TECH_LEVEL_COST: [i32; 27] = [
    0, 50, 80, 130, 210, 340, 550, 890, 1440, 2330, 3770, 6100, 9870, 13850, 18040, 22440, 27050,
    31870, 36900, 42140, 47590, 53250, 59120, 65200, 71490, 77990, 84700,
];

/// What a player wants to research after the current field completes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NextField {
    /// Switch to this specific field.
    Field(usize),
    /// Stay on the current field (stored as `6`).
    Same,
    /// Switch to whichever field is currently lowest (stored as `7`).
    Lowest,
}

impl NextField {
    /// Re-encode as the high nibble of the game's `iTechCur` byte.
    #[must_use]
    pub fn raw(self) -> u8 {
        match self {
            Self::Same => 6,
            Self::Lowest => 7,
            Self::Field(f) => u8::try_from(f).unwrap_or(0),
        }
    }

    /// Decode the high nibble of the game's `iTechCur` byte.
    #[must_use]
    pub fn from_raw(v: u8) -> Self {
        match v {
            6 => Self::Same,
            7 => Self::Lowest,
            f => Self::Field(usize::from(f).min(TECH_FIELDS - 1)),
        }
    }
}

/// A player's research state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Research {
    /// Current level in each field.
    pub levels: [u8; TECH_FIELDS],
    /// Resources accumulated toward the next level in each field.
    pub points: [i32; TECH_FIELDS],
    /// The field currently being researched.
    pub current_field: usize,
    /// What to research once the current field completes.
    pub next_field: NextField,
}

impl Default for Research {
    fn default() -> Self {
        Self {
            levels: [0; TECH_FIELDS],
            points: [0; TECH_FIELDS],
            current_field: 0,
            next_field: NextField::Same,
        }
    }
}

impl Research {
    /// Sum of all six levels, the quantity the "added cost of research" is
    /// charged against.
    #[must_use]
    pub fn total_levels(&self) -> i32 {
        self.levels.iter().map(|l| i32::from(*l)).sum()
    }
}

/// A technology breakthrough, reported so callers can message the player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Breakthrough {
    /// The field that advanced.
    pub field: usize,
    /// The level reached.
    pub level: u8,
    /// The field research carries on in afterwards — `iTechNext2` in
    /// `DoResearch`: the current field, unless it was this one that
    /// finished and the player had asked for another next.
    pub continues_in: usize,
}

/// The resource cost of reaching `level` in `field`.
///
/// Three things move the base table value:
///
/// * the **added cost of research** — 10 resources per level already held,
///   across every field, which is why researching everything costs the same in
///   the end (`MANUAL.PDF` p. 8-5);
/// * the race's per-field research setting — `0` costs 75% extra, `1` is
///   normal, `2` halves it;
/// * the game's "slower tech advances" option, which doubles everything.
#[must_use]
pub fn tech_level_cost(
    field: usize,
    level: u8,
    research: &Research,
    race: &Race,
    slow_tech: bool,
) -> i32 {
    let index = usize::from(level).min(TECH_LEVEL_COST.len() - 1);
    let mut cost = research.total_levels() * 10 + TECH_LEVEL_COST[index];

    // rsTechBonus1..6 are the six per-field research settings.
    let setting = race.attrs[RaceStat::TechBonus1 as usize + field];
    match setting.cmp(&1) {
        // Stored 0: cost * 2 - cost/4, i.e. 75% extra.
        std::cmp::Ordering::Less => cost = cost * 2 - (cost >> 2),
        // Stored 2: half price.
        std::cmp::Ordering::Greater => cost /= 2,
        std::cmp::Ordering::Equal => {}
    }

    if slow_tech {
        cost *= 2;
    }
    cost
}

/// What a player's research came to.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Advance {
    /// Every level gained, in the order they were.
    pub gained: Vec<Breakthrough>,
    /// What went into each field this year.
    pub spent: [i32; TECH_FIELDS],
}

/// One player's part of `UpdateResearchStatus` (`23:4c50` in 2.60i): put the
/// year's resources into the current field, if this is the year's research,
/// and gain every level a field has the points for.
///
/// Generalized Research splits the budget: half to the current field and 15%
/// of the whole to each of the other five (`MANUAL.PDF` p. 8-6). Note that
/// this means such a race spends 125% of its research budget in total, which
/// is deliberate — the trait buys breadth, and the 50% to the primary field is
/// the price.
///
/// A field goes up as far as its points reach before the next one is looked
/// at, which matters: each level gained anywhere adds to the cost of all. When
/// the current field gains a level and another was asked for next, what is
/// left moves there with it, and all six are looked at again. A field wanted
/// next is wanted once: after the change the research stays where it is.
///
/// With slow technology the points are kept at half their worth, and what does
/// not divide is rounded up. `limit` is the highest level there is, and a field
/// that has it keeps nothing of what is put in it.
pub fn advance_research(
    research: &mut Research,
    race: &Race,
    year: Option<i32>,
    slow_tech: bool,
    limit: u8,
) -> Advance {
    let mut advance = Advance::default();
    let mut year = year;
    let mut general = race.has_lrt(lrt::GENERALIZED_RESEARCH);
    let mut current = research.current_field.min(TECH_FIELDS - 1);
    let mut next = research.next_field;
    let kept = |points: i32| {
        if slow_tech {
            (points + 1) >> 1
        } else {
            points
        }
    };
    let mut again = true;
    while std::mem::take(&mut again) {
        for field in 0..TECH_FIELDS {
            let mut points = research.points[field];
            if slow_tech {
                points *= 2;
            }
            // The year's resources come in the current field's turn.
            let resources = if field == current { year.take() } else { None };
            if let Some(resources) = resources {
                let main = if general {
                    (resources + 1) / 2
                } else {
                    resources
                };
                points += main;
                advance.spent[field] += main;
                if std::mem::take(&mut general) {
                    let share = (resources * 3 + 19) / 20;
                    for other in (0..TECH_FIELDS).filter(|other| *other != field) {
                        research.points[other] += if slow_tech { share / 2 } else { share };
                        advance.spent[other] += share;
                    }
                    again = true;
                }
            }
            loop {
                let level = research.levels[field];
                if level >= limit {
                    break;
                }
                let cost = tech_level_cost(field, level + 1, research, race, slow_tech);
                if cost > points {
                    research.points[field] = kept(points);
                    break;
                }
                points -= cost;
                research.levels[field] += 1;
                if research.levels[field] == MAX_TECH_LEVEL && next == NextField::Same {
                    next = NextField::Lowest;
                }
                let goes_on = match next {
                    _ if field != current => None,
                    NextField::Same => None,
                    NextField::Field(wanted) => Some(wanted.min(TECH_FIELDS - 1)),
                    NextField::Lowest => Some(lowest_field(research)),
                };
                advance.gained.push(Breakthrough {
                    field,
                    level: research.levels[field],
                    continues_in: goes_on.unwrap_or(current),
                });
                if let Some(wanted) = goes_on {
                    if next != NextField::Lowest {
                        next = NextField::Same;
                        research.next_field = next;
                    }
                    current = wanted;
                    research.current_field = wanted;
                    research.points[field] = 0;
                    research.points[wanted] += kept(points);
                    again = true;
                    break;
                }
            }
        }
    }
    advance
}

/// The field with the lowest level, the first of them if there are several.
pub(crate) fn lowest_field(research: &Research) -> usize {
    (0..TECH_FIELDS)
        .min_by_key(|field| research.levels[*field])
        .unwrap_or(0)
}

/// What a Super Stealth race learns of everybody's research: half of an even
/// share of what went into each field this year, unless that is hardly
/// anything or there is nobody else.
#[must_use]
pub fn super_stealth_gain(
    race: &Race,
    field_spending: &[i32; TECH_FIELDS],
    living_players: i32,
) -> [i32; TECH_FIELDS] {
    if race.prt() != Some(Prt::Ss) || living_players <= 1 {
        return [0; TECH_FIELDS];
    }
    field_spending.map(|spent| {
        Some(spent / living_players / 2)
            .filter(|gain| *gain > 1)
            .unwrap_or(0)
    })
}

/// Pay for a level in one field, whatever has been spent on it already.
///
/// The Mystery Trader gives technology, and `DoThingInteractions`
/// (`1110:10e3`) does it by paying for it rather than by writing a level down:
/// it **doubles** what the field has already accumulated and adds what
/// `CostOfDevelopingItem` (`research.c`) says is still owed — the cost of the
/// next level less what is already spent. The two together come to exactly
/// `cost + spent`, so the level always lands and the player's part-finished
/// research survives it, which is the whole reason for the doubling. The level
/// itself comes when the points are next looked at ([`advance_research`]).
pub fn pay_for_level(research: &mut Research, race: &Race, slow_tech: bool, field: usize) {
    let field = field.min(TECH_FIELDS - 1);
    if research.levels[field] >= MAX_TECH_LEVEL {
        return;
    }
    let spent = research.points[field];
    let cost = tech_level_cost(field, research.levels[field] + 1, research, race, slow_tech);
    // `CostOfDevelopingItem` counts the spending twice over under "slower tech
    // advances", which is what costs such a game its part-finished level.
    let already = if slow_tech { spent * 2 } else { spent };
    research.points[field] = spent * 2 + (cost - already).max(0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn total_terraforming_is_not_told_of_terraforming_one_value() {
        let told = |race: &Race| {
            let benefits = expected_benefits(&crate::parts::Builder {
                race,
                levels: [4, 3, 3, 3, 3, 6],
                researching: 1,
                trader_parts: 0,
                starbase: false,
                tutorial: false,
                recycling: false,
            });
            let mut parts = benefits.iter();
            parts.any(|b| b.category == crate::components::slot::TERRA)
        };
        let mut race = Race::humanoid();
        assert!(told(&race), "radiation waits for weapons");
        race.lrt_bits |= 1 << crate::race::lrt::TT;
        assert!(!told(&race));
    }

    /// A level the Mystery Trader gives is paid for, not written down — and the
    /// payment is arranged so that part-finished research survives it.
    #[test]
    fn a_granted_level_keeps_what_was_already_spent() {
        let race = Race::humanoid();
        let mut research = Research::default();
        let cost = tech_level_cost(0, 1, &research, &race, false);
        // Half way to the first level in energy.
        research.points[0] = cost / 2;

        pay_for_level(&mut research, &race, false, 0);
        let gained = advance_research(&mut research, &race, None, false, MAX_TECH_LEVEL).gained;
        assert_eq!(gained.len(), 1);
        assert_eq!(research.levels[0], 1);
        // The half-level of progress is still there afterwards.
        assert_eq!(research.points[0], cost / 2);
    }

    /// Read off the Technology Browser of 2.60i, as a player at these levels sees it: the
    /// Temperature Terraforming 11, the Flux Capacitor, and what is within reach.
    #[test]
    fn a_part_costs_every_level_on_the_way_to_it() {
        let mut race = Race::humanoid();
        race.attrs[8..14].copy_from_slice(&[1, 2, 1, 2, 1, 0]);
        let research = Research {
            levels: [9, 14, 15, 16, 10, 4],
            points: [925, 0, 26_804, 0, 0, 0],
            ..Research::default()
        };
        let cost = |need| cost_of_developing(&need, &research, &race, false);
        assert_eq!(cost([10, 0, 0, 0, 0, 3]), Some(3525));
        assert_eq!(cost([14, 0, 0, 0, 8, 0]), Some(54_205));
        assert_eq!(cost([9, 14, 0, 0, 0, 0]), Some(0));
        assert_eq!(cost([27, 0, 0, 0, 0, 0]), None);
    }
}

/// What is still owed on the level being researched, or `None` at the top.
///
/// The dialog's `Resources needed to complete:` line — the level's cost less
/// what the field has already banked. A field at [`MAX_TECH_LEVEL`] reads
/// `Maxed Out` instead, which is the `None`.
///
/// Source: `DrawResearchDlg` (`10d8:090a`).
#[must_use]
pub fn remaining_cost(
    field: usize,
    research: &Research,
    race: &Race,
    slow_tech: bool,
) -> Option<i32> {
    let field = field.min(TECH_FIELDS - 1);
    let level = research.levels[field];
    if level >= MAX_TECH_LEVEL {
        return None;
    }
    let cost = tech_level_cost(field, level + 1, research, race, slow_tech);
    Some((cost - research.points[field]).max(0))
}

/// What it still costs to reach every level a part asks for, or `None` when it asks for a level
/// there is not.
///
/// Each level gained on the way makes the next dearer, in whatever field, so the fields are
/// taken in their order with the levels before them already counted. What a field has banked is
/// taken off its own share, twice over with slow advances, and never makes a share less than
/// nothing.
///
/// Source: `CostOfDevelopingItem` (`research.c`), which the Technology Browser's `Cost:` line
/// shows.
#[must_use]
pub fn cost_of_developing(
    need: &[i8; TECH_FIELDS],
    research: &Research,
    race: &Race,
    slow_tech: bool,
) -> Option<i32> {
    if need.iter().any(|level| *level > 26) {
        return None;
    }
    let mut reached = research.clone();
    let mut total = 0;
    for (field, level) in need.iter().enumerate() {
        let wanted = u8::try_from(*level).unwrap_or(0);
        if wanted <= reached.levels[field] {
            continue;
        }
        let banked = research.points[field];
        let mut owed = if slow_tech { -banked * 2 } else { -banked };
        while reached.levels[field] < wanted {
            let next = reached.levels[field] + 1;
            owed += tech_level_cost(field, next, &reached, race, slow_tech);
            reached.levels[field] = next;
        }
        total += owed.max(0);
    }
    Some(total)
}

/// How long the level being researched will take, in years.
///
/// `None` is the dialog's **Never**: nothing is being put aside for research,
/// so the level will not arrive. A level that is already paid for reads one
/// year.
///
/// A race with **Generalized Research** only sends half its budget to the
/// field it is studying, so only half counts toward this.
///
/// Source: `DrawResearchDlg`, which divides rounding **up**.
#[must_use]
pub fn years_to_next(remaining: i32, budget: i32, generalized: bool) -> Option<i32> {
    if remaining <= 0 {
        return Some(1);
    }
    if budget <= 0 {
        return None;
    }
    // Generalized Research spreads the budget over every field; half of it
    // reaches the one being studied.
    let toward = if generalized {
        budget - budget / 2
    } else {
        budget
    };
    if toward <= 0 {
        return None;
    }
    Some((remaining + toward - 1) / toward)
}

/// One thing a future level of research will bring.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Benefit {
    /// How many levels away it is: `1` is the level being researched now.
    ///
    /// The dialog groups these — the next level in green, the three after it
    /// in red, and everything further off in black — and gathers everything
    /// beyond nine levels into one last group.
    pub levels_away: i16,
    /// The component's category (see [`crate::components::slot`]).
    pub category: u16,
    /// Its index within that category.
    pub item: usize,
    /// What it is called.
    pub name: &'static str,
}

/// What the next levels of research will unlock — the dialog's **Expected
/// Research Benefits**.
///
/// `DrawResearchDlg` walks every component in every category, asks
/// `FLookupPart` how far away it is, and lists those between one and nine
/// levels off, nearest first. The distance is `TechStatus`' answer less one,
/// so a component one level away comes back as `1`; everything ten or more
/// levels off is reported as nine, which is the group the dialog draws last.
///
/// **It is a preview of one field**, the one `who` is researching: the dialog
/// sets the player's field to the choice that is on before it asks, and a
/// component that waits for any other field is not counted down
/// ([`crate::parts::tech_status`]).
///
/// A component the player's traits forbid outright never appears, however
/// close its technology is. Neither does, for a race with Total Terraforming,
/// terraforming of one of a planet's values alone, which comes after that
/// race's own.
#[must_use]
pub fn expected_benefits(who: &crate::parts::Builder<'_>) -> Vec<Benefit> {
    use crate::components::slot;
    use crate::parts::Availability;

    /// How far ahead the dialog looks before lumping the rest together.
    const HORIZON: i16 = 9;
    /// The first terraforming part for one of a planet's values alone.
    const ONE_VALUE: usize = 8;

    let who = *who;
    let total_terraforming = who.race.has_lrt(crate::race::lrt::TT);
    let mut out = Vec::new();
    for category in crate::parts::CATEGORY_ORDER.iter().copied().chain([
        slot::HULL,
        slot::SB_HULL,
        slot::PLANETARY,
    ]) {
        for item in 0.. {
            if total_terraforming && category == slot::TERRA && item == ONE_VALUE {
                break;
            }
            let away = match crate::parts::availability(&who, category, item) {
                Availability::Missing => break,
                // One level off in the field being studied.
                Availability::Nearly => 1,
                Availability::Levels(n) => n - 1,
                // Already buildable, or a trait forbids it outright.
                Availability::Available | Availability::Forbidden => continue,
                Availability::Far => continue,
            };
            if away < 1 {
                continue;
            }
            let Some(part) = crate::parts::part(category, item) else {
                continue;
            };
            out.push(Benefit {
                levels_away: away.min(HORIZON),
                category,
                item,
                name: part.name,
            });
        }
    }
    out.sort_by_key(|b| b.levels_away);
    out
}
