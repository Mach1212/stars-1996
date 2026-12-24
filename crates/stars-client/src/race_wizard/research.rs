//! Page 6: what research costs in each field, and whether the dear fields start higher.

use stars_core::race::{lrt, Prt, RaceStat};

use super::{RaceWizard, LINE};
use crate::gfx::{Canvas, Font, Rect};
use crate::win::look::group_frame;
use crate::win::{Act, What};
use crate::world::World;

const FIRST_COST: u16 = 271;
const LAST_COST: u16 = 288;
const START_HIGHER: u16 = 291;
/// `Energy` and the five fields after it.
const ENERGY: u16 = 0x054;
const RESEARCH: &str = " Research";
/// `&All 'Costs 75%% extra' research fields start at Tech %d`
const START_AT: u16 = 0x4c6;

impl RaceWizard {
    pub(super) fn fill_research(&mut self, world: &World) {
        for field in 0..6u16 {
            let setting = self
                .subject
                .stat(RaceStat::TechBonus1 as usize + usize::from(field));
            let setting = u16::try_from(setting).unwrap_or(1).min(2);
            self.form.check(FIRST_COST + 3 * field + setting, true);
        }
        let level = if self.subject.race.prt() == Some(Prt::Joat) {
            4
        } else {
            3
        };
        let text = world
            .text(START_AT)
            .replace("%%", "%")
            .replacen("%d", &level.to_string(), 1);
        self.form.set_text(START_HIGHER, &text);
        self.form
            .check(START_HIGHER, self.subject.race.has_lrt(lrt::TECH3));
    }

    pub(super) fn draw_research(&self, canvas: &mut Canvas, world: &World) {
        let font = Font::Arial8Bold;
        for field in 0..6u16 {
            let first = self.form.get(FIRST_COST + 3 * field).area;
            let last = self.form.get(FIRST_COST + 3 * field + 2).area;
            let frame =
                Rect::new(first.left, first.top, last.right, last.bottom).grow(LINE, LINE / 2);
            let title = format!("{}{RESEARCH}", world.text(ENERGY + field));
            group_frame(canvas, frame, &title, font);
        }
    }

    pub(super) fn changed_research(&mut self, act: Act) {
        if act.what != What::Clicked {
            return;
        }
        if act.id == START_HIGHER {
            let on = self.form.is_checked(START_HIGHER);
            self.subject.set_trait(lrt::TECH3, on);
        } else if (FIRST_COST..=LAST_COST).contains(&act.id) {
            let choice = usize::from(act.id - FIRST_COST);
            let stat = RaceStat::TechBonus1 as usize + choice / 3;
            self.subject
                .set_stat(stat, i16::try_from(choice % 3).unwrap_or(1));
        }
    }
}
