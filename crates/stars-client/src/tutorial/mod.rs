//! The tutorial: eighty pages that walk a new player through 36 years of a sample game.

mod checks;
pub mod game;
mod pages;
mod window;

use stars_formats::tutorial::{PAGES, PARAGRAPHS_PER_PAGE};
use stars_formats::ProductionTemplate;

use self::window::TutorWindow;
use stars_core::ShipDesign;

use crate::art::Art;
use crate::view::{Layout, ZOOMS};
use crate::win::message::{Buttons, MessageBox};
use crate::win::Answer;
use crate::world::World;

pub use self::game::Year;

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
/// Past this year the tutorial lets the player leave without asking.
const FREE_TO_LEAVE: i16 = 30;

/// A dialog the pages ask about, which the windows report opening and closing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dialog {
    Research,
    Production,
    /// The ship designer, editing a design or not.
    Designer {
        editing: bool,
    },
    TechnologyBrowser,
    BattleVcr,
    MergeFleets,
    ZipOrders,
    CargoTransfer,
    /// One of the reports, with the column it is sorted by, the direction and the mineral.
    Report {
        column: i16,
        ascending: bool,
        subsort: i16,
    },
}

/// Something the player just did that the game's state does not show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Deed {
    Opened(Dialog),
    Closed(Dialog),
    /// A pop-up of the summary pane was shown.
    PopupShown,
    /// The production dialog's queue was taken with OK.
    QueueAccepted,
    /// The designer shows this design, or a starbase one.
    DesignerShows {
        starbase: bool,
        design: usize,
    },
    /// A part was put in a slot of the design being edited.
    SlotFilled {
        slot: usize,
        item: u16,
        count: u8,
    },
}

/// What the player did, as far as the pages care.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Deeds {
    pub open: Vec<Dialog>,
    pub popup_shown: bool,
    pub queue_accepted: bool,
    pub designer: Option<(bool, usize)>,
    pub slots: Vec<(usize, u16, u8)>,
}

impl Deeds {
    fn is_open(&self, dialog: &Dialog) -> bool {
        self.open
            .iter()
            .any(|d| std::mem::discriminant(d) == std::mem::discriminant(dialog))
    }

    fn report(&self) -> Option<(i16, bool, i16)> {
        self.open.iter().find_map(|d| match d {
            Dialog::Report {
                column,
                ascending,
                subsort,
            } => Some((*column, *ascending, *subsort)),
            _ => None,
        })
    }

    fn did(&mut self, deed: Deed) {
        match deed {
            Deed::Opened(dialog) => {
                self.open
                    .retain(|d| std::mem::discriminant(d) != std::mem::discriminant(&dialog));
                self.open.push(dialog);
            }
            Deed::Closed(dialog) => {
                self.open
                    .retain(|d| std::mem::discriminant(d) != std::mem::discriminant(&dialog));
                if matches!(dialog, Dialog::Designer { .. }) {
                    self.designer = None;
                    self.slots.clear();
                }
            }
            Deed::PopupShown => self.popup_shown = true,
            Deed::QueueAccepted => self.queue_accepted = true,
            Deed::DesignerShows { starbase, design } => {
                self.designer = Some((starbase, design));
                self.slots.clear();
            }
            Deed::SlotFilled { slot, item, count } => {
                self.slots.retain(|(s, _, _)| *s != slot);
                self.slots.push((slot, item, count));
            }
        }
    }
}

/// What the view was before the tutorial set it its own way.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Saved {
    coverage: bool,
    minefields: u8,
    fleet_paths: bool,
    planet_names: bool,
    zoom: usize,
    toolbar: bool,
}

/// A running tutorial: `tutor` of the original.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Run {
    /// The first paragraph of the page.
    idt: usize,
    /// The paragraph shown inverted: the one thing to do next.
    bold: usize,
    /// The topic of the guide the Hint button opens.
    help: u16,
    /// The page's task is done and the page stays until the year is generated.
    waiting: bool,
    /// The year the page belongs to.
    turn: i16,
    /// A rung that stays passed once it passed.
    seen: bool,
    hidden: bool,
    told_how_to_return: bool,
    /// The window has to be opened, anew or again.
    wants_window: bool,
    /// The last complaint shown, so the same is not shown again at once.
    complained: Option<u16>,
    /// A complaint not yet shown.
    complaint: Option<u16>,
    finished: bool,
    /// Complete Turn did the year's tasks: what the player would have to look at counts as looked at.
    auto: bool,
    deeds: Deeds,
    saved: Saved,
    years: Vec<Year>,
}

/// Where the tutorial has got to, if it runs.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Tutorial {
    run: Option<Run>,
}

impl Tutorial {
    #[must_use]
    pub fn is_running(&self) -> bool {
        self.run.is_some()
    }

    /// A window tells what the player just did.
    pub fn did(&mut self, deed: Deed) {
        if let Some(run) = &mut self.run {
            run.deeds.did(deed);
        }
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

    /// Leaves the tutorial (`EndTutor`): the game prices as any other again, and the view gets back
    /// what it had.
    pub fn end(&mut self, session: Option<&mut crate::world::Session>) {
        let Some(run) = self.run.take() else {
            return;
        };
        if let Some(session) = session {
            session.game.state.tutorial = false;
            let view = &mut session.view;
            view.coverage = run.saved.coverage;
            view.minefields = run.saved.minefields;
            view.fleet_paths = run.saved.fleet_paths;
            view.planet_names = run.saved.planet_names;
            view.zoom = run.saved.zoom;
            view.toolbar = run.saved.toolbar;
        }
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

/// A part in a slot, as the pages want it: the category's bit, the item, how many.
type Wanted = (u16, u16, u8);

/// What a design must have on each page a design is accepted on, with the text that says what is wrong.
struct Recipe {
    turn: i16,
    page: Option<usize>,
    parts: &'static [(usize, Wanted)],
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
        let fitted = |slot: usize, (category, item, count): Wanted| {
            design.slots.get(slot).is_some_and(|s| {
                s.count == count
                    && (count == 0 || (s.category == category && u16::from(s.item) == item))
            })
        };
        if !recipe
            .parts
            .iter()
            .all(|(slot, wanted)| fitted(*slot, *wanted))
        {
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

/// What Complete Turn does for the player besides giving the year's orders: `FCheckTemplate` and
/// `FCheckMessages` with a filter, asked with bit 9 set, set the player's default template to the
/// page's and filter the message kind the page filters.
pub fn complete_for_player(world: &mut World, turn: i16) {
    let (mut templates, mut kinds) = (Vec::new(), Vec::new());
    for step in pages::STEPS.iter().filter(|step| step.turn == turn) {
        let checks = step.stages.iter().filter_map(|stage| stage.check.as_ref());
        for check in checks.chain(step.escape.iter()) {
            check.done_for_the_player(&mut templates, &mut kinds);
        }
    }
    let Some(session) = &mut world.session else {
        return;
    };
    if let Some(queue) = templates.last().and_then(|at| pages::template(*at)) {
        let key = ProductionTemplate::ini_key(0);
        let kept: Option<String> = world.settings.get(&key);
        let mut template = kept
            .and_then(|text| ProductionTemplate::decode_ini(&text))
            .unwrap_or_default();
        template.queue = Some(queue.clone());
        world.settings.set(&key, template.encode_ini());
        session.game.default_queue = Some(queue);
    }
    for kind in kinds {
        session.game.state.players[session.game.me]
            .message_filter
            .set(kind, true);
    }
}

/// A dialog tells the tutorial that it is up, or that it closes with this answer.
pub fn watch(world: &mut World, dialog: Dialog, answer: &Answer) {
    if !world.tutorial.is_running() {
        return;
    }
    let deed = if matches!(answer, Answer::Close(_) | Answer::Replace(_)) {
        Deed::Closed(dialog)
    } else {
        Deed::Opened(dialog)
    };
    world.tutorial.did(deed);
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
    let Some(session) = &mut world.session else {
        return Err("there is no game open".to_string());
    };
    session.game.state.tutorial = true;
    let view = &mut session.view;
    let saved = Saved {
        coverage: view.coverage,
        minefields: view.minefields,
        fleet_paths: view.fleet_paths,
        planet_names: view.planet_names,
        zoom: view.zoom,
        toolbar: view.toolbar,
    };
    view.coverage = true;
    view.minefields = 0xf;
    view.fleet_paths = true;
    view.planet_names = true;
    view.zoom = ZOOMS.iter().position(|z| *z == 150).unwrap_or(view.zoom);
    view.toolbar = true;
    view.layout = Layout::default();
    world.tutorial.run = Some(Run {
        idt: 0,
        bold: 0,
        help: WAITING_TOPIC,
        waiting: false,
        turn: 0,
        seen: false,
        hidden: false,
        told_how_to_return: false,
        wants_window: true,
        complained: None,
        complaint: None,
        finished: false,
        auto: false,
        deeds: Deeds::default(),
        saved,
        years,
    });
    skip_done_pages(world);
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
    if run.finished {
        world.tutorial.run = None;
        return MessageBox::answer(world.text(FINISHED), Buttons::Ok);
    }
    if let Some(text) = run.complaint.take() {
        return MessageBox::answer(world.text(text), Buttons::Ok);
    }
    if run.wants_window {
        run.wants_window = false;
        run.hidden = false;
        return Answer::Open(Box::new(TutorWindow::new(world)));
    }
    Answer::Nothing
}

/// `AdvanceTutor`: emphasizes the right paragraph, and turns the page when its task is done.
fn advance(world: &mut World) {
    let turn = world.session.as_ref().map_or(0, |s| s.game.state.turn);
    let Some(run) = &mut world.tutorial.run else {
        return;
    };
    if run.waiting && turn != run.turn {
        run.waiting = false;
        run.turn = turn;
    }
    if run.waiting {
        return;
    }
    let Some(session) = &world.session else {
        return;
    };
    let outcome = checks::task_done(session, &world.settings, &world.art, run, turn);
    let before = (run.bold, run.help);
    run.bold = outcome.bold;
    run.help = outcome.help;
    if let Some(text) = outcome.complaint {
        if run.complained != Some(text) {
            run.complained = Some(text);
            run.complaint = Some(text);
        }
    }
    if !outcome.done {
        return;
    }
    if outcome.wait {
        run.waiting = true;
        run.help = WAITING_TOPIC;
        if before.0 != run.bold && run.hidden {
            run.wants_window = true;
        }
        return;
    }
    run.idt += PARAGRAPHS_PER_PAGE;
    run.seen = false;
    run.auto = false;
    run.deeds.popup_shown = false;
    run.deeds.queue_accepted = false;
    run.complained = None;
    skip_done_pages(world);
    if let Some(run) = &mut world.tutorial.run {
        run.wants_window |= run.hidden && !run.finished;
    }
}

/// Turns past the pages whose task is already done, as `StartTutor` and `AdvanceTutor` do.
fn skip_done_pages(world: &mut World) {
    let turn = world.session.as_ref().map_or(0, |s| s.game.state.turn);
    let Some(session) = &world.session else {
        return;
    };
    let Some(run) = &mut world.tutorial.run else {
        return;
    };
    loop {
        if run.idt >= PAGES * PARAGRAPHS_PER_PAGE {
            run.finished = true;
            return;
        }
        let outcome = checks::task_done(session, &world.settings, &world.art, run, turn);
        run.bold = outcome.bold;
        run.help = outcome.help;
        if !outcome.done || outcome.wait {
            run.waiting = outcome.done && outcome.wait;
            run.turn = turn;
            return;
        }
        run.idt += PARAGRAPHS_PER_PAGE;
        run.seen = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::art::Art;
    use crate::view::Command;
    use stars_formats::resources::pack::Pack;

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
    fn the_program_carries_every_year() {
        let Some(world) = world() else { return };
        let years = game::years(&world.art).expect("the years");
        assert_eq!(years.len(), 37);
        assert!(years
            .iter()
            .all(|y| usize::from(y.turn) == years.iter().position(|o| o == y).unwrap()));
        // The last file of each resource is cut short in the program itself: year 31 has no start.
        let without_start: Vec<u16> = years
            .iter()
            .filter(|y| y.start.is_none())
            .map(|y| y.turn)
            .collect();
        assert_eq!(without_start, [31]);
        assert_eq!(years[2].orders.len(), 19);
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
            bold: 328,
            help: 0,
            waiting: false,
            turn: 13,
            seen: false,
            hidden: false,
            told_how_to_return: false,
            wants_window: false,
            complained: None,
            complaint: None,
            finished: false,
            auto: false,
            deeds: Deeds::default(),
            saved: Saved {
                coverage: true,
                minefields: 0xf,
                fleet_paths: true,
                planet_names: false,
                zoom: 4,
                toolbar: true,
            },
            years: Vec::new(),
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
        tutorial.did(Deed::Opened(Dialog::Research));
        assert!(tutorial
            .run
            .as_ref()
            .is_some_and(|r| r.deeds.is_open(&Dialog::Research)));
        tutorial.did(Deed::Closed(Dialog::Research));
        assert!(tutorial
            .run
            .as_ref()
            .is_some_and(|r| !r.deeds.is_open(&Dialog::Research)));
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
        run.seen = false;
        let _ = tick(&mut world);
        assert_eq!(page(&world), (6, Some(2)), "press Change");
        world.tutorial.did(Deed::Opened(Dialog::Production));
        let _ = tick(&mut world);
        assert_eq!(page(&world), (6, Some(3)), "select Factory");
        world.tutorial.did(Deed::Closed(Dialog::Production));
        let _ = tick(&mut world);
        assert_eq!(page(&world), (6, Some(2)));

        game::restart(&mut world, &years[2]).expect("the third year");
        let run = world.tutorial.run.as_mut().expect("a running tutorial");
        run.idt = 48;
        run.seen = false;
        let _ = tick(&mut world);
        assert_eq!(
            page(&world),
            (7, Some(0)),
            "press Goto: the fleet is not in hand"
        );
        select(&mut world, 0);
        assert_eq!(page(&world), (7, Some(2)), "shift-click on Hiho");
    }
}
