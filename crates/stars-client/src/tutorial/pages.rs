//! The eighty pages of the tutorial: what each asks of the player, and which of its paragraphs is
//! emphasized while something is still to be done.
//!
//! A page goes by its [`Rule`]s in order: the first that applies says what the tutor does, and a page
//! with none left is done. The rules were read out of `FTutorTaskDone` of 2.60i (`31:66c6`), a
//! `switch` over the year with an arm for each page, and hold for every state the arms tell apart.

use stars_core::components::slot as category;
pub use stars_core::fleet::grobj;
use stars_core::message::id as message;
use stars_core::production::item;
use stars_formats::{task, XferAction};

/// "Any": the value the checks pass when a field is not to be compared.
///
/// `FCheckFleetWP` (`10f8:6df4`) tests `id & 0x7fff == 0x7fff` and compares
/// the task and warp only when they are not `0xffff`, so one sentinel does
/// for all three.
pub const ANY: u16 = 0xffff;

/// Something a page asks, mostly of the `FCheck*` functions of the original.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Check {
    Not(&'static Check),
    All(&'static [Check]),
    Any(&'static [Check]),
    /// Asked without complaining of a wrong order: what is there may be left from before, not
    /// yet a mistake.
    Quietly(&'static Check),
    /// An order that the page has moved from one place to another. While it is still where it
    /// was the player is not told off for it.
    Moved {
        from: &'static Check,
        to: &'static Check,
    },
    /// The page remembers something: a rule said so ([`Rule::remember`]), or the player closed a
    /// pop-up, the production dialog or the battle, or picked a line of a planet's queue. Bit 10
    /// of `tutor.wFlags`; a new page forgets it.
    Remembered,
    /// Complete Turn did the year for the player: bit 9 of `tutor.wFlags`.
    Completed,
    /// `FCheckSelection` (`10f8:6af4`): that object is in the Command pane.
    Selected {
        class: u8,
        id: i16,
    },
    /// `FCheckSummary` (`10f8:69e2`): the summary pane shows it, a fleet by its whole number
    /// with its owner, or with `None` anything of the class.
    Shown {
        class: u8,
        id: Option<u16>,
    },
    /// `FCheckMessages` (`10f8:6c48`): the messages are read as far as this one, from 0.
    Read(usize),
    /// The same for 9999: there is no message left to go on to.
    AllRead,
    /// The same with a kind and the filter: messages of the kind are filtered out.
    Filtered(u16),
    /// `FCheckFleetWP` (`10f8:6df4`): a fleet's waypoint is where it should
    /// be, doing what it should.
    FleetWaypoint {
        /// The fleet's own id, not its index.
        fleet: u16,
        /// Which waypoint, counting the fleet's own position as zero.
        order: usize,
        /// What the waypoint should be on.
        class: u8,
        /// Which object, or [`ANY`].
        id: u16,
        /// The task it should carry, or [`ANY`].
        task: u16,
        /// The warp it should be flown at, or [`ANY`].
        warp: u16,
    },
    /// `FCheckColonizeWP` (`10f8:70c0`): a colonize task set on waypoint one, and nothing but a
    /// hold full of colonists aboard while the fleet is still at the home planet.
    Colonizes {
        fleet: u16,
        planet: u16,
    },
    /// `FCheckXferWP` (`10f8:7280`): a Transport task with the right cargo
    /// instructions on it.
    Transports {
        fleet: u16,
        order: usize,
        planet: u16,
        /// One action per cargo, ironium first and fuel last.
        goal: [XferAction; 5],
    },
    /// `FCheckTemplate` (`10f8:666e`): the player's default production template is one of
    /// [`TEMPLATES`].
    Template(usize),
    /// `FCheckZip` (`10f8:6460`): a zip order is kept with these actions under this name.
    Zip {
        slot: usize,
        goal: [XferAction; 5],
        /// The text that is its name.
        name: u16,
    },
    /// Whether a dialog the pages ask about is up.
    Open(Dialog),
    /// The open report is sorted by this column (`icolSort`), and as the page cares in which
    /// direction and by which mineral (`fAscending`, `iSubsort`).
    ReportSorted {
        column: i16,
        ascending: Option<bool>,
        subsort: Option<i16>,
    },
    /// `FCheckShipBuilder` (`10f8:7964`): the designer shows this list, with this line of its
    /// dropdown chosen if the page cares.
    DesignerShows {
        list: DesignerList,
        chosen: Option<usize>,
    },
    /// The designer is on starbases (`fStarbaseMode`).
    DesignerOnStarbases,
    /// `FCheckBuilderPart` (`10f8:77d8`): a slot of the design being made holds this many of
    /// this part.
    Part {
        slot: usize,
        category: u16,
        item: u8,
        count: u8,
    },
    /// The same without a look at the part: anything in the slot, or just so many.
    SlotCount {
        slot: usize,
        count: Option<u8>,
    },
    /// The part in a slot of the design being made, whatever its number.
    SlotItem {
        slot: usize,
        item: u8,
    },
    /// What is in the first slot of one of the player's kept designs.
    KeptDesignItem {
        design: usize,
        item: u8,
    },
    /// How many ship designs the player has (`rgplr[idPlayer].cShDef`).
    Designs {
        count: usize,
        cmp: Cmp,
    },
    /// How many starbase designs the player has.
    StarbaseDesigns(usize),
    /// How many fleets the player has.
    Fleets(usize),
    FleetExists(u16),
    /// A fleet's fuel, in mg.
    Fuel {
        fleet: u16,
        amount: i32,
    },
    /// Whether a fleet has **Repeat Orders** ticked.
    Repeats(u16),
    /// How many orders a fleet has, its own place included.
    Orders {
        fleet: u16,
        count: usize,
        cmp: Cmp,
    },
    /// How many entries a planet's production queue has.
    QueueLength {
        planet: i16,
        count: usize,
        cmp: Cmp,
    },
    /// `FCheckCargo` (`10f8:7664`): these colonists aboard and nothing else.
    Cargo {
        fleet: u16,
        colonists: i32,
    },
    /// `FCheckQueue` (`10f8:7442`): that item, that many, in that place of the queue.
    Queue {
        planet: i16,
        slot: usize,
        /// Whether the entry builds a ship or a starbase.
        ship: bool,
        item: u16,
        count: u16,
        /// Whether the planet contributes only leftover resources to research.
        no_research: bool,
    },
    /// `FCheckResearch` (`10f8:6da4`): the field, what follows it, and the
    /// percentage.
    Research {
        field: usize,
        next: u8,
        pct: u8,
    },
    /// `FCheckScanner` (`10f8:685c`): the map shows this view.
    View(u16),
    /// `FCheckPlanetRoute` (`10f8:6f86`): a planet's route destination.
    PlanetRoute {
        planet: i16,
        to: i16,
    },
    /// The task tile offers the colonists' order of the active waypoint's Transport task.
    ColonistsOffered,
    /// The fleet's own place is that of another fleet: it was sent after one that it has reached.
    AtAnotherFleet(u16),
}

/// How a count is compared.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cmp {
    Exactly,
    AtLeast,
}

/// The windows whose being open the pages ask about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dialog {
    Research,
    Production,
    /// The one behind the production dialog's diamond (`vyZPDStatic`).
    Templates,
    Designer,
    Browser,
    Battle,
    MergeFleets,
    SplitFleet,
    CargoTransfer,
    ZipOrders,
    Report,
}

/// What the ship designer lists (`mdBuild`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DesignerList {
    Existing,
    Hulls,
    Enemy,
    Components,
    /// The parts for the design being made.
    Editing,
}

/// The help topics the tutor's **Hint** button opens — `tutor.idh`, which
/// the `FCheck*` helpers set as they fail and a few page arms set
/// outright. Each is a context number of `STARS!.HLP` (`docs/formats/
/// help.md`), named here by the page it opens.
pub mod topic {
    /// *Keyboard Shortcuts* — the arms' fallback for a fleet that must
    /// be picked out (`10f8:1059`, `10f8:585b`, `10f8:5e4b`).
    pub const KEYBOARD_SHORTCUTS: u16 = 0x1771;
    /// *Location Tile* — `FCheckSelection` when a planet is wanted and a
    /// fleet at it is in hand.
    pub const LOCATION_TILE: u16 = 0x5ea;
    /// *Fleets in Orbit Tile* — `FCheckSelection` when a fleet is wanted
    /// and its planet is in hand.
    pub const FLEETS_IN_ORBIT_TILE: u16 = 0x5e6;
    /// *Selecting an Object to Command* — `FCheckSelection` otherwise, and
    /// `FCheckFleetWP` for a fleet that does not exist.
    pub const SELECTING_AN_OBJECT: u16 = 0x5f6;
    /// *Messages Pane* — `FCheckMessages`, and `FCheckSelection` when the
    /// object wanted is the one the message in front points at.
    pub const MESSAGES_PANE: u16 = 0x36b1;
    /// *Key to the Scanner* — `FCheckSummary`.
    pub const KEY_TO_THE_SCANNER: u16 = 0x36d2;
    /// *Choosing Your View of the Universe* — `FCheckScanner`'s view.
    pub const SCANNER_VIEW: u16 = 0x36b8;
    /// *Fleet Waypoints Tile* — `FCheckFleetWP` for the wrong warp, and
    /// the arms for Repeat Orders.
    pub const FLEET_WAYPOINTS_TILE: u16 = 0x5ee;
    /// *Waypoint Task Tile* — `FCheckFleetWP` for the wrong task,
    /// `FCheckXferWP` and `FCheckZip` for the wrong cargo actions.
    pub const WAYPOINT_TASK_TILE: u16 = 0x5ef;
    /// *Adding Fleet Waypoints* — `FCheckFleetWP` for a waypoint not yet
    /// there.
    pub const ADDING_WAYPOINTS: u16 = 0xbf6;
    /// *Moving Fleet Waypoints* — `FCheckFleetWP` for one at the wrong
    /// place.
    pub const MOVING_WAYPOINTS: u16 = 0xbf7;
    /// *Route* — `FCheckPlanetRoute`.
    pub const ROUTE: u16 = 0x5fb;
    /// *Transport* — `FCheckZip` with no zip dialog up, and page 60's
    /// transport order (`10f8:4be7`).
    pub const TRANSPORT: u16 = 0x5f0;
    /// *Production Tile* — `FCheckQueue` in the first two years, and the
    /// queue-length arms of pages 23 and 25.
    pub const PRODUCTION_TILE: u16 = 0x5e3;
    /// *Production Dialog* — `FCheckQueue` thereafter.
    pub const PRODUCTION_DIALOG: u16 = 0x423;
    /// *Cargo Transfer Dialogs* — `FCheckCargo`.
    pub const CARGO_TRANSFER: u16 = 0x433;
    /// *Ship Designer* — `FCheckShipBuilder`, and `FCheckBuilderPart` with
    /// the designer shut.
    pub const SHIP_DESIGNER: u16 = 0x42a;
    /// *Editing an Existing Ship Design* — `FCheckBuilderPart` with the designer up but not editing.
    pub const EDITING_A_DESIGN: u16 = 0xbe0;
    /// *Designing a New Ship from Scratch* — `FCheckBuilderPart` for the
    /// wrong part.
    pub const DESIGNING_A_SHIP: u16 = 0xbdf;
    /// *Custom Zip Orders dialog* — `FCheckZip` with the dialog up.
    pub const ZIP_ORDERS: u16 = 0x44a;
    /// *Production Templates* — `FCheckTemplate`.
    pub const PRODUCTION_TEMPLATES: u16 = 0xc2d;
    /// *Research Dialog* — `FCheckResearch`.
    pub const RESEARCH_DIALOG: u16 = 0x42e;
    /// *Other Fleets Here Tile* — the arms for a fleet to be picked from
    /// those at a planet (`10f8:46fa`, `10f8:4c73`).
    pub const OTHER_FLEETS_HERE_TILE: u16 = 0x5ed;
    /// *Fleet Composition Tile* — the arms for a split or a merge to be
    /// started (`10f8:4c8c`, `10f8:57f0`).
    pub const FLEET_COMPOSITION_TILE: u16 = 0x5ec;
    /// *Merge Fleets Dialog* — page 60 with the dialog up.
    pub const MERGE_DIALOG: u16 = 0x453;
    /// The designer wanted and shut (`10f8:47ed`, `10f8:5104`) — a number
    /// the help file has **no topic for**, so the original's Hint puts up
    /// WinHelp's *topic does not exist*; so does this project's.
    pub const DESIGNER_SHUT: u16 = 0x3e9;
}

/// What the tutor does when a rule applies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Then {
    /// Something is still to be done, and this paragraph says what.
    Say(usize),
    /// Something is still to be done; the paragraph stays the one it was.
    Same,
    /// The page is done.
    Turn,
    /// The year is done: this paragraph says so until the next is generated.
    Rest(usize),
    /// These rules decide, and if none of them applies the rules after this one.
    By(&'static [Rule]),
}

/// One of the things a page goes by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    /// What is asked, and the answer for which the rule applies. Without it the rule always does.
    pub check: Option<(Check, bool)>,
    pub then: Then,
    /// The topic of the guide the arm names itself, over the one of the last thing that failed.
    pub help: Option<u16>,
    /// What becomes of [`Check::Remembered`] when the rule applies.
    pub remember: Option<bool>,
}

impl Rule {
    const fn new(check: Option<(Check, bool)>, then: Then) -> Self {
        Self {
            check,
            then,
            help: None,
            remember: None,
        }
    }

    const fn help(self, topic: u16) -> Self {
        Self {
            help: Some(topic),
            ..self
        }
    }

    const fn remember(self) -> Self {
        Self {
            remember: Some(true),
            ..self
        }
    }

    const fn forget(self) -> Self {
        Self {
            remember: Some(false),
            ..self
        }
    }
}

/// As long as the check fails, the paragraph is what to do next.
const fn until(check: Check, paragraph: usize) -> Rule {
    Rule::new(Some((check, false)), Then::Say(paragraph))
}

/// As long as the check holds, the paragraph is what to do next.
const fn during(check: Check, paragraph: usize) -> Rule {
    Rule::new(Some((check, true)), Then::Say(paragraph))
}

/// The paragraph is what to do next.
const fn say(paragraph: usize) -> Rule {
    Rule::new(None, Then::Say(paragraph))
}

/// As long as the check fails, these rules decide.
const fn unless(check: Check, rules: &'static [Rule]) -> Rule {
    Rule::new(Some((check, false)), Then::By(rules))
}

/// As long as the check holds, these rules decide.
const fn when(check: Check, rules: &'static [Rule]) -> Rule {
    Rule::new(Some((check, true)), Then::By(rules))
}

/// The page is done if the check holds.
const fn done_if(check: Check) -> Rule {
    Rule::new(Some((check, true)), Then::Turn)
}

/// The year is done if the check holds.
const fn rest_if(check: Check, paragraph: usize) -> Rule {
    Rule::new(Some((check, true)), Then::Rest(paragraph))
}

/// The year is done.
const fn rest(paragraph: usize) -> Rule {
    Rule::new(None, Then::Rest(paragraph))
}

/// The page is done.
const TURN: Rule = Rule::new(None, Then::Turn);

/// Whoever answers what a page asks: the open game.
pub trait Asked {
    /// Whether something the page asks about the game holds. Asked `quietly`, a wrong order is
    /// no reason to complain.
    fn holds(&mut self, check: &Check, quietly: bool) -> bool;
}

impl Check {
    fn ask(&self, asked: &mut dyn Asked, quietly: bool) -> bool {
        match self {
            Self::Not(check) => !check.ask(asked, quietly),
            Self::All(checks) => checks.iter().all(|check| check.ask(asked, quietly)),
            Self::Any(checks) => checks.iter().any(|check| check.ask(asked, quietly)),
            Self::Quietly(check) => check.ask(asked, true),
            Self::Moved { from, to } => {
                let moved = to.ask(asked, true);
                if !moved {
                    from.ask(asked, quietly);
                }
                moved
            }
            check => asked.holds(check, quietly),
        }
    }
}

/// The rule that decides for a page: the first that applies, looking into those that have others.
fn decide(rules: &'static [Rule], asked: &mut dyn Asked) -> Option<&'static Rule> {
    rules.iter().find_map(|rule| {
        let applies = match &rule.check {
            Some((check, answer)) => check.ask(asked, false) == *answer,
            None => true,
        };
        match (&rule.then, applies) {
            (_, false) => None,
            (Then::By(rules), true) => decide(rules, asked),
            (_, true) => Some(rule),
        }
    })
}

/// One page of the tutorial.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    /// The year this page belongs to, counted from the tutorial's first. A page is only ever
    /// asked about in its own.
    pub turn: i16,
    /// The first paragraph of the page.
    pub idt: usize,
    pub rules: &'static [Rule],
}

impl Step {
    /// Goes by the page's rules. A page with none left is done.
    pub fn decide(&self, asked: &mut dyn Asked) -> &'static Rule {
        decide(self.rules, asked).unwrap_or(&TURN)
    }

    /// Everything the page asks, for what Complete Turn does in the player's place.
    pub fn checks(&self) -> Vec<&'static Check> {
        fn of(check: &'static Check, all: &mut Vec<&'static Check>) {
            match check {
                Check::Not(check) | Check::Quietly(check) => of(check, all),
                Check::All(checks) | Check::Any(checks) => {
                    checks.iter().for_each(|check| of(check, all));
                }
                Check::Moved { from, to } => {
                    [from, to].into_iter().for_each(|check| of(check, all))
                }
                check => all.push(check),
            }
        }
        fn through(rules: &'static [Rule], all: &mut Vec<&'static Check>) {
            for rule in rules {
                if let Some((check, _)) = &rule.check {
                    of(check, all);
                }
                if let Then::By(rules) = &rule.then {
                    through(rules, all);
                }
            }
        }
        let mut all = Vec::new();
        through(self.rules, &mut all);
        all
    }
}

/// The step whose page begins at `idt`.
#[must_use]
pub fn step(idt: usize) -> Option<&'static Step> {
    STEPS.iter().find(|step| step.idt == idt)
}

/// What the page wanted looked at was, or Complete Turn stands in for the player.
const LOOKED: Check = Check::Any(&[Check::Remembered, Check::Completed]);

/// The planet the tutorial starts on.
const HOME: i16 = 0x0d;

/// Cargo or ships are being passed on, which one dialog of the original's does for both
/// (`mdXferDlg`).
const TRANSFER: Check = Check::Any(&[
    Check::Open(Dialog::CargoTransfer),
    Check::Open(Dialog::SplitFleet),
]);

const fn fleet(id: i16) -> Check {
    Check::Selected {
        class: grobj::FLEET,
        id,
    }
}

const fn planet(id: i16) -> Check {
    Check::Selected {
        class: grobj::PLANET,
        id,
    }
}

const fn planet_shown(id: u16) -> Check {
    Check::Shown {
        class: grobj::PLANET,
        id: Some(id),
    }
}

const fn fleet_shown(id: u16) -> Check {
    Check::Shown {
        class: grobj::FLEET,
        id: Some(id),
    }
}

/// A fleet's waypoint on a planet, with whatever task.
const fn goes_to(fleet: u16, order: usize, planet: u16) -> Check {
    tasked(fleet, order, planet, ANY)
}

/// A fleet's waypoint on a planet, with nothing to do there.
const fn leg(fleet: u16, order: usize, planet: u16) -> Check {
    tasked(fleet, order, planet, 0)
}

const fn tasked(fleet: u16, order: usize, planet: u16, task: u16) -> Check {
    Check::FleetWaypoint {
        fleet,
        order,
        class: grobj::PLANET,
        id: planet,
        task,
        warp: ANY,
    }
}

/// A fleet's waypoint on another fleet, with whatever task.
const fn follows(fleet: u16, order: usize, other: u16) -> Check {
    Check::FleetWaypoint {
        fleet,
        order,
        class: grobj::FLEET,
        id: other,
        task: ANY,
        warp: ANY,
    }
}

const fn merges_with(fleet: u16, other: u16) -> Check {
    Check::FleetWaypoint {
        fleet,
        order: 1,
        class: grobj::FLEET,
        id: other,
        task: task::MERGE as u16,
        warp: ANY,
    }
}

const fn colonizes(fleet: u16, planet: u16) -> Check {
    Check::Colonizes { fleet, planet }
}

const fn transports(fleet: u16, order: usize, planet: u16, goal: [XferAction; 5]) -> Check {
    Check::Transports {
        fleet,
        order,
        planet,
        goal,
    }
}

const fn colonists(fleet: u16, colonists: i32) -> Check {
    Check::Cargo { fleet, colonists }
}

const fn orders(fleet: u16, count: usize) -> Check {
    Check::Orders {
        fleet,
        count,
        cmp: Cmp::Exactly,
    }
}

/// A planet's queue has at least so many entries.
const fn queued(planet: i16, count: usize) -> Check {
    Check::QueueLength {
        planet,
        count,
        cmp: Cmp::AtLeast,
    }
}

/// The home planet has a ship of a design in its queue.
const fn ships(slot: usize, design: u16, count: u16) -> Check {
    Check::Queue {
        planet: HOME,
        slot,
        ship: true,
        item: design,
        count,
        no_research: false,
    }
}

/// The home planet has something else in its queue.
const fn builds(slot: usize, item: u16, count: u16) -> Check {
    Check::Queue {
        planet: HOME,
        slot,
        ship: false,
        item,
        count,
        no_research: false,
    }
}

/// A colony has something in its queue, and puts only what is left over into research.
const fn colony_builds(planet: i16, slot: usize, item: u16, count: u16) -> Check {
    Check::Queue {
        planet,
        slot,
        ship: false,
        item,
        count,
        no_research: true,
    }
}

const fn research(field: usize, next: u8, pct: u8) -> Check {
    Check::Research { field, next, pct }
}

const fn designs(count: usize) -> Check {
    Check::Designs {
        count,
        cmp: Cmp::AtLeast,
    }
}

const fn designer(list: DesignerList, chosen: Option<usize>) -> Check {
    Check::DesignerShows { list, chosen }
}

/// A design is being made.
const EDITING: Check = designer(DesignerList::Editing, None);

/// So many of whatever is in a slot of the design being made.
const fn slot(slot: usize, count: u8) -> Check {
    Check::SlotCount {
        slot,
        count: Some(count),
    }
}

/// Something is in a slot of the design being made.
const fn slot_filled(slot: usize) -> Check {
    Check::SlotCount { slot, count: None }
}

/// The colonizer's design has the better engine.
const BETTER_COLONIZER: Check = Check::KeptDesignItem {
    design: 2,
    item: parts::DADDY_LONG_LEGS_7,
};

/// The views of the map the pages ask for, by their buttons.
const NORMAL_VIEW: Check = Check::View(0);
const HABITABILITY_VIEW: Check = Check::View(3);

/// The zip menu's QuikDrop (`rgiaQuikDrop`): everything out, fuel as dunnage.
const QUIK_DROP: [XferAction; 5] = [
    XferAction::UnloadAll,
    XferAction::UnloadAll,
    XferAction::UnloadAll,
    XferAction::UnloadAll,
    XferAction::LoadDunnage,
];

/// The zip menu's QuikLoad (`rgiaQuikLoad`): the minerals in, the colonists left, fuel as dunnage.
const QUIK_LOAD: [XferAction; 5] = [
    XferAction::LoadAll,
    XferAction::LoadAll,
    XferAction::LoadAll,
    XferAction::None,
    XferAction::LoadDunnage,
];

/// The colonists out and nothing else (`rgiaUnloadAllCol`).
const UNLOAD_COLONISTS: [XferAction; 5] = [
    XferAction::None,
    XferAction::None,
    XferAction::None,
    XferAction::UnloadAll,
    XferAction::None,
];

/// The colonists in and nothing else (`rgiaLoadAllCol`).
const LOAD_COLONISTS: [XferAction; 5] = [
    XferAction::None,
    XferAction::None,
    XferAction::None,
    XferAction::LoadAll,
    XferAction::None,
];

/// The name the page gives its zip order.
const DROP_COL: u16 = 0x203;

const TRANSPORT: u16 = task::TRANSPORT as u16;
const REMOTE_MINING: u16 = task::REMOTE_MINING as u16;
const SCRAP: u16 = task::SCRAP as u16;
const LAY_MINES: u16 = task::LAY_MINES as u16;

/// The tutorial's pages, in order: eighty of them, eight paragraphs each, over the years 0 to 36.
pub static STEPS: &[Step] = {
    use Check::{
        All, AllRead, Any, AtAnotherFleet, FleetExists, Moved, Not, Open, Quietly, Read,
        Remembered, Repeats, Template,
    };
    use Dialog::{
        Battle, Browser, Designer, MergeFleets, Production, Report, Research, SplitFleet,
        Templates, ZipOrders,
    };
    &[
        Step {
            turn: 0,
            idt: 0x00,
            rules: &[until(AllRead, 0x05)],
        },
        Step {
            turn: 0,
            idt: 0x08,
            rules: &[until(fleet(0), 0x0b), until(leg(0, 1, 0x0c), 0x0f)],
        },
        Step {
            turn: 0,
            idt: 0x10,
            rules: &[
                until(fleet(1), 0x12).help(topic::KEYBOARD_SHORTCUTS),
                until(leg(1, 1, 0x10), 0x15),
            ],
        },
        // On from fleet to fleet with the n key: the paragraph goes along.
        Step {
            turn: 0,
            idt: 0x18,
            rules: &[
                unless(
                    fleet(4),
                    &[during(fleet(3), 0x1d), during(fleet(2), 0x1b), say(0x19)],
                ),
                until(leg(4, 1, 0x0f), 0x1f),
            ],
        },
        Step {
            turn: 0,
            idt: 0x20,
            rules: &[
                during(All(&[fleet(4), Not(&LOOKED)]), 0x20),
                during(All(&[fleet(5), Not(&LOOKED)]), 0x22),
                rest_if(research(1, 6, 15), 0x27),
                until(Open(Research), 0x25),
                say(0x26),
            ],
        },
        Step {
            turn: 1,
            idt: 0x28,
            rules: &[
                rest_if(builds(0, item::FACTORY, 20), 0x2f),
                until(Open(Production), 0x2a),
                say(0x2b),
            ],
        },
        Step {
            turn: 2,
            idt: 0x30,
            rules: &[
                done_if(leg(1, 1, 0x15)),
                during(All(&[Not(&fleet(0)), Not(&leg(0, 1, 0x09))]), 0x30),
                until(leg(0, 1, 0x09), 0x32),
                until(leg(0, 2, 0x03), 0x33),
                until(leg(0, 3, 0x08), 0x34),
                until(leg(0, 4, 0x05), 0x35),
                until(leg(0, 5, 0x02), 0x36),
                until(fleet(1), 0x37),
            ],
        },
        Step {
            turn: 2,
            idt: 0x38,
            rules: &[
                done_if(leg(4, 1, 0x0e)),
                until(leg(1, 1, 0x15), 0x39),
                until(leg(1, 2, 0x13), 0x3a),
                until(leg(1, 3, 0x14), 0x3b),
                until(leg(1, 4, 0x07), 0x3c),
                during(All(&[Not(&Read(2)), Not(&fleet(4))]), 0x3d),
                until(fleet(4), 0x3f),
            ],
        },
        Step {
            turn: 2,
            idt: 0x40,
            rules: &[
                done_if(tasked(5, 1, 0x0c, REMOTE_MINING)),
                until(leg(4, 1, 0x0e), 0x40),
                until(leg(4, 2, 0x11), 0x41),
                until(leg(4, 3, 0x12), 0x42),
                until(leg(4, 4, 0x17), 0x43),
                until(leg(4, 5, 0x16), 0x44),
                during(All(&[Not(&Read(4)), Not(&planet_shown(0x0c))]), 0x45),
                until(planet_shown(0x0c), 0x47),
            ],
        },
        Step {
            turn: 2,
            idt: 0x48,
            rules: &[
                done_if(colonizes(2, 0x10)),
                unless(
                    tasked(5, 1, 0x0c, REMOTE_MINING),
                    &[
                        unless(leg(5, 1, 0x0c), &[until(fleet(5), 0x4c), say(0x4d)]),
                        say(0x4f),
                    ],
                ),
                TURN.forget(),
            ],
        },
        // The first planet to look at has a pop-up of its own; the second ends the page.
        Step {
            turn: 2,
            idt: 0x50,
            rules: &[
                done_if(colonizes(2, 0x10)),
                done_if(planet_shown(0x10)),
                when(
                    planet_shown(0x0f),
                    &[during(AllRead, 0x56), until(Remembered, 0x53), say(0x54)],
                ),
                Rule::new(None, Then::Same),
            ],
        },
        Step {
            turn: 2,
            idt: 0x58,
            rules: &[
                unless(
                    colonists(2, 25),
                    &[
                        until(fleet(2), 0x59),
                        until(TRANSFER, 0x5a).help(topic::LOCATION_TILE),
                        say(0x5b),
                    ],
                ),
                rest_if(colonizes(2, 0x10), 0x5f),
                unless(leg(2, 1, 0x10), &[until(fleet(2), 0x59), say(0x5c)]),
                say(0x5d),
            ],
        },
        Step {
            turn: 3,
            idt: 0x60,
            rules: &[
                until(Check::Filtered(message::BUILT_FACTORIES), 0x61),
                done_if(builds(0, item::AUTO_FACTORY, 30)),
                until(All(&[Read(1), planet(HOME)]), 0x62),
                until(Open(Production), 0x65),
                say(0x66),
            ],
        },
        Step {
            turn: 3,
            idt: 0x68,
            rules: &[
                unless(
                    All(&[
                        colony_builds(0x10, 0, item::FACTORY, 3),
                        colony_builds(0x10, 1, item::MINE, 3),
                    ]),
                    &[
                        until(All(&[Read(3), planet(0x10)]), 0x68),
                        until(Open(Production), 0x6a),
                        say(0x6b),
                    ],
                ),
                unless(
                    colonists(3, 210),
                    &[until(fleet(3), 0x6d), until(TRANSFER, 0x6e), say(0x6f)],
                ),
            ],
        },
        Step {
            turn: 3,
            idt: 0x70,
            rules: &[
                unless(
                    transports(3, 1, 0x10, QUIK_DROP),
                    &[
                        until(goes_to(3, 1, 0x10), 0x70),
                        until(tasked(3, 1, 0x10, TRANSPORT), 0x71),
                        say(0x72),
                    ],
                ),
                done_if(Not(&Check::Orders {
                    fleet: 0,
                    count: 6,
                    cmp: Cmp::AtLeast,
                })),
                done_if(fleet(0)),
                until(planet_shown(0x09), 0x73),
                say(0x76),
            ],
        },
        // A waypoint is deleted: the fleet has one order less.
        Step {
            turn: 3,
            idt: 0x78,
            rules: &[
                when(orders(0, 6), &[until(planet_shown(0x09), 0x79), say(0x7b)]),
                rest(0x7f).forget(),
            ],
        },
        Step {
            turn: 4,
            idt: 0x80,
            rules: &[
                when(
                    orders(4, 6),
                    &[
                        unless(
                            fleet(4),
                            &[
                                until(Any(&[planet_shown(0x0e), fleet_shown(4)]), 0x80),
                                say(0x82),
                            ],
                        ),
                        until(planet_shown(0x0e), 0x83),
                        say(0x84),
                    ],
                ),
                done_if(Check::QueueLength {
                    planet: HOME,
                    count: 3,
                    cmp: Cmp::Exactly,
                }),
                done_if(planet(HOME)),
                until(planet_shown(0x15), 0x85),
                say(0x87),
            ],
        },
        Step {
            turn: 4,
            idt: 0x88,
            rules: &[
                rest_if(
                    All(&[
                        Check::QueueLength {
                            planet: HOME,
                            count: 3,
                            cmp: Cmp::Exactly,
                        },
                        ships(1, 2, 1),
                    ]),
                    0x8f,
                ),
                until(Open(Production), 0x88),
                say(0x89),
            ],
        },
        Step {
            turn: 5,
            idt: 0x90,
            rules: &[
                unless(
                    colonists(2, 25),
                    &[until(fleet(2), 0x90), until(TRANSFER, 0x92), say(0x94)],
                ),
                done_if(goes_to(2, 1, 0x0e)),
                until(HABITABILITY_VIEW, 0x96),
                say(0x97),
            ],
        },
        Step {
            turn: 5,
            idt: 0x98,
            rules: &[
                until(colonizes(2, 0x0e), 0x98),
                unless(
                    goes_to(3, 1, 0x0d),
                    &[until(NORMAL_VIEW, 0x99), until(fleet(3), 0x9a), say(0x9b)],
                ),
                when(
                    orders(0, 5),
                    &[until(Any(&[AllRead, planet(0x10)]), 0x9c), say(0x9e)],
                ),
                rest(0x9f),
            ],
        },
        Step {
            turn: 6,
            idt: 0xa0,
            rules: &[
                unless(
                    transports(3, 1, 0x0c, QUIK_LOAD),
                    &[
                        unless(goes_to(3, 1, 0x0c), &[until(fleet(3), 0xa0), say(0xa3)]),
                        until(tasked(3, 1, 0x0c, TRANSPORT), 0xa4),
                        say(0xa5),
                    ],
                ),
                until(goes_to(3, 2, 0x0d), 0xa6),
            ],
        },
        // The second waypoint takes over the task of the first, which is no mistake yet.
        Step {
            turn: 6,
            idt: 0xa8,
            rules: &[
                until(Quietly(&transports(3, 2, 0x0d, QUIK_DROP)), 0xaa),
                until(Repeats(3), 0xab).help(topic::FLEET_WAYPOINTS_TILE),
                rest_if(
                    All(&[
                        Check::QueueLength {
                            planet: HOME,
                            count: 3,
                            cmp: Cmp::Exactly,
                        },
                        ships(1, 2, 1),
                    ]),
                    0xaf,
                ),
                until(planet(HOME), 0xad),
                say(0xae).help(topic::PRODUCTION_DIALOG),
            ],
        },
        Step {
            turn: 7,
            idt: 0xb0,
            rules: &[
                until(colonists(6, 25), 0xb0),
                unless(
                    colonizes(6, 0x12),
                    &[until(HABITABILITY_VIEW, 0xb1), say(0xb3)],
                ),
                until(queued(HOME, 3), 0xb5).help(topic::PRODUCTION_TILE),
                until(ships(1, 2, 3), 0xb5),
                until(NORMAL_VIEW, 0xb6),
            ],
        },
        Step {
            turn: 7,
            idt: 0xb8,
            rules: &[
                unless(
                    Check::Filtered(message::BUILT_MINES),
                    &[until(Read(3), 0xb8), say(0xba)],
                ),
                unless(
                    All(&[
                        colony_builds(0x10, 0, item::AUTO_FACTORY, 10),
                        colony_builds(0x10, 1, item::AUTO_MINE, 10),
                    ]),
                    &[
                        unless(planet(0x10), &[until(Read(4), 0xbb), say(0xbc)]),
                        until(Open(Production), 0xbc),
                        say(0xbd),
                    ],
                ),
                until(AllRead, 0xbe).forget(),
                TURN.forget(),
            ],
        },
        // An enemy's ship to look at, once.
        Step {
            turn: 7,
            idt: 0xc0,
            rules: &[
                until(Any(&[LOOKED, fleet_shown(0x200)]), 0xc0),
                until(queued(HOME, 4), 0xc4)
                    .help(topic::PRODUCTION_TILE)
                    .remember(),
                until(ships(2, 0, 2), 0xc4).remember(),
                rest(0xc6).remember(),
            ],
        },
        // Two colonizers are split into a fleet each: the player has a fleet more then.
        Step {
            turn: 8,
            idt: 0xc8,
            rules: &[
                done_if(All(&[Check::Fleets(11), colonizes(10, 0x08)])),
                when(
                    Any(&[Check::Fleets(9), Open(SplitFleet)]),
                    &[
                        until(fleet(7), 0xc8),
                        during(Open(SplitFleet), 0xcb),
                        say(0xca),
                    ],
                ),
                until(
                    All(&[colonists(7, 50), tasked(7, 1, 0x08, task::COLONIZE as u16)]),
                    0xcd,
                ),
                say(0xce),
            ],
        },
        Step {
            turn: 8,
            idt: 0xd0,
            rules: &[
                until(
                    Moved {
                        from: &colonizes(7, 0x08),
                        to: &colonizes(7, 0x11),
                    },
                    0xd1,
                ),
                unless(goes_to(8, 1, 0x09), &[until(fleet(8), 0xd4), say(0xd6)]),
                TURN.forget(),
            ],
        },
        Step {
            turn: 8,
            idt: 0xd8,
            rules: &[
                until(Check::Filtered(message::HAS_UNLOADED), 0xd8).forget(),
                done_if(research(1, 6, 30)),
                until(AllRead, 0xd9).forget(),
                unless(LOOKED, &[until(planet_shown(0x05), 0xd9), say(0xdb)]),
                until(Open(Research), 0xdd),
                TURN.forget(),
            ],
        },
        // A pop-up of the research dialog is looked at before the budget is changed.
        Step {
            turn: 8,
            idt: 0xe0,
            rules: &[
                when(Open(Research), &[until(Remembered, 0xe2), say(0xe4)]),
                until(research(1, 6, 30), 0xe4),
                rest(0xe6),
            ],
        },
        Step {
            turn: 9,
            idt: 0xe8,
            rules: &[
                unless(
                    research(1, 3, 30),
                    &[until(Open(Research), 0xe8), say(0xec)],
                ),
                until(Check::Filtered(message::MINING_ROBOTS_LOADED), 0xee),
            ],
        },
        Step {
            turn: 9,
            idt: 0xf0,
            rules: &[
                unless(
                    colonizes(9, 0x02),
                    &[
                        unless(fleet(9), &[until(planet_shown(0x02), 0xf0), say(0xf1)]),
                        until(colonists(9, 25), 0xf2),
                        say(0xf3),
                    ],
                ),
                until(Quietly(&goes_to(0, 1, 0x04)), 0xf5),
                rest(0xf7),
            ],
        },
        Step {
            turn: 10,
            idt: 0xf8,
            rules: &[
                until(Check::Filtered(message::FLEET_DISMANTLED), 0xf8).forget(),
                unless(
                    All(&[
                        colony_builds(0x0e, 0, item::AUTO_FACTORY, 3),
                        colony_builds(0x0e, 1, item::AUTO_MINE, 3),
                    ]),
                    &[
                        until(planet(0x0e), 0xf9),
                        until(Open(Production), 0xfa),
                        say(0xfb),
                    ],
                ),
                unless(
                    Template(0),
                    &[until(Open(Production), 0xfe), until(Open(Templates), 0xff)],
                ),
            ],
        },
        Step {
            turn: 10,
            idt: 0x100,
            rules: &[
                until(Template(0), 0x100),
                during(All(&[Not(&Remembered), Open(Production)]), 0x101),
                unless(
                    All(&[queued(HOME, 3), ships(1, 2, 1)]),
                    &[
                        unless(
                            Any(&[Remembered, planet(HOME)]),
                            &[until(planet_shown(0x17), 0x103), say(0x104).remember()],
                        ),
                        say(0x104).help(topic::PRODUCTION_DIALOG),
                    ],
                ),
                until(All(&[queued(HOME, 4), ships(2, 3, 1)]), 0x106)
                    .help(topic::PRODUCTION_DIALOG),
                rest(0x107),
            ],
        },
        Step {
            turn: 11,
            idt: 0x108,
            rules: &[
                unless(goes_to(0, 1, 0x0a), &[until(fleet(0), 0x108), say(0x109)]),
                unless(
                    tasked(1, 1, 0x0d, SCRAP),
                    &[until(fleet(1), 0x10a), say(0x10c)],
                ),
                until(goes_to(4, 1, 0x0d), 0x10d),
                until(follows(8, 1, 0x200), 0x10f),
            ],
        },
        Step {
            turn: 11,
            idt: 0x110,
            rules: &[
                unless(colonizes(2, 0x04), &[until(fleet(2), 0x110), say(0x112)]),
                unless(colonists(11, 210), &[until(fleet(11), 0x113), say(0x114)]),
                until(goes_to(11, 1, 0x05), 0x114),
                until(tasked(11, 1, 0x05, TRANSPORT), 0x115),
                done_if(transports(11, 1, 0x05, UNLOAD_COLONISTS)).forget(),
                until(All(&[fleet(11), Check::ColonistsOffered]), 0x116),
                say(0x117),
            ],
        },
        // The browser is opened and closed again, and the messages read on.
        Step {
            turn: 11,
            idt: 0x118,
            rules: &[
                until(All(&[queued(HOME, 2), builds(0, item::MINE, 70)]), 0x118),
                unless(
                    research(3, 5, 30),
                    &[until(Open(Research), 0x119), say(0x11a)],
                ),
                done_if(fleet(8)),
                unless(
                    All(&[Remembered, Read(11), Not(&Open(Browser))]),
                    &[during(Open(Browser), 0x11c).remember(), say(0x11b)],
                ),
                until(Read(13), 0x11d),
                say(0x11e),
            ],
        },
        Step {
            turn: 11,
            idt: 0x120,
            rules: &[
                unless(LOOKED, &[until(Open(Battle), 0x121), say(0x122)]),
                rest_if(Not(&AllRead), 0x123),
                rest(0x127),
            ],
        },
        // Salvage lies beside the planet: anything but a planet or a fleet will do.
        Step {
            turn: 12,
            idt: 0x128,
            rules: &[
                done_if(queued(0x08, 3)),
                done_if(fleet_shown(3)),
                during(
                    Check::Shown {
                        class: grobj::THING,
                        id: None,
                    },
                    0x12f,
                ),
                until(All(&[Read(1), fleet(8)]), 0x129),
                say(0x12c),
            ],
        },
        Step {
            turn: 12,
            idt: 0x130,
            rules: &[
                until(Read(5), 0x132),
                until(Read(6), 0x134),
                until(planet(0x12), 0x136),
            ],
        },
        Step {
            turn: 12,
            idt: 0x138,
            rules: &[
                rest_if(All(&[queued(HOME, 3), ships(1, 3, 2)]), 0x13f),
                unless(
                    All(&[queued(0x08, 3), colony_builds(0x08, 0, item::TERRAFORM, 2)]),
                    &[until(planet(0x08), 0x139), say(0x13c)],
                ),
                say(0x13e),
            ],
        },
        Step {
            turn: 13,
            idt: 0x140,
            rules: &[
                done_if(Check::Designs {
                    count: 7,
                    cmp: Cmp::Exactly,
                }),
                unless(
                    transports(0, 1, 0x08, UNLOAD_COLONISTS),
                    &[
                        until(colonists(0, 210), 0x140).forget(),
                        say(0x141).forget(),
                    ],
                ),
                until(Read(3), 0x142),
                until(research(5, 2, 30), 0x144),
                unless(
                    LOOKED,
                    &[until(Open(Browser), 0x145), say(0x147).remember()],
                ),
                until(Open(Designer), 0x147),
            ],
        },
        // A miner on the hull the page names, slot by slot.
        Step {
            turn: 13,
            idt: 0x148,
            rules: &[
                done_if(All(&[
                    Not(&Open(Designer)),
                    Check::Designs {
                        count: 7,
                        cmp: Cmp::Exactly,
                    },
                ])),
                unless(
                    EDITING,
                    &[
                        during(designer(DesignerList::Hulls, Some(7)), 0x14a),
                        during(designer(DesignerList::Hulls, None), 0x149),
                        say(0x148),
                    ],
                ),
                until(slot_filled(0), 0x14c).help(topic::DESIGNING_A_SHIP),
                until(
                    Check::Part {
                        slot: 0,
                        category: category::ENGINE,
                        item: parts::LONG_HUMP_6,
                        count: 1,
                    },
                    0x14c,
                ),
                until(slot_filled(1), 0x14d).help(topic::DESIGNING_A_SHIP),
                until(
                    Check::Part {
                        slot: 1,
                        category: category::SCANNER,
                        item: parts::RHINO_SCANNER,
                        count: 1,
                    },
                    0x14d,
                ),
                unless(
                    All(&[slot_filled(2), slot_filled(3)]),
                    &[
                        until(designer(DesignerList::Editing, Some(8)), 0x14e),
                        say(0x14f).help(topic::DESIGNING_A_SHIP),
                    ],
                ),
            ],
        },
        // The new design goes second, or anywhere once the queue is longer than three.
        Step {
            turn: 13,
            idt: 0x150,
            rules: &[
                when(Open(Designer), &[until(EDITING, 0x152), say(0x151)]),
                until(queued(HOME, 3), 0x153),
                until(Any(&[queued(HOME, 4), ships(1, 6, 1)]), 0x153),
                unless(
                    All(&[queued(HOME, 4), builds(0, item::MINE, 100)]),
                    &[until(Open(Production), 0x155).forget(), say(0x156).forget()],
                ),
            ],
        },
        // The lines of the queue are clicked on to see when they are done.
        Step {
            turn: 13,
            idt: 0x158,
            rules: &[
                until(LOOKED, 0x158),
                until(AllRead, 0x159),
                until(goes_to(8, 1, 0x0d), 0x15c),
                rest(0x15e),
            ],
        },
        Step {
            turn: 14,
            idt: 0x160,
            rules: &[
                rest_if(
                    All(&[
                        queued(0x02, 3),
                        colony_builds(0x02, 0, item::AUTO_MIN_TERRAFORM, 2),
                        Template(1),
                    ]),
                    0x166,
                ),
                unless(planet(0x02), &[until(planet(0x11), 0x160), say(0x162)]),
                say(0x164),
            ],
        },
        Step {
            turn: 15,
            idt: 0x168,
            rules: &[
                until(goes_to(8, 1, 0x0b), 0x168),
                until(colonists(6, 210), 0x169).forget(),
                unless(
                    LOOKED,
                    &[
                        until(Open(Report), 0x16b),
                        during(
                            Check::ReportSorted {
                                column: 4,
                                ascending: None,
                                subsort: None,
                            },
                            0x16e,
                        )
                        .remember(),
                        say(0x16c).remember(),
                    ],
                ),
                until(transports(6, 1, 0x05, UNLOAD_COLONISTS), 0x16f),
            ],
        },
        Step {
            turn: 15,
            idt: 0x170,
            rules: &[
                unless(
                    LOOKED,
                    &[until(Open(Research), 0x170), say(0x173).remember()],
                ),
                until(goes_to(11, 1, 0x0d), 0x174),
                rest(0x176),
            ],
        },
        Step {
            turn: 16,
            idt: 0x178,
            rules: &[
                until(goes_to(4, 1, 0x05), 0x178),
                when(orders(7, 1), &[until(fleet(7), 0x179), say(0x17a)]),
                during(Quietly(&goes_to(7, 1, 0x0c)), 0x17a),
                until(merges_with(7, 5), 0x17a),
                unless(
                    All(&[
                        queued(HOME, 2),
                        builds(0, item::AUTO_FACTORY, 60),
                        builds(1, item::AUTO_MINE, 60),
                    ]),
                    &[until(Open(Production), 0x17c), say(0x17d)],
                ),
                until(research(2, 3, 30), 0x17e),
                rest(0x17f),
            ],
        },
        Step {
            turn: 17,
            idt: 0x180,
            rules: &[
                unless(goes_to(0, 1, 0x0d), &[until(AllRead, 0x180), say(0x181)]),
                rest(0x183),
            ],
        },
        Step {
            turn: 18,
            idt: 0x188,
            rules: &[
                until(All(&[queued(HOME, 3), ships(0, 3, 1)]), 0x188),
                until(Read(5), 0x189).forget(),
                unless(
                    LOOKED,
                    &[
                        until(planet(0x10), 0x189),
                        until(Open(Research), 0x18b),
                        say(0x18c),
                    ],
                ),
                during(Open(Research), 0x18e),
                rest(0x18f),
            ],
        },
        // Freighters that go on by themselves: there with colonists, back for more, and again.
        Step {
            turn: 19,
            idt: 0x190,
            rules: &[
                until(colonists(11, 210), 0x190),
                until(transports(11, 1, 0x05, UNLOAD_COLONISTS), 0x191),
                until(Quietly(&transports(11, 2, 0x0d, LOAD_COLONISTS)), 0x192),
                until(Repeats(11), 0x193).help(topic::FLEET_WAYPOINTS_TILE),
                unless(colonists(1, 210), &[until(fleet(1), 0x196), say(0x197)]),
            ],
        },
        Step {
            turn: 19,
            idt: 0x198,
            rules: &[
                until(transports(1, 1, 0x02, UNLOAD_COLONISTS), 0x198),
                until(Quietly(&transports(1, 2, 0x0d, LOAD_COLONISTS)), 0x199),
                until(Repeats(1), 0x19a).help(topic::FLEET_WAYPOINTS_TILE),
                until(queued(0x10, 3), 0x19c).help(topic::FLEET_WAYPOINTS_TILE),
                until(colony_builds(0x10, 2, item::AUTO_MAX_TERRAFORM, 1), 0x19c),
                until(goes_to(6, 1, 0x0d), 0x19d),
                rest(0x19e),
            ],
        },
        // A starbase with a stargate. Its line in the queue is the second starbase design.
        Step {
            turn: 20,
            idt: 0x1a0,
            rules: &[
                until(goes_to(8, 1, 0x06), 0x1a0),
                until(research(3, 1, 30), 0x1a1),
                when(
                    Any(&[Check::StarbaseDesigns(1), Open(Designer)]),
                    &[
                        until(Open(Designer), 0x1a2),
                        during(
                            All(&[
                                Not(&All(&[EDITING, Check::DesignerOnStarbases])),
                                Check::StarbaseDesigns(1),
                            ]),
                            0x1a3,
                        ),
                        until(slot_filled(0), 0x1a4),
                        say(0x1a5),
                    ],
                ),
                until(All(&[queued(HOME, 4), ships(1, 17, 1)]), 0x1a6),
                rest(0x1a7),
            ],
        },
        Step {
            turn: 21,
            idt: 0x1a8,
            rules: &[
                until(colonists(0, 210), 0x1a8),
                until(transports(0, 1, 0x05, UNLOAD_COLONISTS), 0x1a9),
                unless(
                    Check::Zip {
                        slot: 0,
                        goal: UNLOAD_COLONISTS,
                        name: DROP_COL,
                    },
                    &[until(Open(ZipOrders), 0x1ab), say(0x1ac)],
                ),
                until(Quietly(&transports(0, 2, 0x0d, LOAD_COLONISTS)), 0x1ae),
                until(Repeats(0), 0x1af).help(topic::FLEET_WAYPOINTS_TILE),
            ],
        },
        // The planets' report by the average of the concentrations, the best first.
        Step {
            turn: 21,
            idt: 0x1b0,
            rules: &[
                until(AllRead, 0x1b0),
                unless(
                    LOOKED,
                    &[
                        until(Open(Report), 0x1b2),
                        during(
                            Check::ReportSorted {
                                column: 11,
                                ascending: Some(false),
                                subsort: Some(3),
                            },
                            0x1b7,
                        )
                        .remember(),
                        say(0x1b3),
                    ],
                ),
                rest(0x1b7),
            ],
        },
        Step {
            turn: 22,
            idt: 0x1b8,
            rules: &[
                done_if(Check::Fuel {
                    fleet: 3,
                    amount: 383,
                }),
                until(fleet(3), 0x1b8),
                say(0x1bd).help(topic::OTHER_FLEETS_HERE_TILE),
            ],
        },
        // A mine layer.
        Step {
            turn: 22,
            idt: 0x1c0,
            rules: &[
                until(All(&[queued(HOME, 4), ships(1, 3, 1)]), 0x1c0),
                until(research(1, 2, 30), 0x1c1),
                until(AllRead, 0x1c2),
                when(
                    Any(&[Not(&designs(8)), Open(Designer)]),
                    &[
                        until(Open(Designer), 0x1c2).help(topic::DESIGNER_SHUT),
                        until(Any(&[designs(8), EDITING]), 0x1c3),
                        until(slot_filled(0), 0x1c4).help(topic::DESIGNING_A_SHIP),
                        until(
                            Check::Part {
                                slot: 0,
                                category: category::ENGINE,
                                item: parts::DADDY_LONG_LEGS_7,
                                count: 1,
                            },
                            0x1c4,
                        ),
                        until(slot_filled(2), 0x1c5).help(topic::DESIGNING_A_SHIP),
                        until(
                            Check::Part {
                                slot: 2,
                                category: category::MINES,
                                item: parts::MINE_DISPENSER_50,
                                count: 3,
                            },
                            0x1c5,
                        ),
                        say(0x1c6).help(topic::DESIGNING_A_SHIP),
                    ],
                ),
                until(All(&[queued(HOME, 5), ships(2, 7, 1)]), 0x1c7),
            ],
        },
        Step {
            turn: 22,
            idt: 0x1c8,
            rules: &[
                unless(
                    follows(4, 1, 0x204),
                    &[
                        unless(fleet(4), &[until(fleet_shown(0x204), 0x1c8), say(0x1ca)]),
                        say(0x1cb),
                    ],
                ),
                rest(0x1cd).forget(),
            ],
        },
        Step {
            turn: 23,
            idt: 0x1d0,
            rules: &[
                done_if(colonists(6, 210)),
                until(Any(&[Read(1), fleet(4)]), 0x1d0).forget(),
                until(Any(&[Read(2), fleet(6)]), 0x1d4),
                unless(
                    LOOKED,
                    &[
                        during(
                            Check::ReportSorted {
                                column: 2,
                                ascending: None,
                                subsort: None,
                            },
                            0x1d7,
                        )
                        .remember(),
                        say(0x1d5),
                    ],
                ),
            ],
        },
        // Two fleets are merged: the second is gone then.
        Step {
            turn: 23,
            idt: 0x1d8,
            rules: &[
                until(colonists(6, 210), 0x1d8),
                until(goes_to(6, 1, 0x11), 0x1d8),
                until(tasked(6, 1, 0x11, TRANSPORT), 0x1d9),
                until(transports(6, 1, 0x11, UNLOAD_COLONISTS), 0x1da).help(topic::TRANSPORT),
                done_if(Not(&FleetExists(2))).forget(),
                until(Read(3), 0x1db),
                unless(
                    fleet(3),
                    &[
                        until(fleet(2), 0x1db).help(topic::OTHER_FLEETS_HERE_TILE),
                        say(0x1dd).help(topic::OTHER_FLEETS_HERE_TILE),
                    ],
                ),
                until(Open(MergeFleets), 0x1de).help(topic::FLEET_COMPOSITION_TILE),
                say(0x1df).help(topic::MERGE_DIALOG),
            ],
        },
        Step {
            turn: 23,
            idt: 0x1e0,
            rules: &[
                until(tasked(7, 0, 0x0d, LAY_MINES), 0x1e0),
                until(All(&[queued(HOME, 3), ships(0, 6, 1)]), 0x1e1).forget(),
                unless(
                    All(&[Read(14), Any(&[fleet(4), fleet(8)]), LOOKED]),
                    &[during(Open(Battle), 0x1e2).remember(), say(0x1e2)],
                ),
                until(AtAnotherFleet(4), 0x1e4).help(topic::FLEET_WAYPOINTS_TILE),
                unless(
                    Check::Orders {
                        fleet: 8,
                        count: 3,
                        cmp: Cmp::AtLeast,
                    },
                    &[
                        until(All(&[AllRead, fleet(8)]), 0x1e5),
                        until(
                            Moved {
                                from: &goes_to(8, 1, 0x06),
                                to: &goes_to(8, 1, 0x01),
                            },
                            0x1e6,
                        ),
                        say(0x1e7),
                    ],
                ),
                until(goes_to(8, 2, 0x00), 0x1e7),
                rest(0x1e7),
            ],
        },
        Step {
            turn: 24,
            idt: 0x1e8,
            rules: &[
                until(goes_to(4, 1, 0x05), 0x1e8),
                until(
                    Moved {
                        from: &goes_to(2, 1, 0x0c),
                        to: &merges_with(2, 5),
                    },
                    0x1e9,
                ),
                until(AllRead, 0x1ea),
                rest(0x1ec),
            ],
        },
        // The colonizer's design is edited in place.
        Step {
            turn: 25,
            idt: 0x1f0,
            rules: &[
                until(Read(3), 0x1f0),
                done_if(All(&[BETTER_COLONIZER, Not(&Open(Designer))])),
                until(HABITABILITY_VIEW, 0x1f1),
                until(Open(Designer), 0x1f3).help(topic::DESIGNER_SHUT),
                during(BETTER_COLONIZER, 0x1f7),
                unless(
                    EDITING,
                    &[
                        until(designer(DesignerList::Existing, Some(2)), 0x1f4),
                        say(0x1f5),
                    ],
                ),
                until(
                    All(&[
                        Check::SlotItem {
                            slot: 0,
                            item: parts::DADDY_LONG_LEGS_7,
                        },
                        Check::Part {
                            slot: 1,
                            category: category::SPECIAL_M,
                            item: parts::COLONIZATION_MODULE,
                            count: 1,
                        },
                    ]),
                    0x1f6,
                ),
                say(0x1f7),
            ],
        },
        Step {
            turn: 25,
            idt: 0x1f8,
            rules: &[
                until(All(&[queued(HOME, 3), ships(0, 2, 3)]), 0x1f8),
                until(Read(4), 0x1f9),
                when(
                    All(&[
                        Check::QueueLength {
                            planet: 0x11,
                            count: 3,
                            cmp: Cmp::Exactly,
                        },
                        colony_builds(0x11, 2, item::AUTO_MAX_TERRAFORM, 2),
                    ]),
                    &[
                        until(All(&[Read(6), research(2, 3, 30)]), 0x1fc),
                        until(AllRead, 0x1fd),
                        rest(0x1ff).forget(),
                    ],
                ),
                until(planet(0x11), 0x1f9),
                say(0x1fb),
            ],
        },
        // Three colonizers in one fleet are split, one after the other, each to its planet.
        Step {
            turn: 26,
            idt: 0x200,
            rules: &[
                until(Read(4), 0x200),
                when(
                    Check::Fleets(10),
                    &[
                        unless(colonizes(9, 0x00), &[until(fleet(9), 0x201), say(0x202)]),
                        say(0x203),
                    ],
                ),
                until(
                    Moved {
                        from: &colonizes(9, 0x00),
                        to: &colonizes(9, 0x01),
                    },
                    0x204,
                ),
                until(
                    Moved {
                        from: &colonizes(10, 0x00),
                        to: &colonizes(10, 0x17),
                    },
                    0x205,
                ),
                until(AllRead, 0x206),
            ],
        },
        Step {
            turn: 26,
            idt: 0x208,
            rules: &[
                until(All(&[queued(HOME, 4), ships(1, 3, 3)]), 0x209),
                unless(
                    Moved {
                        from: &colonizes(4, 0x05),
                        to: &follows(4, 1, 0x205),
                    },
                    &[
                        until(Any(&[fleet_shown(0x205), fleet_shown(4), fleet(4)]), 0x20b),
                        say(0x20d),
                    ],
                ),
                rest(0x20f),
            ],
        },
        Step {
            turn: 27,
            idt: 0x210,
            rules: &[
                unless(
                    Quietly(&follows(4, 0, 0x205)),
                    &[
                        until(fleet(4), 0x210),
                        say(0x212).help(topic::FLEET_WAYPOINTS_TILE),
                    ],
                ),
                until(Read(1), 0x214),
                done_if(Not(&FleetExists(12))),
                unless(
                    colonists(12, 630),
                    &[during(fleet(12), 0x217), until(fleet(8), 0x214), say(0x216)],
                ),
            ],
        },
        Step {
            turn: 27,
            idt: 0x218,
            rules: &[
                when(
                    FleetExists(12),
                    &[
                        during(All(&[fleet(11), Not(&Open(MergeFleets))]), 0x219)
                            .help(topic::FLEET_COMPOSITION_TILE),
                        say(0x219),
                    ],
                ),
                until(Read(8), 0x21a),
                until(AllRead, 0x21c),
                until(
                    Any(&[
                        Open(Designer),
                        Check::Designs {
                            count: 9,
                            cmp: Cmp::Exactly,
                        },
                    ]),
                    0x21e,
                )
                .help(topic::KEYBOARD_SHORTCUTS),
            ],
        },
        // A destroyer: the engine, the guns and the armor, then the tank and the computer.
        Step {
            turn: 27,
            idt: 0x220,
            rules: &[
                when(
                    All(&[Not(&Open(Designer)), designs(9)]),
                    &[
                        until(All(&[queued(HOME, 3), ships(0, 8, 10)]), 0x226),
                        rest(0x227),
                    ],
                ),
                unless(EDITING, &[until(designs(9), 0x221), say(0x225)]),
                until(
                    All(&[slot(0, 1), slot(1, 1), slot(2, 1), slot(3, 1), slot(4, 2)]),
                    0x222,
                ),
                until(All(&[slot(5, 1), slot(6, 1)]), 0x223),
                say(0x225),
            ],
        },
        Step {
            turn: 28,
            idt: 0x228,
            rules: &[
                unless(goes_to(4, 1, 0x05), &[until(fleet(4), 0x228), say(0x22a)]),
                until(Read(6), 0x22b),
                unless(goes_to(12, 1, 0x0a), &[until(fleet(12), 0x22b), say(0x22c)]),
                until(AllRead, 0x22d),
                rest(0x22f).forget(),
            ],
        },
        Step {
            turn: 29,
            idt: 0x230,
            rules: &[
                unless(
                    Quietly(&Check::FleetWaypoint {
                        fleet: 3,
                        order: 1,
                        class: grobj::PLANET,
                        id: 0x0d,
                        task: ANY,
                        warp: 5,
                    }),
                    &[until(fleet(3), 0x230), say(0x232)],
                ),
                until(Read(6), 0x234),
                until(goes_to(13, 1, 0x0a), 0x235),
                until(
                    Check::PlanetRoute {
                        planet: HOME,
                        to: 0x0a,
                    },
                    0x237,
                ),
            ],
        },
        Step {
            turn: 29,
            idt: 0x238,
            rules: &[
                until(Read(17), 0x239),
                until(research(3, 0, 30), 0x23a),
                until(AllRead, 0x23b),
                unless(
                    Quietly(&tasked(6, 0, 0x11, SCRAP)),
                    &[until(fleet(6), 0x23c), say(0x23e)],
                ),
            ],
        },
        // A bomber.
        Step {
            turn: 29,
            idt: 0x240,
            rules: &[
                unless(
                    Open(Designer),
                    &[
                        until(designs(10), 0x241).help(topic::KEYBOARD_SHORTCUTS),
                        until(All(&[queued(HOME, 3), ships(0, 9, 10)]), 0x246),
                        rest(0x247).forget(),
                    ],
                ),
                unless(EDITING, &[until(designs(10), 0x242), say(0x245)]),
                until(slot(0, 2), 0x243),
                until(All(&[slot(1, 4), slot(2, 4), slot(3, 1)]), 0x244),
                say(0x245),
            ],
        },
        Step {
            turn: 30,
            idt: 0x248,
            rules: &[
                until(Read(5), 0x24a),
                unless(AllRead, &[until(fleet(14), 0x24a), say(0x24c)]),
                rest(0x24e).forget(),
            ],
        },
        Step {
            turn: 31,
            idt: 0x250,
            rules: &[
                until(Read(6), 0x250),
                until(planet(0x05), 0x250),
                until(
                    All(&[queued(0x05, 4), colony_builds(0x05, 0, item::MINE, 100)]),
                    0x252,
                ),
                until(AllRead, 0x254),
                rest(0x256).forget(),
            ],
        },
        Step {
            turn: 32,
            idt: 0x258,
            rules: &[
                until(Read(2), 0x258),
                until(LOOKED, 0x25a),
                unless(Read(18), &[until(fleet(12), 0x258), say(0x25c)]),
                until(AllRead, 0x25e),
                rest(0x25e).forget(),
            ],
        },
        Step {
            turn: 33,
            idt: 0x260,
            rules: &[
                until(Read(10), 0x260),
                unless(
                    All(&[queued(HOME, 3), ships(0, 9, 10)]),
                    &[until(planet(HOME), 0x260), say(0x261)],
                ),
                until(AllRead, 0x263),
                rest(0x264).forget(),
            ],
        },
        Step {
            turn: 34,
            idt: 0x268,
            rules: &[until(AllRead, 0x26b), rest(0x26b).forget()],
        },
        Step {
            turn: 35,
            idt: 0x270,
            rules: &[until(AllRead, 0x270), rest(0x274).forget()],
        },
        Step {
            turn: 36,
            idt: 0x278,
            rules: &[until(AllRead, 0x27c), rest(0x27d).forget()],
        },
    ]
};

/// The queues `FCheckTemplate` compares the default template with, read
/// from its table at `10f8:663a` — two `ZIPPRODQ1` records, 26 bytes each,
/// entry words packed item-low, count-high (`PRODQ1`):
///
/// | # | bytes | queue |
/// |---|-------|-------|
/// | 0 | `01 02 c1 00 c0 00` | no research; Auto Factories 3, Auto Mines 3 |
/// | 1 | `01 03 84 00 c1 00 c0 00` | no research; Min Terraform 2, Auto Factories 3, Auto Mines 3 |
///
/// The first is what page 32 has you build at Shaggy Dog and page 33 import;
/// the second is page 45's, with the terraforming in front.
pub const TEMPLATES: [(bool, &[(u8, u16)]); 2] = [
    (
        true,
        &[
            (stars_core::production::item::AUTO_FACTORY as u8, 3),
            (stars_core::production::item::AUTO_MINE as u8, 3),
        ],
    ),
    (
        true,
        &[
            (stars_core::production::item::AUTO_MIN_TERRAFORM as u8, 2),
            (stars_core::production::item::AUTO_FACTORY as u8, 3),
            (stars_core::production::item::AUTO_MINE as u8, 3),
        ],
    ),
];

/// A [`TEMPLATES`] entry as a [`stars_formats::DefaultQueue`].
#[must_use]
pub fn template(index: usize) -> Option<stars_formats::DefaultQueue> {
    let (no_research, items) = TEMPLATES.get(index)?;
    Some(stars_formats::DefaultQueue {
        no_research: *no_research,
        items: items
            .iter()
            .map(|&(item, count)| stars_formats::DefaultQueueItem { item, count })
            .collect(),
        ..stars_formats::DefaultQueue::default()
    })
}

/// The parts the pages ask for, by their places in the engine's tables of components.
pub mod parts {
    pub const LONG_HUMP_6: u8 = 3;
    pub const DADDY_LONG_LEGS_7: u8 = 4;
    pub const RADIATING_HYDRO_RAM_SCOOP: u8 = 10;
    pub const RHINO_SCANNER: u8 = 1;
    pub const ROBO_MINER: u8 = 2;
    pub const STARGATE_100_250: u8 = 0;
    pub const MINE_DISPENSER_50: u8 = 1;
    pub const COLONIZATION_MODULE: u8 = 0;
    pub const FUEL_TANK: u8 = 5;
    pub const BATTLE_COMPUTER: u8 = 5;
    pub const YAKIMORA_LIGHT_PHASER: u8 = 3;
    pub const CARBONIC_ARMOR: u8 = 2;
    pub const BLACK_CAT_BOMB: u8 = 1;
}
