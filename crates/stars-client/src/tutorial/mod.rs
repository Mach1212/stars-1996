//! The tutorial: eighty pages that walk a new player through 36 years of a sample game.

mod checks;
pub mod game;
mod pages;
mod window;

use stars_core::ShipDesign;
use stars_formats::tutorial::{PAGES, PARAGRAPHS_PER_PAGE};
use stars_formats::{LogRecord, ProductionTemplate};

use self::checks::Asking;
use self::pages::{Check, Then};
use self::window::TutorWindow;
use crate::art::Art;
use crate::dialogs::zip_orders;
use crate::main_window::read_all;
use crate::reports;
use crate::view::{Command, MapMode, Object, View, ZOOMS};
use crate::win::message::{Buttons, Icon, MessageBox};
use crate::win::Answer;
use crate::world::{Session, Settings, World};

pub use self::game::Year;
pub use self::pages::{DesignerList, Dialog};

/// The texts of the tutorial, by their numbers in the original.
const TURN_NOT_DONE: u16 = 0x1e6;
const ASK_TO_LEAVE: u16 = 0x1e5;
const FINISHED: u16 = 0x204;
const HOW_TO_RETURN: u16 = 0x50b;
const NO_DELETING: u16 = 0x1ed;
const NO_CUSTOMIZING: u16 = 0x1ee;
const FINISH_FIRST: u16 = 0x1f3;
const NO_MERGE_THIS_YEAR: u16 = 0x200;
const WRONG_FLEETS_MERGED: u16 = 0x1fe;
const DESIGN_NOT_ASKED_YET: u16 = 0x1f4;
const WRONG_PICTURE: u16 = 0x1f5;
const NOT_A_DESTROYER: u16 = 0x1f6;
const NOT_A_MINER: u16 = 0x1f7;
const NOT_A_MINE_LAYER: u16 = 0x1f8;
const NOT_A_BOMBER: u16 = 0x1f9;
const NAME_NOT_GATER: u16 = 0x1fc;
const NAME_NOT_MINE_LAYER: u16 = 0x1fd;
const NO_STARGATE: u16 = 0x1ff;
const ALREADY_COPIED: u16 = 0x1ef;
const WRONG_DESIGN_COPIED: u16 = 0x1f0;
const WRONG_HULL: u16 = 0x1fa;
const WRONG_DESIGN_EDITED: u16 = 0x1fb;
const GATER: u16 = 0x4c3;
const MINE_LAYER: u16 = 0x201;
/// What the Hint opens while the page waits for the turn, and when nothing else was asked for.
const WAITING_TOPIC: u16 = 0xdb6;
/// Where the tutorial keeps its default production template, after the player's four.
pub const TEMPLATE: usize = 4;
/// Past this year the tutorial lets the player leave without asking.
const FREE_TO_LEAVE: i16 = 30;

/// Something the player just did that the game's state does not show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Deed {
    Opened(Dialog),
    Closed(Dialog),
    /// The open report is sorted by this column, upwards or not, and by which mineral.
    ReportSorted(i16, bool, i16),
    DesignerShows(DesignerView),
    /// A pop-up was let go.
    PopupClosed,
    /// A line of a planet's queue was picked in its tile.
    QueueLinePicked,
    /// The task tile shows a transport's orders for this cargo, ironium first and fuel last.
    CargoOffered(usize),
}

/// What the ship designer shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesignerView {
    pub list: DesignerList,
    pub starbase: bool,
    /// The line of the dropdown that is chosen.
    pub chosen: usize,
    /// The slots of the design being made: the category, the part and how many.
    pub slots: Vec<Part>,
}

/// A part in a slot: the category's bit, its place in the category, and how many.
type Part = (u16, u8, u8);

/// What the windows told of, as far as the pages care.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct Deeds {
    open: Vec<Dialog>,
    report: Option<(i16, bool, i16)>,
    designer: Option<DesignerView>,
    cargo: usize,
}

impl Deeds {
    fn is_open(&self, dialog: Dialog) -> bool {
        self.open.contains(&dialog)
    }

    /// What is in a slot of the design being made.
    fn slot(&self, slot: usize) -> Part {
        let slots = self.designer.as_ref().map(|d| d.slots.as_slice());
        slots.and_then(|s| s.get(slot)).copied().unwrap_or_default()
    }

    fn did(&mut self, deed: Deed) {
        match deed {
            Deed::Opened(dialog) => {
                if !self.is_open(dialog) {
                    self.open.push(dialog);
                }
            }
            Deed::Closed(dialog) => {
                self.open.retain(|open| *open != dialog);
                if dialog == Dialog::Designer {
                    self.designer = None;
                }
            }
            Deed::ReportSorted(column, ascending, subsort) => {
                self.report = Some((column, ascending, subsort));
            }
            Deed::DesignerShows(view) => self.designer = Some(view),
            Deed::CargoOffered(cargo) => self.cargo = cargo,
            Deed::PopupClosed | Deed::QueueLinePicked => {}
        }
    }
}

/// What the player has done and looks at. When it changes the original asks the page again.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Moment {
    orders: (usize, Option<LogRecord>),
    command: Command,
    selected: Object,
    message: Option<usize>,
    mode: MapMode,
    deeds: Deeds,
}

/// What the player had set before the tutorial set it its own way (`SaveGameState`).
#[derive(Debug, Clone, PartialEq)]
struct Saved {
    view: View,
    /// How the report on the player's fleets was sorted.
    fleets_sorted: Option<String>,
}

/// A running tutorial: `tutor` of the original.
#[derive(Debug, Clone, PartialEq)]
struct Run {
    /// The first paragraph of the page.
    idt: usize,
    /// The paragraph shown inverted: the one thing to do next.
    bold: usize,
    /// The topic of the guide the Hint button opens.
    help: u16,
    /// The year the page belongs to.
    turn: i16,
    /// The year's tasks are done, and the page stays until the next is generated.
    waiting: bool,
    /// See [`pages::Check::Remembered`].
    remembered: bool,
    /// See [`pages::Check::Completed`].
    completed: bool,
    hidden: bool,
    told_how_to_return: bool,
    /// The window has to be opened, anew or again.
    wants_window: bool,
    /// The button of the window that has the keyboard, which it keeps while it is away.
    button: Option<u16>,
    /// The last complaint, and what the player did since it was made.
    complained: Option<(u16, u8)>,
    /// A complaint not yet shown.
    complaint: Option<u16>,
    finished: bool,
    moment: Option<Moment>,
    deeds: Deeds,
    years: Vec<Year>,
}

impl Run {
    fn new(years: Vec<Year>) -> Self {
        Self {
            idt: 0,
            bold: 0,
            help: WAITING_TOPIC,
            turn: 0,
            waiting: false,
            remembered: false,
            completed: false,
            hidden: false,
            told_how_to_return: false,
            wants_window: true,
            button: None,
            complained: None,
            complaint: None,
            finished: false,
            moment: None,
            deeds: Deeds::default(),
            years,
        }
    }

    /// Goes by the page's rules (`FTutorTaskDone`): takes over what they say, and returns whether the
    /// page is done, with the complaint about a wrong order if there is one.
    fn ask(&mut self, session: &Session, settings: &Settings, art: &Art) -> (bool, Option<u16>) {
        // A page of a year gone by has nothing more to ask.
        let Some(step) = pages::step(self.idt).filter(|step| step.turn >= self.turn) else {
            return (true, None);
        };
        let mut asking = Asking {
            session,
            settings,
            art,
            deeds: &self.deeds,
            remembered: self.remembered,
            completed: self.completed,
            help: None,
            complaint: None,
        };
        let rule = step.decide(&mut asking);
        let (help, complaint) = (rule.help.or(asking.help), asking.complaint);
        self.remembered = rule.remember.unwrap_or(self.remembered);
        match rule.then {
            Then::Say(paragraph) => self.bold = paragraph,
            Then::Rest(paragraph) => {
                (self.bold, self.waiting, self.help) = (paragraph, true, WAITING_TOPIC);
                return (true, None);
            }
            Then::Turn => return (true, None),
            Then::Same | Then::By(_) => {}
        }
        self.help = help.unwrap_or(self.help);
        (false, complaint)
    }

    fn turn_page(&mut self) {
        self.idt += PARAGRAPHS_PER_PAGE;
        self.bold = self.idt;
        self.remembered = false;
        self.complained = None;
        self.finished = self.idt >= PAGES * PARAGRAPHS_PER_PAGE;
    }

    /// `TutorError`: tells the player off, and for the same thing again only after three more things
    /// that did not put it right.
    fn complain(&mut self, text: u16, acted: bool) {
        self.complained = match self.complained {
            Some((last, since)) if last == text && (since < 3 || !acted) => {
                Some((text, since + u8::from(acted)))
            }
            _ => {
                self.complaint = Some(text);
                Some((text, 0))
            }
        };
    }
}

/// Where the tutorial has got to, if it runs.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Tutorial {
    run: Option<Run>,
    saved: Option<Saved>,
}

impl Tutorial {
    #[must_use]
    pub fn is_running(&self) -> bool {
        self.run.is_some()
    }

    /// A window tells what the player just did.
    pub fn did(&mut self, deed: Deed) {
        let Some(run) = &mut self.run else {
            return;
        };
        run.remembered |= matches!(
            deed,
            Deed::PopupClosed
                | Deed::QueueLinePicked
                | Deed::Closed(Dialog::Production | Dialog::Battle)
        );
        run.deeds.did(deed);
    }

    /// The page on show, from 1, and the paragraph of it that is emphasized.
    #[must_use]
    pub fn page(&self) -> Option<(usize, Option<usize>)> {
        let run = self.run.as_ref()?;
        let page = run.idt / PARAGRAPHS_PER_PAGE;
        let bold =
            (run.bold / PARAGRAPHS_PER_PAGE == page).then_some(run.bold % PARAGRAPHS_PER_PAGE);
        Some((page + 1, bold))
    }

    /// The topic of the guide that helps with the page.
    #[must_use]
    pub fn help_topic(&self) -> Option<u32> {
        self.run.as_ref().map(|run| u32::from(run.help))
    }

    /// Whether Turn > Generate may go ahead, or the text that says why not.
    pub fn may_generate(&self) -> Result<(), u16> {
        match &self.run {
            Some(run) if !run.waiting => Err(TURN_NOT_DONE),
            _ => Ok(()),
        }
    }

    /// The question to ask before a new game, another game, or the end of the program, if any.
    #[must_use]
    pub fn asks_before_leaving(&self, turn: i16) -> Option<u16> {
        self.run
            .as_ref()
            .filter(|_| turn < FREE_TO_LEAVE)
            .map(|_| ASK_TO_LEAVE)
    }

    /// Whether the ship designer may do something, or the text that says why not
    /// (`FTutorialEnabledShipBuilder`): a design is copied or edited only on the page that asks for it,
    /// from the hull or design the page names, and only once.
    pub fn designer_allows(
        &self,
        turn: i16,
        action: DesignerAction,
        state: &DesignerState,
    ) -> Result<(), u16> {
        let Some(run) = &self.run else {
            return Ok(());
        };
        match action {
            DesignerAction::Delete => Err(NO_DELETING),
            DesignerAction::Copy => {
                let copy = COPY_PAGES
                    .iter()
                    .find(|c| (c.turn, c.page) == (turn, run.idt));
                let Some(copy) = copy else {
                    return Err(NO_CUSTOMIZING);
                };
                let count = if copy.starbase {
                    state.starbases
                } else {
                    state.designs
                };
                if count == copy.designs_after {
                    return Err(ALREADY_COPIED);
                }
                let shown = state.hulls == !copy.starbase && state.chosen == copy.chosen;
                if shown && state.starbase == copy.starbase {
                    Ok(())
                } else if copy.starbase {
                    Err(WRONG_DESIGN_COPIED)
                } else {
                    Err(WRONG_HULL)
                }
            }
            DesignerAction::Edit => {
                if (turn, run.idt) != EDIT_PAGE {
                    return Err(NO_CUSTOMIZING);
                }
                let shown = !state.hulls && !state.starbase && state.chosen == EDITED_DESIGN;
                shown.then_some(()).ok_or(WRONG_DESIGN_EDITED)
            }
            DesignerAction::Accept => Ok(()),
            DesignerAction::CancelEdit => Err(FINISH_FIRST),
        }
    }

    /// Whether the Merge Fleets dialog may take the fleets marked in its list, by their places in it,
    /// or the text that says why not (`FOKMergeDialog`).
    pub fn merge_allows(&self, turn: i16, marked: &[usize]) -> Result<(), u16> {
        if self.run.is_none() {
            return Ok(());
        }
        let Some((_, wanted)) = MERGES.iter().find(|(year, _)| *year == turn) else {
            return Err(NO_MERGE_THIS_YEAR);
        };
        let first_four = |i: &usize| *i < 4;
        let mut marked: Vec<usize> = marked.iter().copied().filter(first_four).collect();
        marked.sort_unstable();
        (marked == wanted).then_some(()).ok_or(WRONG_FLEETS_MERGED)
    }

    /// Which of the production templates that are kept is the default one. The tutorial has its own
    /// after the player's four, so that what its pages ask for does not take the place of theirs.
    #[must_use]
    pub fn default_template(&self) -> usize {
        if self.is_running() {
            TEMPLATE
        } else {
            0
        }
    }
}

/// Leaves the tutorial (`EndTutor`): the game prices as any other again, and the player gets back what
/// was set before.
pub fn end(world: &mut World) {
    let Some(saved) = std::mem::take(&mut world.tutorial).saved else {
        return;
    };
    let setting = reports::sort_setting(reports::Kind::Fleets, world);
    let sorted = saved.fleets_sorted.unwrap_or_default();
    world.settings.set(&setting, sorted);
    let template = world.default_queue();
    if let Some(session) = &mut world.session {
        session.game.state.tutorial = false;
        session.game.default_queue = template;
        session.view.look_like(&saved.view);
        session.view.remember(&mut world.settings);
    }
}

/// What the ship designer asks leave for (`FTutorialEnabledShipBuilder`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DesignerAction {
    Delete,
    Copy,
    Edit,
    Accept,
    CancelEdit,
}

/// What the designer shows as it asks leave: starbases or ships, the hull types or the existing
/// designs, which entry of the dropdown, and how many designs the player has of each kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DesignerState {
    pub starbase: bool,
    pub hulls: bool,
    pub chosen: usize,
    pub designs: usize,
    pub starbases: usize,
}

/// A page that has a design copied: from which entry of which list, and how many designs the player
/// has once it is done.
struct Copy {
    turn: i16,
    page: usize,
    starbase: bool,
    chosen: usize,
    designs_after: usize,
}

const COPY_PAGES: [Copy; 5] = [
    Copy {
        turn: 13,
        page: 328,
        starbase: false,
        chosen: 7,
        designs_after: 7,
    },
    Copy {
        turn: 20,
        page: 416,
        starbase: true,
        chosen: 0,
        designs_after: 2,
    },
    Copy {
        turn: 22,
        page: 448,
        starbase: false,
        chosen: 3,
        designs_after: 8,
    },
    Copy {
        turn: 27,
        page: 544,
        starbase: false,
        chosen: 4,
        designs_after: 9,
    },
    Copy {
        turn: 29,
        page: 576,
        starbase: false,
        chosen: 8,
        designs_after: 10,
    },
];
/// The page on which a design is edited, and which of the existing designs it is.
const EDIT_PAGE: (i16, usize) = (25, 496);
const EDITED_DESIGN: usize = 2;
/// The years with a merge, and which of the first four fleets of the list are to be marked.
const MERGES: [(i16, [usize; 2]); 2] = [(23, [0, 1]), (27, [2, 3])];
/// The page on which the first design is finished: "The ship design name and image are just fine."
const DESIGN_DONE_PAGE: usize = 336;

/// What a design must have on each page a design is accepted on, with the text that says what is wrong.
struct Recipe {
    turn: i16,
    page: Option<usize>,
    parts: &'static [(usize, Part)],
    wrong_parts: u16,
    name: Option<(u16, u16)>,
    picture: Option<u8>,
}

const RECIPES: [Recipe; 6] = {
    use pages::parts::*;
    use stars_core::components::slot;
    [
        Recipe {
            turn: 13,
            page: Some(DESIGN_DONE_PAGE),
            parts: &[
                (0, (slot::ENGINE, LONG_HUMP_6, 1)),
                (1, (slot::SCANNER, RHINO_SCANNER, 1)),
                (2, (slot::MINING, ROBO_MINER, 1)),
                (3, (slot::MINING, ROBO_MINER, 1)),
            ],
            wrong_parts: NOT_A_MINER,
            name: None,
            picture: None,
        },
        Recipe {
            turn: 20,
            page: Some(416),
            parts: &[(0, (slot::SPECIAL_SB, STARGATE_100_250, 1))],
            wrong_parts: NO_STARGATE,
            name: Some((GATER, NAME_NOT_GATER)),
            picture: Some(137),
        },
        Recipe {
            turn: 22,
            page: Some(448),
            parts: &[
                (0, (slot::ENGINE, DADDY_LONG_LEGS_7, 1)),
                (2, (slot::MINES, MINE_DISPENSER_50, 3)),
            ],
            wrong_parts: NOT_A_MINE_LAYER,
            name: Some((MINE_LAYER, NAME_NOT_MINE_LAYER)),
            picture: None,
        },
        Recipe {
            turn: 25,
            page: None,
            parts: &[
                (0, (slot::ENGINE, DADDY_LONG_LEGS_7, 1)),
                (1, (slot::SPECIAL_M, COLONIZATION_MODULE, 1)),
            ],
            wrong_parts: NOT_A_MINER,
            name: None,
            picture: None,
        },
        Recipe {
            turn: 27,
            page: Some(544),
            parts: &[
                (0, (slot::ENGINE, RADIATING_HYDRO_RAM_SCOOP, 1)),
                (1, (slot::BEAM, YAKIMORA_LIGHT_PHASER, 1)),
                (2, (slot::BEAM, YAKIMORA_LIGHT_PHASER, 1)),
                (3, (slot::BEAM, YAKIMORA_LIGHT_PHASER, 1)),
                (4, (slot::ARMOR, CARBONIC_ARMOR, 2)),
                (5, (slot::SPECIAL_M, FUEL_TANK, 1)),
                (6, (slot::SPECIAL_E, BATTLE_COMPUTER, 1)),
            ],
            wrong_parts: NOT_A_DESTROYER,
            name: None,
            picture: Some(25),
        },
        Recipe {
            turn: 29,
            page: Some(576),
            parts: &[
                (0, (slot::ENGINE, RADIATING_HYDRO_RAM_SCOOP, 2)),
                (1, (slot::BOMB, BLACK_CAT_BOMB, 4)),
                (2, (slot::BOMB, BLACK_CAT_BOMB, 4)),
                (3, (slot::SPECIAL_M, FUEL_TANK, 1)),
            ],
            wrong_parts: NOT_A_BOMBER,
            name: None,
            picture: None,
        },
    ]
};

impl Tutorial {
    /// Whether a design may be kept with the designer's Done, or the text that says what is wrong with it
    /// (`FTutorialEnabledShipBuilder`'s accept arm, with `FCheckBuilderPart` for each slot).
    pub fn design_accepted(
        &self,
        turn: i16,
        design: &ShipDesign,
        name: &str,
        art: &Art,
    ) -> Result<(), u16> {
        let Some(run) = &self.run else {
            return Ok(());
        };
        let Some(recipe) = RECIPES.iter().find(|r| r.turn == turn) else {
            return Err(NO_CUSTOMIZING);
        };
        if recipe.page.is_some_and(|page| page != run.idt) {
            return Err(DESIGN_NOT_ASKED_YET);
        }
        let fitted = |(slot, wanted): &(usize, Part)| {
            let slot = design.slots.get(*slot);
            slot.is_some_and(|s| (s.category, s.item, s.count) == *wanted)
        };
        if !recipe.parts.iter().all(fitted) {
            return Err(recipe.wrong_parts);
        }
        if let Some((wanted, complaint)) = recipe.name {
            if !name.eq_ignore_ascii_case(art.string(wanted)) {
                return Err(complaint);
            }
        }
        if recipe
            .picture
            .is_some_and(|picture| design.picture != picture)
        {
            return Err(WRONG_PICTURE);
        }
        Ok(())
    }
}

/// The Panic! dialog's Redo Turn, and Complete Turn when it is to `complete` it: the year starts again
/// from the program's file of it.
///
/// # Errors
/// When the program has no file of the year, or it cannot be opened.
fn redo_turn(world: &mut World, complete: bool) -> Result<(), String> {
    let turn = world.session.as_ref().map(|s| s.game.state.turn);
    let years = world.tutorial.run.iter().flat_map(|run| &run.years);
    let mut same = years.filter(|year| i16::try_from(year.turn).ok() == turn);
    let Some(year) = same.next().cloned() else {
        return Ok(());
    };
    game::restart(world, &year)?;
    if complete {
        complete_turn(world, year.orders);
    }
    if let Some(run) = &mut world.tutorial.run {
        (run.idt, run.bold, run.turn) = (0, 0, turn.unwrap_or(0));
        (run.waiting, run.remembered, run.completed) = (false, false, complete);
        run.complained = None;
    }
    advance(world);
    Ok(())
}

/// Gives the year's orders, reads the messages to the last, and does what the original does in the
/// player's place as its pages ask for it: the default template is set, the kinds of message are
/// filtered, and the zip order is kept.
fn complete_turn(world: &mut World, orders: Vec<LogRecord>) {
    let Some(session) = &mut world.session else {
        return;
    };
    for order in orders {
        session.game.give(order);
    }
    let turn = session.game.state.turn;
    let steps = pages::STEPS.iter().filter(|step| step.turn == turn);
    for check in steps.flat_map(pages::Step::checks) {
        match check {
            Check::Template(index) => {
                let key = ProductionTemplate::ini_key(TEMPLATE);
                let kept: Option<String> = world.settings.get(&key);
                let kept = kept.and_then(|text| ProductionTemplate::decode_ini(&text));
                let queue = pages::template(*index);
                let template = ProductionTemplate {
                    queue: queue.clone(),
                    ..kept.unwrap_or_default()
                };
                world.settings.set(&key, template.encode_ini());
                session.game.default_queue = queue;
            }
            Check::Filtered(kind) => session.game.filter(*kind, true),
            Check::Zip { slot, goal, name } => {
                zip_orders::set(&mut world.settings, *slot, goal, world.art.string(*name));
            }
            _ => {}
        }
    }
    read_all(session);
    // The original takes the orders for ones that are saved already.
    session.game.changed = false;
}

/// A dialog tells the tutorial that it is up, or that it closes with this answer.
pub fn watch(world: &mut World, dialog: Dialog, answer: &Answer) {
    let closes = matches!(answer, Answer::Close(_) | Answer::Replace(_));
    world.tutorial.did(if closes {
        Deed::Closed(dialog)
    } else {
        Deed::Opened(dialog)
    });
}

/// Help > Tutorial while the tutorial runs: shows its window again.
#[must_use]
pub fn open(world: &mut World) -> Answer {
    let Some(run) = &mut world.tutorial.run else {
        return Answer::Nothing;
    };
    if !run.hidden {
        return Answer::Nothing;
    }
    run.hidden = false;
    run.wants_window = false;
    Answer::Open(Box::new(TutorWindow::new(world)))
}

/// Begins the tutorial on the game that is open, which is its own: sets the view as `StartTutor`
/// does, turns past the pages already done and asks for the window.
///
/// # Errors
/// When the program's files of the tutorial's years cannot be read.
pub fn start(world: &mut World) -> Result<(), String> {
    let years = game::years(&world.art)?;
    let setting = reports::sort_setting(reports::Kind::Fleets, world);
    let fleets_sorted = world.settings.get(&setting);
    world.settings.set(&setting, reports::FIRST_COLUMN_UPWARDS);
    let Some(session) = &mut world.session else {
        return Err("there is no game open".to_string());
    };
    session.game.state.tutorial = true;
    let view = session.view.clone();
    session.view = View {
        mode: MapMode::Normal,
        zoom: ZOOMS.iter().position(|z| *z == 150).unwrap_or(view.zoom),
        add_waypoints: false,
        coverage: true,
        fleet_paths: true,
        planet_names: true,
        ship_counts: false,
        idle_fleets: false,
        filter_designs: false,
        filter_classes: false,
        minefields: 0xf,
        player_colors: false,
        toolbar: true,
        ..view.clone()
    };
    world.tutorial = Tutorial {
        run: Some(Run::new(years)),
        saved: Some(Saved {
            view,
            fleets_sorted,
        }),
    };
    let template = world.default_queue();
    if let Some(session) = &mut world.session {
        session.game.default_queue = template;
    }
    advance(world);
    Ok(())
}

/// Asked by the main window as time goes by: checks the page's task and says whether the tutor's window
/// has to be shown, or a complaint.
#[must_use]
pub fn tick(world: &mut World) -> Answer {
    if world.tutorial.run.is_none() {
        return Answer::Nothing;
    }
    advance(world);
    let Some(run) = &mut world.tutorial.run else {
        return Answer::Nothing;
    };
    let objection = |world: &World, text| {
        MessageBox::new(world.text(text), Buttons::Ok)
            .with_icon(Icon::Hand)
            .open()
    };
    if run.finished {
        // The game goes on as the tutorial had it, its template now the player's own.
        let kept: Option<String> = world.settings.get(&ProductionTemplate::ini_key(TEMPLATE));
        let default = ProductionTemplate::ini_key(0);
        world.settings.set(&default, kept.unwrap_or_default());
        world.tutorial = Tutorial::default();
        if let Some(session) = &mut world.session {
            (
                session.game.state.tutorial,
                session.game.state.tutorial_game,
            ) = (false, false);
        }
        return objection(world, FINISHED);
    }
    if let Some(text) = run.complaint.take() {
        return objection(world, text);
    }
    if run.wants_window {
        run.wants_window = false;
        run.hidden = false;
        return Answer::Open(Box::new(TutorWindow::new(world)));
    }
    Answer::Nothing
}

/// `AdvanceTutor`: goes by the page's rules and turns the pages whose tasks are done. A hidden tutor
/// shows itself when it has something new to say.
fn advance(world: &mut World) {
    let (Some(run), Some(session)) = (&mut world.tutorial.run, &world.session) else {
        return;
    };
    let turn = session.game.state.turn;
    if turn != run.turn {
        (run.turn, run.waiting, run.completed) = (turn, false, false);
    }
    let before = (run.idt, run.bold);
    let (game, view) = (&session.game, &session.view);
    let moment = Some(Moment {
        orders: (game.log.len(), game.log.last().cloned()),
        command: view.command,
        selected: view.selected,
        message: view.message,
        mode: view.mode,
        deeds: run.deeds.clone(),
    });
    let acted = moment != run.moment;
    run.moment = moment;
    let (mut done, complaint) = run.ask(session, &world.settings, &world.art);
    if let Some(text) = complaint {
        run.complain(text, acted);
    }
    while done && !run.waiting {
        run.turn_page();
        if run.finished {
            return;
        }
        done = run.ask(session, &world.settings, &world.art).0;
    }
    run.wants_window |= run.hidden && (run.idt, run.bold) != before;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::art::Art;
    use crate::view::Command;
    use stars_formats::resources::pack::Pack;
    use stars_formats::DefaultQueue;

    /// A world with the original's pack, when `STARS_REFERENCE` names a copy of it.
    fn world() -> Option<World> {
        let folder = std::path::PathBuf::from(std::env::var_os("STARS_REFERENCE")?);
        let read = |name| std::fs::read(folder.join(name)).expect("a copy of the original");
        let pack = Pack::from_original(&read("STARS.exe"), read("STARS!.HLP")).expect("2.60i");
        Some(World::new(Art::new(pack)))
    }

    fn page(world: &World) -> (usize, Option<usize>) {
        world.tutorial.page().expect("a running tutorial")
    }

    #[test]
    fn the_pages_follow_what_the_player_does() {
        let Some(mut world) = world() else { return };
        crate::files::begin_tutorial(&mut world).expect("the tutorial's game");
        assert!(world.tutorial.is_running(), "opening its game starts it");
        assert!(matches!(tick(&mut world), Answer::Open(_)));
        assert_eq!(page(&world), (1, Some(5)));
        assert_eq!(world.tutorial.may_generate(), Err(TURN_NOT_DONE));
        let count = world
            .session
            .as_ref()
            .map_or(0, |s| s.game.state.messages.len());
        assert_eq!(count, 5, "the five messages of the first year");
        if let Some(session) = &mut world.session {
            session.view.message = Some(count - 1);
        }
        assert!(
            matches!(tick(&mut world), Answer::Nothing),
            "the window is up already"
        );
        assert_eq!(page(&world), (2, Some(3)));
        assert_eq!(
            world.tutorial.help_topic(),
            Some(u32::from(pages::topic::FLEETS_IN_ORBIT_TILE))
        );
        if let Some(session) = &mut world.session {
            session.view.take_command(Command::Fleet(0));
        }
        assert!(matches!(tick(&mut world), Answer::Nothing));
        assert_eq!(page(&world), (2, Some(7)));
        assert_eq!(
            world.tutorial.help_topic(),
            Some(u32::from(pages::topic::ADDING_WAYPOINTS))
        );
    }

    #[test]
    fn the_n_key_walks_the_fleets_by_number_during_the_tutorial() {
        let Some(mut world) = world() else { return };
        crate::files::begin_tutorial(&mut world).expect("the tutorial's game");
        let order = crate::reports::in_order(&world, crate::reports::Kind::Fleets);
        let numbers: Vec<u32> = order.iter().map(|word| word & 0x1ff).collect();
        assert_eq!(
            numbers,
            vec![0, 1, 2, 3, 4, 5],
            "Armed Probe #1 to Cotton Picker #6"
        );
    }

    #[test]
    fn the_program_carries_every_year() {
        let Some(world) = world() else { return };
        let years = game::years(&world.art).expect("the years");
        let turns: Vec<u16> = years.iter().map(|year| year.turn).collect();
        assert_eq!(turns, (0..=36).collect::<Vec<u16>>());
        assert_eq!(years[2].orders.len(), 19);
        let with_host = years.iter().filter(|year| year.host.is_some());
        assert_eq!(with_host.map(|y| y.turn).collect::<Vec<_>>(), [36]);
    }

    #[test]
    fn the_designer_is_held_to_the_pages() {
        let mut tutorial = Tutorial::default();
        let hulls = DesignerState {
            starbase: false,
            hulls: true,
            chosen: 7,
            designs: 6,
            starbases: 1,
        };
        let (copy, delete) = (DesignerAction::Copy, DesignerAction::Delete);
        assert_eq!(tutorial.designer_allows(13, delete, &hulls), Ok(()));
        tutorial.run = Some(Run {
            idt: 328,
            turn: 13,
            ..Run::new(Vec::new())
        });
        assert_eq!(
            tutorial.designer_allows(13, delete, &hulls),
            Err(NO_DELETING)
        );
        assert_eq!(tutorial.designer_allows(13, copy, &hulls), Ok(()));
        let other = DesignerState { chosen: 5, ..hulls };
        assert_eq!(tutorial.designer_allows(13, copy, &other), Err(WRONG_HULL));
        let copied = DesignerState {
            designs: 7,
            ..hulls
        };
        assert_eq!(
            tutorial.designer_allows(13, copy, &copied),
            Err(ALREADY_COPIED)
        );
        assert_eq!(
            tutorial.designer_allows(14, copy, &hulls),
            Err(NO_CUSTOMIZING)
        );
        assert_eq!(tutorial.merge_allows(23, &[1, 0]), Ok(()));
        assert_eq!(
            tutorial.merge_allows(23, &[0, 1, 2]),
            Err(WRONG_FLEETS_MERGED)
        );
        assert_eq!(tutorial.merge_allows(24, &[0, 1]), Err(NO_MERGE_THIS_YEAR));
        assert_eq!(tutorial.asks_before_leaving(29), Some(ASK_TO_LEAVE));
        assert_eq!(tutorial.asks_before_leaving(30), None);
    }

    /// Page 5 waits while the remote miner or the next fleet is in hand, then follows the
    /// research dialog; page 6 follows the production dialog.
    #[test]
    fn the_emphasis_follows_the_fleet_in_hand_and_the_dialogs() {
        let Some(mut world) = world() else { return };
        crate::files::begin_tutorial(&mut world).expect("the tutorial's game");
        assert!(world.tutorial.is_running(), "opening its game starts it");
        let _ = tick(&mut world);
        let select = |world: &mut World, fleet: u16| {
            if let Some(session) = &mut world.session {
                session.view.take_command(Command::Fleet(fleet));
            }
            let _ = tick(world);
        };
        let run = world.tutorial.run.as_mut().expect("a running tutorial");
        run.idt = 32;
        select(&mut world, 4);
        assert_eq!(page(&world), (5, Some(0)), "hit the n key");
        select(&mut world, 5);
        assert_eq!(page(&world), (5, Some(2)), "hit it again");
        select(&mut world, 0);
        assert_eq!(page(&world), (5, Some(5)), "choose Research");
        world.tutorial.did(Deed::Opened(Dialog::Research));
        let _ = tick(&mut world);
        assert_eq!(page(&world), (5, Some(6)), "change the field of study");
        world.tutorial.did(Deed::Closed(Dialog::Research));
        let _ = tick(&mut world);
        assert_eq!(page(&world), (5, Some(5)));

        let years = game::years(&world.art).expect("the years");
        game::restart(&mut world, &years[1]).expect("the second year");
        let run = world.tutorial.run.as_mut().expect("a running tutorial");
        run.idt = 40;
        run.remembered = false;
        let _ = tick(&mut world);
        assert_eq!(page(&world), (6, Some(2)), "press Change");
        world.tutorial.did(Deed::Opened(Dialog::Production));
        let _ = tick(&mut world);
        assert_eq!(page(&world), (6, Some(3)), "select Factory");
        world.tutorial.did(Deed::Closed(Dialog::Production));
        let _ = tick(&mut world);
        assert_eq!(page(&world), (6, Some(2)));

        // The home planet was in hand for the production dialog, and stays in hand over the
        // new year, as what is commanded does.
        if let Some(session) = &mut world.session {
            let home = session.game.player().home.expect("a home planet");
            session.view.take_command(Command::Planet(home));
        }
        game::restart(&mut world, &years[2]).expect("the third year");
        let run = world.tutorial.run.as_mut().expect("a running tutorial");
        run.idt = 48;
        run.remembered = false;
        let _ = tick(&mut world);
        assert_eq!(
            page(&world),
            (7, Some(0)),
            "press Goto: the fleet is not in hand"
        );
        select(&mut world, 0);
        assert_eq!(page(&world), (7, Some(2)), "shift-click on Hiho");
    }

    /// The program's own orders for a year satisfy every page of it, whatever the player would have
    /// had to look at.
    #[test]
    fn complete_turn_finishes_every_year() {
        let Some(mut world) = world() else { return };
        crate::files::begin_tutorial(&mut world).expect("the tutorial's game");
        let years = game::years(&world.art).expect("the years");
        for year in &years {
            game::restart(&mut world, year).expect("the year opens");
            redo_turn(&mut world, true).expect("the year is done again");
            let turn = i16::try_from(year.turn).unwrap();
            let last = pages::STEPS.iter().rfind(|step| step.turn == turn).unwrap();
            let run = world.tutorial.run.as_ref().expect("a running tutorial");
            assert_eq!((run.idt, run.waiting), (last.idt, true), "year {turn}");
            assert_eq!(run.complaint, None, "year {turn}");
        }
    }

    #[test]
    fn a_wrong_order_is_told_again_after_three_more_deeds() {
        let Some(mut world) = world() else { return };
        crate::files::begin_tutorial(&mut world).expect("the tutorial's game");
        let _ = tick(&mut world);
        read_all(world.session.as_mut().expect("a game"));
        let _ = tick(&mut world);
        // Armed Probe #1 is sent to 90210, not where page 2 wants it.
        let years = game::years(&world.art).expect("the years");
        let mut order = years[0].orders[1].clone();
        order.data[0] = 0;
        let session = world.session.as_mut().expect("a game");
        session.view.take_command(Command::Fleet(0));
        assert!(session.game.give(order));
        let mut told = Vec::new();
        for deed in 0..9 {
            for _ in 0..3 {
                let complains = matches!(tick(&mut world), Answer::Open(_));
                if complains {
                    told.push(deed);
                }
            }
            let session = world.session.as_mut().expect("a game");
            session.view.message = Some(deed % 2);
        }
        assert_eq!(told, [0, 4, 8]);
    }

    #[test]
    fn the_parts_are_where_the_pages_look_for_them() {
        use pages::parts::*;
        use stars_core::components::{
            ARMORS, BEAMS, BOMBS, ENGINES, MINE_LAYERS, MINING, SCANNERS, SPECIALS_E, SPECIALS_M,
            SPECIALS_SB,
        };
        let at = usize::from;
        let names = [
            ENGINES[at(LONG_HUMP_6)].name,
            ENGINES[at(DADDY_LONG_LEGS_7)].name,
            ENGINES[at(RADIATING_HYDRO_RAM_SCOOP)].name,
            SCANNERS[at(RHINO_SCANNER)].name,
            MINING[at(ROBO_MINER)].name,
            SPECIALS_SB[at(STARGATE_100_250)].name,
            MINE_LAYERS[at(MINE_DISPENSER_50)].name,
            SPECIALS_M[at(COLONIZATION_MODULE)].name,
            SPECIALS_M[at(FUEL_TANK)].name,
            SPECIALS_E[at(BATTLE_COMPUTER)].name,
            BEAMS[at(YAKIMORA_LIGHT_PHASER)].name,
            ARMORS[at(CARBONIC_ARMOR)].name,
            BOMBS[at(BLACK_CAT_BOMB)].name,
        ];
        let wanted = [
            "Long Hump 6",
            "Daddy Long Legs 7",
            "Radiating Hydro-Ram Scoop",
            "Rhino Scanner",
            "Robo-Miner",
            "Stargate 100/250",
            "Mine Dispenser 50",
            "Colonization Module",
            "Fuel Tank",
            "Battle Computer",
            "Yakimora Light Phaser",
            "Carbonic Armor",
            "Black Cat Bomb",
        ];
        assert_eq!(names, wanted);
    }

    /// The map, the default template and the sorting of the fleets' report are the player's again
    /// after the tutorial, whatever its pages had them do.
    #[test]
    fn the_tutorial_gives_back_what_it_changed() {
        let Some(mut world) = world() else { return };
        let queue = pages::template(1);
        let own = ProductionTemplate {
            queue: queue.clone(),
            ..ProductionTemplate::default()
        };
        let key = ProductionTemplate::ini_key(0);
        world.settings.set(&key, own.encode_ini());
        crate::files::begin_tutorial(&mut world).expect("the tutorial's game");
        let default = |world: &World| world.session.as_ref().unwrap().game.default_queue.clone();
        assert_eq!(default(&world), Some(DefaultQueue::default()));
        let years = game::years(&world.art).expect("the years");
        game::restart(&mut world, &years[10]).expect("the year opens");
        redo_turn(&mut world, true).expect("the year is done again");
        assert_eq!(default(&world), pages::template(0));
        let view = |world: &World| world.session.as_ref().unwrap().view.clone();
        assert!(
            view(&world).planet_names,
            "the map is as the tutorial has it"
        );
        end(&mut world);
        assert!(!world.tutorial.is_running());
        assert_eq!(default(&world), queue);
        assert_eq!(world.settings.get(&key), Some(own.encode_ini()));
        assert!(!view(&world).planet_names);
    }

    /// The last year is the host's to make, with the computer player's file still that of the
    /// first. Then the player is on their own.
    #[test]
    fn the_game_goes_on_after_the_tutorial() {
        let Some(mut world) = world() else { return };
        crate::files::begin_tutorial(&mut world).expect("the tutorial's game");
        let years = game::years(&world.art).expect("the years");
        game::restart(&mut world, &years[35]).expect("the year opens");
        assert_eq!(game::next_year(&mut world), Ok(true));
        redo_turn(&mut world, true).expect("the year is done again");
        assert_eq!(world.tutorial.may_generate(), Ok(()));
        assert_eq!(game::next_year(&mut world), Ok(false));
        crate::files::next_year(&mut world, "tutorial", &[None, None]).expect("a year");
        crate::files::open_file(&mut world, game::NAME).expect("the turn opens");
        assert!(matches!(tick(&mut world), Answer::Open(_)), "it says so");
        assert!(!world.tutorial.is_running());
        let state = &world.session.as_ref().unwrap().game.state;
        assert_eq!((state.turn, state.tutorial), (37, false));
        let view = &world.session.as_ref().unwrap().view;
        assert!(view.planet_names, "the map stays as the tutorial had it");
    }
}
