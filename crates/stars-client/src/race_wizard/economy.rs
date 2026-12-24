//! Page 5: how colonists make resources, and what factories and mines cost and do.

use stars_core::race::lrt;

use super::{RaceWizard, ECONOMY, LINE};
use crate::gfx::{Canvas, Font, Rect};
use crate::input::Input;
use crate::win::look::{arrow_btn, Arrow, Repeat, SHADOW, TEXT};
use crate::win::{Act, What};
use crate::world::World;

const CHEAP_FACTORIES: u16 = 291;
/// `One resource is generated each year for every ` and the thirteen texts after it, a label and a
/// trailer a line.
const FIRST_TEXT: u16 = 0x0f2;
/// What an alternate reality race reads in the first line instead.
const AR_LABEL: u16 = 0x100;
const AR_TRAILER: u16 = 0x101;
/// How many digits each number takes; a negative count ends in `00` or `kT`.
const DIGITS: [i32; 7] = [-2, 2, 2, 2, -2, 2, 2];
/// How many half lines each line is from the next.
const SPACING: [i32; 7] = [4, 3, 3, 3, 3, 3, 3];

impl RaceWizard {
    pub(super) fn fill_economy(&mut self) {
        let cheap = self.subject.race.has_lrt(lrt::CHEAP_FACT);
        self.form.check(CHEAP_FACTORIES, cheap);
        let top = 3 * LINE + 6 + SPACING[..4].iter().sum::<i32>() * LINE / 2;
        let place = Rect::at(6, top, self.form.size.width - 12, 3 * LINE / 2);
        self.form.get_mut(CHEAP_FACTORIES).area = place;
        self.form
            .enable(CHEAP_FACTORIES, !self.subject.is_alternate_reality());
    }

    /// The spin buttons of the seven numbers, up and down each, and whether they work.
    fn economy_places(&self, world: &World) -> Vec<(Rect, bool)> {
        let font = Font::Arial8Bold;
        let digit = font.width("9");
        let unit = font.width("kT");
        let alternate = self.subject.is_alternate_reality();
        let mut places = Vec::new();
        let mut y = 3 * LINE + 6;
        for (i, (digits, spacing)) in DIGITS.iter().zip(SPACING).enumerate() {
            if i == 4 {
                y += 5 * LINE / 2;
            }
            let label = if i == 0 && alternate {
                AR_LABEL
            } else {
                FIRST_TEXT + 2 * u16::try_from(i).unwrap_or(0)
            };
            let mut room = digits.abs() * digit;
            if *digits < 0 && (i > 0 || !alternate) {
                room += unit;
            }
            let x = font.width(world.text(label)) + 6 + room;
            let up = Rect::at(x + 4, y - 3, 15, LINE / 2 + 3);
            let works = !(alternate && i > 0) && !self.read_only;
            places.push((up, works));
            places.push((up.shift(0, up.height() - 1), works));
            y += spacing * LINE / 2;
        }
        places
    }

    pub(super) fn draw_economy(&self, canvas: &mut Canvas, world: &World) {
        let font = Font::Arial8Bold;
        let alternate = self.subject.is_alternate_reality();
        let places = self.economy_places(world);
        let mut y = 3 * LINE + 6;
        for (i, (digits, spacing)) in DIGITS.iter().zip(SPACING).enumerate() {
            if i == 4 {
                y += 5 * LINE / 2;
            }
            let dim = alternate && i > 0;
            let color = if dim { SHADOW } else { TEXT };
            let (label, trailer) = if i == 0 && alternate {
                (AR_LABEL, AR_TRAILER)
            } else {
                let label = FIRST_TEXT + 2 * u16::try_from(i).unwrap_or(0);
                (label, label + 1)
            };
            canvas.text(6, y, world.text(label), font, color);
            let mut number = self.subject.stat(ECONOMY[i] as usize).to_string();
            if *digits < 0 && (i > 0 || !alternate) {
                number.push_str(if i == 0 { "00" } else { "kT" });
            }
            let (up, works) = places[2 * i];
            let (down, _) = places[2 * i + 1];
            canvas.text_right(up.left - 4, y, &number, font, color);
            for (at, place, arrow) in [(2 * i, up, Arrow::Up), (2 * i + 1, down, Arrow::Down)] {
                let held = self.held.is_some_and(|(held, r)| held == at && r.down);
                arrow_btn(canvas, place, arrow, true, held, !works);
            }
            canvas.text(down.right + 4, y, world.text(trailer), font, color);
            y += spacing * LINE / 2;
        }
    }

    /// Turns a number up or down, by three with Shift.
    fn turn_stat(&mut self, at: usize, input: &Input) {
        let times = if input.mods.shift { 3 } else { 1 };
        let step = if at.is_multiple_of(2) { times } else { -times };
        let stat = ECONOMY[at / 2] as usize;
        let value = self.subject.stat(stat) + step;
        self.subject.set_stat(stat, value);
    }

    /// The spin buttons. Says whether the input was theirs.
    pub(super) fn handle_economy(&mut self, input: &Input, world: &World) -> bool {
        let places = self.economy_places(world);
        if let Some((at, mut repeat)) = self.held {
            if repeat.follow(input, places[at].0.contains(input.at)) {
                self.turn_stat(at, input);
            }
            self.held = (!input.released()).then_some((at, repeat));
            return true;
        }
        if !input.pressed() {
            return false;
        }
        let hit = places
            .iter()
            .position(|(place, works)| *works && place.contains(input.at));
        let Some(at) = hit else {
            return false;
        };
        self.held = Some((at, Repeat::start(input.now)));
        self.turn_stat(at, input);
        true
    }

    pub(super) fn changed_economy(&mut self, act: Act) {
        if act.id == CHEAP_FACTORIES && act.what == What::Clicked {
            let on = self.form.is_checked(CHEAP_FACTORIES);
            self.subject.set_trait(lrt::CHEAP_FACT, on);
        }
    }
}
