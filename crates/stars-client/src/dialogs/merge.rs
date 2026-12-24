//! Fleets of the player's at one place become one.

use stars_core::fleet::Fleet;
use stars_formats::{FleetMerge, LogRecord};

use crate::game::Game;
use crate::gfx::{Canvas, Point, Size};
use crate::guide;
use crate::input::Input;
use crate::tutorial::{self, Dialog};
use crate::view::Command;
use crate::win::form::{CANCEL, HELP, OK};
use crate::win::look::FACE;
use crate::win::message::{Buttons, Icon, MessageBox};
use crate::win::{Answer, Form, Reply, Window};
use crate::world::World;

const TEMPLATE: u16 = 82;
const TOPIC: u32 = 1107;
const LIST: u16 = 81;
const SELECT_ALL: u16 = 2040;
const UNSELECT_ALL: u16 = 2041;
/// Under which name the place of the dialog is kept.
const PLACE: &str = "MergeFleetsDlg";
/// How many ships of all designs together the fleets at a place may have to be merged.
const MOST_SHIPS: usize = 32766;
/// How many fleets one order names.
const MOST_NAMED: usize = 511;

pub struct MergeDialog {
    form: Form,
    /// The fleet in command, and the player's fleets where it is, by [`Fleet::word`].
    fleet: u16,
    fleets: Vec<u16>,
}

/// The player's fleets where one of them is, itself among them, in the order of their numbers.
fn fleets_with(game: &Game, fleet: u16) -> Vec<&Fleet> {
    let at = game.fleet(fleet).map(|f| f.position);
    let there = game.own_fleets().filter(|f| Some(f.position) == at);
    there.collect()
}

/// Whether a fleet of the player's has others of theirs with it to merge with.
#[must_use]
pub fn can_merge(game: &Game, fleet: u16) -> bool {
    let fleets = fleets_with(game, fleet);
    let ships: i32 = fleets.iter().map(|f| f.ships()).sum();
    let room = MOST_SHIPS + 1 - game.own_fleets().count();
    fleets.len() > 1 && usize::try_from(ships).is_ok_and(|ships| ships <= room)
}

impl MergeDialog {
    /// For one of the player's fleets that has others of theirs with it.
    #[must_use]
    pub fn new(world: &World, fleet: u16) -> Option<Self> {
        let game = &world.session.as_ref()?.game;
        let fleets = fleets_with(game, fleet);
        let mut form = Form::new(&world.art.pack().dialog(TEMPLATE).ok()?);
        form.paper = FACE;
        let names = fleets.iter().map(|f| {
            let name = game.fleet_name(f.word(), &world.art);
            // A star marks a fleet that has somewhere to go.
            let mark = if f.waypoints.len() > 1 { " *" } else { "" };
            format!("{name}{mark}")
        });
        form.fill(LIST, names.collect(), None);
        let fleets: Vec<u16> = fleets.iter().map(|f| f.word()).collect();
        let list = form.list_mut(LIST);
        list.selected = fleets
            .iter()
            .rposition(|f| fleets.len() == 2 || *f == fleet);
        list.marked = Some(
            fleets
                .iter()
                .map(|f| fleets.len() == 2 || *f == fleet)
                .collect(),
        );
        list.reveal();
        (fleets.len() > 1).then_some(Self {
            form,
            fleet,
            fleets,
        })
    }

    /// Selects all fleets, which leaves the keys on the last of them, or none.
    fn mark_all(&mut self, marked: bool) {
        let list = self.form.list_mut(LIST);
        list.marked = Some(vec![marked; list.items.len()]);
        if marked {
            list.selected = list.items.len().checked_sub(1);
            list.reveal();
        }
    }

    /// Merges the marked fleets into the one in command, or into the first of them when that is
    /// not among them, which the player then commands. Says whether there was anything to merge.
    fn order(&self, world: &mut World) -> bool {
        let marks = self.form.list(LIST).marked.clone().unwrap_or_default();
        let marked = self.fleets.iter().zip(marks).filter(|(_, on)| *on);
        let marked: Vec<u16> = marked.map(|(fleet, _)| *fleet).collect();
        let first = marked.iter().find(|f| **f == self.fleet).or(marked.first());
        let (Some(into), Some(session)) = (first.copied(), &mut world.session) else {
            return false;
        };
        let others: Vec<u16> = marked.into_iter().filter(|f| *f != into).collect();
        if others.is_empty() {
            return false;
        }
        if session.view.command != Command::Fleet(into) {
            session.view.take_command(Command::Fleet(into));
        }
        for others in others.chunks(MOST_NAMED - 1) {
            let fleets = [into].into_iter().chain(others.iter().copied()).collect();
            session
                .game
                .give(LogRecord::merge_fleets(&FleetMerge { fleets }));
        }
        true
    }
}

impl Window for MergeDialog {
    fn title(&self, world: &World) -> String {
        let dialog = world.art.pack().dialog(TEMPLATE);
        dialog.map_or_else(|_| String::new(), |d| d.caption)
    }

    fn size(&self) -> Size {
        self.form.size
    }

    fn place(&self, world: &World) -> Option<Point> {
        world.settings.place(PLACE)
    }

    fn moved(&mut self, corner: Point, world: &mut World) {
        world.settings.set_place(PLACE, corner);
    }

    fn draw(&mut self, canvas: &mut Canvas, _world: &World) {
        self.form.draw(canvas);
    }

    fn handle(&mut self, input: &Input, world: &mut World) -> Answer {
        let answer = self.answer(input, world);
        tutorial::watch(world, Dialog::MergeFleets, &answer);
        answer
    }
}

impl MergeDialog {
    fn answer(&mut self, input: &Input, world: &mut World) -> Answer {
        let Some(act) = self.form.handle(input) else {
            return Answer::Nothing;
        };
        match act.id {
            OK => {
                if let Some(refused) = self.refused(world) {
                    return refused;
                }
                let merged = self.order(world);
                return Answer::Close(if merged { Reply::Ok } else { Reply::Cancel });
            }
            CANCEL => return Answer::Close(Reply::Cancel),
            HELP => return guide::open(world, Some(TOPIC)),
            SELECT_ALL | UNSELECT_ALL => self.mark_all(act.id == SELECT_ALL),
            _ => {}
        }
        Answer::Nothing
    }

    /// The tutorial's objection to merging what is marked, if it has one.
    fn refused(&self, world: &World) -> Option<Answer> {
        let turn = world.session.as_ref()?.game.state.turn;
        let marks = self.form.list(LIST).marked.clone().unwrap_or_default();
        let marked: Vec<usize> = (0..)
            .zip(marks)
            .filter(|(_, on)| *on)
            .map(|(i, _)| i)
            .collect();
        let text = world.tutorial.merge_allows(turn, &marked).err()?;
        Some(
            MessageBox::new(world.text(text), Buttons::Ok)
                .with_icon(Icon::Hand)
                .open(),
        )
    }
}
