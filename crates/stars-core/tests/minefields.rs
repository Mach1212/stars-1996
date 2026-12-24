//! The minefield subsystem, end to end through a generated turn.
//!
//! Laying is a waypoint task, so it runs where the original runs it — after
//! movement, in the same pass as remote mining — and what it produces is a
//! field that other players' fleets then have to fly around. See
//! `docs/formulas/minefields.md`.

use stars_core::components::slot;
use stars_core::design::{DesignSlot, ShipDesign};
use stars_core::fleet::{Cargo, Fleet, ShipStack, Waypoint};
use stars_core::minefield::Minefield;
use stars_core::movement::Point;
use stars_core::planet::Planet;
use stars_core::race::{Prt, Race};
use stars_core::{generate_turn, GameState, Player, Rng};

/// A one-player game with a minelayer sitting still, ordered to lay.
fn a_layer(years: u16, prt: Prt) -> GameState {
    let mut state = GameState::new(7);
    let mut race = Race::humanoid();
    race.attrs[stars_core::race::RaceStat::MajorAdv as usize] = prt as i16;
    state.players = vec![Player::new(race)];
    state.designs = vec![vec![ShipDesign {
        name: "Layer".to_string(),
        picture: 0,
        stored_armor: 0,
        obsolete: false,
        designed: 0,
        built: 0,
        gift: false,
        hull_id: 0,
        slots: vec![
            DesignSlot {
                category: slot::ENGINE,
                item: 1, // something that will actually fly
                count: 1,
            },
            DesignSlot {
                category: slot::MINES,
                item: 0, // Mine Dispenser 40
                count: 1,
            },
        ],
    }]];
    let mut planet = Planet::unowned(1);
    planet.owner = Some(0);
    planet.position = Some(Point::new(1000, 1000));
    planet.pop = 25_000;
    state.planets = vec![planet];

    state.fleets = vec![Fleet {
        name: None,
        repeat_orders: false,
        marks: Default::default(),
        heading: None,
        id: 1,
        owner: 0,
        position: Point::new(1000, 1000),
        orbiting: Some(1),
        stacks: vec![ShipStack {
            design: 0,
            count: 2,
            damaged_pct: 0,
            damage_pct: 0,
        }],
        cargo: Cargo::default(),
        battle_plan: 0,
        warp: None,
        waypoints: vec![Waypoint {
            position: Point::new(1000, 1000),
            target: Some(1),
            target_class: 1,
            flags: stars_formats::waypoint_flags::VALID_TASK,
            warp: 0,
            task: stars_formats::task::LAY_MINES,
            transport: None,
            task_data: years.to_le_bytes().to_vec(),
        }],
    }];
    state
}

/// Two ships with a Mine Dispenser 40 apiece lay eighty mines a year, into the
/// same field year after year.
#[test]
fn a_fleet_lays_mines_where_it_sits() {
    let mut state = a_layer(5, Prt::Joat);
    let mut rng = Rng::from_seeds(1, 2);

    let report = generate_turn(&mut state, &mut rng);
    assert_eq!(report.mines_laid, vec![(1, 0, 80)]);
    assert_eq!(state.minefields.len(), 1);
    assert_eq!(state.minefields[0].mines, 80);
    assert_eq!(state.minefields[0].owner, 0);
    assert_eq!(state.minefields[0].position, Point::new(1000, 1000));

    // A second year adds to the same field rather than starting another —
    // less the decay, which runs first: the fleet's own planet sits inside the
    // field, so it loses 2% + 4% a year, and never fewer than ten mines.
    let report = generate_turn(&mut state, &mut rng);
    assert_eq!(report.mines_laid, vec![(1, 0, 80)]);
    assert_eq!(report.mines_decayed, vec![(0, 0, 10)]);
    assert_eq!(state.minefields.len(), 1);
    assert_eq!(state.minefields[0].mines, 80 - 10 + 80);
    // "Indefinitely" is never spent.
    assert_eq!(
        state.fleets[0].waypoints[0].task,
        stars_formats::task::LAY_MINES
    );
}

#[test]
fn munitions_lay_standard_mines_and_layer_hulls_double_their_load() {
    // Field sizes from single-stack turns in 2.60i.
    for (hull, category, item, fitted, ships, kind, mines) in [
        (4, slot::BEAM, 18, 1, 3, 0, 120),
        (27, slot::MINES, 0, 2, 2, 0, 320),
        (28, slot::MINES, 4, 2, 3, 1, 600),
        (27, slot::MINES, 7, 2, 1, 2, 80),
        (28, slot::MINES, 3, 16, 30_000, 0, 100_000_000),
    ] {
        let mut state = a_layer(5, Prt::Sd);
        let design = &mut state.designs[0][0];
        design.hull_id = hull;
        design.slots[1] = DesignSlot {
            category,
            item,
            count: fitted,
        };
        state.fleets[0].stacks[0].count = ships;
        let report = generate_turn(&mut state, &mut Rng::from_seeds(1, 2));
        assert_eq!(
            report.mines_laid,
            [(1, kind, mines)],
            "hull {hull}, item {item}"
        );
    }
}

/// A countdown of years runs out and the order clears itself.
#[test]
fn a_counted_order_runs_out() {
    let mut state = a_layer(2, Prt::Joat);
    let mut rng = Rng::from_seeds(1, 2);

    generate_turn(&mut state, &mut rng);
    assert_eq!(&state.fleets[0].waypoints[0].task_data[0..2], &[1, 0]);
    generate_turn(&mut state, &mut rng);
    assert_eq!(&state.fleets[0].waypoints[0].task_data[0..2], &[0, 0]);
    // The next year finds a zero and gives up the order.
    generate_turn(&mut state, &mut rng);
    assert_eq!(state.fleets[0].waypoints[0].task, stars_formats::task::NONE);
    assert_eq!(
        state.minefields[0].mines,
        240 - 20,
        "three years of laying, less two years of decay"
    );
}

/// Everybody but Space Demolition has to sit still to lay: a fleet with a
/// lay order on the waypoint it stands at does not move at all
/// (`MoveFleets` holds a fleet whose current task is to lay), while a
/// Space Demolition fleet **on its way** to a waypoint with a lay order
/// lays as it goes, at half the rate.
#[test]
fn only_space_demolition_lays_on_the_move() {
    for (prt, expect) in [(Prt::Joat, 0), (Prt::Sd, 40)] {
        let mut state = a_layer(5, prt);
        // The lay order is on the leg's far end: a long one, at warp 6, so
        // the fleet is still under way when the laying comes round.
        let order = state.fleets[0].waypoints[0].clone();
        state.fleets[0].waypoints[0].task = 0;
        state.fleets[0].waypoints[0].task_data = Vec::new();
        state.fleets[0].waypoints.push(Waypoint {
            position: Point::new(1300, 1000),
            target: None,
            target_class: 0,
            flags: stars_formats::waypoint_flags::VALID_TASK,
            warp: 6,
            task: order.task,
            transport: None,
            task_data: order.task_data,
        });
        state.fleets[0].cargo.fuel = 1000;
        let mut rng = Rng::from_seeds(1, 2);
        let report = generate_turn(&mut state, &mut rng);
        assert!(
            report.moved.iter().any(|(_, d)| *d > 0),
            "the fleet flew this year"
        );
        let laid: i32 = report.mines_laid.iter().map(|(_, _, n)| n).sum();
        assert_eq!(laid, expect, "{prt:?} laying while moving");
        // And the Space Demolition fleet lays half of the eighty it would
        // standing still.
    }
}

/// A fleet crossing somebody else's field at speed is stopped and damaged.
#[test]
fn a_field_stops_a_fleet_that_flies_into_it() {
    let mut state = a_layer(5, Prt::Joat);
    // 2005 armour a ship, the hull's 25 and eleven Kelarium: the minimum's
    // thousand each is a little under half of it.
    state.designs[0][0].slots.push(DesignSlot {
        category: slot::ARMOR,
        item: 5,
        count: 11,
    });
    state.players.push(Player::new(Race::humanoid()));
    state.designs.push(state.designs[0].clone());
    // Player 1's field lies across player 0's course.
    state.minefields.push(Minefield {
        id: 0,
        owner: 1,
        position: Point::new(1100, 1000),
        mines: 10_000, // radius 100
        kind: 1,       // heavy: 500 a ship, and a 3% chance a light year at warp 9
        detonating: false,
        detected_by: 0,
        visible_to: 0,
        turn: 0,
    });
    // Send the fleet 200 light years east at warp 9, straight through it.
    let fleet = &mut state.fleets[0];
    fleet.waypoints[0].task = stars_formats::task::NONE;
    fleet.warp = Some(9);
    fleet.orbiting = None;
    fleet.cargo.fuel = 10_000;
    fleet.waypoints.push(Waypoint {
        position: Point::new(1200, 1000),
        target: None,
        target_class: 4,
        flags: stars_formats::waypoint_flags::VALID_TASK,
        warp: 9,
        task: stars_formats::task::NONE,
        transport: None,
        task_data: Vec::new(),
    });

    let mut rng = Rng::from_seeds(11, 22);
    let report = generate_turn(&mut state, &mut rng);
    // Eighty-one light years at warp 9 through a heavy field is a 3% roll a
    // light year, so a miss is under a ten-thousandth as likely as a hit; the
    // seed is fixed regardless.
    let hit = report
        .mine_hits
        .first()
        .expect("81 light years at warp 9 through a hundred-light-year field");
    assert_eq!(hit.1.field_owner, 1);
    assert_eq!(hit.1.kind, 1);
    assert_eq!(hit.1.damage, 2000, "two ships, so the minimum applies");
    assert_eq!(hit.1.ships_lost, 0);
    // It stopped where the mines caught it, short of its waypoint, its ships
    // all marked with nearly half their armour gone.
    assert!(state.fleets[0].position.x < 1200);
    assert_eq!(state.fleets[0].stacks[0].count, 2);
    assert_eq!(state.fleets[0].stacks[0].damaged_pct, 100);
    assert_eq!(state.fleets[0].stacks[0].damage_pct, 249);
    // Both owners hear of it.
    let ids: Vec<(usize, u16)> = state.messages.iter().map(|m| (m.player, m.id)).collect();
    assert!(
        ids.contains(&(0, stars_core::message::id::MINE_HIT)),
        "{ids:?}"
    );
    assert!(
        ids.contains(&(1, stars_core::message::id::YOUR_FIELD_HIT)),
        "{ids:?}"
    );
}

/// A fleet whose armour cannot take its share is destroyed, and the
/// minerals it carried are left as salvage where it was stopped.
#[test]
fn a_field_destroys_a_thin_skinned_fleet_and_leaves_its_cargo() {
    let mut state = a_layer(5, Prt::Joat);
    state.players.push(Player::new(Race::humanoid()));
    state.designs.push(state.designs[0].clone());
    state.minefields.push(Minefield {
        id: 0,
        owner: 1,
        position: Point::new(1100, 1000),
        mines: 10_000,
        kind: 1,
        detonating: false,
        detected_by: 0,
        visible_to: 0,
        turn: 0,
    });
    let fleet = &mut state.fleets[0];
    fleet.waypoints[0].task = stars_formats::task::NONE;
    fleet.warp = Some(9);
    fleet.orbiting = None;
    fleet.cargo.fuel = 10_000;
    fleet.cargo.minerals = [50, 0, 0];
    fleet.waypoints.push(Waypoint {
        position: Point::new(1200, 1000),
        target: None,
        target_class: 4,
        flags: stars_formats::waypoint_flags::VALID_TASK,
        warp: 9,
        task: stars_formats::task::NONE,
        transport: None,
        task_data: Vec::new(),
    });

    let mut rng = Rng::from_seeds(11, 22);
    let report = generate_turn(&mut state, &mut rng);
    let hit = report.mine_hits.first().expect("hit");
    assert_eq!(hit.1.ships_lost, 2);
    assert!(hit.1.fleet_destroyed);
    assert!(state.fleets.iter().all(|f| f.id != 1), "the fleet is gone");
    let salvage = state
        .packets
        .iter()
        .find(|p| p.warp == 0)
        .expect("its minerals lie where it was stopped");
    assert_eq!(salvage.minerals, [50, 0, 0]);
    assert!(salvage.position.x > 1000 && salvage.position.x < 1200);
    let ids: Vec<(usize, u16)> = state.messages.iter().map(|m| (m.player, m.id)).collect();
    assert!(
        ids.contains(&(0, stars_core::message::id::MINE_HIT_DESTROYED_SALVAGE)),
        "{ids:?}"
    );
    assert!(
        ids.contains(&(1, stars_core::message::id::YOUR_FIELD_DESTROYED_FLEET)),
        "{ids:?}"
    );
}

/// Where some of a fleet are lost to mines, the minerals of the others are left
/// behind. The share that went down with the dead is gone.
#[test]
fn a_mine_hit_leaves_what_the_survivors_carried() {
    let mut state = a_layer(5, Prt::Joat);
    state.players.push(Player::new(Race::humanoid()));
    state.designs.push(Vec::new());
    // A Small Freighter, which the minimum of the hit destroys, and a Medium
    // Freighter with 550 kT of Kelarium around it.
    let mut thin = state.designs[0][0].clone();
    thin.hull_id = 0;
    thin.slots.truncate(1);
    let mut stout = thin.clone();
    stout.hull_id = 1;
    stout.slots.push(DesignSlot {
        category: slot::ARMOR,
        item: 5,
        count: 11,
    });
    state.designs[0] = vec![thin, stout];
    state.minefields.push(Minefield {
        id: 0,
        owner: 1,
        position: Point::new(1100, 1000),
        mines: 10_000,
        kind: 1,
        detonating: false,
        detected_by: 0,
        visible_to: 0,
        turn: 0,
    });
    let fleet = &mut state.fleets[0];
    fleet.stacks = [0, 1]
        .map(|design| ShipStack {
            design,
            count: 1,
            damaged_pct: 0,
            damage_pct: 0,
        })
        .to_vec();
    fleet.orbiting = None;
    fleet.warp = Some(9);
    fleet.cargo.fuel = 10_000;
    fleet.cargo.minerals = [280, 0, 0];
    let mut leg = fleet.waypoints[0].clone();
    (leg.position, leg.target, leg.target_class) = (Point::new(1200, 1000), None, 4);
    (leg.warp, leg.task) = (9, stars_formats::task::NONE);
    fleet.waypoints[0].task = stars_formats::task::NONE;
    fleet.waypoints.push(leg);

    let report = generate_turn(&mut state, &mut Rng::from_seeds(11, 22));
    let hit = &report.mine_hits.first().expect("hit").1;
    assert_eq!((hit.ships_lost, hit.fleet_destroyed), (1, false));
    assert_eq!(state.fleets[0].cargo.minerals, [0; 3]);
    let salvage = state.packets.iter().find(|p| p.warp == 0);
    assert_eq!(salvage.map(|p| p.minerals), Some([210, 0, 0]));
}

/// A fleet with beam weapons sitting in somebody else's field clears mines
/// from it every year, and a field small enough goes altogether.
#[test]
fn a_beam_fleet_sweeps_the_field_it_sits_in() {
    // Four lasers apiece on two ships: range 1, ten damage, so 40 a ship.
    let sweep = 4 * 10 * 2;
    for (mines, expect_left) in [(5_000, Some(5_000 - 300 - sweep)), (60, None)] {
        let mut state = a_layer(5, Prt::Joat);
        state.fleets[0].waypoints[0].task = stars_formats::task::NONE;
        state.designs[0][0].slots.push(DesignSlot {
            category: slot::BEAM,
            item: 0, // Laser
            count: 4,
        });
        state.players.push(Player::new(Race::humanoid()));
        state.minefields.push(Minefield {
            id: 0,
            owner: 1,
            position: Point::new(1000, 1000), // right on top of the fleet
            mines,
            kind: 0,
            detonating: false,
            detected_by: 0,
            visible_to: 0,
            turn: 0,
        });

        let mut rng = Rng::from_seeds(1, 2);
        let report = generate_turn(&mut state, &mut rng);
        match expect_left {
            // Decay takes its 6% first, then the sweep takes its 80.
            Some(left) => {
                assert_eq!(state.minefields[0].mines, left);
                assert_eq!(report.mines_swept, vec![(0, 1, sweep)]);
                // The sweeper can see what it is standing in.
                assert_eq!(state.minefields[0].detected_by, 1);
            }
            // Sixty mines, less ten to decay, is less than the fleet sweeps.
            None => assert!(state.minefields.is_empty(), "swept away entirely"),
        }
    }
}

/// Your own fields, and a friend's, are left alone; an enemy's is swept.
#[test]
fn sweeping_leaves_friends_alone() {
    let sweep = 4 * 10 * 2;
    // A 400-mine field with a planet inside decays 6% before anything else.
    let decayed = 400 - 400 * 6 / 100;
    for (owner, relation, expect) in [(0, 0, decayed), (1, 1, decayed), (1, 2, decayed - sweep)] {
        let mut state = a_layer(5, Prt::Joat);
        state.fleets[0].waypoints[0].task = stars_formats::task::NONE;
        state.designs[0][0].slots.push(DesignSlot {
            category: slot::BEAM,
            item: 0,
            count: 4,
        });
        state.players.push(Player::new(Race::humanoid()));
        state.players[0].relations = vec![0, relation];
        state.minefields.push(Minefield {
            id: 0,
            owner,
            position: Point::new(1000, 1000),
            mines: 400,
            kind: 0,
            detonating: false,
            detected_by: 0,
            visible_to: 0,
            turn: 0,
        });

        let mut rng = Rng::from_seeds(1, 2);
        generate_turn(&mut state, &mut rng);
        assert_eq!(
            state.minefields[0].mines, expect,
            "field of player {owner}, regarded as {relation}"
        );
    }
}

/// A field armed to detonate goes off under everyone standing in it, without
/// anybody having to fly anywhere.
#[test]
fn an_armed_field_detonates() {
    let mut state = a_layer(5, Prt::Joat);
    state.fleets[0].waypoints[0].task = stars_formats::task::NONE;
    state.players.push(Player::new(Race::humanoid()));
    state.minefields.push(Minefield {
        id: 0,
        owner: 1,
        position: Point::new(1000, 1000),
        mines: 10_000,
        kind: 0,
        detonating: true,
        detected_by: 0,
        visible_to: 0,
        turn: 0,
    });

    let mut rng = Rng::from_seeds(1, 2);
    let report = generate_turn(&mut state, &mut rng);
    let hit = report.mine_hits.first().expect("the mines went off");
    assert_eq!(hit.1.field_owner, 1);
    assert_eq!(hit.1.damage, 500, "two ships, so the minimum applies");
    // An armed field decays 25 points faster than an unarmed one.
    assert_eq!(state.minefields[0].mines, 10_000 - 3_100);
}

#[test]
fn detonations_prevent_repairs_even_for_speed_bumps() {
    for (kind, damage, notice) in [
        (0, 62, stars_core::message::id::MINE_DETONATED_ON),
        (2, 0, stars_core::message::id::MINE_HIT_NO_DAMAGE),
    ] {
        let mut state = a_layer(5, Prt::Joat);
        state.designs[0][0].slots.push(DesignSlot {
            category: slot::ARMOR,
            item: 5,
            count: 11,
        });
        state.fleets[0].waypoints[0].task = stars_formats::task::NONE;
        state.players.push(Player::new(Race::humanoid()));
        state.minefields.push(Minefield {
            id: 0,
            owner: 1,
            position: state.fleets[0].position,
            mines: 900,
            kind,
            detonating: true,
            detected_by: 0,
            visible_to: 0,
            turn: 0,
        });
        generate_turn(&mut state, &mut Rng::from_seeds(11, 22));
        assert!(state.fleets[0].marks.no_heal);
        assert_eq!(state.fleets[0].stacks[0].damage_pct, damage);
        assert!(state.messages.iter().any(|m| m.id == notice));
    }
}
