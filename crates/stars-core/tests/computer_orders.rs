//! Order records from 2.60i with the oracle's deterministic seed.
use stars_core::ai::orders::PlayerFiles;
use stars_core::{rng::Rng, GameState};
use stars_formats::{OrderLog, StarsFile, Universe};
use std::path::Path;

#[test]
fn a_meta_morph_name_uses_the_eight_choice_fallback_even_on_a_warship() {
    use stars_core::ai::parts::{names, pick_name};
    let mut actual = Rng::randomize(37);
    let mut expected = actual.clone();
    for _ in 0..16 {
        let index = usize::try_from(expected.random(8)).unwrap();
        assert_eq!(pick_name(31, &[], &mut actual), names::ZOMBIE[index]);
    }
}

fn opening(game: &str, players: usize) -> Option<OrderLog> {
    orders(game, "2401", players)
}

fn orders(game: &str, year: &str, players: usize) -> Option<OrderLog> {
    orders_at_skill(game, year, players, None)
}

fn orders_at_skill(game: &str, year: &str, players: usize, skill: Option<u8>) -> Option<OrderLog> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/games")
        .join(game)
        .join(year);
    if !folder.exists() {
        return None;
    }
    let read = |ext: &str| std::fs::read(folder.join(format!("Game.{ext}"))).unwrap();
    let universe = Universe::decode(&read("xy")).unwrap();
    let starbases = std::env::var_os("STARS_EXE").map(|path| {
        stars_core::ai::starbases::Catalogue::read(&std::fs::read(path).unwrap()).unwrap()
    });
    let (host, _) = GameState::from_file(&StarsFile::decode(&read("hst")).unwrap());
    let mut run = stars_core::ai::orders::OrderRun::with_host(Rng::DETERMINISTIC_TURN_SEED, &host);
    let mut log = None;
    for n in 1..=players {
        let mut control = host.players[n - 1].control;
        if let (Some(level), stars_core::ai::Control::Computer { skill_bits, .. }) =
            (skill, &mut control)
        {
            *skill_bits = level;
        }
        log = Some(
            PlayerFiles {
                starbases: starbases.as_ref(),
                universe: &universe,
                turn: &StarsFile::decode(&read(&format!("m{n}"))).unwrap(),
                history: Some(&StarsFile::decode(&read(&format!("h{n}"))).unwrap()),
                control,
            }
            .orders(&mut run)
            .unwrap(),
        );
    }
    log
}

#[test]
fn packet_targets_use_the_date_and_both_estimates_in_history() {
    use stars_core::ai::{AiPersonality, Control};
    use stars_formats::{DesignRecord, PlanetRecord};

    let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/games/all-computer-players/2425");
    if !folder.exists() {
        return;
    }
    let read = |ext: &str| std::fs::read(folder.join(format!("Game.{ext}"))).unwrap();
    let universe = Universe::decode(&read("xy")).unwrap();
    let mut turn = StarsFile::decode(&read("m1")).unwrap();
    let mut history = StarsFile::decode(&read("h1")).unwrap();
    // Seed 12345 passes the launch roll at planet 197 (18:4dc4).
    for b in &mut turn.blocks {
        if b.type_id == 26 {
            let mut d = DesignRecord::from_payload(&b.data).unwrap();
            if d.starbase && d.full_design && d.design_number == 2 {
                d.slots[0] = stars_formats::Slot {
                    category: stars_core::components::slot::SPECIAL_SB,
                    item_id: 12,
                    count: 1,
                };
                b.data = d.encode().unwrap();
            }
        } else if b.type_id == 13 {
            let mut p = PlanetRecord::decode(&b.data, 13).unwrap();
            if p.id == 197 {
                p.surface_minerals = Some(stars_formats::Minerals {
                    ironium: 6000,
                    boranium: 6000,
                    germanium: 6000,
                });
                b.data = p.encode();
            }
        }
    }
    let (index, mut target) = history
        .blocks
        .iter()
        .enumerate()
        .filter(|(_, b)| b.type_id == 14)
        .find_map(|(i, b)| {
            PlanetRecord::decode(&b.data, 14)
                .filter(|p| p.id == 191)
                .map(|p| (i, p))
        })
        .unwrap();
    target.owner = Some(1);
    for (year, defence, pop, fires) in [
        (23u16, 13, 750, true),
        (23, 14, 749, true),
        (23, 14, 750, false),
        (22, 13, 749, false),
    ] {
        target.trailing = year.to_le_bytes().to_vec();
        target.defense_guess = Some(defence);
        target.pop_guess = Some(pop * 400);
        history.blocks[index].data = target.encode();
        let log = PlayerFiles {
            universe: &universe,
            turn: &turn,
            history: Some(&history),
            starbases: None,
            control: Control::Computer {
                personality: Some(AiPersonality::TurinDrone),
                skill_bits: 2,
            },
        }
        .orders(&mut stars_core::ai::orders::OrderRun::new(12345))
        .unwrap();
        let route = log
            .records
            .iter()
            .filter_map(|r| r.as_planet_routing())
            .find(|r| r.planet_id == 197);
        assert_eq!(
            route.map(|r| (r.fling_target, r.fling_warp)),
            fires.then_some((192, 9)),
            "{year} {defence} {pop}"
        );
    }
}

#[test]
fn base_fitting_precedes_scout_retirement_and_supplies_its_header() {
    if std::env::var_os("STARS_EXE").is_none() {
        return;
    }
    for player in [4, 10, 13] {
        let Some(log) = orders_at_skill("all-computer-players", "2450", player, Some(2)) else {
            return;
        };
        let first = log.records[0].as_ship_design_change().unwrap();
        assert_eq!((first.mode, first.design_index), (1, 21));
        assert!(log.records[5].as_research().is_some());
        let retired = log.records[6].as_ship_design_change().unwrap();
        assert_eq!(
            (retired.mode, retired.design_index, retired.header_high),
            (0, 0, 5)
        );
    }
}

#[test]
fn macinti_settling_in_place_does_not_claim_a_destination() {
    if std::env::var_os("STARS_EXE").is_none() {
        return;
    }
    let Some(log) = orders_at_skill("all-computer-players", "2425", 15, Some(0)) else {
        return;
    };
    let colonies: Vec<_> = log
        .records
        .iter()
        .filter_map(|r| r.as_waypoint())
        .filter(|w| w.task == stars_formats::task::COLONIZE && w.target_id == 240)
        .map(|w| (w.fleet_id & 511, w.waypoint_index))
        .take(2)
        .collect();
    assert_eq!(colonies, [(5, 0), (6, 1)]);
}

#[test]
fn macinti_diverts_the_colonizer_and_loads_a_separate_hauler() {
    if std::env::var_os("STARS_EXE").is_none() {
        return;
    }
    let Some(log) = orders("all-computer-players", "2425", 15) else {
        return;
    };
    let leg = log.records[14].as_waypoint().unwrap();
    assert_eq!(
        (leg.grobj, leg.target_id, leg.valid_task),
        (8, 0x4008, false)
    );
    let transfer = log.records[16].as_cargo_transfer().unwrap();
    assert_eq!(
        (transfer.id1, transfer.id2, transfer.quantities),
        (7175, 254, vec![260])
    );
    let delivery = log.records[17].as_waypoint().unwrap();
    assert_eq!((delivery.target_id, delivery.task_data.len()), (298, 8));
}

#[test]
fn robotoid_lays_mines_for_five_years_and_repeats_for_five() {
    if std::env::var_os("STARS_EXE").is_none() {
        return;
    }
    let Some(log) = orders("no-random-events", "2450", 4) else {
        return;
    };
    let lay = log.records[12].as_waypoint().unwrap();
    assert_eq!(lay.task_data, [5, 0, 5]);
}

#[test]
fn cyber_inherits_the_previous_armada_threshold_and_meets_at_home() {
    if std::env::var_os("STARS_EXE").is_none() {
        return;
    }
    let Some(log) = orders("no-random-events", "2500", 11) else {
        return;
    };
    assert_eq!(
        log.records[1].record_type,
        stars_formats::LogRecordType::FleetOrderUpdate
    );
    assert_eq!(
        log.records[1].data,
        [1, 20, 0, 0, 206, 4, 39, 4, 0, 20, 96, 18, 144, 0, 34, 0, 112, 163, 185, 51, 168]
    );
}

#[test]
fn cyber_uses_the_last_free_picture_then_rolls_for_the_next_design() {
    if std::env::var_os("STARS_EXE").is_none() {
        return;
    }
    let Some(log) = orders("no-random-events", "2500", 12) else {
        return;
    };
    let pictures: Vec<_> = log.records[1..4]
        .iter()
        .map(|r| {
            let change = r.as_ship_design_change().unwrap();
            (change.design_index, change.design.unwrap().pic)
        })
        .collect();
    assert_eq!(pictures, [(11, 31), (10, 31), (13, 76)]);
}

#[test]
fn robotoid_keeps_warship_claims_out_of_the_mineral_search() {
    if std::env::var_os("STARS_EXE").is_none() {
        return;
    }
    let Some(log) = orders("no-random-events", "2500", 3) else {
        return;
    };
    assert_eq!(
        &log.records[6].data[..12],
        &[8, 4, 1, 0, 68, 4, 248, 4, 18, 0, 65, 17]
    );
    assert_eq!(
        &log.records[10].data[..12],
        &[3, 4, 1, 0, 29, 4, 246, 4, 8, 0, 64, 17]
    );
}

#[test]
fn robotoid_assigns_meta_morphs_and_loads_the_departing_armada() {
    if std::env::var_os("STARS_EXE").is_none() {
        return;
    }
    let Some(log) = orders("no-random-events", "2500", 4) else {
        return;
    };
    assert_eq!(log.records[18].data, [124, 0, 4, 40, 4, 0]);
    assert_eq!(
        log.records[72].data,
        [146, 6, 1, 0, 97, 5, 147, 6, 63, 0, 65, 17, 0, 0, 0, 0, 0, 16]
    );
    let load = log.records[77].as_cargo_transfer().unwrap();
    assert_eq!(
        (load.id1, load.id2, load.quantities),
        (0x629, 104, vec![422])
    );
    assert_eq!(
        &log.records[78].data[12..],
        &[0, 0, 0, 164, 251, 45, 144, 0, 137, 71]
    );
}

#[test]
fn turindrone_merges_before_retiring_designs_and_skips_the_shifted_fleet() {
    if std::env::var_os("STARS_EXE").is_none() {
        return;
    }
    let Some(log) = orders("all-computer-players", "2450", 1) else {
        return;
    };
    let base = log.records[0]
        .as_ship_design_change()
        .unwrap()
        .design
        .unwrap();
    assert_eq!(base.armor, Some(1900));
    let moves: Vec<_> = log
        .records
        .iter()
        .filter(|r| r.record_type == stars_formats::LogRecordType::FleetCargoXfer)
        .map(|r| {
            let x = r.as_cargo_transfer().unwrap();
            (x.id1, x.id2, x.items_mask)
        })
        .collect();
    assert_eq!(
        moves,
        [(5, 8, 1024), (5, 16, 1024), (5, 18, 1024), (13, 20, 1024)]
    );
    assert_eq!(log.records[10].as_ship_design_change().unwrap().mode, 0);
}

#[test]
fn macinti_budgets_orbital_mining_for_a_counted_destroyer_group() {
    if std::env::var_os("STARS_EXE").is_none() {
        return;
    }
    let Some(log) = orders("all-computer-players", "2450", 15) else {
        return;
    };
    assert_eq!(log.records[4].data, [42, 1, 2, 8, 4, 0, 3, 48, 4, 0]);
}

#[test]
fn cyber_return_leg_keeps_the_lookup_frame_before_the_pickup_order() {
    if std::env::var_os("STARS_EXE").is_none() {
        return;
    }
    let Some(log) = orders("no-random-events", "2450", 14) else {
        return;
    };
    let leg = log.records[13].as_waypoint().unwrap();
    assert_eq!((leg.fleet_id, leg.target_id), (0x1a3b, 79));
    assert_eq!(
        leg.task_data,
        [0xba, 0x93, 0x50, 5, 0x18, 1, 0x54, 0xa3, 0x96, 0x0d]
    );
    assert_eq!(log.records.len(), 38);
}

#[test]
fn cyber_returns_the_people_when_it_cannot_find_a_destination() {
    if std::env::var_os("STARS_EXE").is_none() {
        return;
    }
    let Some(log) = orders("no-random-events", "2450", 11) else {
        return;
    };
    let take = log.records[6].as_cargo_transfer().unwrap();
    let give = log.records[7].as_cargo_transfer().unwrap();
    assert_eq!((take.id1, take.id2, take.quantities), (5145, 39, vec![250]));
    assert_eq!((give.id1, give.id2, give.quantities), (39, 5145, vec![250]));
}

#[test]
fn cyber_aims_at_the_surveyed_planet_before_filling_the_queue() {
    if std::env::var_os("STARS_EXE").is_none() {
        return;
    }
    let Some(log) = orders("no-random-events", "2450", 13) else {
        return;
    };
    let route = log.records[56].as_planet_routing().unwrap();
    assert_eq!((route.planet_id, route.fling_target), (68, 85));
    assert_eq!(
        &log.records[57].data[..10],
        &[68, 0, 5, 60, 2, 0, 5, 56, 2, 0]
    );
}

#[test]
fn a_hauler_logs_each_salvaged_mineral_before_departing() {
    if std::env::var_os("STARS_EXE").is_none() {
        return;
    }
    let Some(log) = orders("no-random-events", "2450", 5) else {
        return;
    };
    for (index, mask, amount) in [(10, 1, 45), (11, 2, 104)] {
        let load = log.records[index].as_cargo_transfer().unwrap();
        assert_eq!(
            (load.id1, load.id2, load.items_mask, load.quantities),
            (2051, 0x2802, mask, vec![amount])
        );
    }
    assert_eq!(log.records[12].as_waypoint().unwrap().target_id, 36);
}

#[test]
fn a_reassigned_hauler_targets_salvage_and_interceptors_can_stay_put() {
    if std::env::var_os("STARS_EXE").is_none() {
        return;
    }
    let Some(log) = orders("no-random-events", "2450", 4) else {
        return;
    };
    let salvage = log.records[17].as_waypoint().unwrap();
    assert_eq!(
        (salvage.fleet_id, salvage.target_id, salvage.valid_task),
        (1585, 0x2200, false)
    );
    assert_eq!(salvage.task_data, [0, 16, 0, 16, 0, 16]);
    let intercept = log.records[19].as_waypoint().unwrap();
    assert_eq!(
        (
            intercept.fleet_id,
            intercept.waypoint_index,
            intercept.target_id
        ),
        (1579, 0, 1044)
    );
    assert_eq!(log.records[26].as_waypoint().unwrap().target_id, 3079);
    // Planet 58 can staff seven more mines after next year's growth.
    assert_eq!(&log.records[60].data[..6], &[58, 0, 7, 32, 2, 0]);
}

#[test]
fn salvage_selection_does_not_respeed_the_previous_hauler() {
    if std::env::var_os("STARS_EXE").is_none() {
        return;
    }
    let Some(log) = orders("no-random-events", "2450", 1) else {
        return;
    };
    let updates: Vec<_> = log
        .records
        .iter()
        .filter(|r| r.record_type == stars_formats::LogRecordType::FleetOrderUpdate)
        .map(|r| r.data[0])
        .collect();
    assert_eq!(updates, [23]);
    assert_eq!(log.records.len(), 12);
}

#[test]
fn turindrone_turns_off_research_at_a_small_colony() {
    let Some(log) = orders("all-computer-players", "2425", 1) else {
        return;
    };
    let route = log
        .records
        .iter()
        .find_map(|r| r.as_planet_routing())
        .unwrap();
    assert_eq!((route.planet_id, route.no_research), (165, true));
}

#[test]
fn a_new_owner_overrides_an_older_unoccupied_survey() {
    let Some(log) = orders("no-random-events", "2425", 7) else {
        return;
    };
    let drop = log.records[1].as_waypoint().unwrap();
    assert_eq!(
        (drop.target_id, drop.waypoint_index, drop.warp),
        (115, 0, 0)
    );
    assert_eq!(drop.task_data, [0, 0, 0, 0, 0, 0, 0, 32]);
    assert_eq!(log.records[3].as_waypoint().unwrap().target_id, 126);
}

#[test]
fn robotoid_assigns_a_hauler_after_colony_dispatch() {
    let Some(log) = orders("no-random-events", "2425", 2) else {
        return;
    };
    let plan = log.records[10].as_fleet_plan().unwrap();
    assert_eq!((plan.fleet_id, plan.plan), (534, 4));
    let transfer = log.records[11].as_cargo_transfer().unwrap();
    assert_eq!(
        (transfer.id1, transfer.id2, transfer.quantities),
        (534, 59, vec![250])
    );
    let leg = log.records[12].as_waypoint().unwrap();
    assert_eq!((leg.fleet_id, leg.target_id, leg.warp), (534, 67, 4));
}

#[test]
fn robotoid_resubmits_its_queue_after_dispatching_colonizers() {
    let Some(log) = orders("no-random-events", "2405", 1) else {
        return;
    };
    let queues: Vec<_> = log
        .records
        .iter()
        .enumerate()
        .filter_map(|(i, r)| {
            r.as_production_queue()
                .map(|q| (i, q.planet_id, q.items[0].item))
        })
        .collect();
    assert_eq!(queues, [(1, Some(48), 1), (10, Some(48), 8)]);
}

#[test]
fn adjacent_updates_to_the_same_queue_are_coalesced() {
    let Some(log) = orders("no-random-events", "2410", 5) else {
        return;
    };
    let queues: Vec<_> = log
        .records
        .iter()
        .filter_map(|r| r.as_production_queue())
        .collect();
    assert_eq!(queues.len(), 2);
    assert_eq!(queues[1].items.len(), 7);
}

#[test]
fn macinti_replaces_unused_stations_in_three_strengths() {
    if std::env::var_os("STARS_EXE").is_none() {
        return;
    }
    let Some(log) = opening("no-random-events", 16) else {
        return;
    };
    let changes: Vec<_> = log
        .records
        .iter()
        .filter_map(|r| r.as_ship_design_change())
        .collect();
    assert_eq!(changes.len(), 14);
    assert_eq!(changes[0].header_high, 3);
    let armor: Vec<_> = changes
        .iter()
        .filter_map(|c| c.design.as_ref()?.armor)
        .collect();
    assert_eq!(armor, [900, 900, 1300, 2100, 900, 1300, 2100]);
    assert_eq!(
        log.records
            .last()
            .unwrap()
            .as_production_queue()
            .unwrap()
            .planet_id,
        Some(22)
    );
}

#[test]
fn turindrone_scout_starts_at_quick_jump_speed() {
    let Some(log) = opening("all-computer-players", 1) else {
        return;
    };
    let scout = log.records[1].as_waypoint().unwrap();
    assert_eq!((scout.target_id, scout.warp), (202, 5));
    assert_eq!(
        log.records.len(),
        3,
        "the queued scouts consume this year's resources"
    );
}

#[test]
fn cyber_loads_the_colony_ship_before_departure() {
    let Some(log) = opening("no-random-events", 11) else {
        return;
    };
    let transfer = log.records[1].as_cargo_transfer().unwrap();
    assert_eq!(
        (transfer.id2, transfer.items_mask, transfer.quantities),
        (39, 8, vec![25])
    );
    let colony = log.records[2].as_waypoint().unwrap();
    assert_eq!(
        (colony.fleet_id, colony.task, colony.warp),
        (transfer.id1, stars_formats::task::COLONIZE, 6)
    );
    assert_eq!(log.records.len(), 4);
}

#[test]
fn automitron_creation_and_deletion_use_different_header_words() {
    let Some(log) = opening("all-computer-players", 14) else {
        return;
    };
    let headers: Vec<_> = log
        .records
        .iter()
        .filter_map(|r| r.as_ship_design_change())
        .map(|d| (d.mode, d.header_high))
        .collect();
    assert_eq!(headers, [(0, 0), (1, 3)]);
}

#[test]
fn automitron_replaces_the_colony_design_before_sending_the_scout() {
    let Some(log) = opening("no-random-events", 10) else {
        return;
    };
    let delete = log.records[1].as_ship_design_change().unwrap();
    assert_eq!((delete.design_index, delete.design), (1, None));
    let replacement = log.records[2].as_ship_design_change().unwrap();
    assert_eq!(
        (replacement.design_index, replacement.design.unwrap().armor),
        (1, Some(50))
    );
    let legs: Vec<_> = log
        .records
        .iter()
        .filter_map(|r| r.as_waypoint())
        .map(|w| (w.target_id, w.warp))
        .collect();
    assert_eq!(legs, [(62, 6), (62, 5)]);
}
