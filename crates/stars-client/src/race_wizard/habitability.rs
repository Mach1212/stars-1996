//! Page 4: the three habitable ranges as bars, with buttons that shift and widen them, and the
//! growth rate.

use stars_core::race::{adjust_hab_range, drag_hab_range};

use super::{RaceWizard, LINE};
use crate::gfx::{Canvas, Color, Font, Rect};
use crate::input::{Event, Input};
use crate::new_game::paragraph;
use crate::win::look::{arrow_btn, word_button, Arrow, Repeat, FACE, TEXT};
use crate::win::{Act, What};
use crate::world::World;

const FIRST_IMMUNE: u16 = 291;
/// `Maximum colonist growth rate per year:  `
const GROWTH: u16 = 0x0f1;
/// `You can expect that 1 in %d planets will be habitable to your race.`, and the two for when
/// nearly all or all are.
const ONE_IN: u16 = 0x183;
const ALL_PLANETS: u16 = 0x184;
const NEARLY_ALL: u16 = 0x185;
const AXES: [&str; 3] = ["Gravity", "Temperature", "Radiation"];
/// The widest label, which sets the column of the bars.
const WIDEST_LABEL: &str = "Temperature:";
const WIDEST_VALUE: &str = "200mR";
const NOT_APPLICABLE: &str = "N/A";
const WIDEN: &str = "<<     >>";
const NARROW: &str = ">>     <<";
const BAR_COLORS: [Color; 3] = [Color::DARK_BLUE, Color::DARK_RED, Color::DARK_GREEN];
/// What an immune axis is marked with in the race.
const IMMUNE: i8 = -1;
/// The buttons of an axis: shift down, the bar, shift up, widen, narrow; then the growth's up and
/// down.
const PER_AXIS: usize = 5;
const GROWTH_UP: usize = 15;
const GROWTH_DOWN: usize = 16;

impl RaceWizard {
    pub(super) fn fill_habitability(&mut self) {
        let places = self.hab_places();
        for axis in 0..3 {
            let id = FIRST_IMMUNE + u16::try_from(axis).unwrap_or(0);
            let widen = places[axis * PER_AXIS + 3];
            let narrow = places[axis * PER_AXIS + 4];
            let place = Rect::new(widen.right + 6, widen.top, narrow.left - 6, widen.bottom);
            self.form.get_mut(id).area = place;
            self.form.check(id, self.subject.race.env_max[axis] < 0);
        }
    }

    /// The seventeen places of the page's own buttons and bars (`vrgrcRCW`).
    fn hab_places(&self) -> [Rect; 17] {
        let font = Font::Arial8Bold;
        let label = font.width(WIDEST_LABEL) + 10;
        let middle = self.form.size.width - label - (font.width(WIDEST_VALUE) + 10);
        let dy = 3 * LINE / 2;
        let top = 3 * LINE;
        let mut places = [Rect::default(); 17];
        for axis in 0..3 {
            let y = top + 3 * dy * i32::try_from(axis).unwrap_or(0);
            let row = &mut places[axis * PER_AXIS..axis * PER_AXIS + PER_AXIS];
            row[0] = Rect::new(label, y, label + dy, y + dy);
            row[1] = Rect::new(label + dy + 6, y, label + middle - dy - 6, y + dy);
            row[2] = Rect::new(label + middle - dy, y, label + middle, y + dy);
            row[3] = Rect::new(label, y + dy + 4, label + 3 * dy, y + 2 * dy + 4);
            row[4] = Rect::new(
                label + middle - 3 * dy,
                y + dy + 4,
                label + middle,
                y + 2 * dy + 4,
            );
        }
        let growth = Rect::at(
            label + font.width("Maximum colonist growth rate per year:  ") + font.width("15%") + 4,
            9 * dy + top - 3,
            15,
            LINE / 2 + 3,
        );
        places[GROWTH_UP] = growth;
        places[GROWTH_DOWN] = growth.shift(0, growth.height() - 1);
        places
    }

    pub(super) fn draw_habitability(&self, canvas: &mut Canvas, world: &World) {
        let font = Font::Arial8Bold;
        let places = self.hab_places();
        let race = &self.subject.race;
        let width = self.form.size.width;
        let values_at = (width - places[2].right) / 2 + places[2].right;
        for axis in 0..3 {
            let row = &places[axis * PER_AXIS..axis * PER_AXIS + PER_AXIS];
            let immune = race.env_max[axis] < 0;
            let y = row[2].top + 1;
            if immune {
                canvas.text_centered(values_at, y + LINE, NOT_APPLICABLE, font, TEXT);
            } else {
                canvas.text_centered(values_at, y, &shown(axis, race.env_min[axis]), font, TEXT);
                canvas.text_centered(values_at, y + LINE, "to", font, TEXT);
                let high = shown(axis, race.env_max[axis]);
                canvas.text_centered(values_at, y + 2 * LINE, &high, font, TEXT);
            }
            canvas.text_right(
                row[0].left - 4,
                row[0].top + LINE / 4,
                AXES[axis],
                font,
                TEXT,
            );
            let disabled = immune || self.read_only;
            let down = |i: usize| {
                self.held
                    .is_some_and(|(at, r)| at == axis * PER_AXIS + i && r.down)
            };
            arrow_btn(canvas, row[0], Arrow::Left, false, down(0), disabled);
            arrow_btn(canvas, row[2], Arrow::Right, false, down(2), disabled);
            word_button(canvas, row[3], WIDEN, down(3), disabled);
            word_button(canvas, row[4], NARROW, down(4), disabled);
            canvas.fill(row[1], TEXT);
            if !immune {
                let (low, high) = (i32::from(race.env_min[axis]), i32::from(race.env_max[axis]));
                let inside = row[1].grow(-1, -1);
                let from = inside.left + low * inside.width() / 100;
                let band = Rect::at(
                    from,
                    inside.top,
                    (high - low) * inside.width() / 100,
                    inside.height(),
                );
                canvas.fill(band, BAR_COLORS[axis]);
            }
        }
        let growth = places[GROWTH_UP];
        canvas.text(
            places[0].left,
            growth.top + 3,
            world.text(GROWTH),
            font,
            TEXT,
        );
        let percent = format!("{}%", race.pct_ideal_growth);
        canvas.text_right(growth.left - 4, growth.top + 3, &percent, font, TEXT);
        for (i, arrow) in [(GROWTH_UP, Arrow::Up), (GROWTH_DOWN, Arrow::Down)] {
            let down = self.held.is_some_and(|(at, r)| at == i && r.down);
            arrow_btn(canvas, places[i], arrow, true, down, self.read_only);
        }
        let sentence = Rect::new(
            places[0].left,
            growth.top + LINE + 8,
            places[GROWTH_DOWN].right + 20,
            growth.top + LINE + 8 + 3 * LINE,
        );
        canvas.fill(sentence, FACE);
        paragraph(canvas, sentence, &self.habitable_sentence(world), font);
    }

    /// How many planets of the galaxy this race can live on, as the page tells it.
    fn habitable_sentence(&self, world: &World) -> String {
        let race = &self.subject.race;
        let mut share: i64 = 1;
        for axis in 0..3 {
            let (low, high) = (i64::from(race.env_min[axis]), i64::from(race.env_max[axis]));
            if high < 0 || high - low == 100 {
                share *= 100;
            } else if axis == 2 {
                share *= high - low;
            } else {
                // Gravity and temperature cluster around the middle: a step counts for less at
                // the ends of the spectrum.
                let weight: i64 = (low..=high)
                    .map(|v| match v {
                        v if v < 10 => v,
                        v if v < 90 => 10,
                        v => 100 - v,
                    })
                    .sum();
                share = share * weight / 9;
            }
        }
        let share = share.max(1);
        let one_in = (share / 2 + 1_000_000) / share;
        if share == 1_000_000 {
            world.text(ALL_PLANETS).to_string()
        } else if one_in == 1 {
            world.text(NEARLY_ALL).to_string()
        } else {
            world.text(ONE_IN).replacen("%d", &one_in.to_string(), 1)
        }
    }

    /// Moves or resizes an axis by its buttons, or the growth rate; ten times as far with Shift.
    fn nudge(&mut self, at: usize, input: &Input) {
        let times = if input.mods.shift { 10 } else { 1 };
        let race = &mut self.subject.race;
        match at {
            GROWTH_UP | GROWTH_DOWN => {
                let step = if at == GROWTH_UP { times } else { -times };
                race.pct_ideal_growth = (race.pct_ideal_growth + step).clamp(1, 20);
            }
            _ => {
                let (axis, which) = (at / PER_AXIS, at % PER_AXIS);
                let (shift, widen) = match which {
                    0 => (-times, 0),
                    2 => (times, 0),
                    3 => (0, times),
                    _ => (0, -times),
                };
                let (low, high) = (race.env_min[axis], race.env_max[axis]);
                let (low, high) = adjust_hab_range(low, high, shift, widen);
                race.env_min[axis] = low;
                race.env_max[axis] = high;
                race.env_center[axis] = low + (high - low) / 2;
            }
        }
    }

    fn drag(&mut self, axis: usize, input: &Input) {
        let bar = self.hab_places()[axis * PER_AXIS + 1];
        let x = input.at.x.clamp(bar.left, bar.right);
        let center = (x - bar.left) * 100 / bar.width();
        let race = &mut self.subject.race;
        let (low, high) = (race.env_min[axis], race.env_max[axis]);
        let (low, high) = drag_hab_range(low, high, i8::try_from(center).unwrap_or(50));
        race.env_min[axis] = low;
        race.env_max[axis] = high;
        race.env_center[axis] = low + (high - low) / 2;
    }

    /// The page's own buttons and bars. Says whether the input was theirs.
    pub(super) fn handle_habitability(&mut self, input: &Input) -> bool {
        let places = self.hab_places();
        if let Some(axis) = self.dragging {
            if input.event == Event::Move {
                self.drag(axis, input);
            }
            if input.released() {
                self.dragging = None;
            }
            return true;
        }
        if let Some((at, mut repeat)) = self.held {
            if repeat.follow(input, places[at].contains(input.at)) {
                self.nudge(at, input);
            }
            self.held = (!input.released()).then_some((at, repeat));
            return true;
        }
        if !input.pressed() {
            return false;
        }
        let Some(at) = places.iter().position(|p| p.contains(input.at)) else {
            return false;
        };
        let immune = at < 15 && self.subject.race.env_max[at / PER_AXIS] < 0;
        if immune {
            return false;
        }
        if at < 15 && at % PER_AXIS == 1 {
            self.dragging = Some(at / PER_AXIS);
            self.drag(at / PER_AXIS, input);
        } else {
            self.held = Some((at, Repeat::start(input.now)));
            self.nudge(at, input);
        }
        true
    }

    pub(super) fn changed_habitability(&mut self, act: Act) {
        if !(FIRST_IMMUNE..FIRST_IMMUNE + 3).contains(&act.id) || act.what != What::Clicked {
            return;
        }
        let axis = usize::from(act.id - FIRST_IMMUNE);
        let race = &mut self.subject.race;
        if self.form.is_checked(act.id) {
            race.env_min[axis] = IMMUNE;
            race.env_max[axis] = IMMUNE;
            race.env_center[axis] = IMMUNE;
        } else {
            race.env_min[axis] = 20;
            race.env_max[axis] = 80;
            race.env_center[axis] = 50;
        }
    }
}

/// A habitability value as the game writes it: a gravity in g, a temperature in degrees, a
/// radiation in mR.
#[must_use]
pub fn shown(axis: usize, value: i8) -> String {
    let value = i32::from(value);
    match axis {
        0 => {
            let away = (value - 50).abs();
            let mut hundredths = if away <= 25 {
                away * 4 + 100
            } else {
                (away - 25) * 24 + 200
            };
            if value < 50 {
                hundredths = 10000 / hundredths;
            }
            format!("{}.{:02}g", hundredths / 100, hundredths % 100)
        }
        1 => format!("{}\u{b0}C", value * 4 - 200),
        _ => format!("{value}mR"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_are_written_as_the_game_writes_them() {
        assert_eq!(shown(0, 15), "0.22g");
        assert_eq!(shown(0, 50), "1.00g");
        assert_eq!(shown(0, 85), "4.40g");
        assert_eq!(shown(1, 15), "-140\u{b0}C");
        assert_eq!(shown(2, 85), "85mR");
    }
}
