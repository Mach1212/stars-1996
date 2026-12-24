//! Page 1: the names, the password, the predefined races, the leftover points and the emblem.

use stars_core::presets;
use stars_core::race::RaceStat;
use stars_formats::password::salt;
use stars_formats::resources::art::{emblem, EmblemSize, EMBLEMS};

use super::{RaceWizard, LINE, NEXT};
use crate::gfx::{Canvas, Font, Rect};
use crate::input::Input;
use crate::win::look::{arrow_btn, group_frame, Arrow, Repeat};
use crate::win::{Act, What};
use crate::world::World;

const NAME: u16 = 268;
const PLURAL: u16 = 2075;
const PASSWORD: u16 = 269;
const HUMANOID: u16 = 271;
const RANDOM: u16 = 277;
const CUSTOM: u16 = 278;
const LEFTOVER: u16 = 2074;
/// `Surface minerals`, the first of the five things leftover points can go to.
const SURFACE_MINERALS: u16 = 0x102;
const PREDEFINED_RACES: &str = "Predefined Races";
const NAME_LIMIT: usize = 15;
const PASSWORD_LIMIT: usize = 16;

impl RaceWizard {
    pub(super) fn fill_names(&mut self, world: &World) {
        let subject = &self.subject;
        self.form.set_text(NAME, &subject.name);
        self.form.set_text(PLURAL, &subject.plural);
        self.form.limit(NAME, NAME_LIMIT);
        self.form.limit(PLURAL, NAME_LIMIT);
        self.form.limit(PASSWORD, PASSWORD_LIMIT);
        self.form.set_text(PASSWORD, &self.password);
        let preset = u16::try_from(subject.preset_index()).unwrap_or(7);
        self.form.check(HUMANOID + preset, true);
        let choices = (0..5).map(|i| world.text(SURFACE_MINERALS + i).to_string());
        let leftover = usize::try_from(subject.stat(RaceStat::UseLeftover as usize)).unwrap_or(0);
        self.form.fill(LEFTOVER, choices.collect(), Some(leftover));
        self.form.enable(NEXT, HUMANOID + preset != RANDOM);
        self.form.focus(NAME);
    }

    /// The predefined race whose button is on, if it is not Custom.
    pub(super) fn chosen_preset(&self) -> Option<usize> {
        (HUMANOID..CUSTOM)
            .position(|id| self.form.is_checked(id))
            .filter(|i| *i < presets::ALL.len())
    }

    /// Where the emblem is: beside the leftover list, its lower edge on the list's.
    fn emblem_place(&self) -> Rect {
        let list = self.form.get(LEFTOVER).area;
        Rect::at(list.right + 32, list.bottom - 32, 32, 32)
    }

    /// The two buttons below the emblem that turn it.
    fn emblem_buttons(&self) -> [Rect; 2] {
        let place = self.emblem_place();
        let back = Rect::at(place.left + 2, place.top + 35, 14, 14);
        [back, back.shift(14, 0)]
    }

    pub(super) fn draw_names(&self, canvas: &mut Canvas, world: &World) {
        let first = self.form.get(HUMANOID).area;
        let last = self.form.get(CUSTOM).area;
        let frame = Rect::new(first.left, first.top, last.right, last.bottom).grow(LINE, LINE / 2);
        group_frame(canvas, frame, PREDEFINED_RACES, Font::Arial8Bold);
        let place = self.emblem_place();
        if let Some(cell) = emblem(self.subject.logo % EMBLEMS, EmblemSize::Large) {
            world.art.draw(canvas, cell, place);
        }
        if !self.read_only {
            let buttons = self.emblem_buttons();
            for (i, area) in buttons.into_iter().enumerate() {
                let down = self.held.is_some_and(|(at, r)| at == i && r.down);
                let arrow = if i == 0 { Arrow::Left } else { Arrow::Right };
                arrow_btn(canvas, area, arrow, true, down, false);
            }
        }
    }

    fn turn_emblem(&mut self, back: bool) {
        let step = if back { EMBLEMS - 1 } else { 1 };
        self.subject.logo = (self.subject.logo % EMBLEMS + step) % EMBLEMS;
    }

    /// The emblem's buttons, which keep turning it while held.
    pub(super) fn handle_logo(&mut self, input: &Input) -> bool {
        let buttons = self.emblem_buttons();
        if let Some((at, mut repeat)) = self.held {
            if repeat.follow(input, buttons[at].contains(input.at)) {
                self.turn_emblem(at == 0);
            }
            self.held = (!input.released()).then_some((at, repeat));
            return true;
        }
        if input.pressed() {
            if let Some(at) = buttons.iter().position(|b| b.contains(input.at)) {
                self.held = Some((at, Repeat::start(input.now)));
                self.turn_emblem(at == 0);
                return true;
            }
        }
        false
    }

    pub(super) fn changed_names(&mut self, act: Act) {
        if !(HUMANOID..=CUSTOM).contains(&act.id) || act.what != What::Clicked {
            return;
        }
        let index = usize::from(act.id - HUMANOID);
        let name = self.form.text(NAME);
        let named_after_preset = presets::ALL.iter().any(|p| p.name == name);
        if named_after_preset && index < presets::ALL.len() {
            let preset = &presets::ALL[index];
            self.form.set_text(NAME, preset.name);
            self.form.set_text(PLURAL, preset.plural);
        }
        let (leftover, logo) = match presets::ALL.get(index) {
            Some(preset) => (preset.race.stat(RaceStat::UseLeftover), preset.emblem),
            None => (
                self.subject.stat(RaceStat::UseLeftover as usize),
                self.subject.logo,
            ),
        };
        let leftover = usize::try_from(leftover).unwrap_or(0);
        let choices = self.form.list(LEFTOVER).items.clone();
        self.form.fill(LEFTOVER, choices, Some(leftover));
        self.form.enable(NEXT, act.id != RANDOM);
        self.subject.logo = logo;
    }

    /// Takes the page's choices into the race: a predefined race replaces it whole, and the names,
    /// the leftover choice and the password go with it either way.
    pub(super) fn take_names(&mut self) {
        let logo = self.subject.logo;
        if let Some(index) = self.chosen_preset() {
            self.subject.race = presets::ALL[index].race.clone();
        }
        self.subject.name = self.form.text(NAME);
        self.subject.plural = self.form.text(PLURAL);
        if let Some(choice) = self.form.selected(LEFTOVER) {
            let choice = i16::try_from(choice).unwrap_or(0);
            self.subject
                .set_stat(RaceStat::UseLeftover as usize, choice);
        }
        let typed = self.form.text(PASSWORD);
        if typed != self.password {
            self.subject.salt = salt(&typed);
            self.password = typed;
        }
        self.subject.logo = logo;
    }
}
