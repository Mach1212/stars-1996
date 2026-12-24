//! Pages 2 and 3: the primary racial trait and the lesser ones, each with its description.

use stars_core::race::{lrt, Prt, RaceStat};

use super::{lesser_trait, RaceWizard, HELP, LINE};
use crate::gfx::{Canvas, Font, Rect};
use crate::new_game::paragraph;
use crate::win::look::group_frame;
use crate::win::{Act, What};
use crate::world::World;

const FIRST_PRIMARY: u16 = 271;
const LAST_PRIMARY: u16 = 280;
const FIRST_LESSER: u16 = 291;
const LAST_LESSER: u16 = 304;
const PRIMARY_RACIAL_TRAIT: u16 = 0x10e;
const DESCRIPTION_OF_TRAIT: u16 = 0x10f;
/// The first of thirty texts, three a primary trait.
const PRIMARY_TEXTS: u16 = 0x110;
/// The first of the fourteen names of the lesser traits, and of their fourteen descriptions.
const LESSER_NAMES: u16 = 0x12e;
const LESSER_TEXTS: u16 = 0x13c;

impl RaceWizard {
    pub(super) fn fill_primary(&mut self) {
        let prt = u16::try_from(self.subject.stat(RaceStat::MajorAdv as usize)).unwrap_or(0);
        self.form.check(FIRST_PRIMARY + prt.min(9), true);
    }

    pub(super) fn fill_lesser(&mut self, world: &World) {
        for i in 0..14u16 {
            let id = FIRST_LESSER + i;
            self.form.set_text(id, world.text(LESSER_NAMES + i));
            let on = self.subject.race.has_lrt(lesser_trait(usize::from(i)));
            self.form.check(id, on);
        }
    }

    /// The frame with the description below the choices, down to just above the buttons.
    fn description_frame(&self, above: Rect, gap: i32) -> Rect {
        let help = self.form.get(HELP).area;
        Rect::new(
            12,
            above.bottom + 12,
            self.form.size.width - 12,
            help.top - gap,
        )
    }

    pub(super) fn draw_primary(&self, canvas: &mut Canvas, world: &World) {
        let font = Font::Arial8Bold;
        let first = self.form.get(FIRST_PRIMARY).area;
        let last = self.form.get(LAST_PRIMARY).area;
        let mut choices =
            Rect::new(first.left, first.top, last.right, last.bottom).grow(LINE + 2, LINE / 2);
        choices.top -= 4;
        group_frame(canvas, choices, world.text(PRIMARY_RACIAL_TRAIT), font);
        let frame = self.description_frame(choices, 6);
        group_frame(canvas, frame, world.text(DESCRIPTION_OF_TRAIT), font);
        let prt = u16::try_from(self.subject.stat(RaceStat::MajorAdv as usize)).unwrap_or(0);
        let text: String = (0..3)
            .map(|i| world.text(PRIMARY_TEXTS + prt * 3 + i))
            .collect();
        let mut inside = frame.grow(-(LINE + 2), -(LINE / 2));
        inside.top += 4;
        paragraph(canvas, inside, &text, font);
    }

    pub(super) fn draw_lesser(&self, canvas: &mut Canvas, world: &World) {
        let font = Font::Arial8Bold;
        let last = self.form.get(LAST_LESSER).area;
        let frame = self.description_frame(last, 12);
        let described = u16::try_from(self.described).unwrap_or(0);
        group_frame(canvas, frame, world.text(LESSER_NAMES + described), font);
        let mut inside = frame.grow(-(LINE + 2), -(LINE / 2));
        inside.top += 4;
        paragraph(canvas, inside, world.text(LESSER_TEXTS + described), font);
    }

    pub(super) fn changed_primary(&mut self, act: Act) {
        if !(FIRST_PRIMARY..=LAST_PRIMARY).contains(&act.id) || act.what != What::Clicked {
            return;
        }
        let prt = i16::try_from(act.id - FIRST_PRIMARY).unwrap_or(0);
        self.subject.set_stat(RaceStat::MajorAdv as usize, prt);
        // An alternate reality race has no factories or mines to speak of.
        if self.subject.race.prt() == Some(Prt::Ar) {
            for (stat, value) in [
                (RaceStat::FactProd, 10),
                (RaceStat::FactBuild, 10),
                (RaceStat::FactOperate, 10),
                (RaceStat::MineProd, 10),
                (RaceStat::MineBuild, 5),
                (RaceStat::MineOperate, 10),
            ] {
                self.subject.set_stat(stat as usize, value);
            }
            self.subject.set_trait(lrt::CHEAP_FACT, false);
        }
    }

    pub(super) fn changed_lesser(&mut self, act: Act) {
        if !(FIRST_LESSER..=LAST_LESSER).contains(&act.id) {
            return;
        }
        let index = usize::from(act.id - FIRST_LESSER);
        self.described = index;
        let on = self.form.is_checked(act.id);
        self.subject.set_trait(lesser_trait(index), on);
    }
}
