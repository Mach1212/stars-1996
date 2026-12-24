//! What the player's scientists work on, and how much of what the planets make they get.

use stars_core::parts::Builder;
use stars_core::production::{projected_research_spending, starbase_hull};
use stars_core::race::lrt;
use stars_core::research::{
    expected_benefits, remaining_cost, years_to_next, Benefit, NextField, MAX_TECH_LEVEL,
    TECH_FIELDS,
};
use stars_core::resources::resources_at_planet_with_starbase;
use stars_formats::{LogRecord, ResearchOrder};

use crate::art::pointer;
use crate::game::Game;
use crate::gfx::{Canvas, Color, Font, Point, Rect, Size};
use crate::guide;
use crate::input::Input;
use crate::main_window::open_part_note;
use crate::tutorial::{self, Dialog};
use crate::win::form::{CANCEL, HELP};
use crate::win::look::{arrow_btn, group_frame, Arrow, Repeat, HILITE, TEXT};
use crate::win::popup::Popup;
use crate::win::text::fill;
use crate::win::{Answer, Form, Reply, Window};
use crate::world::World;

const TEMPLATE: u16 = 127;
const TOPIC: u32 = 1070;
/// The six choices of a field, in the order of the fields.
const FIRST_FIELD: u16 = 1073;
const LAST_FIELD: u16 = 1078;
const NEXT: u16 = 1083;

/// Texts of the original.
const TECHNOLOGY_STATUS: u16 = 0x44;
const EXPECTED_BENEFITS: u16 = 0x45;
const CURRENTLY_RESEARCHING: u16 = 0x46;
const RESOURCE_ALLOCATION: u16 = 0x47;
/// Six labels that end where their numbers begin, from what a level still costs to next year's
/// budget.
const NEEDED: u16 = 0x4c;
const TIME: u16 = 0x4d;
const ANNUAL: u16 = 0x4e;
const LAST_YEAR: u16 = 0x4f;
const BUDGETED: u16 = 0x50;
const PROJECTED: u16 = 0x51;
const NEXT_FIELD: u16 = 0x52;
/// The eight lines of the list of what comes next: the same field, the six fields, the lowest.
const NEXT_CHOICES: u16 = 0x53;
const FIELD_NAMES: u16 = 0x54;
const CURRENT: u16 = 0x1b8;
const FIELD_OF_STUDY: u16 = 0x1b9;
const MAXED_OUT: u16 = 0x339;
const NEVER: u16 = 0x33a;
const YEARS: u16 = 0x33b;
const WIDEST_NUMBER: u16 = 0x37e;
const RACE_HAS: u16 = 0x4fb;
const GENERALIZED: u16 = 0x132;
const BLEEDING_EDGE: u16 = 0x13a;
const ABOUT_GENERALIZED: u16 = 0x140;
const ABOUT_BLEEDING_EDGE: u16 = 0x148;

const FONT: Font = Font::Arial8Bold;
/// How high a line of Arial 8 is, and a button or a choice.
const LINE: i32 = 14;
const HIGH: i32 = 3 * LINE / 2;
/// How many benefits a press can show more of.
const NOTED: usize = 8;
const PLACE: &str = "ResDlg";

const DARK_GREEN: Color = Color::DARK_GREEN;
const DARK_BLUE: Color = Color::DARK_BLUE;

/// One of the two arrows beside the percentage, held down.
struct Held {
    up: bool,
    step: i32,
    repeat: Repeat,
}

pub struct ResearchDialog {
    form: Form,
    field: usize,
    percent: i32,
    /// What all planets make in a year, and what research gets of it next year.
    total: i32,
    budget: i32,
    /// How wide the left half is, the right half, and the widest label there.
    left: i32,
    right: i32,
    label: i32,
    benefits: Vec<Benefit>,
    held: Option<Held>,
}

impl ResearchDialog {
    #[must_use]
    pub fn new(world: &World) -> Option<Self> {
        let game = &world.session.as_ref()?.game;
        let player = game.player();
        let mut form = Form::new(&world.art.pack().dialog(TEMPLATE).ok()?);
        form.paper = HILITE;
        let width = |id: u16| FONT.width(world.text(id));
        let fields = (FIELD_NAMES..).take(TECH_FIELDS);
        let radio = fields.clone().map(width).max().unwrap_or(0) + 64;
        let left = radio + width(CURRENT) + 40;
        let label = (NEEDED..=PROJECTED).map(width).max().unwrap_or(0);
        let right = label + width(WIDEST_NUMBER) + 48;
        let mut y = 4 * LINE - LINE / 2 + 1;
        for (id, name) in (FIRST_FIELD..=LAST_FIELD).zip(fields) {
            let choice = form.get_mut(id);
            choice.area = Rect::at(16, y, radio, HIGH);
            choice.text = world.text(name).to_string();
            choice.font = FONT;
            y += HIGH;
        }
        y += 10 * LINE;
        form.size = Size::new(left + right, y);
        let foot = y - HIGH - 8;
        form.get_mut(CANCEL).area = Rect::at(left + right - 152, foot, 70, HIGH);
        form.get_mut(HELP).area = Rect::at(left + right - 76, foot, 70, HIGH);
        let labels = left + 16 + label;
        let list = Rect::at(labels - 60, 6 * LINE + 2, right - 24 - label + 50, 9 * LINE);
        form.place_combo(NEXT, list);
        let choices = (NEXT_CHOICES..).take(TECH_FIELDS + 2);
        let choices = choices.map(|id| world.text(id).to_string()).collect();
        let next = match player.research.next_field.raw() {
            6 => 0,
            field @ 0..=5 => usize::from(field) + 1,
            other => usize::from(other),
        };
        form.fill(NEXT, choices, Some(next));
        let field = player.research.current_field.min(TECH_FIELDS - 1);
        form.check(FIRST_FIELD + u16::try_from(field).unwrap_or(0), true);
        form.focus_first();
        let mut dialog = Self {
            form,
            field,
            percent: i32::from(player.research_pct),
            total: total(game),
            budget: 0,
            left,
            right,
            label,
            benefits: Vec::new(),
            held: None,
        };
        dialog.budget = dialog.projected(game);
        dialog.benefits = dialog.coming(game);
        Some(dialog)
    }

    fn projected(&self, game: &Game) -> i32 {
        let who = Builder::player(game.player()).in_tutorial(game.state.tutorial);
        let percent = u8::try_from(self.percent).unwrap_or(0);
        let (planets, designs) = (&game.state.planets, game.designs());
        projected_research_spending(planets, game.owner(), &who, percent, designs)
    }

    /// What the chosen field brings, the nearest first.
    fn coming(&self, game: &Game) -> Vec<Benefit> {
        let who = Builder {
            researching: self.field,
            ..Builder::player(game.player())
        };
        let mut benefits = expected_benefits(&who);
        benefits.sort_by_key(|b| (b.levels_away, b.category, b.item));
        benefits
    }

    /// Where the labels of the right half end and their numbers begin, and where those end.
    fn columns(&self) -> (i32, i32) {
        let labels = self.left + 16 + self.label;
        (labels, labels + FONT.width("999999"))
    }

    /// The two arrows that make the percentage more and less.
    fn arrows(&self) -> [Rect; 2] {
        let (_, numbers) = self.columns();
        let y = 8 * LINE + HIGH + LINE + 2 * HIGH;
        let left = numbers + FONT.width("%") + 4;
        let up = Rect::new(left, y - 4, left + 15, y + LINE / 2 + 1);
        [up, up.shift(0, up.height() - 1)]
    }

    /// The frame of the list of what the field brings, and how many lines of it there is room for.
    fn benefit_frame(&self) -> (Rect, usize) {
        let frame = Rect::new(
            8,
            13 * LINE + HIGH,
            self.left - 8,
            self.form.size.height - 8,
        );
        let lines = (frame.height() - LINE) / LINE;
        (frame, usize::try_from(lines).unwrap_or(0))
    }

    /// The part of a line of that list, as [`stars_core::parts`] names it.
    fn benefit_at(&self, at: Point) -> Option<(u16, usize)> {
        let (frame, lines) = self.benefit_frame();
        let shown = self.benefits.len().min(lines).min(NOTED);
        let line = usize::try_from((at.y - frame.top - LINE).div_euclid(LINE)).ok()?;
        let within = at.x > 12 && at.x < self.left - 12 && at.y >= frame.top + LINE;
        let benefit = self.benefits.get(line).filter(|_| within && line < shown)?;
        Some((benefit.category, benefit.item))
    }

    /// Where it says which traits change how the race does research, if it has one of them.
    fn notes_top(&self, game: &Game) -> Option<i32> {
        let race = &game.player().race;
        let any = race.has_lrt(lrt::GENERALIZED_RESEARCH) || race.has_lrt(lrt::BLEEDING_EDGE_TECH);
        any.then_some(18 * LINE)
    }

    /// The text that a press on the notes below the right half shows.
    fn note_at(&self, at: Point, game: &Game) -> Option<u16> {
        let top = self.notes_top(game)?;
        let race = &game.player().race;
        let (general, edge) = (
            race.has_lrt(lrt::GENERALIZED_RESEARCH),
            race.has_lrt(lrt::BLEEDING_EDGE_TECH),
        );
        let within = at.y >= top && at.y < top + 3 * LINE && at.x > self.left;
        within.then(|| {
            if general && (at.y < top + HIGH || !edge) {
                ABOUT_GENERALIZED
            } else {
                ABOUT_BLEEDING_EDGE
            }
        })
    }

    fn step(&mut self, world: &World) {
        let Some(held) = &self.held else {
            return;
        };
        let change = if held.up { held.step } else { -held.step };
        let percent = (self.percent + change).clamp(0, 100);
        if percent != self.percent {
            self.percent = percent;
            if let Some(session) = &world.session {
                self.budget = self.projected(&session.game);
            }
        }
    }

    /// Follows the mouse while an arrow is held. Says whether it took what happened.
    fn track(&mut self, input: &Input, world: &World) -> bool {
        let arrows = self.arrows();
        if input.pressed() {
            let Some(up) = arrows.iter().position(|a| a.contains(input.at)) else {
                return false;
            };
            self.held = Some(Held {
                up: up == 0,
                step: if input.mods.shift { 10 } else { 1 },
                repeat: Repeat::start(input.now),
            });
            self.step(world);
            return true;
        }
        let Some(held) = &mut self.held else {
            return false;
        };
        let on = arrows[usize::from(!held.up)].contains(input.at);
        if input.released() {
            self.held = None;
        } else if held.repeat.follow(input, on) {
            self.step(world);
        }
        true
    }

    /// Tells the host what the player chose, if anything is other than it was.
    fn write(&self, world: &mut World) {
        let Some(session) = &mut world.session else {
            return;
        };
        let game = &mut session.game;
        let next = match self.form.selected(NEXT).unwrap_or(0) {
            0 => 6,
            choice @ 1..=6 => choice - 1,
            other => other,
        };
        let next = u8::try_from(next).unwrap_or(6);
        let percent = u8::try_from(self.percent).unwrap_or(0);
        let now = &game.player().research;
        let same = now.current_field == self.field
            && now.next_field == NextField::from_raw(next)
            && game.player().research_pct == percent;
        if !same {
            game.give(LogRecord::research_settings(ResearchOrder {
                pct_resources: percent,
                current_field: u8::try_from(self.field).unwrap_or(0),
                next_field: next,
            }));
        }
    }

    fn draw_status(&self, canvas: &mut Canvas, world: &World, game: &Game) {
        let frame = Rect::new(8, LINE, self.left - 8, 13 * LINE);
        group_frame(canvas, frame, world.text(TECHNOLOGY_STATUS), FONT);
        let current = FONT.width(world.text(CURRENT));
        let right = frame.right - 8;
        let mut y = frame.top + LINE / 2;
        canvas.text(right - current, y, world.text(CURRENT), FONT, TEXT);
        y += LINE;
        canvas.text(frame.left + 26, y, world.text(FIELD_OF_STUDY), FONT, TEXT);
        let center = right - current / 2;
        canvas.text(center - FONT.width("Level") / 2, y, "Level", FONT, TEXT);
        canvas.fill(
            Rect::at(frame.left + 8, y + LINE, frame.width() - 16, 1),
            TEXT,
        );
        y += LINE / 4 + LINE + 2;
        for level in game.player().research.levels {
            let level = level.to_string();
            canvas.text(center - FONT.width(&level) / 2, y, &level, FONT, TEXT);
            y += HIGH;
        }
    }

    fn draw_benefits(&self, canvas: &mut Canvas, world: &World) {
        let (frame, lines) = self.benefit_frame();
        group_frame(canvas, frame, world.text(EXPECTED_BENEFITS), FONT);
        for (line, benefit) in (1..).zip(self.benefits.iter().take(lines)) {
            let color = match benefit.levels_away {
                1 => DARK_GREEN,
                2..=4 => DARK_BLUE,
                _ => TEXT,
            };
            let y = frame.top + line * LINE;
            canvas.text(frame.left + 8, y, benefit.name, FONT, color);
        }
    }

    fn draw_researching(&self, canvas: &mut Canvas, world: &World, game: &Game) {
        let player = game.player();
        let frame = Rect::new(self.left + 8, LINE, self.left + self.right - 8, 8 * LINE);
        group_frame(canvas, frame, world.text(CURRENTLY_RESEARCHING), FONT);
        let (labels, _) = self.columns();
        let level = player.research.levels[self.field];
        let name = world.text(FIELD_NAMES + u16::try_from(self.field).unwrap_or(0));
        let mut y = frame.top + LINE;
        let heading = format!("{name}, Tech Level {}", u16::from(level) + 1);
        canvas.text_right(labels, y, &heading, FONT, TEXT);
        y += HIGH;
        let slow = game.state.slow_tech;
        let left = remaining_cost(self.field, &player.research, &player.race, slow);
        let left = left.filter(|_| level < MAX_TECH_LEVEL);
        canvas.text_right(labels, y, world.text(NEEDED), FONT, TEXT);
        let needed = left.map_or_else(|| world.text(MAXED_OUT).to_string(), |l| l.to_string());
        canvas.text(labels, y, &needed, FONT, TEXT);
        y += HIGH;
        canvas.text_right(labels, y, world.text(TIME), FONT, TEXT);
        let general = player.race.has_lrt(lrt::GENERALIZED_RESEARCH);
        let time = match left {
            None => world.text(MAXED_OUT).to_string(),
            Some(left) => match years_to_next(left, self.budget, general) {
                None => world.text(NEVER).to_string(),
                Some(years) => {
                    let more = if years == 1 { ' ' } else { 's' };
                    fill(world.text(YEARS), &[&years, &more])
                }
            },
        };
        canvas.text(labels, y, &time, FONT, TEXT);
        canvas.text_right(
            labels - 60,
            y + LINE + 5,
            world.text(NEXT_FIELD),
            FONT,
            TEXT,
        );
    }

    fn draw_allocation(&self, canvas: &mut Canvas, world: &World, game: &Game) {
        let top = 8 * LINE + HIGH;
        let frame = Rect::new(
            self.left + 8,
            top,
            self.left + self.right - 8,
            top + 8 * LINE,
        );
        group_frame(canvas, frame, world.text(RESOURCE_ALLOCATION), FONT);
        let (labels, numbers) = self.columns();
        let last_year = game.player().research_last_year;
        let rows = [
            (ANNUAL, self.total),
            (LAST_YEAR, last_year),
            (BUDGETED, self.percent),
            (PROJECTED, self.budget),
        ];
        let mut y = frame.top + LINE;
        for (label, number) in rows {
            canvas.text_right(labels, y, world.text(label), FONT, TEXT);
            canvas.text_right(numbers, y, &number.to_string(), FONT, TEXT);
            if label == BUDGETED {
                canvas.text(numbers, y, "%", FONT, TEXT);
            }
            y += HIGH;
        }
        let [up, down] = self.arrows();
        let pressed = |is_up: bool| {
            let held = self.held.as_ref();
            held.is_some_and(|held| held.repeat.down && held.up == is_up)
        };
        arrow_btn(canvas, up, Arrow::Up, true, pressed(true), false);
        arrow_btn(canvas, down, Arrow::Down, true, pressed(false), false);
    }

    fn draw_notes(&self, canvas: &mut Canvas, world: &World, game: &Game) {
        let Some(mut y) = self.notes_top(game) else {
            return;
        };
        let race = &game.player().race;
        let has = world.text(RACE_HAS);
        let x = self.left + 8;
        let traits = [
            (lrt::GENERALIZED_RESEARCH, GENERALIZED),
            (lrt::BLEEDING_EDGE_TECH, BLEEDING_EDGE),
        ];
        for (_, name) in traits.into_iter().filter(|(bit, _)| race.has_lrt(*bit)) {
            let after = canvas.text(x, y, has, FONT, TEXT);
            canvas.text(x + after, y, world.text(name), FONT, TEXT);
            y += LINE + 2;
        }
    }
}

fn total(game: &Game) -> i32 {
    let player = game.player();
    let energy = i16::from(player.research.levels[0]);
    let made = game.own_planets().filter_map(|planet| {
        let hull = starbase_hull(planet, game.designs());
        resources_at_planet_with_starbase(planet, &player.race, energy, hull)
    });
    made.map(i32::from).sum()
}

impl Window for ResearchDialog {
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

    fn draw(&mut self, canvas: &mut Canvas, world: &World) {
        let Some(session) = &world.session else {
            return;
        };
        let game = &session.game;
        self.draw_status(canvas, world, game);
        self.draw_benefits(canvas, world);
        self.draw_researching(canvas, world, game);
        self.draw_allocation(canvas, world, game);
        self.draw_notes(canvas, world, game);
        self.form.draw(canvas);
    }

    fn handle(&mut self, input: &Input, world: &mut World) -> Answer {
        let answer = self.answer(input, world);
        tutorial::watch(world, Dialog::Research, &answer);
        answer
    }

    fn pointer(&self, at: Point, world: &World) -> Option<&'static str> {
        let game = &world.session.as_ref()?.game;
        let on_note = self
            .notes_top(game)
            .is_some_and(|top| at.y >= top && at.y < top + 2 * LINE && at.x > self.left);
        (on_note || self.benefit_at(at).is_some()).then_some(pointer::HELP)
    }
}

impl ResearchDialog {
    fn answer(&mut self, input: &Input, world: &mut World) -> Answer {
        if self.track(input, world) {
            return Answer::Nothing;
        }
        if let (true, Some(session)) = (input.pressed(), &world.session) {
            if let Some((category, item)) = self.benefit_at(input.at) {
                return open_part_note(world, category, item, input.screen);
            }
            if let Some(note) = self.note_at(input.at, &session.game) {
                return Popup::text(input.screen, world.text(note), self.right);
            }
        }
        let Some(act) = self.form.handle(input) else {
            return Answer::Nothing;
        };
        match act.id {
            CANCEL => {
                self.write(world);
                return Answer::Close(Reply::Ok);
            }
            HELP => return guide::open(world, Some(TOPIC)),
            id @ FIRST_FIELD..=LAST_FIELD => {
                self.field = usize::from(id - FIRST_FIELD);
                if let Some(session) = &world.session {
                    self.benefits = self.coming(&session.game);
                }
            }
            _ => {}
        }
        Answer::Nothing
    }
}
