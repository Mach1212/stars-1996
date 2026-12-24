//! The answers to what the pages ask: from the game, from what the player looks at, and from what the
//! windows told.

use stars_core::fleet::{grobj, Fleet};
use stars_formats::{task, TransportTask, XferAction};

use super::pages::{template, topic, Asked, Check, Cmp, DesignerList, ANY};
use super::{Deeds, Dialog};
use crate::art::Art;
use crate::dialogs::designer::own_designs;
use crate::dialogs::zip_orders;
use crate::main_window::{all_read, pointed_at};
use crate::view::{Command, MapMode, Object};
use crate::world::{Session, Settings};

/// The complaints about what the player did wrong rather than not yet (`TutorError`).
const WRONG_DESTINATION: u16 = 0x1e8;
const TASK_NOT_WANTED: u16 = 0x1e9;
const WRONG_TASK: u16 = 0x1ea;
const WRONG_CARGO: u16 = 0x1eb;
const QUEUE_WRONG_ITEM: u16 = 0x1e7;
const QUEUE_WRONG_COUNT: u16 = 0x1ec;
const QUEUE_WRONG_BOX: u16 = 0x50a;
const WRONG_TRANSFER: u16 = 0x262;
const ZIP_WRONG_NAME: u16 = 0x202;
const WRONG_NUMBER_OF_PARTS: u16 = 0x1f1;
const WRONG_PART: u16 = 0x1f2;

/// The planet the tutorial starts on, and how many colonists a colonizer holds.
const HOME: u16 = 0x0d;
const COLONIZER_HOLD: i32 = 25;
/// The colonists among the cargoes of a transport's orders.
const COLONISTS: usize = 3;

/// The open game, asked by a page.
pub struct Asking<'a> {
    pub session: &'a Session,
    pub settings: &'a Settings,
    pub art: &'a Art,
    pub deeds: &'a Deeds,
    pub remembered: bool,
    /// Complete Turn stands in for the player: what they would have to select, to filter or to keep
    /// counts as done.
    pub completed: bool,
    /// The topic of the guide for the last thing that failed.
    pub help: Option<u16>,
    /// The text that tells the player off for the last wrong order.
    pub complaint: Option<u16>,
}

impl Asked for Asking<'_> {
    fn holds(&mut self, check: &Check, quietly: bool) -> bool {
        let complaint = self.complaint;
        let holds = self.answer(check);
        if quietly {
            self.complaint = complaint;
        }
        holds
    }
}

impl Asking<'_> {
    fn game(&self) -> &crate::game::Game {
        &self.session.game
    }

    fn fleet(&self, id: u16) -> Option<&Fleet> {
        self.game().fleet(id)
    }

    /// Hints at a topic when something does not hold.
    fn or_see(&mut self, holds: bool, topic: u16) -> bool {
        if !holds {
            self.help = Some(topic);
        }
        holds
    }

    /// Fails with a topic to see, or with how to select the fleet when it is not in hand.
    fn fleet_fails(&mut self, fleet: u16, topic: u16) -> bool {
        self.help = Some(topic);
        self.selected(grobj::FLEET, i16::try_from(fleet).unwrap_or(-1));
        false
    }

    fn answer(&mut self, check: &Check) -> bool {
        let view = &self.session.view;
        match check {
            Check::Not(_)
            | Check::All(_)
            | Check::Any(_)
            | Check::Quietly(_)
            | Check::Moved { .. } => unreachable!("a page asks these itself"),
            Check::Remembered => self.remembered,
            Check::Completed => self.completed,
            Check::Selected { class, id } => self.selected(*class, *id),
            Check::Shown { class, id } => {
                let (shown, number) = match view.selected {
                    Object::Planet(planet) => (grobj::PLANET, u16::try_from(planet).ok()),
                    Object::Fleet(word) => (grobj::FLEET, Some(word)),
                    Object::Thing(word) => (grobj::THING, Some(word)),
                    Object::Space(_) => (grobj::POSITION, None),
                };
                let holds = shown == *class && (id.is_none() || *id == number);
                self.or_see(holds, topic::KEY_TO_THE_SCANNER)
            }
            Check::Read(message) => {
                let read = view.message.is_some_and(|at| at >= *message);
                self.or_see(read, topic::MESSAGES_PANE)
            }
            Check::AllRead => self.or_see(all_read(self.session), topic::MESSAGES_PANE),
            Check::Filtered(kind) => {
                let hidden = self.game().player().message_filter.hidden(*kind);
                self.or_see(self.completed || hidden, topic::MESSAGES_PANE)
            }
            Check::FleetWaypoint {
                fleet,
                order,
                class,
                id,
                task,
                warp,
            } => self.waypoint(*fleet, *order, (*class, *id), *task, *warp),
            Check::Colonizes { fleet, planet } => self.colonizes(*fleet, *planet),
            Check::Transports {
                fleet,
                order,
                planet,
                goal,
            } => self.transports(*fleet, *order, *planet, goal),
            Check::Template(index) => {
                let kept = self.game().default_queue.clone();
                let holds = self.completed || (kept.is_some() && kept == template(*index));
                self.or_see(holds, topic::PRODUCTION_TEMPLATES)
            }
            Check::Zip { slot, goal, name } => self.completed || self.zip(*slot, goal, *name),
            Check::Open(dialog) => self.deeds.is_open(*dialog),
            Check::ReportSorted {
                column,
                ascending,
                subsort,
            } => self.deeds.report.is_some_and(|(c, a, s)| {
                self.deeds.is_open(Dialog::Report)
                    && c == *column
                    && ascending.is_none_or(|wanted| wanted == a)
                    && subsort.is_none_or(|wanted| wanted == s)
            }),
            Check::DesignerShows { list, chosen } => {
                let holds = self.deeds.designer.as_ref().is_some_and(|shown| {
                    shown.list == *list && chosen.is_none_or(|line| line == shown.chosen)
                });
                self.or_see(holds, topic::SHIP_DESIGNER)
            }
            Check::DesignerOnStarbases => self.deeds.designer.as_ref().is_some_and(|d| d.starbase),
            Check::Part {
                slot,
                category,
                item,
                count,
            } => self.part(*slot, (*category, *item, *count)),
            Check::SlotCount { slot, count } => {
                let (_, _, has) = self.deeds.slot(*slot);
                count.map_or(has != 0, |wanted| wanted == has)
            }
            Check::SlotItem { slot, item } => {
                let (_, has, count) = self.deeds.slot(*slot);
                count != 0 && has == *item
            }
            Check::KeptDesignItem { design, item } => {
                let design = self.game().designs().get(*design);
                design
                    .and_then(|design| design.slots.first())
                    .is_some_and(|slot| slot.item == *item)
            }
            Check::Designs { count, cmp } => {
                compare(own_designs(self.game(), false).len(), *count, *cmp)
            }
            Check::StarbaseDesigns(count) => own_designs(self.game(), true).len() == *count,
            Check::Fleets(count) => self.game().own_fleets().count() == *count,
            Check::FleetExists(fleet) => self.fleet(*fleet).is_some(),
            Check::Fuel { fleet, amount } => {
                self.fleet(*fleet).is_some_and(|f| f.cargo.fuel == *amount)
            }
            Check::Repeats(fleet) => self.fleet(*fleet).is_some_and(|f| f.repeat_orders),
            Check::Orders { fleet, count, cmp } => {
                let orders = self.fleet(*fleet).map_or(0, |f| f.waypoints.len());
                compare(orders, *count, *cmp)
            }
            Check::QueueLength { planet, count, cmp } => {
                let entries = self.game().planet(*planet).map_or(0, |p| p.queue.len());
                compare(entries, *count, *cmp)
            }
            Check::Cargo { fleet, colonists } => self.cargo(*fleet, *colonists),
            Check::Queue {
                planet,
                slot,
                ship,
                item,
                count,
                no_research,
            } => self.queue(*planet, *slot, (*ship, *item, *count), *no_research),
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
                self.or_see(holds, topic::RESEARCH_DIALOG)
            }
            Check::View(wanted) => {
                let mode = MapMode::ALL.iter().position(|mode| *mode == view.mode);
                let holds = self.completed || mode == Some(usize::from(*wanted));
                self.or_see(holds, topic::SCANNER_VIEW)
            }
            Check::PlanetRoute { planet, to } => {
                let route = self.game().planet(*planet).and_then(|p| p.route_dest);
                self.or_see(route == Some(*to), topic::ROUTE)
            }
            Check::ColonistsOffered => {
                let Command::Fleet(word) = view.command else {
                    return false;
                };
                let orders = self.fleet(word).map(|f| &f.waypoints);
                let active = orders.and_then(|orders| orders.get(view.waypoint));
                active.is_some_and(|w| w.task == task::TRANSPORT) && self.deeds.cargo == COLONISTS
            }
            Check::AtAnotherFleet(fleet) => {
                let here = self.fleet(*fleet).and_then(|f| f.waypoints.first());
                here.is_some_and(|w| w.target_class == grobj::FLEET)
            }
        }
    }

    /// `FCheckSelection`: what the Command pane has.
    fn selected(&mut self, class: u8, id: i16) -> bool {
        let command = self.session.view.command;
        let (wanted, object) = if class == grobj::FLEET {
            let word = u16::try_from(id).unwrap_or(u16::MAX);
            (Command::Fleet(word), Object::Fleet(word))
        } else {
            (Command::Planet(id), Object::Planet(id))
        };
        if self.completed || command == wanted {
            return true;
        }
        let planet_of = |word| self.fleet(word).and_then(|f| f.orbiting);
        let topic = match (command, wanted) {
            _ if pointed_at(self.session) == Some(object) => topic::MESSAGES_PANE,
            (Command::Fleet(word), Command::Planet(id)) if planet_of(word) == number(id) => {
                topic::LOCATION_TILE
            }
            (Command::Planet(id), Command::Fleet(word)) if planet_of(word) == number(id) => {
                topic::FLEETS_IN_ORBIT_TILE
            }
            _ => topic::SELECTING_AN_OBJECT,
        };
        self.help = Some(topic);
        false
    }

    fn waypoint(
        &mut self,
        fleet: u16,
        order: usize,
        (class, id): (u8, u16),
        task: u16,
        warp: u16,
    ) -> bool {
        let Some(orders) = self.fleet(fleet).map(|f| &f.waypoints) else {
            return self.fleet_fails(fleet, topic::SELECTING_AN_OBJECT);
        };
        let Some(waypoint) = orders.get(order).cloned() else {
            return self.fleet_fails(fleet, topic::ADDING_WAYPOINTS);
        };
        if waypoint.target_class != class || waypoint.target != Some(id) {
            self.complaint = Some(WRONG_DESTINATION);
            return self.fleet_fails(fleet, topic::MOVING_WAYPOINTS);
        }
        if task != ANY && u16::from(waypoint.task) != task {
            if waypoint.task != task::NONE {
                self.complaint = Some(if task == u16::from(task::NONE) {
                    TASK_NOT_WANTED
                } else {
                    WRONG_TASK
                });
            }
            return self.fleet_fails(fleet, topic::WAYPOINT_TASK_TILE);
        }
        if warp != ANY && u16::from(waypoint.warp) != warp {
            return self.fleet_fails(fleet, topic::FLEET_WAYPOINTS_TILE);
        }
        true
    }

    fn colonizes(&mut self, fleet: u16, planet: u16) -> bool {
        let Some(found) = self.fleet(fleet) else {
            return false;
        };
        let hold = found.ships() * COLONIZER_HOLD;
        if found.orbiting == Some(HOME) && !self.cargo(fleet, hold) {
            return false;
        }
        let task = u16::from(task::COLONIZE);
        self.waypoint(fleet, 1, (grobj::PLANET, planet), task, ANY)
    }

    fn transports(
        &mut self,
        fleet: u16,
        order: usize,
        planet: u16,
        goal: &[XferAction; 5],
    ) -> bool {
        let task = u16::from(task::TRANSPORT);
        if !self.waypoint(fleet, order, (grobj::PLANET, planet), task, ANY) {
            return false;
        }
        let orders = self.fleet(fleet).and_then(|f| f.waypoints.get(order));
        let given = orders
            .and_then(|w| w.transport)
            .unwrap_or_else(|| TransportTask::decode(&[]));
        let actions = given.items.iter().map(|item| item.action);
        let Some((wrong, _)) = actions.zip(goal).find(|(action, wanted)| action != *wanted) else {
            return true;
        };
        if wrong != XferAction::None {
            self.complaint = Some(WRONG_TRANSFER);
        }
        self.fleet_fails(fleet, topic::WAYPOINT_TASK_TILE)
    }

    fn zip(&mut self, slot: usize, goal: &[XferAction; 5], name: u16) -> bool {
        let kept = zip_orders::kept(self.settings);
        let Some(order) = kept.get(slot).and_then(|order| order.as_ref()) else {
            let up = self.deeds.is_open(Dialog::ZipOrders);
            return self.or_see(
                false,
                if up {
                    topic::ZIP_ORDERS
                } else {
                    topic::TRANSPORT
                },
            );
        };
        let actions = order.orders.items.iter().map(|item| item.action);
        let mut both = actions.zip(goal);
        if both.any(|(action, wanted)| action != *wanted && action != XferAction::None) {
            return self.or_see(false, topic::WAYPOINT_TASK_TILE);
        }
        let named = order.name.eq_ignore_ascii_case(self.art.string(name));
        if !named {
            self.complaint = Some(ZIP_WRONG_NAME);
        }
        self.or_see(named, topic::WAYPOINT_TASK_TILE)
    }

    fn cargo(&mut self, fleet: u16, colonists: i32) -> bool {
        let Some(cargo) = self.fleet(fleet).map(|f| f.cargo) else {
            return false;
        };
        let minerals = cargo.minerals.iter().any(|mineral| *mineral != 0);
        if minerals || (colonists == 0 && cargo.colonists != 0) {
            self.complaint = Some(WRONG_CARGO);
        } else if cargo.colonists == colonists {
            return true;
        }
        self.fleet_fails(fleet, topic::CARGO_TRANSFER)
    }

    fn queue(
        &mut self,
        planet: i16,
        slot: usize,
        (ship, item, count): (bool, u16, u16),
        no_research: bool,
    ) -> bool {
        let found = self.game().planet(planet);
        let entry = found.and_then(|p| Some((p.queue.get(slot)?, p.no_research)));
        if let Some((entry, box_ticked)) = entry {
            let wrong = if entry.ship != ship || entry.item != item {
                QUEUE_WRONG_ITEM
            } else if entry.count != i32::from(count) {
                QUEUE_WRONG_COUNT
            } else if box_ticked != no_research {
                QUEUE_WRONG_BOX
            } else {
                return true;
            };
            self.complaint = Some(wrong);
        }
        self.help = Some(if self.game().state.turn < 2 {
            topic::PRODUCTION_TILE
        } else {
            topic::PRODUCTION_DIALOG
        });
        self.selected(grobj::PLANET, planet);
        false
    }

    fn part(&mut self, slot: usize, (category, item, count): (u16, u8, u8)) -> bool {
        let editing = |d: &super::DesignerView| d.list == DesignerList::Editing;
        match self.deeds.designer.as_ref().map(editing) {
            None => return self.or_see(false, topic::SHIP_DESIGNER),
            Some(false) => return self.or_see(false, topic::EDITING_A_DESIGN),
            Some(true) => {}
        }
        let (kind, fitted, has) = self.deeds.slot(slot);
        if has == 0 || has > count {
            self.complaint = Some(WRONG_NUMBER_OF_PARTS);
        } else if has == count {
            if (kind, fitted) == (category, item) {
                return true;
            }
            self.complaint = Some(WRONG_PART);
        }
        self.or_see(false, topic::DESIGNING_A_SHIP)
    }
}

/// A planet's id as fleets keep the one they are at.
fn number(planet: i16) -> Option<u16> {
    u16::try_from(planet).ok()
}

fn compare(have: usize, count: usize, cmp: Cmp) -> bool {
    match cmp {
        Cmp::Exactly => have == count,
        Cmp::AtLeast => have >= count,
    }
}
