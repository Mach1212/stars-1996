//! How fast a computer player sends a fleet, and how it recognises a warship.
//!
//! Source: `IFindIdealWarp` (`1090:...`), `FMoveAiFleet` (`1090:3d0a`),
//! `FIsAiAttack` (`1090:4a72`) and `FIsTurinDroneAiAttack` (`1090:4b9a`).

use crate::components::{slot, ENGINES};
use crate::design::ShipDesign;

/// The highest warp the game will consider (`IFindIdealWarp` starts here).
pub const MAX_WARP: u8 = 10;

/// Fuel use at or above this is refused outright: the search walks down from
/// warp 10 until it finds a speed costing less than this (`1090:...` compares
/// against `0x79`).
pub const FUEL_LIMIT: i16 = 121;

/// Engines that will run at warp 10 — the three top drives and the two
/// ramscoops. Every other engine is held to warp 9.
const WARP_10_ENGINES: [i16; 5] = [7, 8, 9, 14, 15];

/// The two ramscoop engines, which are exempt from the fuel-economy back-off
/// because they refuel as they fly.
const RAMSCOOPS: [i16; 2] = [14, 15];

/// The warp the AI sends a fleet at.
///
/// Source: `IFindIdealWarp`. Starting from warp 10 it walks down to the first
/// speed the engine can sustain — fuel use below [`FUEL_LIMIT`] — and then
/// applies two adjustments:
///
/// - **Fuel economy.** If the fleet still burns fuel at that speed, and it is
///   not a ramscoop, it drops back to reach a speed the engine runs free at,
///   by up to three. This is why AI fleets so often travel one or two warp
///   below what their engine could manage.
/// - **The warp 10 rule.** Only the three top drives and the two ramscoops are
///   sent at warp 10; anything else is held to 9.
///
/// A design with no engine — a starbase — gives warp 0, and the whole fleet is
/// then held at 0.
///
/// `ignore_scoops` is the routine's second argument: set, it skips the fuel
/// economy back-off entirely.
///
/// Scouts and colonizers skip the back-off (18:4086 and 18:08c0).
#[must_use]
pub fn ideal_warp(designs: &[(&ShipDesign, i32)], ignore_scoops: bool) -> u8 {
    let mut warp = MAX_WARP;
    for (design, count) in designs {
        if *count <= 0 {
            continue;
        }
        // The design's engine, found the way the routine does: the first slot
        // in the engine category. A design without one is a starbase, and the
        // whole fleet is then held at warp 0.
        let Some(engine_id) = design
            .slots
            .iter()
            .find(|s| s.category == slot::ENGINE)
            .map(|s| s.item)
        else {
            return 0;
        };
        // 2:50a5 indexes the table, not the one-based component id.
        let Some(engine) = ENGINES.get(usize::from(engine_id)) else {
            continue;
        };
        let engine_id = i16::from(engine_id);

        while warp > 0 {
            let fuel = engine
                .fuel_used
                .get(usize::from(warp))
                .copied()
                .unwrap_or(i16::MAX);
            if fuel >= FUEL_LIMIT {
                warp -= 1;
                continue;
            }

            let ramscoop = RAMSCOOPS.contains(&engine_id);
            if fuel > 0 && !ignore_scoops && !ramscoop {
                let free_at =
                    |w: u8| -> bool { engine.fuel_used.get(usize::from(w)).copied() == Some(0) };
                if warp >= 5 && free_at(warp - 1) {
                    warp -= 1;
                } else if warp >= 6 && free_at(warp - 2) {
                    warp -= 2;
                } else if warp > 6 && free_at(warp - 3) {
                    // The decompilation reads this third test out of the ore
                    // cost array and off its end, into the fuel table that
                    // follows. With the two tests above stepping down one and
                    // two to reach a free speed, three is the only reading that
                    // fits the pattern.
                    warp -= 3;
                }
            }
            if warp == MAX_WARP && !WARP_10_ENGINES.contains(&engine_id) {
                warp = 9;
            }
            break;
        }
    }
    warp
}

// 18:5e0e truncates sqrt(mines) + 10.5, then squares it. Only the
// player's navigation view gets the extra ten light years.
fn avoidance_area(mines: i32) -> i64 {
    let mines = i64::from(mines.max(0));
    let radius = mines.isqrt();
    (radius + 10 + i64::from(mines > radius * (radius + 1))).pow(2)
}

/// The second speed decision, after the personality has assigned a leg
/// (18:12ba and 11:5650). A change here is a separate waypoint update.
pub(super) fn leg_warp(
    state: &crate::GameState,
    fleet: &crate::fleet::Fleet,
    rng: &mut crate::rng::Rng,
) -> Option<u8> {
    use crate::race::{lrt, Prt};
    let leg = fleet.waypoints.get(1)?;
    let player = usize::try_from(fleet.owner).ok()?;
    let race = &state.players[player].race;
    let designs = state.designs.get(player)?;
    if let Some(field) = state.minefields.iter().find(|m| {
        m.owner != fleet.owner
            && m.kind != 2
            && m.distance_squared(fleet.position) < avoidance_area(m.mines)
    }) {
        let safe = if field.kind == 1 {
            6
        } else {
            4 + u8::from(rng.random(10) >= 4)
        };
        return Some(safe + u8::from(race.prt() == Some(Prt::Ss)));
    }
    let stacks: Vec<_> = fleet
        .stacks
        .iter()
        .filter(|s| s.count > 0)
        .filter_map(|s| designs.get(usize::from(s.design)).map(|d| (d, s.count)))
        .collect();
    let cruise = ideal_warp(&stacks, false);
    let destination = state
        .planets
        .iter()
        .find(|p| p.position == Some(leg.position));
    let flat_out = matches!(
        leg.task,
        stars_formats::task::COLONIZE | stars_formats::task::SCRAP
    ) || stacks.iter().any(|(d, _)| {
        d.slots
            .iter()
            .any(|s| s.category == slot::SPECIAL_M && s.item < 2)
    }) || destination.is_some_and(|p| {
        // 11:58f4 reads the slot even without a base. Loading this
        // year's planet clears its base flag but need not replace the nibble.
        let slot = p
            .starbase_design
            .or_else(|| state.players[player].former_base_slots.get(&p.id).copied());
        p.owner == Some(fleet.owner)
            && designs
                .get(16 + usize::from(slot.unwrap_or(0)))
                .is_some_and(|d| d.hull_id != 32)
    });
    let dx = i64::from(leg.position.x) - i64::from(fleet.position.x);
    let dy = i64::from(leg.position.y) - i64::from(fleet.position.y);
    let square = dx * dx + dy * dy;
    let distance = i32::try_from(square.isqrt()).ok()?;
    let fuel_distance = distance + i32::from(i64::from(distance).pow(2) < square);
    let limit = if cruise >= 9 {
        cruise
    } else if flat_out {
        9
    } else {
        ideal_warp(&stacks, true).min(9)
    };
    let mut warp = limit;
    while warp > cruise {
        // 10:6aac takes the larger estimate: one burn for the entire
        // distance or separately rounded burns for each year's travel.
        let burn = |span| fleet.fuel_use(designs, warp, span, race.has_lrt(lrt::IFE));
        let year = i32::from(warp).pow(2);
        let full = fuel_distance / year;
        let yearly =
            i64::from(burn(year)) * i64::from(full) + i64::from(burn(fuel_distance % year));
        if yearly.max(i64::from(burn(fuel_distance))) <= i64::from(fleet.cargo.fuel) {
            break;
        }
        warp -= 1;
    }
    if leg.target_class != crate::fleet::grobj::FLEET {
        warp = u8::try_from(crate::movement::settle_warp(i16::from(warp), distance)).ok()?;
    }
    if (leg.target_class == crate::fleet::grobj::FLEET || distance > i32::from(warp).pow(2))
        && destination.is_some_and(|dst| {
            state
                .planets
                .iter()
                .find(|p| p.position == Some(fleet.position))
                .is_some_and(|src| {
                    crate::stargate::is_safe_leg(
                        fleet,
                        designs,
                        race.prt() == Some(Prt::It),
                        src,
                        dst,
                    )
                })
        })
    {
        return Some(11);
    }
    Some(warp)
}

/// Whether a fleet counts as a warship, by the hull of anything it carries.
///
/// Source: `FIsTurinDroneAiAttack` (`1090:4b9a`), the simpler of the two
/// tests: any design present whose hull index is 4 to 10.
#[must_use]
pub fn is_attack_fleet_simple(hulls: &[(u8, i32)]) -> bool {
    hulls
        .iter()
        .any(|(hull, count)| *count > 0 && (4..=10).contains(hull))
}

/// The hull index range every personality but Turindrone treats as a warship
/// outright (`1090:4a72`).
pub const ATTACK_HULLS: std::ops::RangeInclusive<u8> = 6..=10;

/// Hull 5 is a warship only if the design is actually armed; so are the two
/// special hulls 29 and 31, and then only when their maximum stat is under 500
/// (`WtMaxShdefStat`).
pub const CONDITIONAL_HULLS: [u8; 3] = [5, 29, 31];

#[cfg(test)]
mod tests {
    #[test]
    fn mine_avoidance_rounds_the_radius_before_padding() {
        assert_eq!(super::avoidance_area(908), 1600);
        assert_eq!(super::avoidance_area(930), 1600);
        assert_eq!(super::avoidance_area(931), 1681);
    }

    use super::*;

    /// Hull classification follows the ranges the two predicates test.
    #[test]
    fn a_warship_is_recognised_by_its_hull() {
        assert!(is_attack_fleet_simple(&[(4, 1)]));
        assert!(is_attack_fleet_simple(&[(10, 3)]));
        assert!(!is_attack_fleet_simple(&[(3, 5)]));
        assert!(!is_attack_fleet_simple(&[(11, 5)]));
        // A design with none aboard does not count.
        assert!(!is_attack_fleet_simple(&[(6, 0)]));
        assert!(ATTACK_HULLS.contains(&6) && !ATTACK_HULLS.contains(&5));
        assert!(CONDITIONAL_HULLS.contains(&5));
    }
}
