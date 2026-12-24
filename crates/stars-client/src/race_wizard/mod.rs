//! The Custom Race Wizard, six pages long, and the same pages for looking at a race.

mod economy;
mod habitability;
mod names;
mod research;
mod traits;

use stars_core::advantage::advantage_points;
use stars_core::presets;
use stars_core::race::{lrt, Prt, Race, RaceStat, STAT_MAX, STAT_MIN};
use stars_core::{load, save};
use stars_formats::{PlayerRecord, RaceRecord, StarsFile};

pub use self::habitability::shown as hab_value;
use crate::dialogs::file::{FileDialog, SAVE_RACE_FILTERS};
use crate::dialogs::password::{corner_below, PasswordDialog};
use crate::gfx::{Canvas, Color, Font, Point, Rect, Size};
use crate::guide;
use crate::input::Input;
use crate::win::form::{CANCEL, HELP};
use crate::win::look::{Repeat, FACE, TEXT};
use crate::win::message::MessageBox;
use crate::win::{Act, Answer, Form, Frame, Reply, Window};
use crate::world::World;

const TEMPLATES: [u16; 6] = [146, 149, 150, 147, 148, 151];
const TOPICS: [u32; 6] = [1023, 1032, 1041, 1053, 1056, 1057];
const BACK: u16 = 1070;
const NEXT: u16 = 1071;
const FINISH: u16 = 1072;
/// The id of a label, which nothing is asked of and nothing is done to.
const NOBODY: u16 = 0xffff;
const TITLE: u16 = 0x10a;
const READ_ONLY_TITLE: u16 = 0x10b;
/// `Your advantage points are currently in the hole by %d points...`
const IN_THE_HOLE: u16 = 0x506;
const COULD_NOT_SAVE: u16 = 0x107;
/// Where the wizard was left, as `StickyDlgPos` keeps it for all its pages.
pub const PLACE: &str = "RaceDlg";
pub const DEFAULT_FILE: &str = "stars.r1";
/// A line of Arial 8 (`dyArial8`).
const LINE: i32 = 14;
/// The points are written in Arial Bold 24 pixels high: this much larger than Arial 10, and this
/// high a line, as measured on the original.
const POINTS_SCALE: f32 = 1.9;
const POINTS_LINE: i32 = 30;

/// A race as the wizard has it in hand: what a race file holds, and which file it was.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subject {
    pub race: Race,
    pub name: String,
    pub plural: String,
    pub logo: u8,
    /// What the password folds to, 0 for none.
    pub salt: u32,
    pub file: Option<String>,
}

impl Subject {
    /// One of the seven predefined races.
    #[must_use]
    pub fn preset(index: usize) -> Self {
        let preset = &presets::ALL[index.min(presets::ALL.len() - 1)];
        Self {
            race: preset.race.clone(),
            name: preset.name.to_string(),
            plural: preset.plural.to_string(),
            logo: preset.emblem,
            salt: 0,
            file: None,
        }
    }

    /// The race a file holds.
    ///
    /// # Errors
    /// With the reason when the file is not a race file.
    pub fn from_file(file: &str, bytes: &[u8]) -> Result<Self, String> {
        let decoded = StarsFile::decode(bytes).map_err(|e| e.to_string())?;
        let block = decoded
            .blocks
            .iter()
            .find(|b| b.type_id == 6)
            .ok_or_else(|| format!("{file} holds no race"))?;
        let player = PlayerRecord::from_payload(&block.data).map_err(|e| e.to_string())?;
        let record = RaceRecord::from_payload(&block.data).map_err(|e| e.to_string())?;
        Ok(Self {
            race: load::race_from_record(&record),
            name: record.singular_name,
            plural: record.plural_name,
            logo: player.logo,
            salt: player.password.unwrap_or(0),
            file: Some(file.to_string()),
        })
    }

    /// The race file, as the original writes one.
    ///
    /// # Errors
    /// When the names do not fit a file.
    pub fn file_bytes(&self) -> Result<Vec<u8>, String> {
        save::race_file_with_password(&self.race, &self.name, &self.plural, self.logo, self.salt)
            .map_err(|e| e.to_string())
    }

    #[must_use]
    pub fn points(&self) -> i16 {
        advantage_points(&self.race)
    }

    /// Which predefined race this is, if any; 7 means a custom one. A password alone makes it one.
    #[must_use]
    pub fn preset_index(&self) -> usize {
        let same = |p: &presets::Preset| p.race == self.race && self.salt == 0;
        presets::ALL.iter().position(same).unwrap_or(7)
    }

    fn stat(&self, stat: usize) -> i16 {
        self.race.attrs[stat]
    }

    /// Sets a statistic within the wizard's bounds, and says whether it changed.
    fn set_stat(&mut self, stat: usize, value: i16) -> bool {
        let value = value.clamp(STAT_MIN[stat], STAT_MAX[stat]);
        let changed = self.race.attrs[stat] != value;
        self.race.attrs[stat] = value;
        changed
    }

    fn set_trait(&mut self, bit: u32, on: bool) {
        if on {
            self.race.lrt_bits |= 1 << bit;
        } else {
            self.race.lrt_bits &= !(1 << bit);
        }
    }

    fn is_alternate_reality(&self) -> bool {
        self.race.prt() == Some(Prt::Ar)
    }
}

/// What the wizard is waiting for. Its page is gone meanwhile, as the original's is: Finish ends
/// the page's dialog before the points are judged, the password asked and the file named.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Asked {
    /// The word that the points are in the hole.
    Points,
    Password,
    File,
}

pub struct RaceWizard {
    subject: Subject,
    /// What is typed as the password, kept apart from the salt it folds to.
    password: String,
    page: usize,
    form: Form,
    read_only: bool,
    /// Where the window that opened the wizard sits, for the dialogs the wizard opens.
    owner: Point,
    asked: Option<Asked>,
    /// The small buttons of the page that is held down, and what repeats while it is.
    held: Option<(usize, Repeat)>,
    /// The bar of page 4 being dragged.
    dragging: Option<usize>,
    /// The lesser trait last touched, whose description page 3 shows.
    described: usize,
}

impl RaceWizard {
    #[must_use]
    pub fn new(world: &World, subject: Subject, read_only: bool, owner: Point) -> Self {
        // A race opened by its password shows it.
        let typed = subject.salt != 0 && !world.is_locked(subject.salt);
        let password = typed.then(|| world.password.clone());
        let mut wizard = Self {
            subject,
            password: password.unwrap_or_default(),
            page: 1,
            form: Form::new(&stars_formats::resources::window::Dialog::default()),
            read_only,
            owner,
            asked: None,
            held: None,
            dragging: None,
            described: 0,
        };
        wizard.turn_to(1, world);
        wizard
    }

    /// The pages for looking at the player's own race, which change nothing.
    #[must_use]
    pub fn view(world: &World) -> Option<Self> {
        let game = &world.session.as_ref()?.game;
        let player = game.player();
        let subject = Subject {
            race: player.race.clone(),
            name: player.name.clone(),
            plural: player.plural_name.clone(),
            logo: player.logo,
            salt: 0,
            file: None,
        };
        Some(Self::new(world, subject, true, Point::default()))
    }

    fn turn_to(&mut self, page: usize, world: &World) {
        self.page = page;
        self.held = None;
        self.dragging = None;
        let dialog = world
            .art
            .pack()
            .dialog(TEMPLATES[page - 1])
            .unwrap_or_default();
        self.form = Form::new(&dialog);
        match page {
            1 => self.fill_names(world),
            2 => self.fill_primary(),
            3 => self.fill_lesser(world),
            4 => self.fill_habitability(),
            5 => self.fill_economy(),
            _ => self.fill_research(world),
        }
        if self.read_only {
            let ids: Vec<u16> = self.form.controls.iter().map(|c| c.id).collect();
            for id in ids {
                if ![CANCEL, HELP, BACK, NEXT, FINISH, NOBODY].contains(&id) {
                    self.form.enable(id, false);
                }
            }
        }
        self.form.focus_first();
    }

    /// The race whose points the page shows: on page 1 the predefined race chosen, else this one.
    fn points_of(&self) -> i16 {
        if self.page == 1 {
            if let Some(index) = self.chosen_preset() {
                return advantage_points(&presets::ALL[index].race);
            }
        }
        self.subject.points()
    }

    /// The box in the upper right corner with the advantage points left.
    fn draw_points(&self, canvas: &mut Canvas) {
        let font = Font::Arial10Bold;
        let scale = POINTS_SCALE;
        let right = self.form.size.width;
        let width = canvas.scaled_width("-99999", font, scale) + 8;
        let numbers = Rect::new(right - width, 0, right, POINTS_LINE + 4);
        let points = self.points_of();
        let color = if points < 0 { Color::DARK_RED } else { TEXT };
        canvas.fill(numbers, FACE);
        let text = points.to_string();
        let x = numbers.left + (numbers.width() - canvas.scaled_width(&text, font, scale)) / 2;
        let y = numbers.top + (numbers.height() - POINTS_LINE) / 2;
        // The original's larger letters stand a pixel off from where these would.
        canvas.text_scaled(Point::new(x + 1, y - 1), &text, font, scale, color);
        let small = Font::Arial8Bold;
        canvas.text_right(numbers.left, 3, "Advantage", small, TEXT);
        canvas.text_right(numbers.left, LINE + 3, "Points Left", small, TEXT);
        let left = numbers.left - small.width("Points Left") - 4;
        let bottom = numbers.bottom;
        canvas.fill(Rect::at(left - 1, 0, 1, bottom + 1), TEXT);
        canvas.fill(Rect::at(left - 4, 0, 2, bottom + 4), TEXT);
        canvas.fill(Rect::at(left, bottom, right - left, 1), TEXT);
        canvas.fill(Rect::at(left - 2, bottom + 2, right - left + 2, 2), TEXT);
    }

    fn page_number(&self) -> usize {
        self.page
    }

    fn leave(&mut self, to: usize, world: &mut World) -> Answer {
        if self.page == 1 && !self.read_only {
            self.take_names();
        }
        match to {
            0 => self.finish(world),
            page => {
                self.turn_to(page, world);
                Answer::Nothing
            }
        }
    }

    fn finish(&mut self, world: &World) -> Answer {
        if self.read_only {
            return Answer::Close(Reply::Cancel);
        }
        let points = self.subject.points();
        if points < 0 {
            let text = world
                .text(IN_THE_HOLE)
                .replacen("%d", &(-points).to_string(), 1);
            self.asked = Some(Asked::Points);
            return MessageBox::stop(text);
        }
        if self.subject.salt != 0 {
            self.asked = Some(Asked::Password);
            let dialog = PasswordDialog::new(world, self.subject.salt, corner_below(world));
            return Answer::Open(Box::new(dialog));
        }
        self.ask_file(world)
    }

    fn ask_file(&mut self, world: &World) -> Answer {
        self.asked = Some(Asked::File);
        let suggestion = self
            .subject
            .file
            .clone()
            .unwrap_or_else(|| DEFAULT_FILE.to_string());
        FileDialog::save(
            world,
            "Save As",
            SAVE_RACE_FILTERS,
            &suggestion,
            "r1",
            self.owner,
        )
    }

    fn save(&mut self, file: &str, world: &mut World) -> Answer {
        match self.subject.file_bytes() {
            Ok(bytes) => {
                world.files.write(file, bytes);
                self.subject.file = Some(file.to_string());
                Answer::Close(Reply::Text(file.to_string()))
            }
            Err(_) => {
                self.turn_to(1, world);
                MessageBox::stop(world.text(COULD_NOT_SAVE))
            }
        }
    }
}

impl Window for RaceWizard {
    fn frame(&self) -> Frame {
        if self.asked.is_some() {
            Frame::Bare
        } else {
            Frame::Dialog
        }
    }

    fn title(&self, world: &World) -> String {
        let format = world.text(if self.read_only {
            READ_ONLY_TITLE
        } else {
            TITLE
        });
        format.replacen("%d", &self.page_number().to_string(), 1)
    }

    fn size(&self) -> Size {
        if self.asked.is_some() {
            Size::default()
        } else {
            self.form.size
        }
    }

    fn place(&self, world: &World) -> Option<Point> {
        world.settings.place(PLACE)
    }

    fn moved(&mut self, corner: Point, world: &mut World) {
        world.settings.set_place(PLACE, corner);
    }

    fn draw(&mut self, canvas: &mut Canvas, world: &World) {
        if self.asked.is_some() {
            return;
        }
        self.draw_points(canvas);
        match self.page {
            1 => self.draw_names(canvas, world),
            2 => self.draw_primary(canvas, world),
            3 => self.draw_lesser(canvas, world),
            4 => self.draw_habitability(canvas, world),
            5 => self.draw_economy(canvas, world),
            _ => self.draw_research(canvas, world),
        }
        self.form.draw(canvas);
    }

    fn handle(&mut self, input: &Input, world: &mut World) -> Answer {
        if !self.read_only {
            let taken = match self.page {
                1 => self.handle_logo(input),
                4 => self.handle_habitability(input),
                5 => self.handle_economy(input, world),
                _ => false,
            };
            if taken {
                return Answer::Nothing;
            }
        }
        let Some(act) = self.form.handle(input) else {
            return Answer::Nothing;
        };
        crate::new_game::remember(world, PLACE, input);
        let Act { id, .. } = act;
        match id {
            CANCEL => Answer::Close(Reply::Cancel),
            HELP => guide::open(world, Some(TOPICS[self.page - 1])),
            BACK => self.leave(self.page - 1, world),
            NEXT => self.leave(self.page + 1, world),
            FINISH => self.leave(0, world),
            _ => {
                match self.page {
                    1 => self.changed_names(act),
                    2 => self.changed_primary(act),
                    3 => self.changed_lesser(act),
                    4 => self.changed_habitability(act),
                    5 => self.changed_economy(act),
                    _ => self.changed_research(act),
                }
                Answer::Nothing
            }
        }
    }

    fn reply(&mut self, reply: Reply, world: &mut World) -> Answer {
        match (self.asked.take(), reply) {
            (Some(Asked::Points), _) => Answer::Nothing,
            (Some(Asked::Password), Reply::Ok) => self.ask_file(world),
            (Some(Asked::Password), _) => {
                self.turn_to(1, world);
                Answer::Nothing
            }
            (Some(Asked::File), Reply::Text(file)) => self.save(&file, world),
            (Some(Asked::File), _) => {
                self.turn_to(1, world);
                Answer::Nothing
            }
            _ => Answer::Nothing,
        }
    }
}

/// What a lesser racial trait bit means to the wizard's third page: its place among the fourteen.
#[must_use]
pub fn lesser_trait(index: usize) -> u32 {
    lrt::ALL[index.min(lrt::ALL.len() - 1)]
}

/// The statistics of the fifth page, in the order shown.
pub const ECONOMY: [RaceStat; 7] = [
    RaceStat::ResGen,
    RaceStat::FactProd,
    RaceStat::FactBuild,
    RaceStat::FactOperate,
    RaceStat::MineProd,
    RaceStat::MineBuild,
    RaceStat::MineOperate,
];
