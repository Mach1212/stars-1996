//! Fleets: stacks of ships, what they carry, and where they are.
//!
//! A fleet is a group of ships of one player, made of *stacks* — some number
//! of one design each. Everything the simulation needs about it derives from
//! those stacks plus the designs they name.
//!
//! `stars_formats::FleetRecord` decodes fleets from `.hst`/`.mN` files; see
//! `docs/formats/fleet.md`.

use crate::design::ShipDesign;
use crate::movement::Point;

/// Some number of ships of one design. There may be none left of them: the
/// original keeps the damage of a design slot after its last ship is gone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShipStack {
    /// The owner's design slot this stack was built from.
    pub design: u8,
    /// How many ships.
    pub count: i32,
    /// Percentage of the stack that is damaged.
    pub damaged_pct: i32,
    /// Damage each of those carries, in 500ths of the design's armour.
    pub damage_pct: i32,
}

/// What a fleet is carrying, in kT except fuel (mg) and colonists (hundreds).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Cargo {
    /// Ironium, boranium, germanium.
    pub minerals: [i32; 3],
    /// Colonists, in units of 100.
    pub colonists: i32,
    /// Fuel.
    pub fuel: i32,
}

impl Cargo {
    /// Mass of the cargo, in kT. Fuel is massless in Stars!; colonists are
    /// not.
    #[must_use]
    pub fn mass(&self) -> i32 {
        self.minerals.iter().sum::<i32>() + self.colonists
    }
}

/// The `grobj` classes a waypoint's target can belong to.
///
/// These are the game's own `GrobjClass` bits, and the value stored in a
/// waypoint's high nibble is the class of whatever it landed on
/// (`FAddWayPoint`, `1058:7504`). They are also the bits
/// `FFindNearestObject` (`1038:4070`) is asked to search with.
pub mod grobj {
    /// A planet.
    pub const PLANET: u8 = 1;
    /// A fleet.
    pub const FLEET: u8 = 2;
    /// Nothing — a point in deep space, or one of the fleet's own waypoints.
    pub const POSITION: u8 = 4;
    /// A `THING`: a minefield, a packet, a wormhole or the Mystery Trader.
    pub const THING: u8 = 8;
}

/// A point a fleet is ordered to travel to, and how fast.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Waypoint {
    /// Where to go.
    pub position: Point,
    /// The planet or fleet it refers to, if any.
    pub target: Option<u16>,
    /// What kind of object [`Self::target`] names — one of [`grobj`]. The
    /// Merge task needs it: a bare id cannot say whether it means planet 7 or
    /// fleet 7.
    pub target_class: u8,
    /// What the file keeps beside the class
    /// ([`stars_formats::waypoint_flags`]). Nothing goes by the unknown ones.
    pub flags: u8,
    /// Warp factor for the leg **into** this waypoint.
    pub warp: u8,
    /// The task to perform on arrival, as stored. See
    /// [`stars_formats::task`] for the ids.
    ///
    /// Ongoing tasks such as Route and Patrol can remain on a reached waypoint.
    pub task: u8,
    /// A Transport task's per-cargo instructions, when the waypoint carries
    /// one.
    pub transport: Option<stars_formats::TransportTask>,
    /// The task's payload exactly as the file holds it — the ten bytes after
    /// the waypoint header, empty when there is no task.
    ///
    /// [`Self::transport`] is the decoded view of it for a Transport task. The
    /// Lay Minefield task uses the first word as a **countdown of years**, so
    /// the raw bytes have to survive a load and a save; every other task's
    /// payload is carried for the same reason.
    pub task_data: Vec<u8>,
}

/// Which way a fleet was flying, and how fast.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Heading {
    /// From where it set out to where it was bound, made shorter until neither
    /// part is over 127 light years.
    pub dx: i16,
    /// The same, down the map.
    pub dy: i16,
    /// The warp it flew at.
    pub warp: u8,
}

impl Heading {
    /// The heading of a flight, unless it goes nowhere.
    #[must_use]
    pub fn new(from: Point, to: Point, warp: u8) -> Option<Self> {
        let (mut dx, mut dy) = (to.x - from.x, to.y - from.y);
        while dx.abs() > 127 || dy.abs() > 127 {
            (dx, dy) = (dx / 2, dy / 2);
        }
        ((dx, dy) != (0, 0)).then_some(Self { dx, dy, warp })
    }
}

/// What a year has done to a fleet. Its record keeps this until the next year
/// does it again, and what is done before anything moves goes by it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Marks {
    /// It has not moved all year (`fHereAllTurn`), and so can lay mines, mine
    /// from orbit and serve others where it is.
    pub here_all_turn: bool,
    /// It fought, hit a mine or went through a stargate (`fNoHeal`), and mends
    /// nothing this year.
    pub no_heal: bool,
    /// It has bombed, or been caught in a minefield going off (`fBombed`).
    pub bombed: bool,
    /// There was no room for it in this year's battle (`fSkipped`), and it does
    /// nothing after it.
    pub skipped: bool,
    /// Its record counts its ships in bytes (`fByteCsh`). The original reads
    /// that bit into the one that says a fleet has finished its move
    /// (`fDone`), so a fleet that is gone before anything moves has finished if
    /// this is set, and never does otherwise.
    pub byte_counts: bool,
    /// It was scrapped, settled or given away this year (`fDead`). It no longer
    /// exists, but keeps all it had until the year ends, and orders to load and
    /// unload that are aimed at it still find that.
    pub gone: bool,
}

/// A fleet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fleet {
    /// Fleet id, unique per player.
    pub id: u16,
    /// Owning player.
    pub owner: i16,
    /// Where it is.
    pub position: Point,
    /// The planet it is orbiting, if any.
    pub orbiting: Option<u16>,
    /// The ships it is made of.
    pub stacks: Vec<ShipStack>,
    /// What it carries.
    pub cargo: Cargo,
    /// The battle plan it fights under.
    pub battle_plan: u8,
    /// Warp factor of its current leg, if it is moving.
    pub warp: Option<u8>,
    /// Ordered waypoints. The first is where the fleet is now; the second, if
    /// present, is where it is heading.
    pub waypoints: Vec<Waypoint>,
    /// The name the player gave the fleet, when they have renamed it.
    ///
    /// An unnamed fleet is shown as its design and number ("Long Range Scout
    /// #3"), which is why this is optional rather than always filled in.
    ///
    /// It is written to and read from a [`FLEET_NAME_BLOCK`] that follows the
    /// fleet's waypoints. No file in this repository's fixtures contains one —
    /// nobody renamed a fleet in any of the captured games — so the layout is
    /// recovered from the binary rather than fixture-verified; see that
    /// constant.
    pub name: Option<String>,
    /// Whether the fleet's waypoint orders repeat (`FLEET.fRepOrders`).
    ///
    /// A repeating fleet returns to its first waypoint once it reaches its
    /// last, which is how a freighter is set to shuttle back and forth
    /// indefinitely.
    pub repeat_orders: bool,
    /// What the year has done to it.
    pub marks: Marks,
    /// How it last flew this year (`FLEET.dirLong`), which is what others who
    /// see it are told.
    pub heading: Option<Heading>,
}

impl Fleet {
    /// Total ships in the fleet.
    #[must_use]
    pub fn ships(&self) -> i32 {
        self.stacks.iter().map(|s| s.count).sum()
    }

    /// Its owner and number in one word, as waypoints and battle recordings
    /// name a fleet.
    #[must_use]
    pub fn word(&self) -> u16 {
        (u16::try_from(self.owner).unwrap_or(0) << 9) | (self.id & 0x1ff)
    }

    /// The stack of a design slot, which is made if there is none. Stacks stand
    /// in the order of the slots, as the original goes through them.
    pub fn stack_mut(&mut self, design: u8) -> &mut ShipStack {
        let at = self.stacks.partition_point(|s| s.design < design);
        if self.stacks.get(at).is_none_or(|s| s.design != design) {
            let none = ShipStack {
                design,
                count: 0,
                damaged_pct: 0,
                damage_pct: 0,
            };
            self.stacks.insert(at, none);
        }
        &mut self.stacks[at]
    }

    /// Whether the fleet is gone. A jump through a gate can leave one with less
    /// than no ships ([`crate::stargate::jump`]), which goes on until the end of
    /// the year.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.marks.gone || self.stacks.iter().all(|s| s.count == 0)
    }

    /// Mass of the fleet in kT, given the designs its stacks name.
    ///
    /// This is the hulls and everything fitted, plus the cargo — which is what
    /// fuel use is charged against.
    #[must_use]
    pub fn mass(&self, designs: &[ShipDesign]) -> i32 {
        let hulls: i32 = self
            .stacks
            .iter()
            .map(|s| {
                designs
                    .get(usize::from(s.design))
                    .and_then(ShipDesign::mass)
                    .unwrap_or(0)
                    * s.count
            })
            .sum();
        hulls + self.cargo.mass()
    }

    /// The fleet's cloaking, in percent — `PctCloakFromLpfl`
    /// (`1080:2d5e`).
    ///
    /// Each design's points (`300` more for a Super Stealth race, and a
    /// starbase's Improved Starbases bonus does not apply here) are
    /// weighted by the mass of its ships, and the total is spread over the
    /// whole fleet's mass — the hulls, and the cargo too unless the race is
    /// Super Stealth (`MANUAL.PDF` p. 24-1: cargo counts against the cloak,
    /// and an uncloaked ship counts as cargo) — then read off
    /// [`crate::design::cloak_pct_of_points`]. The original's fall-back to
    /// floating point past 4,000 points or 500,000 kT is the same
    /// arithmetic in 64 bits here.
    #[must_use]
    pub fn cloak_pct(&self, designs: &[ShipDesign], race: &crate::race::Race) -> i32 {
        let stealth = race.prt() == Some(crate::race::Prt::Ss);
        let mut weighted: i64 = 0;
        let mut mass: i64 = 0;
        for stack in &self.stacks {
            if stack.count <= 0 {
                continue;
            }
            let Some(design) = designs.get(usize::from(stack.design)) else {
                continue;
            };
            let ships_mass = i64::from(stack.count) * i64::from(design.mass().unwrap_or(0));
            let mut points = i64::from(design.cloak_points());
            if stealth {
                points += 300;
            }
            weighted += points * ships_mass;
            mass += ships_mass;
        }
        if weighted == 0 {
            return 0;
        }
        if !stealth {
            mass += i64::from(self.cargo.mass());
        }
        if mass <= 0 {
            return 0;
        }
        crate::design::cloak_pct_of_points(weighted / mass)
    }

    /// Total cargo capacity, in kT.
    #[must_use]
    pub fn cargo_capacity(&self, designs: &[ShipDesign]) -> i32 {
        self.stacks
            .iter()
            .map(|s| {
                designs
                    .get(usize::from(s.design))
                    .and_then(ShipDesign::cargo_capacity)
                    .unwrap_or(0)
                    * s.count
            })
            .sum()
    }

    /// Total fuel capacity, in mg.
    #[must_use]
    pub fn fuel_capacity(&self, designs: &[ShipDesign]) -> i32 {
        self.stacks
            .iter()
            .map(|s| {
                designs
                    .get(usize::from(s.design))
                    .and_then(ShipDesign::fuel_capacity)
                    .unwrap_or(0)
                    * s.count
            })
            .sum()
    }

    /// Where the fleet is heading, and at what warp, if it has somewhere to go.
    #[must_use]
    pub fn next_leg(&self) -> Option<(Point, u8)> {
        let next = self.waypoints.get(1)?;
        (next.warp > 0).then_some((next.position, next.warp))
    }

    /// Fuel the fleet burns covering `distance` light years at `warp`.
    ///
    /// Source: `EstFuelUse` (`1050:9fe4`). The subtlety is the cargo: it is
    /// assigned to the **most fuel-efficient designs first**, filling each up
    /// to its capacity, so a fleet carries its load in whatever burns least to
    /// move it. Each design then burns
    /// `mass * engine figure * distance / 2000`, and the total is divided by
    /// ten, rounding up.
    ///
    /// Improved Fuel Efficiency cuts each engine's figure by 15% first.
    #[must_use]
    pub fn fuel_use(
        &self,
        designs: &[ShipDesign],
        warp: u8,
        distance: i32,
        improved_fuel_efficiency: bool,
    ) -> i32 {
        let tenths = self.fuel_tenths(designs, warp, distance, improved_fuel_efficiency);
        i32::try_from((tenths + 9) / 10).unwrap_or(i32::MAX)
    }

    /// The fuel of [`Fleet::fuel_use`] before it is rounded, in tenths.
    fn fuel_tenths(
        &self,
        designs: &[ShipDesign],
        warp: u8,
        distance: i32,
        improved_fuel_efficiency: bool,
    ) -> i64 {
        // Pair each stack with its engine's fuel figure at this warp; a stack
        // with no usable engine is treated as very thirsty, as the original
        // does.
        let mut stacks: Vec<(i64, &ShipStack, &ShipDesign)> = Vec::new();
        for stack in self.stacks.iter().filter(|s| s.count > 0) {
            let Some(design) = designs.get(usize::from(stack.design)) else {
                continue;
            };
            let engine = design.engine();
            let figure = engine.and_then(|e| e.fuel_used.get(usize::from(warp)));
            let figure = figure.map_or(99_999, |f| {
                let figure = i64::from(*f);
                let saved = if improved_fuel_efficiency { 15 } else { 0 };
                figure - figure * saved / 100
            });
            stacks.push((figure, stack, design));
        }
        // Cheapest to move first, and then in the order of the designs.
        stacks.sort_by_key(|(figure, stack, _)| (*figure, stack.design));

        let mut cargo_left = self.cargo.mass();
        let mut total = 0;
        for (figure, stack, design) in stacks {
            let capacity = design.cargo_capacity().unwrap_or(0) * stack.count;
            let carried = cargo_left.min(capacity);
            cargo_left -= carried;
            let mass =
                i64::from(carried) + i64::from(stack.count) * i64::from(design.mass().unwrap_or(0));
            let product = mass * figure * i64::from(distance);
            // Below 200 kT 2.60i multiplies in a signed long even with
            // the 99,999 missing-engine figure (10:662f, 10:6684).
            let product = if mass < 200 {
                i64::from(product as i32)
            } else {
                product
            };
            total += product / 2000;
        }
        total
    }

    /// How far the fleet could travel at `warp` on the fuel it has.
    #[must_use]
    pub fn fuel_range(
        &self,
        designs: &[ShipDesign],
        warp: u8,
        improved_fuel_efficiency: bool,
    ) -> i32 {
        // The original measures use over a nominal 1000 light years and scales.
        let per_1000 = self.fuel_tenths(designs, warp, 1000, improved_fuel_efficiency) / 10;
        let per_1000 = i32::try_from(per_1000).unwrap_or(i32::MAX);
        match per_1000 {
            0 => 1_000_000_000, // a ramscoop at a free warp
            _ => self.cargo.fuel.wrapping_mul(1000) / per_1000,
        }
    }

    /// What the fleet's ramscoops gather for each light year flown at `warp`
    /// (`LCalcFuelGainFromRamScoops`, `1038:56b8`).
    ///
    /// Per ship whose engine burns nothing at this warp: the engine count,
    /// plus twice it when the next warp is free too, three times for the one
    /// after and four for the one after that — the more headroom the scoop
    /// has, the more it gathers. Nothing above warp 8.
    #[must_use]
    pub fn ramscoop_rate(&self, designs: &[ShipDesign], warp: u8) -> i64 {
        if warp > 8 {
            return 0;
        }
        let mut per_ly: i64 = 0;
        for stack in self.stacks.iter().filter(|s| s.count > 0) {
            let Some(design) = designs.get(usize::from(stack.design)) else {
                continue;
            };
            let Some(slot) = design
                .slots
                .iter()
                .find(|s| s.is(crate::components::slot::ENGINE))
            else {
                continue;
            };
            let Some(engine) = crate::components::ENGINES.get(usize::from(slot.item)) else {
                continue;
            };
            let free = |w: u8| {
                engine
                    .fuel_used
                    .get(usize::from(w))
                    .is_some_and(|f| *f == 0)
            };
            let engines = i64::from(slot.count);
            let mut share = 0i64;
            if free(warp) {
                share += engines;
                if free(warp + 1) {
                    share += engines * 2;
                    if free(warp + 2) {
                        share += engines * 3;
                        if warp < 8 && free(warp + 3) {
                            share += engines * 4;
                        }
                    }
                }
            }
            per_ly += share * i64::from(stack.count);
        }
        per_ly
    }

    /// Whether any ship in the fleet carries a weapon.
    #[must_use]
    pub fn is_armed(&self, designs: &[ShipDesign]) -> bool {
        self.stacks.iter().any(|s| {
            s.count > 0
                && designs
                    .get(usize::from(s.design))
                    .is_some_and(ShipDesign::is_armed)
        })
    }
}

/// Which design a fleet is drawn as, and how many different ones it holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Primary {
    /// The owner's design slot whose picture stands for the fleet.
    pub design: usize,
    /// How many of the sixteen slots the fleet has any ships in, which is what
    /// the original counts to decide how many extra marks to draw beside the
    /// picture.
    pub distinct: usize,
}

/// The design whose picture stands for a fleet.
///
/// `IshdefPrimaryFromLpfl` (`1038:3e1c`) walks the sixteen design slots in
/// order and keeps the one with the most ships, comparing strictly — so a tie
/// stays with the slot that got there first.
///
/// There is one twist. When the design it has just chosen is a **fuel
/// transport** — hull 25 or 26 — its count is docked by one, which lowers the
/// bar the *following* slots have to clear. The effect is narrow and worth
/// stating exactly: a tanker **loses a tie** it would otherwise have won, and
/// nothing more. A tanker that is genuinely the most numerous ship still holds
/// the picture; a tanker merely level with the warships beside it does not.
///
/// Returns `None` for a fleet with no ships in it, which is what the
/// original's out-of-range `16` means.
#[must_use]
pub fn primary_design(fleet: &Fleet, designs: &[crate::design::ShipDesign]) -> Option<Primary> {
    let mut best: Option<usize> = None;
    let mut beat = 0i32;
    let mut distinct = 0;
    for slot in 0..16u8 {
        let count: i32 = fleet
            .stacks
            .iter()
            .filter(|stack| stack.design == slot)
            .map(|stack| stack.count)
            .sum();
        if count <= 0 {
            continue;
        }
        distinct += 1;
        if beat < count {
            best = Some(usize::from(slot));
            beat = count;
            // A tanker holds the picture less firmly than anything else.
            if designs
                .get(usize::from(slot))
                .is_some_and(crate::design::ShipDesign::is_fuel_transport)
            {
                beat -= 1;
            }
        }
    }
    best.map(|design| Primary { design, distinct })
}

/// What a player is told of the time a fleet takes to a waypoint (`CchGetETA`,
/// `1038:8a4e`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arrival {
    /// After so many years.
    Years(i32),
    /// A leg is flown at warp 0, or by a stargate that is not there.
    Never,
    /// A stargate on the way would damage the ships.
    Danger,
    /// A stargate on the way takes no cargo.
    Unload,
    /// A stargate on the way is somebody else's, or cannot be seen.
    Uncertain,
}

impl crate::GameState {
    /// The designs of a fleet's owner.
    fn designs_of(&self, fleet: &Fleet) -> &[ShipDesign] {
        let owner = usize::try_from(fleet.owner).ok();
        let designs = owner.and_then(|owner| self.designs.get(owner));
        designs.map_or(&[], Vec::as_slice)
    }

    /// The most fuel a fleet has used at any moment on its way to one of its
    /// waypoints (`LFuelUseToWaypoint`, `1038:5d4a`), which is what it needs in
    /// its tanks to get there. It fills up at its owner's starbases that have a
    /// dock, a leg of several years is paid year by year, and what ramscoops
    /// and fuel transports make in the years between is taken off.
    #[must_use]
    pub fn fuel_to_waypoint(&self, fleet: &Fleet, waypoint: usize) -> i32 {
        let designs = self.designs_of(fleet);
        let owner = usize::try_from(fleet.owner).ok();
        let race = owner
            .and_then(|owner| self.players.get(owner))
            .map(|p| &p.race);
        let efficient = race.is_some_and(|race| race.has_lrt(crate::race::lrt::IFE));
        let transports: i32 = fleet
            .stacks
            .iter()
            .filter(|s| {
                let design = designs.get(usize::from(s.design));
                design.is_some_and(ShipDesign::is_fuel_transport)
            })
            .map(|s| s.count * 200)
            .sum();
        let (mut most, mut used) = (0i64, 0i64);
        for leg in fleet.waypoints.windows(2).take(waypoint) {
            let (from, to) = (&leg[0], &leg[1]);
            let warp = i32::from(to.warp);
            let use_over =
                |distance: i32| i64::from(fleet.fuel_use(designs, to.warp, distance, efficient));
            let mut fuel = 0;
            if (1..=10).contains(&warp) {
                let apart = crate::movement::distance(from.position, to.position);
                #[allow(clippy::cast_possible_truncation)]
                let (whole, flown) = ((apart + 0.99999) as i32, (apart + 0.9999) as i32);
                #[allow(clippy::cast_possible_truncation)]
                let years = ((apart + 0.99999) / f64::from(warp * warp) + 0.9999) as i32;
                fuel = use_over(flown);
                if years > 1 {
                    let a_year = use_over(warp * warp);
                    let by_years =
                        a_year * i64::from(years - 1) + use_over(whole - warp * warp * (years - 1));
                    fuel = fuel.max(by_years);
                    let made = fleet.ramscoop_rate(designs, to.warp) * i64::from(warp * warp)
                        + i64::from(transports);
                    if made > 0 && a_year <= made {
                        fuel = a_year;
                    } else if made > 0 {
                        fuel = fuel.min((a_year - made) * i64::from(years - 1) + a_year);
                    }
                }
            }
            used += fuel;
            most = most.max(used);
            let planet = (to.target_class == grobj::PLANET)
                .then_some(to.target)
                .flatten()
                .and_then(|id| self.planets.iter().find(|p| u16::try_from(p.id) == Ok(id)));
            let dock = planet
                .filter(|p| p.owner == Some(fleet.owner))
                .and_then(|p| {
                    let hull = crate::production::starbase_hull(p, designs)?;
                    crate::components::hull(hull)
                });
            if dock.is_some_and(|hull| hull.cargo_max != 0) {
                used = 0;
            }
        }
        i32::try_from(most).unwrap_or(i32::MAX)
    }

    /// The warp the original gives a leg that the player draws on the map
    /// (`IWarpBestForWaypoint`, `1058:7a18`), for the waypoint the leg ends at,
    /// which is in the fleet's orders already. It starts from what the engines
    /// hold without strain. A fleet that goes to settle, to be scrapped, or to
    /// a planet that is the player's own or nobody's flies at warp 9 if its
    /// fuel lasts; elsewhere it keeps the pace of the leg before, and goes one
    /// faster only while the way takes less than a tenth of a tank that is
    /// still seven tenths full. Then it slows down as far as it can without
    /// arriving later, and takes the stargates where that is safe.
    #[must_use]
    pub fn best_warp(
        &self,
        fleet: &Fleet,
        waypoint: usize,
        known_empty: &dyn Fn(&crate::Planet) -> bool,
    ) -> u8 {
        use crate::components::slot;
        use crate::movement::{distance, ideal_warp, settle_warp};
        use crate::stargate::{gate_leg, GateLeg};
        use stars_formats::task::{COLONIZE, SCRAP};
        /// The Colonization Module and the Orbital Construction Module, the
        /// first two of [`crate::components::SPECIALS_M`].
        const SETTLERS: u8 = 1;

        let designs = self.designs_of(fleet);
        let ideal = ideal_warp(&fleet.stacks, designs, false);
        let before = waypoint.checked_sub(1);
        let leg = before.and_then(|before| fleet.waypoints.get(before..=waypoint));
        let Some([from, to]) = leg else {
            return u8::try_from(ideal).unwrap_or(0);
        };
        let settles = |stack: &ShipStack| {
            let design = designs.get(usize::from(stack.design));
            stack.count > 0
                && design.is_some_and(|design| {
                    let mut fitted = design.slots.iter().filter(|s| s.count > 0);
                    fitted.any(|s| s.category == slot::SPECIAL_M && s.item <= SETTLERS)
                })
        };
        let flat_out = matches!(to.task, COLONIZE | SCRAP) || fleet.stacks.iter().any(settles);
        let fuel = fleet.cargo.fuel;
        let mut warp = ideal;
        let mut settled = false;
        if ideal < 9 {
            let mut planets = self.planets.iter().chain(&self.known_planets);
            let planet = planets.find(|p| p.position == Some(to.position));
            let foreign = planet.is_none_or(|p| p.owner.is_some_and(|o| o != fleet.owner));
            if !flat_out && foreign {
                if waypoint > 1 && i16::from(from.warp) > warp && from.warp <= 10 {
                    warp = i16::from(from.warp);
                }
                let tank = fleet.fuel_capacity(designs);
                settled =
                    self.fuel_to_waypoint(fleet, waypoint) >= tank / 10 || fuel < tank * 7 / 10;
                if !settled {
                    warp += 1;
                }
            } else {
                warp = 9;
            }
            if !settled {
                let own = planet.filter(|p| p.owner == Some(fleet.owner));
                let base = own.and_then(|p| crate::production::starbase_hull(p, designs));
                let dock = base.and_then(crate::components::hull);
                let refuels = dock.is_some_and(|hull| hull.cargo_max != 0);
                let mut tried = fleet.clone();
                while warp > ideal {
                    tried.waypoints[waypoint].warp = u8::try_from(warp).unwrap_or(0);
                    let needed = self.fuel_to_waypoint(&tried, waypoint);
                    if needed <= fuel && (refuels || needed <= fuel / 2 || flat_out) {
                        break;
                    }
                    warp -= 1;
                }
            }
        }
        if warp > 1 && to.target_class != grobj::FLEET {
            #[allow(clippy::cast_possible_truncation)]
            let apart = distance(to.position, from.position) as i32;
            warp = settle_warp(warp, apart);
        }
        if gate_leg(self, fleet, from.position, to.position, known_empty) == GateLeg::Safe {
            return crate::stargate::WARP;
        }
        match u8::try_from(warp).unwrap_or(0) {
            12.. => 9,
            warp => warp,
        }
    }

    /// How long a fleet takes to one of its waypoints. `known_empty` says of a
    /// planet nobody owns whether the player has seen that this year, which
    /// rules a stargate out there.
    #[must_use]
    pub fn arrival(
        &self,
        fleet: &Fleet,
        waypoint: usize,
        known_empty: &dyn Fn(&crate::Planet) -> bool,
    ) -> Arrival {
        use crate::stargate::{gate_leg, GateLeg};
        let mut years = 0;
        for leg in fleet.waypoints.windows(2).take(waypoint) {
            let (from, to) = (leg[0].position, leg[1].position);
            #[allow(clippy::cast_possible_truncation)]
            let apart = crate::movement::distance(from, to) as i32;
            let warp = i32::from(leg[1].warp);
            let a_year = if warp <= 10 {
                warp * warp
            } else {
                match gate_leg(self, fleet, from, to, known_empty) {
                    GateLeg::Never => 0,
                    GateLeg::Safe => 8000,
                    GateLeg::Danger => return Arrival::Danger,
                    GateLeg::Unload => return Arrival::Unload,
                    GateLeg::Uncertain => return Arrival::Uncertain,
                }
            };
            if a_year == 0 {
                return Arrival::Never;
            }
            years += if a_year >= apart {
                1
            } else {
                (apart + a_year - 1) / a_year
            };
        }
        Arrival::Years(years)
    }

    /// How a message names a fleet that is about to be gone.
    pub(crate) fn fleet_name_word(&self, index: usize) -> i16 {
        let fleet = &self.fleets[index];
        let designs = usize::try_from(fleet.owner)
            .ok()
            .and_then(|o| self.designs.get(o))
            .map_or(&[][..], Vec::as_slice);
        let (design, mixed) = primary_design(fleet, designs).map_or((0, false), |main| {
            (u8::try_from(main.design).unwrap_or(0), main.distinct > 1)
        });
        crate::message::fleet_name_word(fleet.id, design, mixed)
    }

    /// Put a new fleet in its place: they are kept by owner and number, which
    /// is the order they do everything in (`LpflNew`). Returns where that is.
    pub(crate) fn add_fleet(&mut self, fleet: Fleet) -> usize {
        let index = self
            .fleets
            .partition_point(|f| (f.owner, f.id) < (fleet.owner, fleet.id));
        self.fleets.insert(index, fleet);
        index
    }

    /// Take a fleet out for good, so that its number is free again
    /// (`FDeleteFleet`). Orders aimed at it are aimed at what else is there: a
    /// fleet, its player's own before others, or the planet
    /// (`FleetOrdersChangeTarget`).
    pub(crate) fn delete_fleet(&mut self, index: usize) {
        let gone = self.fleets.remove(index);
        let here = |f: &&Fleet| f.position == gone.position;
        let mut there = self.fleets.iter().filter(here);
        let instead = there
            .clone()
            .find(|f| f.owner == gone.owner)
            .or_else(|| there.next())
            .map(|f| (grobj::FLEET, f.word()))
            .or_else(|| {
                let mut planets = self.planets.iter().chain(&self.known_planets);
                let planet = planets.find(|p| p.position == Some(gone.position))?;
                Some((grobj::PLANET, u16::try_from(planet.id).ok()?))
            });
        for fleet in &mut self.fleets {
            for (leg, waypoint) in fleet.waypoints.iter_mut().enumerate() {
                if waypoint.target_class == grobj::FLEET && waypoint.target == Some(gone.word()) {
                    let place = (grobj::POSITION, u16::try_from(leg).unwrap_or(0));
                    let (class, target) = instead.unwrap_or(place);
                    waypoint.target_class = class;
                    waypoint.target = Some(target);
                }
            }
        }
    }
}

/// `held × part ÷ whole`, which the original works out in whole numbers as long
/// as neither factor is over 45,000, and beyond that on the coprocessor as
/// `part ÷ whole × held`. Rounded twice to the 64 bits that keeps, a share that
/// comes out even can end up one short.
fn share_of(held: i64, part: i64, whole: i64) -> i64 {
    const LARGEST: i64 = 45_000;
    const SCALE: u32 = 96;
    if held <= LARGEST && part <= LARGEST {
        return held * part / whole;
    }
    let rounded = |value: u128, inexact: bool| {
        let bits = u128::BITS - value.leading_zeros();
        let excess = bits.saturating_sub(64);
        if excess == 0 {
            return value;
        }
        let (kept, rest) = (value >> excess, value & ((1 << excess) - 1));
        let half = 1 << (excess - 1);
        let up = rest > half || rest == half && (inexact || kept & 1 == 1);
        (kept + u128::from(up)) << excess
    };
    let [held, part, whole] = [held, part, whole].map(|n| u128::try_from(n).unwrap_or(0));
    let scaled = part << SCALE;
    let quotient = rounded(scaled / whole, !scaled.is_multiple_of(whole));
    i64::try_from(rounded(quotient * held, false) >> SCALE).unwrap_or(i64::MAX)
}

/// Share two fleets' cargo and fuel out after ships have passed between them.
///
/// `FleetTransferCargoBalance` (`1050:ae7d`), which the original runs on
/// every ship transfer — a split, a merge, a Split All, a stargate jump, a
/// minefield's toll — after the ship counts have changed and before the
/// cargo has. Each side gives up the share of what it carries that the
/// ships it **lost** made of its capacity: `fuel × lost tank ÷ tank` and
/// `cargo × lost hold ÷ hold`, the cargo spread over the four kinds in
/// proportion to what is aboard, with any rounding shortfall made up one
/// unit at a time from the first kind that still has some. A side that
/// gained ships gives nothing, so a split hands the new fleet its ships'
/// share and a merge pulls everything into the survivor.
///
/// `before` is each fleet's ship counts before the transfer, by design
/// slot. The damage the same routine rebalances is [`balance_damage`]'s
/// job, for the callers whose two fleets both live on.
pub fn balance_cargo(fleets: [&mut Fleet; 2], before: [&[ShipStack]; 2], designs: &[ShipDesign]) {
    let [a, b] = fleets;
    let mut delta = [[0i64; 5]; 2];
    for (side, (fleet, was)) in [(&*a, before[0]), (&*b, before[1])].into_iter().enumerate() {
        let (mut fuel_cap, mut fuel_lost, mut cargo_cap, mut cargo_lost) = (0i64, 0i64, 0i64, 0i64);
        for stack in was {
            let design = designs.get(usize::from(stack.design));
            let tank = i64::from(design.and_then(ShipDesign::fuel_capacity).unwrap_or(0));
            let hold = i64::from(design.and_then(ShipDesign::cargo_capacity).unwrap_or(0));
            let now = fleet
                .stacks
                .iter()
                .find(|s| s.design == stack.design)
                .map_or(0, |s| s.count);
            let lost = i64::from(stack.count - now);
            fuel_cap += i64::from(stack.count) * tank;
            cargo_cap += i64::from(stack.count) * hold;
            if lost > 0 {
                fuel_lost += lost * tank;
                cargo_lost += lost * hold;
            }
        }
        if fuel_cap != 0 {
            delta[side][4] -= share_of(i64::from(fleet.cargo.fuel), fuel_lost, fuel_cap);
        }
        if cargo_cap != 0 {
            let holds = [
                fleet.cargo.minerals[0],
                fleet.cargo.minerals[1],
                fleet.cargo.minerals[2],
                fleet.cargo.colonists,
            ];
            let total: i64 = holds.iter().map(|h| i64::from(*h)).sum();
            if total != 0 {
                let moving = share_of(total, cargo_lost, cargo_cap);
                let mut left = moving;
                for (kind, held) in holds.iter().enumerate() {
                    let part = share_of(i64::from(*held), moving, total).min(left);
                    delta[side][kind] -= part;
                    left -= part;
                }
                for (kind, held) in holds.iter().enumerate() {
                    if left <= 0 {
                        break;
                    }
                    if i64::from(*held) + delta[side][kind] > 0 {
                        delta[side][kind] -= 1;
                        left -= 1;
                    }
                }
            }
        }
    }
    // What one side sheds, the other takes.
    let net: Vec<i32> = (0..5)
        .map(|kind| i32::try_from(delta[0][kind] - delta[1][kind]).unwrap_or(0))
        .collect();
    for (fleet, sign) in [(a, 1), (b, -1)] {
        for (held, moved) in fleet.cargo.minerals.iter_mut().zip(&net) {
            *held += sign * moved;
        }
        fleet.cargo.colonists += sign * net[3];
        fleet.cargo.fuel += sign * net[4];
    }
}

/// Share a design's damage between two fleets after ships of it have
/// passed from one to the other — the other half of
/// `FleetTransferCargoBalance` (`1050:b2c0`–`bcf4`), run only when a
/// design's loss on one side is exactly the other's gain and neither
/// fleet is dead.
///
/// The damaged ships are counted on each side from `pctSh` of the count
/// before; as many of the giver's damaged ships as it gave — at most the
/// ships moved — go across. A taker with no damage of its own takes the
/// giver's damage figure (`pctDp`) as it is; one with damage already
/// averages the two, ship-weighted and rounded up. Each side's `pctSh` is
/// then its damaged ships over its ships now, rounded up, and a giver with none
/// left damaged has no damage at all. `before` is each fleet's stacks before
/// the transfer.
pub fn balance_damage(fleets: [&mut Fleet; 2], before: [&[ShipStack]; 2]) {
    let [a, b] = fleets;
    let designs: std::collections::BTreeSet<u8> = before[0]
        .iter()
        .chain(before[1])
        .chain(a.stacks.iter())
        .chain(b.stacks.iter())
        .map(|s| s.design)
        .collect();
    let was = |side: usize, design: u8| -> ShipStack {
        before[side]
            .iter()
            .find(|s| s.design == design)
            .copied()
            .unwrap_or(ShipStack {
                design,
                count: 0,
                damaged_pct: 0,
                damage_pct: 0,
            })
    };
    let ceil_pct = |damaged: i32, ships: i32| -> i32 {
        if ships < 1 {
            0
        } else {
            (damaged * 100 + ships - 1) / ships
        }
    };
    for design in designs {
        let now_a = a
            .stacks
            .iter()
            .find(|s| s.design == design)
            .map_or(0, |s| s.count);
        let now_b = b
            .stacks
            .iter()
            .find(|s| s.design == design)
            .map_or(0, |s| s.count);
        let (old_a, old_b) = (was(0, design), was(1, design));
        let loss = [old_a.count - now_a, old_b.count - now_b];
        if loss[0] != -loss[1] || loss[0] == 0 {
            continue;
        }
        let src = usize::from(loss[0] < 0);
        let (giver_old, taker_old) = if src == 0 {
            (old_a, old_b)
        } else {
            (old_b, old_a)
        };
        let moved_ships = loss[src];
        let damaged_src = if giver_old.count < 1 {
            0
        } else {
            giver_old.damaged_pct * giver_old.count / 100
        };
        let damaged_dst = if taker_old.count < 1 {
            0
        } else {
            taker_old.damaged_pct * taker_old.count / 100
        };
        let (giver, taker) = if src == 0 {
            (&mut *a, &mut *b)
        } else {
            (&mut *b, &mut *a)
        };
        if damaged_src == 0 && damaged_dst == 0 {
            continue;
        }
        let ships = |fleet: &Fleet| {
            let stack = fleet.stacks.iter().find(|s| s.design == design);
            stack.map_or(0, |s| s.count)
        };
        let (giver_now, taker_now) = (ships(giver), ships(taker));
        let moved = damaged_src.min(moved_ships);
        let taker = taker.stack_mut(design);
        taker.damaged_pct = ceil_pct(damaged_dst + moved, taker_now);
        if damaged_src == 0 {
            continue;
        }
        taker.damage_pct = if damaged_dst == 0 {
            giver_old.damage_pct
        } else {
            let sum = moved * giver_old.damage_pct + damaged_dst * taker_old.damage_pct;
            (sum + taker_now - 1) / taker_now
        };
        let giver = giver.stack_mut(design);
        if moved == damaged_src {
            (giver.damaged_pct, giver.damage_pct) = (0, 0);
        } else {
            giver.damaged_pct = ceil_pct(damaged_src - moved, giver_now);
        }
    }
}

#[cfg(test)]
mod primary_tests {
    use super::*;
    use crate::design::ShipDesign;

    fn design(hull_id: i16) -> ShipDesign {
        ShipDesign {
            hull_id,
            slots: Vec::new(),
            name: String::new(),
            picture: 0,
            stored_armor: 0,
            obsolete: false,
            designed: 0,
            built: 0,
            gift: false,
        }
    }

    fn fleet(stacks: &[(u8, i32)]) -> Fleet {
        Fleet {
            id: 1,
            owner: 0,
            position: Point::new(0, 0),
            orbiting: None,
            stacks: stacks
                .iter()
                .map(|(design, count)| ShipStack {
                    design: *design,
                    count: *count,
                    damaged_pct: 0,
                    damage_pct: 0,
                })
                .collect(),
            cargo: Cargo::default(),
            battle_plan: 0,
            warp: None,
            waypoints: Vec::new(),
            name: None,
            repeat_orders: false,
            marks: Default::default(),
            heading: None,
        }
    }

    /// The most numerous design holds the picture, and a tie goes to the
    /// earlier slot because the comparison is strict.
    #[test]
    fn the_commonest_design_holds_the_picture() {
        let designs = [design(4), design(6), design(9)];
        let f = fleet(&[(0, 3), (1, 7), (2, 2)]);
        let primary = primary_design(&f, &designs).expect("a design");
        assert_eq!(primary.design, 1);
        assert_eq!(primary.distinct, 3);

        let tie = fleet(&[(0, 5), (2, 5)]);
        assert_eq!(
            primary_design(&tie, &designs).map(|p| p.design),
            Some(0),
            "a tie stays with the first"
        );
    }

    /// A fuel transport loses a tie it would otherwise have won, because the
    /// original docks its count by one once it has been chosen. That is the
    /// whole of the rule: it is a tie-break, not a ban.
    #[test]
    fn a_tanker_loses_a_tie() {
        for tanker in [25, 26] {
            let designs = [design(tanker), design(10)];

            // Level with the dreadnoughts, the tanker gives way — where any
            // other design in slot 0 would have kept it.
            let level = fleet(&[(0, 6), (1, 6)]);
            assert_eq!(
                primary_design(&level, &designs).map(|p| p.design),
                Some(1),
                "hull {tanker} yields the tie"
            );
            let ordinary = [design(4), design(10)];
            assert_eq!(
                primary_design(&level, &ordinary).map(|p| p.design),
                Some(0),
                "where a freighter would have kept it"
            );

            // A single ship clear and it holds the picture: the decrement
            // costs it a tie and nothing more.
            let ahead = fleet(&[(0, 6), (1, 5)]);
            assert_eq!(
                primary_design(&ahead, &designs).map(|p| p.design),
                Some(0),
                "hull {tanker} keeps it when it really is the most numerous"
            );
        }
    }

    /// Ships that take 29,900 of a full 50,900 with them get one unit less, as
    /// they did in the original.
    #[test]
    fn a_big_share_is_rounded_like_the_coprocessor() {
        assert_eq!(share_of(50_900, 29_900, 50_900), 29_899);
        assert_eq!(share_of(45_000, 29_900, 45_000), 29_900);
        assert_eq!(share_of(100_000, 50_000, 100_000), 50_000);
        assert_eq!(share_of(100_000, 0, 100_000), 0);
    }

    /// A fleet with nothing in it has no picture.
    #[test]
    fn an_empty_fleet_has_no_primary() {
        let designs = [design(4)];
        assert_eq!(primary_design(&fleet(&[]), &designs), None);
        assert_eq!(primary_design(&fleet(&[(0, 0)]), &designs), None);
    }

    /// Damage follows the ships across a transfer
    /// (`FleetTransferCargoBalance`): the giver's damaged ships go first,
    /// a taker with damage of its own averages the two, and each side's
    /// damaged share is recounted over what it now holds.
    #[test]
    fn damage_follows_the_ships_across_a_transfer() {
        // Ten ships, half of them damaged at 100/500, give four away to a
        // fleet with none of that design.
        let mut giver = fleet(&[(0, 10)]);
        giver.stacks[0].damaged_pct = 50;
        giver.stacks[0].damage_pct = 100;
        let mut taker = fleet(&[]);
        let before = [giver.stacks.clone(), Vec::new()];
        giver.stacks[0].count = 6;
        taker.stacks.push(ShipStack {
            design: 0,
            count: 4,
            damaged_pct: 0,
            damage_pct: 0,
        });
        balance_damage([&mut giver, &mut taker], [&before[0], &before[1]]);
        // Five damaged; four went, all of them damaged: the taker is
        // wholly damaged at the giver's figure, the giver keeps one in six.
        assert_eq!(
            (taker.stacks[0].damaged_pct, taker.stacks[0].damage_pct),
            (100, 100)
        );
        assert_eq!(
            (giver.stacks[0].damaged_pct, giver.stacks[0].damage_pct),
            (17, 100)
        );

        // Both sides damaged: the taker's figure is the ship-weighted mean,
        // rounded up.
        let mut giver = fleet(&[(0, 4)]);
        giver.stacks[0].damaged_pct = 100;
        giver.stacks[0].damage_pct = 200;
        let mut taker = fleet(&[(0, 4)]);
        taker.stacks[0].damaged_pct = 50;
        taker.stacks[0].damage_pct = 100;
        let before = [giver.stacks.clone(), taker.stacks.clone()];
        giver.stacks[0].count = 2;
        taker.stacks[0].count = 6;
        balance_damage([&mut giver, &mut taker], [&before[0], &before[1]]);
        // Two damaged ships moved at 200, two there at 100: (400 + 200 + 5) / 6 = 100.
        assert_eq!(taker.stacks[0].damage_pct, 100);
        // Four damaged of six: 67%.
        assert_eq!(taker.stacks[0].damaged_pct, 67);
        // The giver's two remaining damaged ships of two: 100%.
        assert_eq!(giver.stacks[0].damaged_pct, 100);
    }
}
