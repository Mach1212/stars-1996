//! The Transport task, pass by pass.
//!
//! The `grTaskXfer` arm of `SatisfyOrders` (`10b0:686a`): four passes a
//! year, the odd ones unloading and the even ones loading, before and
//! after the fleets move; a task that cannot be finished holds the fleet
//! where it is. See `docs/formulas/waypoint-tasks.md`, *Transport*.

use stars_core::components::slot;
use stars_core::design::{DesignSlot, ShipDesign};
use stars_core::fleet::{Cargo, Fleet, ShipStack, Waypoint};
use stars_core::message::id;
use stars_core::movement::Point;
use stars_core::planet::Planet;
use stars_core::race::Race;
use stars_core::{generate_turn, GameState, Player, Rng};
use stars_formats::{task, ItemAction, TransportTask, XferAction};

const HOME: Point = Point { x: 1000, y: 1000 };
const AWAY: Point = Point { x: 1030, y: 1000 };

fn freighter() -> ShipDesign {
    ShipDesign {
        name: "Teamster".to_string(),
        picture: 0,
        stored_armor: 0,
        obsolete: false,
        designed: 0,
        built: 0,
        gift: false,
        // Medium Freighter: a 210 kT hold, a 450 mg tank.
        hull_id: 1,
        slots: vec![DesignSlot {
            category: slot::ENGINE,
            item: 3,
            count: 1,
        }],
    }
}

fn item(action: XferAction, quantity: u16) -> ItemAction {
    ItemAction { quantity, action }
}

fn nothing() -> ItemAction {
    item(XferAction::None, 0)
}

fn orders(items: [ItemAction; 5]) -> Option<TransportTask> {
    Some(TransportTask { items })
}

/// One player with a planet at home (1) and another (2) thirty light
/// years east, both theirs, and a freighter at home.
fn a_game() -> GameState {
    let mut state = GameState::new(11);
    state.players = vec![Player::new(Race::humanoid())];
    state.designs = vec![vec![freighter()]];
    let mut home = Planet::unowned(1);
    home.owner = Some(0);
    home.position = Some(HOME);
    home.pop = 1000;
    home.surface_min = [500, 400, 300];
    let mut away = Planet::unowned(2);
    away.owner = Some(0);
    away.position = Some(AWAY);
    away.pop = 100;
    away.surface_min = [0, 0, 0];
    state.planets = vec![home, away];
    state.fleets = vec![Fleet {
        name: None,
        repeat_orders: false,
        marks: Default::default(),
        heading: None,
        id: 1,
        owner: 0,
        position: HOME,
        orbiting: Some(1),
        stacks: vec![ShipStack {
            design: 0,
            count: 1,
            damaged_pct: 0,
            damage_pct: 0,
        }],
        cargo: Cargo {
            minerals: [0, 0, 0],
            colonists: 0,
            fuel: 450,
        },
        battle_plan: 0,
        warp: None,
        waypoints: vec![Waypoint {
            position: HOME,
            target: Some(1),
            target_class: 1,
            flags: stars_formats::waypoint_flags::VALID_TASK,
            warp: 0,
            task: 0,
            transport: None,
            task_data: Vec::new(),
        }],
    }];
    state
}

fn leg_to_away(warp: u8, job: u8, transport: Option<TransportTask>) -> Waypoint {
    Waypoint {
        position: AWAY,
        target: Some(2),
        target_class: 1,
        flags: stars_formats::waypoint_flags::VALID_TASK,
        warp,
        task: job,
        transport,
        task_data: Vec::new(),
    }
}

/// A task set at the waypoint the fleet already stands at runs before
/// the fleet moves: it loads at home in pass 2 and flies off with the
/// cargo, and the task is consumed.
#[test]
fn a_task_at_the_current_waypoint_runs_before_moving() {
    let mut state = a_game();
    let fleet = &mut state.fleets[0];
    fleet.waypoints[0].task = task::TRANSPORT;
    fleet.waypoints[0].transport = orders([
        item(XferAction::LoadExact, 100),
        nothing(),
        item(XferAction::LoadAll, 0),
        nothing(),
        nothing(),
    ]);
    fleet.waypoints.push(leg_to_away(6, task::NONE, None));
    generate_turn(&mut state, &mut Rng::randomize(1));

    let fleet = &state.fleets[0];
    assert_eq!(
        fleet.cargo.minerals,
        [100, 0, 110],
        "100 asked, the rest germanium"
    );
    assert_eq!(fleet.position, AWAY, "moved after loading");
    assert_eq!(fleet.waypoints.len(), 1);
    assert_eq!(fleet.waypoints[0].task, task::NONE);
    assert_eq!(state.planets[0].surface_min, [400, 400, 190]);
}

/// A task on the waypoint the fleet arrives at runs after the move:
/// unloading in pass 3, loading in pass 4.
#[test]
fn a_task_on_arrival_unloads_then_loads() {
    let mut state = a_game();
    state.fleets[0].cargo.minerals = [50, 0, 0];
    state.planets[1].surface_min = [0, 80, 0];
    state.fleets[0].waypoints.push(leg_to_away(
        6,
        task::TRANSPORT,
        orders([
            item(XferAction::UnloadAll, 0),
            item(XferAction::LoadAll, 0),
            nothing(),
            nothing(),
            nothing(),
        ]),
    ));
    generate_turn(&mut state, &mut Rng::randomize(1));

    let fleet = &state.fleets[0];
    assert_eq!(fleet.position, AWAY);
    assert_eq!(fleet.cargo.minerals, [0, 80, 0]);
    assert_eq!(state.planets[1].surface_min, [50, 0, 0]);
    assert_eq!(fleet.waypoints[0].task, task::NONE);
    let ids: Vec<u16> = state
        .messages
        .iter()
        .filter(|m| m.id == id::HAS_UNLOADED || m.id == id::HAS_LOADED)
        .map(|m| m.id)
        .collect();
    assert_eq!(ids, vec![id::HAS_UNLOADED, id::HAS_LOADED]);
}

/// "Wait for" a percentage the planet cannot yet fill: the fleet keeps the
/// task, does not move, and takes what it can each year until the hold
/// is full.
#[test]
fn a_wait_holds_the_fleet_until_the_hold_is_full() {
    let mut state = a_game();
    state.planets[0].surface_min = [80, 0, 0];
    let fleet = &mut state.fleets[0];
    fleet.waypoints[0].task = task::TRANSPORT;
    fleet.waypoints[0].transport = orders([
        item(XferAction::WaitPercent, 100),
        nothing(),
        nothing(),
        nothing(),
        nothing(),
    ]);
    fleet.waypoints.push(leg_to_away(6, task::NONE, None));

    generate_turn(&mut state, &mut Rng::randomize(1));
    let fleet = &state.fleets[0];
    assert_eq!(fleet.position, HOME, "waiting");
    assert_eq!(fleet.waypoints[0].task, task::TRANSPORT, "the task stays");
    assert_eq!(fleet.cargo.minerals[0], 80, "took what there was");

    // Enough turns up: the hold fills to 210 and the fleet goes.
    state.planets[0].surface_min[0] = 500;
    generate_turn(&mut state, &mut Rng::randomize(2));
    let fleet = &state.fleets[0];
    assert_eq!(fleet.cargo.minerals[0], 210);
    assert_eq!(fleet.position, AWAY);
}

/// Loading from a planet that is not yours waits through the year and is
/// given up on the last pass with a message, even with a Robber Baron.
#[test]
fn loading_from_somebody_elses_planet_is_refused() {
    let mut state = a_game();
    state.players.push(Player::new(Race::humanoid()));
    state.designs.push(Vec::new());
    state.planets[0].owner = Some(1);
    let fleet = &mut state.fleets[0];
    fleet.waypoints[0].task = task::TRANSPORT;
    fleet.waypoints[0].transport = orders([
        item(XferAction::LoadAll, 0),
        nothing(),
        nothing(),
        nothing(),
        nothing(),
    ]);
    generate_turn(&mut state, &mut Rng::randomize(1));
    assert_eq!(state.fleets[0].cargo.minerals, [0, 0, 0]);
    assert_eq!(state.fleets[0].waypoints[0].task, task::NONE, "given up");
    let told: Vec<_> = state
        .messages
        .iter()
        .filter(|m| m.id == id::LOAD_NOT_YOUR_PLANET)
        .collect();
    assert_eq!(told.len(), 1, "{:?}", state.messages);
    assert_eq!(told[0].params, vec![1, 0]);

    let mut state = a_game();
    state.players.push(Player::new(Race::humanoid()));
    state.designs.push(Vec::new());
    state.planets[0].owner = Some(1);
    state.designs[0][0].slots.push(DesignSlot {
        category: slot::SCANNER,
        item: stars_core::transport::ROBBER_BARON,
        count: 1,
    });
    let fleet = &mut state.fleets[0];
    fleet.waypoints[0].task = task::TRANSPORT;
    fleet.waypoints[0].transport = orders([
        item(XferAction::LoadExact, 100),
        nothing(),
        nothing(),
        nothing(),
        nothing(),
    ]);
    generate_turn(&mut state, &mut Rng::randomize(1));
    assert_eq!(state.fleets[0].cargo.minerals, [0; 3]);
    assert_eq!(state.planets[0].surface_min[0], 500);
    assert!(state
        .messages
        .iter()
        .any(|m| m.id == id::LOAD_NOT_YOUR_PLANET));

    // Direct cargo orders, unlike automatic waypoint loads, do take it.
    let mut log = stars_formats::OrderLog::new(0, [0; 11]);
    log.records.push(stars_formats::LogRecord::cargo(
        &stars_formats::CargoTransfer {
            id1: 1,
            id2: 1,
            grobj1: stars_core::fleet::grobj::FLEET,
            grobj2: stars_core::fleet::grobj::PLANET,
            items_mask: 1,
            quantities: vec![100],
            quantity_bytes: Vec::new(),
        },
    ));
    stars_core::replay::replay_logs(&mut state, &[(0, log)]);
    assert_eq!(state.fleets[0].cargo.minerals, [100, 0, 0], "robbed");
    assert_eq!(state.planets[0].surface_min[0], 400);
}

/// Colonists unloaded onto an empty planet die; the task is cancelled
/// and the player told to colonise first.
#[test]
fn colonists_cannot_be_unloaded_onto_an_empty_planet() {
    let mut state = a_game();
    state.planets[1].owner = None;
    state.planets[1].pop = 0;
    state.fleets[0].cargo.colonists = 100;
    state.fleets[0].waypoints.push(leg_to_away(
        6,
        task::TRANSPORT,
        orders([
            nothing(),
            nothing(),
            nothing(),
            item(XferAction::UnloadAll, 0),
            nothing(),
        ]),
    ));
    generate_turn(&mut state, &mut Rng::randomize(1));
    assert_eq!(state.fleets[0].cargo.colonists, 100, "kept aboard");
    assert_eq!(state.planets[1].owner, None);
    assert_eq!(state.fleets[0].waypoints[0].task, task::NONE);
    assert!(state
        .messages
        .iter()
        .any(|m| m.id == id::BEAM_DOWN_UNINHABITED));
}

/// "Set amount to" tops the hold up to the figure, or empties it down to
/// it, and never asks for what the planet has not got without saying so.
#[test]
fn set_amount_tops_up_or_empties_down() {
    let mut state = a_game();
    state.fleets[0].cargo.minerals = [30, 150, 0];
    state.planets[0].surface_min = [40, 0, 0];
    let fleet = &mut state.fleets[0];
    fleet.waypoints[0].task = task::TRANSPORT;
    fleet.waypoints[0].transport = orders([
        item(XferAction::SetAmount, 100),
        item(XferAction::SetAmount, 50),
        nothing(),
        nothing(),
        nothing(),
    ]);
    generate_turn(&mut state, &mut Rng::randomize(1));
    let fleet = &state.fleets[0];
    // Ironium: wanted 70 more, the planet had 40.
    assert_eq!(fleet.cargo.minerals, [70, 50, 0]);
    assert_eq!(state.planets[0].surface_min, [0, 100, 0]);
    assert!(state.messages.iter().any(|m| m.id == id::SET_AMOUNT_SHORT));
}

/// Dunnage: what is left over after the rest has loaded fills the hold, as far
/// as there is any.
#[test]
fn dunnage_fills_what_room_is_left() {
    for (boranium, aboard) in [(400, 160), (100, 100), (0, 0)] {
        let mut state = a_game();
        state.planets[0].surface_min = [500, boranium, 0];
        let fleet = &mut state.fleets[0];
        fleet.waypoints[0].task = task::TRANSPORT;
        fleet.waypoints[0].transport = orders([
            item(XferAction::LoadExact, 50),
            item(XferAction::LoadDunnage, 0),
            item(XferAction::LoadDunnage, 0),
            nothing(),
            nothing(),
        ]);
        generate_turn(&mut state, &mut Rng::randomize(1));
        assert_eq!(state.fleets[0].cargo.minerals, [50, aboard, 0]);
    }
}

#[test]
fn a_planet_transfer_checks_orbit_but_moves_cargo_at_the_named_planet() {
    let mut state = a_game();
    state.planets[0].surface_min = [10, 5, 0];
    state.planets[1].surface_min = [0, 100, 0];
    let fleet = &mut state.fleets[0];
    fleet.cargo.minerals[0] = 20;
    let here = &mut fleet.waypoints[0];
    here.target = Some(2);
    here.task = task::TRANSPORT;
    here.transport = orders([
        item(XferAction::UnloadAll, 0),
        item(XferAction::LoadExact, 30),
        nothing(),
        nothing(),
        nothing(),
    ]);
    for pass in [1, 2] {
        stars_core::transport::run(&mut state, 0, stars_core::transport::Pass(pass)).unwrap();
    }
    assert_eq!(state.planets[0].surface_min, [10, 5, 0]);
    assert_eq!(state.planets[1].surface_min, [20, 95, 0]);
    assert_eq!(state.fleets[0].cargo.minerals, [0, 5, 0]);
}

fn packet_at(at: Point) -> stars_core::packet::Packet {
    stars_core::packet::Packet {
        id: 0,
        owner: 0,
        position: at,
        target: 2,
        warp: 0,
        minerals: [50, 45, 44],
        decay_rate: 0,
        size: 14,
        moved: false,
        include: true,
        turn: 0,
    }
}

#[test]
fn packet_transfers_follow_the_id_not_the_waypoint_position() {
    for present in [true, false] {
        let mut state = a_game();
        if present {
            state.packets.push(packet_at(AWAY));
        }
        let here = &mut state.fleets[0].waypoints[0];
        here.target_class = stars_core::fleet::grobj::THING;
        here.target = Some(stars_core::orders::packet_word(0, 0));
        here.task = task::TRANSPORT;
        here.transport = orders([
            item(XferAction::LoadAll, 0),
            nothing(),
            nothing(),
            nothing(),
            nothing(),
        ]);

        let outcome =
            stars_core::transport::run(&mut state, 0, stars_core::transport::Pass(2)).unwrap();
        assert!(!outcome.keep);
        assert_eq!(
            state.fleets[0].cargo.minerals[0],
            if present { 50 } else { 0 }
        );
        assert!(!state.messages.iter().any(|m| m.id == id::TRANSFER_FUTILE));
    }
}

#[test]
fn unloading_to_an_overfull_packet_takes_its_excess_instead() {
    let mut state = a_game();
    let mut packet = packet_at(HOME);
    packet.size = 13;
    state.packets.push(packet);
    let fleet = &mut state.fleets[0];
    fleet.cargo.minerals[1] = 104;
    let here = &mut fleet.waypoints[0];
    here.target_class = stars_core::fleet::grobj::THING;
    here.target = Some(stars_core::orders::packet_word(0, 0));
    here.task = task::TRANSPORT;
    here.transport = orders([
        nothing(),
        item(XferAction::UnloadAll, 0),
        nothing(),
        nothing(),
        nothing(),
    ]);

    stars_core::transport::run(&mut state, 0, stars_core::transport::Pass(1)).unwrap();
    assert_eq!(state.fleets[0].cargo.minerals[1], 113);
    assert_eq!(state.packets[0].minerals, [50, 36, 44]);
}

/// A fleet in space short of fuel for its next leg is told by how much, or that
/// its tank is too small, each amount in two words.
#[test]
fn a_fleet_short_of_fuel_is_told_how_much_it_takes() {
    const SPACE: Point = Point { x: 1000, y: 1100 };
    for distance in [30, 390] {
        let mut state = a_game();
        let fleet = &mut state.fleets[0];
        (fleet.position, fleet.orbiting) = (SPACE, None);
        fleet.cargo.fuel = 10;
        let mut leg = leg_to_away(9, task::NONE, None);
        (leg.position, leg.target_class) = (SPACE, 4);
        leg.position.x += distance;
        let need = fleet.fuel_use(&[freighter()], 9, distance.into(), false);
        fleet.waypoints = vec![leg.clone(), leg];
        let here = &mut fleet.waypoints[0];
        (here.position, here.task) = (SPACE, task::TRANSPORT);
        here.transport = orders([
            nothing(),
            nothing(),
            nothing(),
            nothing(),
            item(XferAction::LoadDunnage, 0),
        ]);
        generate_turn(&mut state, &mut Rng::randomize(1));

        let need = i16::try_from(need).unwrap();
        let (told, params) = if need > 450 {
            (id::FUEL_NEVER_ENOUGH, vec![1, 450, 0, need, 0])
        } else {
            let short = need - 10;
            (id::FUEL_NOT_AVAILABLE, vec![SPACE.x, SPACE.y, 1, short, 0])
        };
        let message = state.messages.iter().find(|m| m.id == told);
        assert_eq!(message.map(|m| &m.params), Some(&params));
    }
}

/// To set what a place in space holds is to load there, even if that is nothing:
/// the fleet waits for it all year and then gives it up.
#[test]
fn a_waypoint_set_to_nothing_in_space_holds_the_fleet() {
    const SPACE: Point = Point { x: 1000, y: 1100 };
    let mut state = a_game();
    let fleet = &mut state.fleets[0];
    (fleet.position, fleet.orbiting) = (SPACE, None);
    let mut here = leg_to_away(0, task::TRANSPORT, None);
    (here.position, here.target_class) = (SPACE, 4);
    here.transport = orders([
        nothing(),
        item(XferAction::SetWaypoint, 0),
        nothing(),
        nothing(),
        nothing(),
    ]);
    fleet.waypoints = vec![here, leg_to_away(9, task::NONE, None)];
    generate_turn(&mut state, &mut Rng::randomize(1));

    let fleet = &state.fleets[0];
    assert_eq!(fleet.position, SPACE);
    assert_eq!(fleet.waypoints[0].task, task::NONE);
    let told = state.messages.iter().find(|m| m.id == id::LOAD_FROM_SPACE);
    assert_eq!(told.map(|m| &m.params[..]), Some(&[1, 1][..]));
}

/// What an order has done is gone from its settings, and does not come back
/// behind those of the patrol the fleet takes up next.
#[test]
fn an_order_done_leaves_nothing_to_the_next() {
    let mut state = a_game();
    let fleet = &mut state.fleets[0];
    fleet.cargo.minerals = [0, 0, 10];
    let unload = item(XferAction::UnloadAll, 0);
    let task = orders([nothing(), nothing(), unload, nothing(), nothing()]);
    let mut there = leg_to_away(6, task::TRANSPORT, task);
    there.task_data = there.transport.unwrap().encode();
    let mut on = leg_to_away(6, task::PATROL, None);
    on.position.x += 200;
    (on.target, on.target_class) = (None, 4);
    on.task_data = vec![9, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    fleet.waypoints.extend([there, on]);
    generate_turn(&mut state, &mut Rng::randomize(1));

    let here = &state.fleets[0].waypoints[0];
    assert_eq!((here.position, here.task), (AWAY, task::PATROL));
    assert_eq!(here.task_data, [9, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
}

/// Minerals unloaded in space are gone, and the player is told so.
#[test]
fn space_takes_what_is_unloaded_there() {
    const SPACE: Point = Point { x: 1000, y: 1100 };
    let mut state = a_game();
    let fleet = &mut state.fleets[0];
    (fleet.position, fleet.orbiting) = (SPACE, None);
    fleet.cargo.minerals = [0, 17, 0];
    let mut here = leg_to_away(0, task::TRANSPORT, None);
    (here.position, here.target_class) = (SPACE, 4);
    let unload = item(XferAction::UnloadAll, 0);
    here.transport = orders([unload, unload, unload, nothing(), unload]);
    fleet.waypoints = vec![here];
    generate_turn(&mut state, &mut Rng::randomize(1));

    let left = state.fleets[0].cargo;
    assert_eq!((left.minerals, left.fuel), ([0; 3], 450));
    assert!(state.packets.is_empty());
    let told = state.messages.iter().find(|m| m.id == id::HAS_UNLOADED);
    let told = told.map(|m| &m.params[..]);
    assert_eq!(told, Some(&[1, 17, 0, 1, SPACE.x, SPACE.y][..]));
}

/// A fleet given away, or scrapped, is gone, but until the year ends an order
/// aimed at it finds what it was: here a tank with room for the fuel the next
/// leg can do without, and no minerals to stop waiting for.
#[test]
fn an_order_still_finds_the_fleet_that_was_given_away() {
    const SPACE: Point = Point { x: 1000, y: 1100 };
    let mut state = a_game();
    state.players.push(Player::new(Race::humanoid()));
    state.designs.push(Vec::new());
    let at_space = |job, class, target| {
        let mut stop = leg_to_away(5, job, None);
        (stop.position, stop.target_class, stop.target) = (SPACE, class, target);
        stop
    };
    let mut gift = state.fleets[0].clone();
    (gift.position, gift.orbiting, gift.cargo.fuel) = (SPACE, None, 100);
    gift.waypoints = vec![at_space(task::TRANSFER, 4, None)];
    let mut comes = state.fleets[0].clone();
    comes.id = 2;
    let mut there = at_space(task::TRANSPORT, 2, Some(1));
    there.transport = orders([
        item(XferAction::WaitPercent, 100),
        nothing(),
        nothing(),
        nothing(),
        item(XferAction::LoadDunnage, 0),
    ]);
    comes.position = Point { x: 1010, y: 1100 };
    comes.orbiting = None;
    comes.waypoints[0].position = comes.position;
    comes
        .waypoints
        .extend([there, leg_to_away(5, task::NONE, None)]);
    state.fleets = vec![gift, comes];
    generate_turn(&mut state, &mut Rng::randomize(1));

    let gift = state.fleets.iter().find(|f| f.owner == 1).unwrap();
    assert_eq!((gift.position, gift.cargo.fuel), (SPACE, 100));
    let comes = state.fleets.iter().find(|f| f.id == 2).unwrap();
    let here = &comes.waypoints[0];
    assert_eq!((here.position, here.task), (SPACE, task::TRANSPORT));
    let aboard = comes.cargo.fuel;
    assert!((1..300).contains(&aboard), "{aboard}");
}
