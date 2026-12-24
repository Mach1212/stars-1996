//! The battle plans: how the player's fleets fight, whom, and what they aim at first.

use stars_formats::{game_flag, BattlePlanChange, BattlePlanRecord, LogRecord};

use super::rename::RenameDialog;
use crate::game::Game;
use crate::gfx::{Canvas, Point, Size, SCREEN};
use crate::guide;
use crate::input::{Event, Input, Key};
use crate::view::Command;
use crate::win::form::{Kind, HELP, OK};
use crate::win::look::FACE;
use crate::win::message::{Buttons, Icon, MessageBox};
use crate::win::{Answer, Form, Reply, Window};
use crate::world::World;

const TEMPLATE: u16 = 2013;
const TOPIC: u32 = 1081;
const PLAN: u16 = 1054;
const RENAME: u16 = 1051;
const PRIMARY: u16 = 1055;
const SECONDARY: u16 = 1056;
const TACTIC: u16 = 1057;
const WHO: u16 = 1058;
const DUMP_CARGO: u16 = 1053;
const DELETE: u16 = 2071;
const COPY: u16 = 1052;
/// The four lists of which the original takes every word Windows sends for a change of the plan:
/// one getting the keyboard or losing it, dropping down or closing, as much as another line.
const CHOICES: [u16; 4] = [PRIMARY, SECONDARY, TACTIC, WHO];

/// Texts of the original: eight kinds of targets, six tactics, four kinds of opponents.
const TARGETS: u16 = 0x18c;
const TACTICS: u16 = 0x194;
const OPPONENTS: u16 = 0x78;
const EVERYONE: u16 = 0x7b;
const FLEETS_USE_IT: u16 = 0x34a;

/// How many plans a player can have, and the longest name that still gets a number.
const MOST: usize = 15;
const LONGEST_NUMBERED: usize = 27;
const PLACE: &str = "BattlePlansDlg";
/// How far from the dialog's corner the one for a name opens.
const NAME_AWAY: i32 = 70;

/// The name of a copy: a number in brackets after it, or one more than the number there.
fn copy_name(name: &str) -> String {
    let letters: Vec<char> = name.chars().collect();
    if letters.len() > LONGEST_NUMBERED {
        return name.to_string();
    }
    match letters.as_slice() {
        [before @ .., '(', digit @ '0'..='9', ')'] => {
            let next = if *digit == '9' {
                '0'
            } else {
                char::from(*digit as u8 + 1)
            };
            let before: String = before.iter().collect();
            format!("{before}({next})")
        }
        _ => format!("{name} (2)"),
    }
}

/// The line of the list of opponents that stands for whom a plan attacks, which has no line for
/// the player, and the other way round.
fn opponent_line(attack: u8, me: usize) -> usize {
    let attack = usize::from(attack);
    attack - usize::from(attack >= me + 4)
}

fn opponent_of(line: usize, me: usize) -> u8 {
    u8::try_from(line + usize::from(line >= me + 4)).unwrap_or(0)
}

/// What the dialog waits to hear of from a window it opened.
enum Asked {
    Name,
    /// Whether the plan may go although fleets use it.
    Delete,
}

/// It replies with the number of the plan it showed last.
pub struct BattlePlansDialog {
    form: Form,
    plans: Vec<BattlePlanRecord>,
    shown: usize,
    /// The plan shown as it is in the dialog, and whether the host has not been told of it yet.
    plan: BattlePlanRecord,
    changed: bool,
    corner: Point,
    asked: Option<Asked>,
}

impl BattlePlansDialog {
    #[must_use]
    pub fn new(world: &World) -> Option<Self> {
        let session = world.session.as_ref()?;
        let game = &session.game;
        let plans = game.player().battle_plans.clone();
        let of_fleet = match session.view.command {
            Command::Fleet(word) => game.fleet(word).map(|f| usize::from(f.battle_plan)),
            Command::Planet(_) => None,
        };
        let shown = of_fleet.filter(|at| *at < plans.len()).unwrap_or(0);
        let plan = plans.get(shown)?.clone();
        let mut form = Form::new(&world.art.pack().dialog(TEMPLATE).ok()?);
        // This dialog tells Windows that its buttons and lists stand on its face.
        form.paper = FACE;
        for id in [PLAN, PRIMARY, SECONDARY, TACTIC, WHO] {
            if let Kind::Combo(combo) = &mut form.get_mut(id).kind {
                combo.on_face = true;
            }
        }
        let texts = |first: u16, count: u16| -> Vec<String> {
            let ids = first..first + count;
            ids.map(|id| world.text(id).to_string()).collect()
        };
        form.fill(TACTIC, texts(TACTICS, 6), None);
        form.fill(PRIMARY, texts(TARGETS, 8), None);
        form.fill(SECONDARY, texts(TARGETS, 8), None);
        if alone(game) {
            form.fill(WHO, texts(EVERYONE, 1), Some(0));
            form.enable(WHO, false);
        } else {
            let others = (0..game.state.players.len()).filter(|player| *player != game.me);
            let mut whom = texts(OPPONENTS, 4);
            whom.extend(others.map(|player| game.race_name(player, true)));
            form.fill(WHO, whom, None);
        }
        let size = form.size;
        let middle = Point::new(
            (SCREEN.width - size.width - 10) / 2,
            (SCREEN.height - size.height - 29) / 2,
        );
        let mut dialog = Self {
            form,
            plans,
            shown,
            plan,
            changed: false,
            corner: world.settings.place(PLACE).unwrap_or(middle),
            asked: None,
        };
        dialog.list_plans();
        dialog.show(game);
        dialog.form.focus_first();
        Some(dialog)
    }

    fn list_plans(&mut self) {
        let names = self.plans.iter().map(|plan| plan.name.clone()).collect();
        self.form.fill(PLAN, names, Some(self.shown));
    }

    /// Shows the plan in the lists and the box, and whether it can be renamed and deleted: the
    /// first plan cannot.
    fn show(&mut self, game: &Game) {
        let plan = &self.plan;
        let line = |value: u8| Some(usize::from(value));
        for (id, value) in [
            (PRIMARY, plan.primary_target),
            (SECONDARY, plan.secondary_target),
            (TACTIC, plan.tactic_nibble()),
        ] {
            self.form.list_mut(id).selected = line(value);
        }
        if !alone(game) {
            let who = opponent_line(plan.attack_who, game.me);
            self.form.list_mut(WHO).selected = Some(who);
        }
        self.form.check(DUMP_CARGO, plan.dump_cargo());
        self.form.enable(RENAME, self.shown > 0);
        self.form.enable(DELETE, self.shown > 0);
        if self.shown == 0 && self.form.focused() == Some(DELETE) {
            self.form.leave_default(COPY);
        }
    }

    /// Tells the host of the plan as it is now, if it has not been told.
    fn settle(&mut self, world: &mut World) {
        if !std::mem::take(&mut self.changed) {
            return;
        }
        self.plans[self.shown] = self.plan.clone();
        let change = BattlePlanChange {
            plan: self.plan.clone(),
            delete: false,
        };
        give(world, &change);
    }

    /// Goes over to another plan.
    fn turn_to(&mut self, at: usize, world: &mut World) {
        if at == self.shown || at >= self.plans.len() {
            return;
        }
        self.settle(world);
        self.shown = at;
        self.plan = self.plans[at].clone();
        self.form.list_mut(PLAN).selected = Some(at);
        if let Some(session) = &world.session {
            self.show(&session.game);
        }
    }

    /// Takes what the lists and the box say into the plan.
    fn read(&mut self, id: u16, world: &World) {
        let Some(session) = &world.session else {
            return;
        };
        self.changed = true;
        if id == DUMP_CARGO {
            self.plan.set_dump_cargo(self.form.is_checked(DUMP_CARGO));
            return;
        }
        let line = self.form.selected(id).unwrap_or(0);
        let value = u8::try_from(line).unwrap_or(0);
        match id {
            PRIMARY => self.plan.primary_target = value,
            SECONDARY => self.plan.secondary_target = value,
            TACTIC => self.plan.set_tactic(value),
            WHO if alone(&session.game) => self.plan.attack_who = 3,
            WHO => self.plan.attack_who = opponent_of(line, session.game.me),
            _ => {}
        }
    }

    /// A window opens above the dialog: the list that has the keyboard loses it for so long, which
    /// the original hears of too.
    fn covered(&mut self, world: &World) {
        if let Some(id) = self.form.focused().filter(|id| CHOICES.contains(id)) {
            self.read(id, world);
        }
    }

    fn ask_name(&mut self, world: &World) -> Answer {
        self.covered(world);
        let at = Point::new(self.corner.x + NAME_AWAY, self.corner.y + NAME_AWAY);
        match RenameDialog::battle_plan(world, &self.plan.name, at) {
            Some(dialog) => {
                self.asked = Some(Asked::Name);
                Answer::Open(Box::new(dialog))
            }
            None => Answer::Nothing,
        }
    }

    /// Makes a plan like the one shown, and asks for its name.
    fn copy(&mut self, world: &mut World) -> Answer {
        if self.plans.len() >= MOST {
            return Answer::Nothing;
        }
        self.settle(world);
        self.shown = self.plans.len();
        self.plan.name = copy_name(&self.plan.name);
        self.plan.plan_id = u8::try_from(self.shown).unwrap_or(0);
        self.plans.push(self.plan.clone());
        self.changed = true;
        self.list_plans();
        // It can be deleted once it has its name.
        self.form.enable(RENAME, true);
        self.ask_name(world)
    }

    /// Deletes the plan shown, after asking when fleets use it.
    fn delete(&mut self, world: &mut World) -> Answer {
        self.settle(world);
        let used = world.session.as_ref().is_some_and(|session| {
            let mut fleets = session.game.own_fleets();
            fleets.any(|fleet| usize::from(fleet.battle_plan) == self.shown)
        });
        if used {
            self.covered(world);
            self.asked = Some(Asked::Delete);
            let ask = MessageBox::new(world.text(FLEETS_USE_IT), Buttons::OkCancel);
            return ask.with_icon(Icon::Exclamation).open();
        }
        self.remove(world);
        Answer::Nothing
    }

    fn remove(&mut self, world: &mut World) {
        let change = BattlePlanChange {
            plan: self.plan.clone(),
            delete: true,
        };
        give(world, &change);
        self.plans.remove(self.shown);
        for (at, plan) in self.plans.iter_mut().enumerate().skip(self.shown) {
            plan.plan_id = u8::try_from(at).unwrap_or(0);
        }
        self.shown = self.shown.saturating_sub(1);
        self.plan = self.plans[self.shown].clone();
        self.changed = false;
        self.list_plans();
        if let Some(session) = &world.session {
            self.show(&session.game);
        }
    }

    fn close(&mut self, world: &mut World) -> Answer {
        self.settle(world);
        Answer::Close(Reply::Number(i32::try_from(self.shown).unwrap_or(0)))
    }
}

/// Whether the game has one person in it: everyone else is an opponent then.
fn alone(game: &Game) -> bool {
    game.info.flags & game_flag::SINGLE_PLAYER != 0
}

fn give(world: &mut World, change: &BattlePlanChange) {
    let (Some(session), Ok(record)) = (&mut world.session, LogRecord::battle_plan(change)) else {
        return;
    };
    session.game.give(record);
}

impl Window for BattlePlansDialog {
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
        self.corner = corner;
        world.settings.set_place(PLACE, corner);
    }

    /// Its lists drop down lower than the dialog reaches.
    fn captures(&self) -> bool {
        self.form.dropped().is_some()
    }

    fn draw(&mut self, canvas: &mut Canvas, _world: &World) {
        self.form.draw(canvas);
    }

    fn handle(&mut self, input: &Input, world: &mut World) -> Answer {
        let key = matches!(input.event, Event::Key(_) | Event::Text(_));
        if key && !self.form.hears_keys() {
            return Answer::Nothing;
        }
        // The dialog has no Cancel button, and Escape closes it all the same, a dropped list or not.
        if input.event == Event::Key(Key::Escape) {
            return self.close(world);
        }
        let before = [self.form.focused(), self.form.dropped()];
        let act = self.form.handle(input);
        let now = [self.form.focused(), self.form.dropped()];
        let moved = before.into_iter().zip(now).filter(|(was, is)| was != is);
        let told = moved
            .flat_map(|(was, is)| [was, is])
            .chain([act.map(|act| act.id)]);
        let told: Vec<u16> = told.flatten().filter(|id| CHOICES.contains(id)).collect();
        for id in told {
            self.read(id, world);
        }
        match act.map(|act| act.id) {
            Some(OK) => self.close(world),
            Some(HELP) => guide::open(world, Some(TOPIC)),
            Some(DUMP_CARGO) => {
                self.read(DUMP_CARGO, world);
                Answer::Nothing
            }
            Some(PLAN) => {
                let at = self.form.selected(PLAN).unwrap_or(self.shown);
                self.turn_to(at, world);
                Answer::Nothing
            }
            Some(RENAME) => self.ask_name(world),
            Some(COPY) => self.copy(world),
            Some(DELETE) => self.delete(world),
            _ => Answer::Nothing,
        }
    }

    fn reply(&mut self, reply: Reply, world: &mut World) -> Answer {
        match (self.asked.take(), reply) {
            (Some(Asked::Name), reply) => {
                // The original sets the focus to the dialog itself here, while a copy cannot be
                // deleted yet.
                self.form.settle();
                self.form.refocus();
                if let Reply::Text(name) = reply {
                    self.plan.name = name;
                    self.changed = true;
                    self.plans[self.shown] = self.plan.clone();
                    self.list_plans();
                }
                self.form.enable(RENAME, self.shown > 0);
                self.form.enable(DELETE, self.shown > 0);
            }
            (Some(Asked::Delete), reply) => {
                self.form.settle();
                if reply == Reply::Ok {
                    self.remove(world);
                }
            }
            _ => {}
        }
        Answer::Nothing
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copy_gets_the_next_number() {
        assert_eq!(copy_name("Default"), "Default (2)");
        assert_eq!(copy_name("Default (2)"), "Default (3)");
        assert_eq!(copy_name("Sniper (9)"), "Sniper (0)");
        assert_eq!(copy_name("(4)"), "(5)");
        let long = "a".repeat(LONGEST_NUMBERED + 1);
        assert_eq!(copy_name(&long), long);
    }

    #[test]
    fn the_list_of_opponents_leaves_the_player_out() {
        // The third player sees the first two, then the fourth, after the four kinds.
        let me = 2;
        assert_eq!(opponent_line(3, me), 3);
        assert_eq!(opponent_line(5, me), 5);
        assert_eq!(opponent_line(7, me), 6);
        assert_eq!(opponent_of(5, me), 5);
        assert_eq!(opponent_of(6, me), 7);
    }
}
