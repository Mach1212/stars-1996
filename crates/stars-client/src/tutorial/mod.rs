//! The tutorial: eighty pages that walk a new player through 36 years of a sample game.

mod checks;
mod game;
mod pages;
mod window;

use stars_formats::tutorial::{PAGES, PARAGRAPHS_PER_PAGE};

use self::window::TutorWindow;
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

    /// Whether the ship designer may do something, or the text that says why not.
    pub fn designer_allows(&self, turn: i16, action: DesignerAction) -> Result<(), u16> {
        let Some(run) = &self.run else {
            return Ok(());
        };
        match action {
            DesignerAction::Delete => Err(NO_DELETING),
            DesignerAction::Copy => {
                let asked = COPY_PAGES.contains(&(turn, run.idt));
                asked.then_some(()).ok_or(NO_CUSTOMIZING)
            }
            DesignerAction::Edit => {
                let asked = (turn, run.idt) == EDIT_PAGE;
                asked.then_some(()).ok_or(NO_CUSTOMIZING)
            }
            DesignerAction::Accept => Ok(()),
            DesignerAction::CancelEdit => Err(FINISH_FIRST),
        }
    }

    /// Whether the Merge Fleets dialog may take its fleets this year, or the text that says why not.
    pub fn merge_allows(&self, turn: i16) -> Result<(), u16> {
        match &self.run {
            Some(_) if !MERGE_YEARS.contains(&turn) => Err(NO_MERGE_THIS_YEAR),
            _ => Ok(()),
        }
    }

    /// Leaves the tutorial, giving the view back what it had.
    pub fn end(&mut self, world_view: Option<&mut crate::view::View>) {
        let Some(run) = self.run.take() else {
            return;
        };
        if let Some(view) = world_view {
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

/// The years and pages on which a design is to be copied, and the one on which a design is edited.
const COPY_PAGES: [(i16, usize); 5] = [(13, 328), (20, 416), (22, 448), (27, 544), (29, 576)];
const EDIT_PAGE: (i16, usize) = (25, 496);
const MERGE_YEARS: [i16; 2] = [23, 27];

/// Help > Tutorial, and the title screen's Begin Tutorial: starts the tutorial, or shows its window
/// again.
#[must_use]
pub fn open(world: &mut World) -> Answer {
    if let Some(run) = &mut world.tutorial.run {
        if !run.hidden {
            return Answer::Nothing;
        }
        run.hidden = false;
        run.wants_window = false;
        return Answer::Open(Box::new(TutorWindow::new(world)));
    }
    let years = match game::years(&world.art) {
        Ok(years) => years,
        Err(why) => return MessageBox::answer(why, Buttons::Ok),
    };
    let fresh = match game::fresh() {
        Ok(fresh) => fresh,
        Err(why) => return MessageBox::answer(why, Buttons::Ok),
    };
    world.start(game::NAME.to_string(), fresh);
    let Some(session) = &mut world.session else {
        return Answer::Nothing;
    };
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
        wants_window: false,
        complained: None,
        complaint: None,
        finished: false,
        auto: false,
        deeds: Deeds::default(),
        saved,
        years,
    });
    skip_done_pages(world);
    if world.tutorial.run.as_ref().is_some_and(|run| run.finished) {
        world.tutorial.run = None;
        return MessageBox::answer(world.text(FINISHED), Buttons::Ok);
    }
    Answer::Open(Box::new(TutorWindow::new(world)))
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
    let outcome = checks::task_done(session, run, turn);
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
        run.wants_window = run.hidden && !run.finished;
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
        let outcome = checks::task_done(session, run, turn);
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
        assert!(matches!(open(&mut world), Answer::Open(_)));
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
        assert_eq!(tutorial.designer_allows(13, DesignerAction::Delete), Ok(()));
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
            tutorial.designer_allows(13, DesignerAction::Delete),
            Err(NO_DELETING)
        );
        assert_eq!(tutorial.designer_allows(13, DesignerAction::Copy), Ok(()));
        assert_eq!(
            tutorial.designer_allows(14, DesignerAction::Copy),
            Err(NO_CUSTOMIZING)
        );
        assert_eq!(tutorial.merge_allows(23), Ok(()));
        assert_eq!(tutorial.merge_allows(24), Err(NO_MERGE_THIS_YEAR));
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
}
