//! `FTutorTaskDone`: whether a page's task is done, asked of the game and of what the windows reported.

use stars_core::fleet::{grobj, Fleet};
use stars_formats::{task, XferAction};

use super::pages::{step, topic, Check, Cmp, ANY};
use super::{Deeds, Dialog, Run};
use crate::art::Art;
use crate::dialogs::zip_orders;
use crate::view::{Command, MapMode, Object, ZOOMS};
use crate::world::{Session, Settings};

/// The complaints the checks raise when the player did a thing wrong rather than not yet.
const WRONG_DESTINATION: u16 = 0x1e8;
const TASK_NOT_WANTED: u16 = 0x1e9;
const WRONG_TASK: u16 = 0x1ea;
const WRONG_CARGO: u16 = 0x1eb;
const QUEUE_WRONG_ITEM: u16 = 0x1e7;
const QUEUE_WRONG_COUNT: u16 = 0x1ec;
const QUEUE_WRONG_BOX: u16 = 0x50a;
const WRONG_TRANSFER: u16 = 0x262;
const ZIP_WRONG_NAME: u16 = 0x202;

/// What asking a page comes to.
pub struct Outcome {
    pub done: bool,
    /// Done, and the page stays until the year is generated.
    pub wait: bool,
    pub bold: usize,
    pub help: u16,
    pub complaint: Option<u16>,
}

/// What a check found out as it failed.
struct Asked<'a> {
    session: &'a Session,
    settings: &'a Settings,
    art: &'a Art,
    deeds: &'a Deeds,
    turn: i16,
    /// Complete Turn stands for the player: what they would look at counts as looked at.
    auto: bool,
    /// The page's sticky bit: one of its rungs passed once.
    seen: bool,
    help: u16,
    complaint: Option<u16>,
}

/// Asks the page the run is on whether its task is done in year `turn`.
pub fn task_done(
    session: &Session,
    settings: &Settings,
    art: &Art,
    run: &mut Run,
    turn: i16,
) -> Outcome {
    let idt = run.idt;
    let (deeds, seen) = (&run.deeds, &mut run.seen);
    let bold = idt;
    let Some(page) = step(idt) else {
        return Outcome {
            done: true,
            wait: false,
            bold,
            help: topic::SELECTING_AN_OBJECT,
            complaint: None,
        };
    };
    let mut asked = Asked {
        session,
        settings,
        art,
        deeds,
        turn,
        auto: run.auto,
        seen: *seen,
        help: topic::SELECTING_AN_OBJECT,
        complaint: None,
    };
    // A page of a year gone by is done; one of a year to come is not asked yet.
    if page.turn != turn {
        return Outcome {
            done: page.turn < turn,
            wait: false,
            bold,
            help: asked.help,
            complaint: None,
        };
    }
    let mut outcome = Outcome {
        done: true,
        wait: false,
        bold,
        help: asked.help,
        complaint: None,
    };
    if let Some(escape) = &page.escape {
        if asked.holds(escape) {
            return outcome;
        }
    }
    // A rung that only chooses the paragraph, once it has, keeps it against the gate after it:
    // `if (!selected) bold = a; if (!leg) return 0;` leaves `a` emboldened.
    let mut caught = false;
    for stage in page.stages {
        let passed = match (&stage.check, stage.sticky) {
            (None, _) => false,
            (Some(check), true) => {
                *seen = *seen || asked.holds(check);
                asked.seen = *seen;
                *seen
            }
            (Some(check), false) => asked.holds(check),
        };
        if stage.held {
            if passed {
                outcome.bold = stage.bold;
                if stage.gates {
                    outcome.done = false;
                    return outcome;
                }
            }
            continue;
        }
        if !passed {
            if !(caught && stage.gates) {
                outcome.bold = stage.bold;
            }
            outcome.help = stage.help.unwrap_or(asked.help);
            outcome.complaint = asked.complaint;
            if stage.gates || stage.check.is_none() {
                outcome.done = false;
                return outcome;
            }
            caught = true;
        }
    }
    if let Some(wait) = page.wait {
        outcome.bold = wait;
        outcome.wait = true;
    }
    outcome.complaint = None;
    outcome
}

impl Asked<'_> {
    fn game(&self) -> &crate::game::Game {
        &self.session.game
    }

    fn fleet(&self, id: u16) -> Option<&Fleet> {
        self.game().fleet(id & 0x1ff)
    }

    fn holds(&mut self, check: &Check) -> bool {
        let looking = matches!(
            check,
            Check::Selection { .. }
                | Check::Summary { .. }
                | Check::Messages { .. }
                | Check::Scanner { .. }
                | Check::BattleVcr { .. }
                | Check::Browser { .. }
                | Check::ResearchDialog { .. }
                | Check::ProductionDialog { .. }
                | Check::ReportOpen
                | Check::ReportSort { .. }
                | Check::Designer { .. }
                | Check::ShipBuilder { .. }
                | Check::DesignSlot { .. }
                | Check::Zip { .. }
        );
        if self.auto && looking {
            return true;
        }
        match check {
            Check::Any(checks) => checks.iter().any(|check| self.holds(check)),
            Check::Selection { class, id } => self.selection(*class, *id),
            Check::InHand { class, id } => !self.auto && !self.seen && self.selection(*class, *id),
            Check::Summary { class, id } => {
                let shown = match self.session.view.selected {
                    Object::Planet(planet) => (grobj::PLANET, planet),
                    Object::Fleet(word) => {
                        (grobj::FLEET, i16::try_from(word & 0x1ff).unwrap_or(-1))
                    }
                    _ => (0, -1),
                };
                let holds = shown == (*class, *id);
                if !holds {
                    self.help = topic::KEY_TO_THE_SCANNER;
                }
                holds
            }
            Check::Messages {
                message,
                kind,
                filter,
            } => self.messages(*message, *kind, *filter),
            Check::FleetWaypoint {
                fleet,
                order,
                class,
                id,
                task,
                warp,
            } => self.waypoint(*fleet, *order, *class, *id, *task, *warp),
            Check::ColonizeWaypoint { fleet, id, warp } => {
                let holds = self.waypoint(
                    *fleet,
                    1,
                    grobj::PLANET,
                    *id,
                    u16::from(task::COLONIZE),
                    *warp,
                );
                if !holds {
                    self.help = topic::COLONIZE;
                }
                holds
            }
            Check::TransportWaypoint {
                fleet,
                order,
                id,
                warp,
                goal,
            } => self.transport(*fleet, *order, *id, *warp, goal),
            Check::Template { template } => self.template(*template),
            Check::BattleVcr { open } => self.deeds.is_open(&Dialog::BattleVcr) == *open,
            Check::Zip { slot, goal, name } => self.zip(*slot, goal, *name),
            Check::Browser { open } => self.deeds.is_open(&Dialog::TechnologyBrowser) == *open,
            Check::ResearchDialog { open } => self.deeds.is_open(&Dialog::Research) == *open,
            Check::ProductionDialog { open } => self.deeds.is_open(&Dialog::Production) == *open,
            Check::ReportOpen => self.deeds.report().is_some(),
            Check::ReportSort {
                column,
                ascending,
                subsort,
            } => self.deeds.report().is_some_and(|(c, a, s)| {
                c == *column && ascending.is_none_or(|w| w == a) && subsort.is_none_or(|w| w == s)
            }),
            Check::Designer { open } => {
                let shown = self.deeds.is_open(&Dialog::Designer { editing: false });
                if shown != *open {
                    self.help = topic::SHIP_DESIGNER;
                }
                shown == *open
            }
            Check::SavedDesignSlot { design, slot, item } => {
                let designs = self.game().designs();
                designs
                    .get(*design)
                    .and_then(|d| d.slots.get(*slot))
                    .is_some_and(|s| s.item == *item)
            }
            Check::DesignSlot { slot, item, count } => {
                self.help = topic::DESIGNING_A_SHIP;
                let filled = self.deeds.slots.iter().find(|(s, _, _)| s == slot);
                filled.is_some_and(|(_, i, c)| i == item && c >= count)
            }
            Check::Fuel { fleet, amount } => {
                self.fleet(*fleet).is_some_and(|f| f.cargo.fuel == *amount)
            }
            Check::FleetExists { fleet, exists } => self.fleet(*fleet).is_some() == *exists,
            Check::DesignCount { count, cmp } => compare(self.game().designs().len(), *count, *cmp),
            Check::FleetCount { count, cmp } => {
                compare(self.game().own_fleets().count(), *count, *cmp)
            }
            Check::RepeatOrders { fleet } => {
                self.help = topic::FLEET_WAYPOINTS_TILE;
                self.fleet(*fleet).is_some_and(|f| f.repeat_orders)
            }
            Check::QueueLength { planet, count, cmp } => {
                self.help = topic::PRODUCTION_TILE;
                let queue = self.game().planet(*planet).map_or(0, |p| p.queue.len());
                compare(queue, *count, *cmp)
            }
            Check::FleetOrders { fleet, count, cmp } => {
                let orders = self.fleet(*fleet).map_or(0, |f| f.waypoints.len());
                compare(orders, *count, *cmp)
            }
            Check::Cargo {
                fleet,
                minerals,
                colonists,
            } => self.cargo(*fleet, *minerals, *colonists),
            Check::Queue {
                planet,
                slot,
                ship,
                item,
                count,
                no_research,
            } => self.queue(*planet, *slot, *ship, *item, *count, *no_research),
            Check::Research { field, next, pct } => {
                let player = self.game().player();
                let next_now = match player.research.next_field {
                    stars_core::research::NextField::Field(f) => u8::try_from(f).unwrap_or(0),
                    stars_core::research::NextField::Same => 6,
                    stars_core::research::NextField::Lowest => 7,
                };
                let holds = player.research.current_field == *field
                    && next_now == *next
                    && player.research_pct == *pct;
                if !holds {
                    self.help = topic::RESEARCH_DIALOG;
                }
                holds
            }
            Check::Scanner { view, zoom } => self.scanner(*view, *zoom),
            Check::PlanetRoute { planet, to } => {
                let route = self.game().planet(*planet).and_then(|p| p.route_dest);
                route == Some(*to)
            }
            Check::ShipBuilder { starbase, design } => {
                self.help = topic::SHIP_DESIGNER;
                self.deeds.designer.is_some_and(|(sb, d)| {
                    starbase.is_none_or(|w| w == sb) && design.is_none_or(|w| w == d)
                })
            }
        }
    }

    /// `FCheckSelection`: what the Command pane has.
    fn selection(&mut self, class: u8, id: i16) -> bool {
        let command = self.session.view.command;
        let holds = match command {
            Command::Planet(planet) => class == grobj::PLANET && planet == id,
            Command::Fleet(word) => class == grobj::FLEET && i16::try_from(word & 0x1ff) == Ok(id),
        };
        if holds {
            return true;
        }
        self.help = match command {
            Command::Fleet(word) if class == grobj::PLANET => {
                let there = self.fleet(word).and_then(|f| f.orbiting);
                if there == u16::try_from(id).ok() {
                    topic::LOCATION_TILE
                } else {
                    topic::SELECTING_AN_OBJECT
                }
            }
            Command::Planet(planet) if class == grobj::FLEET => {
                let wanted = u16::try_from(id).ok().and_then(|id| self.fleet(id));
                if wanted.and_then(|f| f.orbiting) == u16::try_from(planet).ok() {
                    topic::FLEETS_IN_ORBIT_TILE
                } else {
                    topic::SELECTING_AN_OBJECT
                }
            }
            _ => topic::SELECTING_AN_OBJECT,
        };
        false
    }

    /// `FCheckMessages`: how far the messages were read, or whether a kind is filtered out.
    fn messages(&mut self, message: i32, kind: Option<u16>, filter: bool) -> bool {
        let shown = self.session.view.message;
        let count = self.game().state.messages.len();
        self.help = topic::MESSAGES_PANE;
        let reached = shown.map_or(0, |at| at + 1);
        if message == 9999 && reached < count {
            return false;
        }
        if message != 9999 && message >= 0 && reached < usize::try_from(message).unwrap_or(0) {
            return false;
        }
        if let Some(kind) = kind {
            let filtered = self.game().player().message_filter.bits;
            let bit = filtered
                .get(usize::from(kind >> 3))
                .is_some_and(|b| b & (1 << (kind & 7)) != 0);
            if filter && !bit {
                return false;
            }
            if !filter {
                let in_front = shown.and_then(|at| self.game().state.messages.get(at));
                if in_front.is_none_or(|m| m.id != kind) {
                    return false;
                }
            }
        }
        true
    }

    /// `FCheckFleetWP`: a fleet's waypoint is on the object wanted, with the task and warp wanted.
    fn waypoint(
        &mut self,
        fleet: u16,
        order: usize,
        class: u8,
        id: u16,
        task: u16,
        warp: u16,
    ) -> bool {
        let Some(found) = self.fleet(fleet) else {
            self.help = topic::SELECTING_AN_OBJECT;
            return false;
        };
        let Some(waypoint) = found.waypoints.get(order).cloned() else {
            self.help = topic::ADDING_WAYPOINTS;
            return false;
        };
        let target = waypoint.target.unwrap_or(0xffff);
        if id & 0x7fff != 0x7fff && (waypoint.target_class != class || target != id) {
            self.help = topic::MOVING_WAYPOINTS;
            self.complaint = Some(WRONG_DESTINATION);
            return false;
        }
        if task != ANY && u16::from(waypoint.task) != task {
            self.help = topic::WAYPOINT_TASK_TILE;
            if waypoint.task != task::NONE {
                self.complaint = Some(if task == u16::from(task::NONE) {
                    TASK_NOT_WANTED
                } else {
                    WRONG_TASK
                });
            }
            return false;
        }
        if warp != ANY && u16::from(waypoint.warp) != warp {
            self.help = topic::FLEET_WAYPOINTS_TILE;
            return false;
        }
        true
    }

    /// `FCheckXferWP`: a Transport task with the right actions, and the right quantities where they count.
    fn transport(
        &mut self,
        fleet: u16,
        order: usize,
        id: u16,
        warp: u16,
        goal: &[XferAction; 5],
    ) -> bool {
        let class = if id & 0x8000 != 0 {
            grobj::FLEET
        } else {
            grobj::PLANET
        };
        if !self.waypoint(
            fleet,
            order,
            class,
            id & 0x7fff,
            u16::from(task::TRANSPORT),
            warp,
        ) {
            return false;
        }
        self.help = topic::WAYPOINT_TASK_TILE;
        let orders = self.fleet(fleet).and_then(|f| f.waypoints.get(order));
        let Some(transport) = orders.and_then(|w| w.transport.as_ref()) else {
            return false;
        };
        for (item, wanted) in transport.items.iter().zip(goal) {
            if item.action != *wanted {
                if item.action != XferAction::None {
                    self.complaint = Some(WRONG_TRANSFER);
                }
                return false;
            }
        }
        true
    }

    /// `FCheckZip`: a kept zip order with these actions, under this name.
    fn zip(&mut self, slot: usize, goal: &[XferAction; 5], name: u16) -> bool {
        self.help = topic::ZIP_ORDERS;
        let kept = zip_orders::kept(self.settings);
        let Some(order) = kept.get(slot).and_then(|o| o.as_ref()) else {
            if !self.deeds.is_open(&Dialog::ZipOrders) {
                self.help = topic::TRANSPORT;
            }
            return false;
        };
        self.help = topic::WAYPOINT_TASK_TILE;
        let actions = order.orders.items.iter().zip(goal);
        if actions
            .clone()
            .any(|(item, wanted)| item.action != *wanted && item.action != XferAction::None)
        {
            return false;
        }
        if !order.name.eq_ignore_ascii_case(self.art.string(name)) {
            self.complaint = Some(ZIP_WRONG_NAME);
            return false;
        }
        true
    }

    /// `FCheckCargo`: exactly this aboard.
    fn cargo(&mut self, fleet: u16, minerals: [i32; 3], colonists: i32) -> bool {
        self.help = topic::CARGO_TRANSFER;
        let Some(found) = self.fleet(fleet) else {
            return false;
        };
        let cargo = &found.cargo;
        let wrong = minerals
            .iter()
            .zip(cargo.minerals)
            .any(|(wanted, has)| *wanted == 0 && has != 0)
            || (colonists == 0 && cargo.colonists != 0);
        if wrong {
            self.complaint = Some(WRONG_CARGO);
            return false;
        }
        cargo.minerals == minerals && cargo.colonists == colonists
    }

    /// `FCheckQueue`: that item, that many, in that place of the queue.
    fn queue(
        &mut self,
        planet: i16,
        slot: usize,
        ship: bool,
        item: u16,
        count: u16,
        no_research: Option<bool>,
    ) -> bool {
        self.help = if self.turn < 2 {
            topic::PRODUCTION_TILE
        } else {
            topic::PRODUCTION_DIALOG
        };
        let Some(found) = self.game().planet(planet) else {
            return false;
        };
        let Some(entry) = found.queue.get(slot) else {
            return false;
        };
        if entry.ship != ship || entry.item != item {
            self.complaint = Some(QUEUE_WRONG_ITEM);
            return false;
        }
        if entry.count != i32::from(count) {
            self.complaint = Some(QUEUE_WRONG_COUNT);
            return false;
        }
        if no_research.is_some_and(|wanted| found.no_research != wanted) {
            self.complaint = Some(QUEUE_WRONG_BOX);
            return false;
        }
        true
    }

    /// `FCheckTemplate`: the default production template holds one of the two canned queues.
    fn template(&mut self, template: usize) -> bool {
        self.help = topic::PRODUCTION_TEMPLATES;
        let Some(wanted) = super::pages::template(template) else {
            return false;
        };
        self.game().default_queue.as_ref() == Some(&wanted)
    }

    /// `FCheckScanner`: the map's view and zoom.
    fn scanner(&mut self, view: Option<u16>, zoom: Option<i8>) -> bool {
        let map = &self.session.view;
        self.help = topic::SCANNER_VIEW;
        if let Some(wanted) = view {
            if wanted < 6 {
                let mode = MapMode::ALL
                    .iter()
                    .position(|m| *m == map.mode)
                    .unwrap_or(0);
                if mode != usize::from(wanted) {
                    return false;
                }
            } else {
                let bits = u16::from(map.add_waypoints) << 4
                    | u16::from(map.coverage) << 5
                    | u16::from(map.minefields != 0) << 6
                    | u16::from(map.fleet_paths) << 7
                    | u16::from(map.idle_fleets) << 8
                    | u16::from(map.filter_designs) << 9
                    | u16::from(map.planet_names) << 10
                    | u16::from(map.filter_classes) << 11
                    | u16::from(map.ship_counts) << 12
                    | u16::from(map.player_colors) << 13;
                if bits & wanted != wanted {
                    return false;
                }
            }
        }
        if let Some(wanted) = zoom {
            self.help = topic::ZOOMING;
            let at = i8::try_from(
                ZOOMS
                    .iter()
                    .position(|z| *z == ZOOMS[map.zoom])
                    .unwrap_or(0),
            );
            if at != Ok(wanted) {
                return false;
            }
        }
        true
    }
}

fn compare(have: usize, count: usize, cmp: Cmp) -> bool {
    match cmp {
        Cmp::Exactly => have == count,
        Cmp::NotExactly => have != count,
        Cmp::AtLeast => have >= count,
    }
}
