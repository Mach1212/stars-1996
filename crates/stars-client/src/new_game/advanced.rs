//! The Advanced New Game Wizard: the universe, the players, the victory conditions.

use stars_core::newgame::{Density, Size};
use stars_core::presets;
use stars_formats::{game_flag, victory};

use super::{
    around, ask_name, ask_saving, begin, saved_as_answered, CustomRace, Setup, Slot,
    EXPANSION_PLAYER, NAME_LIMIT, PLACE, RANDOM_RACE,
};
use crate::dialogs::file::{FileDialog, RACE_FILTERS};
use crate::dialogs::password::{corner_below, PasswordDialog};
use crate::gfx::{Canvas, Color, Font, Point, Rect, Size as Pixels};
use crate::guide;
use crate::input::{Event, Input};
use crate::race_wizard::{RaceWizard, Subject};
use crate::win::form::{CANCEL, HELP};
use crate::win::look::{arrow_btn, diamond, group_frame, Arrow, Repeat, TEXT};
use crate::win::menu::{Item, Menu};
use crate::win::message::MessageBox;
use crate::win::popup::PopupMenu;
use crate::win::{Act, Answer, Form, Reply, Window};
use crate::world::World;

const TEMPLATES: [u16; 3] = [390, 391, 392];
const TOPICS: [u32; 3] = [1012, 1020, 1021];
const BACK: u16 = 1070;
const NEXT: u16 = 1071;
const FINISH: u16 = 1072;
const NAME: u16 = 1030;
const TINY: u16 = 1000;
const HUGE: u16 = 1004;
const SPARSE: u16 = 1005;
const PACKED: u16 = 1008;
const CLOSE: u16 = 1009;
const DISTANT: u16 = 1012;
const FLAGS: [u16; 7] = [1016, 1017, 1018, 1019, 1020, 1021, 1050];
const FIRST_CONDITION: u16 = 291;
const TITLE: u16 = 0x10c;
const READ_ONLY_TITLE: u16 = 0x10d;
const UNIVERSE_SIZE: u16 = 0x1c1;
const DENSITY: u16 = 0x1c3;
const PLAYER_POSITIONS: u16 = 0x1c4;
/// `Player #%d`, and `Player #16:`, the widest.
const PLAYER_NUMBER: u16 = 0x25c;
const WIDEST_PLAYER: u16 = 0x308;
const NO_PLAYER: u16 = 0x2fb;
const NO_PLAYER_MENU: u16 = 0x2fa;
const THE: u16 = 0x2ff;
const THE_FROM_FILE: u16 = 0x300;
const COMPUTER_PLAYER_OF: u16 = 0x301;
const COMPUTER_PLAYER: u16 = 0x2f9;
const RANDOM_MENU: u16 = 0x205;
const UNKNOWN_PLAYER: u16 = 0x206;
const EXPANSION_MENU: u16 = 0x207;
const PREDEFINED_RACE: u16 = 0x2f7;
const CUSTOM_RACE: u16 = 0x2f8;
const EDIT_RACE: u16 = 0x2fc;
const NEW_RACE: u16 = 0x2fd;
const OPEN_RACE: u16 = 0x2fe;
const DECEASED: u16 = 0x30f;
const NEED_A_PLAYER: u16 = 0x181;
/// The first of the texts of the victory conditions, `Owns `.
const OWNS: u16 = 0x399;
/// The menu's numbers for a seat: a predefined race, a custom one, a computer player's kind and
/// strength, and the four commands.
const PRESET_ITEM: u16 = 15016;
const CUSTOM_ITEM: u16 = 15032;
const COMPUTER_ITEM: u16 = 15048;
const NEW_ITEM: u16 = 0x3a98;
const OPEN_ITEM: u16 = 0x3a99;
const EDIT_ITEM: u16 = 0x3a9a;
const NOBODY_ITEM: u16 = 0x3a9b;
/// A line of Arial 8 (`dyArial8`).
const LINE: i32 = 14;
/// The most a condition's setting goes to.
const CONDITION_MOST: [i32; 10] = [16, 18, 4, 19, 28, 49, 29, 87, 7, 47];
/// How many digits each number of step 3 takes, a percentage marked negative, two numbers a line
/// at most.
const DIGITS: [[i32; 2]; 9] = [
    [-3, 0],
    [2, 1],
    [5, 0],
    [-3, 0],
    [3, 0],
    [3, 0],
    [3, 0],
    [1, 0],
    [3, 0],
];
pub const KINDS: [&str; 7] = [
    "Robotoids",
    "Turindrones",
    "Automitrons",
    "Rototills",
    "Cybertrons",
    "Macinti",
    "Random",
];
pub const STRENGTHS: [&str; 5] = ["Easy", "Standard", "Tough", "Expert", "Random"];

/// What the wizard is waiting for.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Asked {
    Menu(usize),
    NewRace(usize),
    OpenRace(usize),
    Password(usize),
    EditRace(usize),
    Name,
    /// Whether to save the open turn, before the game under this name is made.
    Saving(String),
}

/// One of the sixteen players of a game being looked at, for the read-only wizard.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Shown {
    name: String,
    dead: bool,
}

pub struct AdvancedWizard {
    setup: Setup,
    step: usize,
    /// The furthest step reached, which decides what is still rolled afresh.
    visited: usize,
    difficulty: usize,
    form: Form,
    read_only: bool,
    /// Only the victory conditions are asked, for a game made elsewhere: Finish answers with them.
    victory_only: bool,
    /// The players of the game being looked at, in place of the setup's seats.
    shown: Vec<Shown>,
    /// The spin buttons of step 3, up and down for each number.
    spins: Vec<Rect>,
    held: Option<(usize, Repeat)>,
    asked: Option<Asked>,
    /// The last place a seat's menu was opened from.
    corner: Point,
}

impl AdvancedWizard {
    /// The wizard for a setup the basic dialog made at a difficulty, whose computer players are
    /// dealt afresh for the size chosen in the first step.
    #[must_use]
    pub fn new(world: &World, setup: Setup, difficulty: usize) -> Self {
        let mut wizard = Self {
            setup,
            step: 1,
            visited: 0,
            difficulty,
            form: Form::new(&stars_formats::resources::window::Dialog::default()),
            read_only: false,
            victory_only: false,
            shown: Vec::new(),
            spins: Vec::new(),
            held: None,
            asked: None,
            corner: Point::default(),
        };
        wizard.turn_to(1, world);
        wizard
    }

    /// The third step alone, for the victory conditions of a game set up elsewhere, starting from
    /// these bytes or the wizard's own for a universe of this size. It replies with the bytes as
    /// [`Reply::File`].
    #[must_use]
    pub fn victory_only(world: &World, size: Size, victory: Option<&[u8]>) -> Self {
        let mut bytes = stars_core::newgame::default_victory(size);
        if let Some(given) = victory.filter(|v| v.len() == bytes.len()) {
            bytes.copy_from_slice(given);
        }
        let setup = Setup {
            victory: bytes,
            ..Setup::simple(world, 1, size, Slot::Preset(0), Vec::new())
        };
        let mut wizard = Self::new(world, setup, 1);
        wizard.victory_only = true;
        wizard.visited = 2;
        wizard.turn_to(3, world);
        wizard
    }

    /// The wizard that shows the game's settings and may change nothing.
    #[must_use]
    pub fn view(world: &World) -> Option<Self> {
        let session = world.session.as_ref()?;
        let game = &session.game;
        let info = &game.info;
        let flags = info.flags;
        let flag = |bit: u16| flags & bit != 0;
        let setup = Setup {
            name: info.name.clone(),
            size: Size::ALL[usize::try_from(info.size).ok()?.min(4)],
            density: Density::ALL[usize::try_from(info.density).ok()?.min(3)],
            positions: usize::try_from(info.start_distance).ok()?.min(3),
            flags: super::Flags {
                max_minerals: flag(game_flag::EXTRA_FUEL),
                slow_tech: flag(game_flag::SLOW_TECH),
                accelerated_bbs: flag(game_flag::BBS_PLAY),
                no_random_events: flag(game_flag::NO_RANDOM),
                computer_alliances: flag(game_flag::AIS_BAND),
                public_scores: flag(game_flag::VIS_SCORES),
                clumping: flag(game_flag::CLUMPING),
            },
            victory: info.victory_bytes(),
            slots: [Slot::Nobody; 16],
            customs: Vec::new(),
            after_deal: None,
        };
        // The original names all of a known race's people, and a player it knows nothing of as
        // unknown.
        let shown = (0..game.state.players.len())
            .map(|player| Shown {
                name: if game.state.players[player].name.trim().is_empty() {
                    world.text(UNKNOWN_PLAYER).to_string()
                } else {
                    let people = game.race_name(player, true);
                    world.text(THE).replacen("%s", &people, 1)
                },
                dead: game.state.players[player].dead,
            })
            .collect();
        let mut wizard = Self::new(world, setup, 1);
        wizard.read_only = true;
        wizard.shown = shown;
        wizard.turn_to(1, world);
        Some(wizard)
    }

    fn turn_to(&mut self, step: usize, world: &World) {
        self.step = step;
        self.held = None;
        let dialog = world
            .art
            .pack()
            .dialog(TEMPLATES[step - 1])
            .unwrap_or_default();
        self.form = Form::new(&dialog);
        match step {
            1 => self.fill_universe(),
            2 => {}
            _ => self.fill_victory(),
        }
        if self.read_only && step != 2 {
            let ids: Vec<u16> = self.form.controls.iter().map(|c| c.id).collect();
            for id in ids {
                if ![CANCEL, HELP, BACK, NEXT, FINISH, 0xffff].contains(&id) {
                    self.form.enable(id, false);
                }
            }
        }
        if self.victory_only {
            self.form.enable(BACK, false);
        }
        self.form.focus_first();
    }

    fn fill_universe(&mut self) {
        let setup = &self.setup;
        self.form.set_text(NAME, &setup.name);
        self.form.limit(NAME, NAME_LIMIT);
        self.form.check(TINY + setup.size as u16, true);
        self.form.check(SPARSE + setup.density as u16, true);
        self.form
            .check(CLOSE + u16::try_from(setup.positions).unwrap_or(0), true);
        let flags = setup.flags;
        let on = [
            flags.max_minerals,
            flags.slow_tech,
            flags.accelerated_bbs,
            flags.no_random_events,
            flags.computer_alliances,
            flags.public_scores,
            flags.clumping,
        ];
        for (id, on) in FLAGS.into_iter().zip(on) {
            self.form.check(id, on);
        }
    }

    fn fill_victory(&mut self) {
        for i in 0..7u16 {
            let condition = usize::from(i) + usize::from(i >= 2);
            let on = self.setup.victory[condition] & 0x80 != 0;
            self.form.check(FIRST_CONDITION + i, on);
        }
    }

    fn take_universe(&mut self) {
        let chosen = |first: u16, last: u16| {
            (first..=last)
                .position(|id| self.form.is_checked(id))
                .unwrap_or(0)
        };
        let setup = &mut self.setup;
        setup.size = Size::ALL[chosen(TINY, HUGE)];
        setup.density = Density::ALL[chosen(SPARSE, PACKED)];
        setup.positions = chosen(CLOSE, DISTANT);
        let on: Vec<bool> = FLAGS.iter().map(|id| self.form.is_checked(*id)).collect();
        setup.flags = super::Flags {
            max_minerals: on[0],
            slow_tech: on[1],
            accelerated_bbs: on[2],
            no_random_events: on[3],
            computer_alliances: on[4],
            public_scores: on[5],
            clumping: on[6],
        };
        let name = self.form.text(NAME);
        if !name.trim().is_empty() {
            setup.name = name;
        }
    }

    /// What `InitNewGamePlr` does on the way between steps: the least years to a win follow the
    /// size until step 3 was seen, and the seats are dealt anew until step 2 was.
    fn settle(&mut self, world: &World) {
        if self.read_only || self.visited >= 2 {
            return;
        }
        let least = u8::try_from(self.setup.size as usize * 2).unwrap_or(0);
        let byte = &mut self.setup.victory[victory::LEAST_YEARS];
        *byte = (*byte & 0x80) | least;
        if self.visited < 1 {
            self.setup.deal(world, self.difficulty);
        }
    }

    fn leave(&mut self, to: usize, world: &mut World, corner: Point) -> Answer {
        if self.step == 1 && !self.read_only {
            self.take_universe();
        }
        if self.step == 2 && self.setup.slots[0] == Slot::Nobody && !self.read_only {
            return MessageBox::stop(world.text(NEED_A_PLAYER));
        }
        self.visited = self.visited.max(self.step - 1);
        self.settle(world);
        match to {
            0 => {
                if self.read_only {
                    return Answer::Close(Reply::Cancel);
                }
                if self.victory_only {
                    return Answer::Close(Reply::File(self.setup.victory.to_vec()));
                }
                self.asked = Some(Asked::Name);
                ask_name(world, corner)
            }
            step => {
                self.turn_to(step, world);
                Answer::Nothing
            }
        }
    }

    /// Where the diamonds of step 2 are: a column right of the widest label.
    fn diamonds(&self, world: &World) -> (i32, i32) {
        let x = Font::Arial8Bold.width(world.text(WIDEST_PLAYER)) + 12;
        (x, 6)
    }

    fn seat_at(&self, at: Point, world: &World) -> Option<usize> {
        if self.read_only {
            return None;
        }
        let (x, top) = self.diamonds(world);
        if at.x < x || at.x > x + LINE || at.y < top {
            return None;
        }
        let row = (at.y - top) / (LINE + 4);
        let within = (at.y - top) % (LINE + 4) < LINE + 1;
        (row < 16 && within).then(|| usize::try_from(row).unwrap_or(0))
    }

    fn seat_text(&self, seat: usize, world: &World) -> (String, bool) {
        if self.read_only {
            return match self.shown.get(seat) {
                Some(Shown { name, dead: false }) => (name.clone(), false),
                Some(Shown { name, dead: true }) => {
                    (format!("{name} ({})", world.text(DECEASED)), true)
                }
                None => (world.text(UNKNOWN_PLAYER).to_string(), false),
            };
        }
        let the = |name: &str| world.text(THE).replacen("%s", name, 1);
        let text = match self.setup.slots[seat] {
            Slot::Nobody => world.text(NO_PLAYER).to_string(),
            Slot::Preset(RANDOM_RACE) => world.text(RANDOM_MENU).to_string(),
            Slot::Preset(EXPANSION_PLAYER) => world.text(EXPANSION_MENU).to_string(),
            Slot::Preset(i) => the(presets::ALL[i.min(5)].plural),
            Slot::Custom(i) => match self.setup.customs.get(i) {
                Some(CustomRace { plural, file, .. }) if !file.is_empty() => world
                    .text(THE_FROM_FILE)
                    .replacen("%s", plural, 1)
                    .replacen("%s", file, 1),
                Some(CustomRace { plural, .. }) => the(plural),
                None => the(""),
            },
            Slot::Computer { kind, strength } => world
                .text(COMPUTER_PLAYER_OF)
                .replacen("%s", KINDS[kind.min(6)], 1)
                .replacen("%s", STRENGTHS[strength.min(4)], 1),
        };
        (text, false)
    }

    fn seat_menu(&self, seat: usize, world: &World) -> Vec<Item> {
        let current = self.setup.slots[seat];
        let command = |id: u16, text: String, checked: bool| Item::Command {
            id,
            text,
            enabled: true,
            checked,
        };
        let the = |name: &str| world.text(THE).replacen("%s", name, 1);
        let mut predefined: Vec<Item> = (0..6)
            .map(|i| {
                let id = PRESET_ITEM + u16::try_from(i).unwrap_or(0);
                command(id, the(presets::ALL[i].plural), current == Slot::Preset(i))
            })
            .collect();
        // The original marks these two along with the last race above them, and never by themselves.
        for (id, text) in [(6, RANDOM_MENU), (7, EXPANSION_MENU)] {
            let text = world.text(text).to_string();
            predefined.push(command(PRESET_ITEM + id, text, current == Slot::Preset(5)));
        }
        let mut custom = vec![
            command(NEW_ITEM, world.text(NEW_RACE).to_string(), false),
            command(OPEN_ITEM, world.text(OPEN_RACE).to_string(), false),
        ];
        for (i, race) in self.setup.customs.iter().enumerate() {
            let id = CUSTOM_ITEM + u16::try_from(i).unwrap_or(0);
            custom.push(command(id, the(&race.plural), current == Slot::Custom(i)));
        }
        // The original looks for the seat's race here, a place further on: computer players are never
        // marked, but a predefined race marks one.
        let marked = |kind: usize| current == Slot::Preset(kind + 1);
        let computer = KINDS
            .iter()
            .enumerate()
            .map(|(kind, name)| Item::Menu {
                text: (*name).to_string(),
                checked: marked(kind),
                items: STRENGTHS
                    .iter()
                    .enumerate()
                    .map(|(strength, level)| {
                        let id = COMPUTER_ITEM + u16::try_from(kind + strength * 8).unwrap_or(0);
                        command(id, (*level).to_string(), marked(kind) && strength == 0)
                    })
                    .collect(),
            })
            .collect();
        let mut items = vec![
            Item::Menu {
                text: world.text(PREDEFINED_RACE).to_string(),
                items: predefined,
                checked: matches!(current, Slot::Preset(_)),
            },
            Item::Menu {
                text: world.text(CUSTOM_RACE).to_string(),
                items: custom,
                checked: matches!(current, Slot::Custom(_)),
            },
        ];
        if matches!(current, Slot::Preset(_) | Slot::Custom(_)) {
            items.push(command(EDIT_ITEM, world.text(EDIT_RACE).to_string(), false));
        }
        items.push(Item::Separator);
        items.push(Item::Menu {
            text: world.text(COMPUTER_PLAYER).to_string(),
            items: computer,
            checked: matches!(current, Slot::Computer { .. }),
        });
        items.push(Item::Separator);
        items.push(command(
            NOBODY_ITEM,
            world.text(NO_PLAYER_MENU).to_string(),
            current == Slot::Nobody,
        ));
        items
    }

    fn open_menu(&mut self, seat: usize, input: &Input, world: &World) -> Answer {
        let items = self.seat_menu(seat, world);
        let width = Menu::open(items.clone(), Point::default()).area().width();
        self.asked = Some(Asked::Menu(seat));
        self.corner = Point::new(input.screen.x - input.at.x, input.screen.y - input.at.y);
        let at = Point::new(input.screen.x - width / 2, input.screen.y);
        PopupMenu::answer(items, at)
    }

    fn seat(&mut self, seat: usize, slot: Slot) {
        self.setup.seat(seat, slot);
    }

    /// Keeps a race that was made or opened, in a free place of the custom races.
    fn place_new(&mut self, seat: usize, race: CustomRace) {
        let taken = |i: usize| self.setup.slots.contains(&Slot::Custom(i));
        let at = if self.setup.customs.len() < 16 {
            self.setup.customs.push(race);
            self.setup.customs.len() - 1
        } else {
            let at = (0..16).rev().find(|i| !taken(*i)).unwrap_or(15);
            self.setup.customs[at] = race;
            at
        };
        self.seat(seat, Slot::Custom(at));
    }

    fn chose(&mut self, seat: usize, id: u16, world: &mut World) -> Answer {
        match id {
            NEW_ITEM => {
                self.asked = Some(Asked::NewRace(seat));
                let wizard = RaceWizard::new(world, Subject::preset(0), false, self.corner);
                Answer::Open(Box::new(wizard))
            }
            OPEN_ITEM => {
                self.asked = Some(Asked::OpenRace(seat));
                FileDialog::open(world, &RACE_FILTERS, self.corner)
            }
            EDIT_ITEM => self.edit(seat, world),
            NOBODY_ITEM => {
                self.seat(seat, Slot::Nobody);
                Answer::Nothing
            }
            id if (PRESET_ITEM..CUSTOM_ITEM).contains(&id) => {
                self.seat(seat, Slot::Preset(usize::from(id - PRESET_ITEM)));
                Answer::Nothing
            }
            id if (CUSTOM_ITEM..COMPUTER_ITEM).contains(&id) => {
                self.seat(seat, Slot::Custom(usize::from(id - CUSTOM_ITEM)));
                Answer::Nothing
            }
            id if id >= COMPUTER_ITEM => {
                let n = usize::from(id - COMPUTER_ITEM);
                self.seat(
                    seat,
                    Slot::Computer {
                        kind: n % 8,
                        strength: n / 8,
                    },
                );
                Answer::Nothing
            }
            _ => Answer::Nothing,
        }
    }

    fn subject(&self, seat: usize) -> Result<Subject, String> {
        match self.setup.slots[seat] {
            Slot::Preset(i) => Ok(Subject::preset(i.min(6))),
            Slot::Custom(i) => {
                let race = self.setup.customs.get(i).ok_or("no such race")?;
                Subject::from_file(&race.file, &race.bytes)
            }
            _ => Err("nobody to edit".to_string()),
        }
    }

    /// Opens the race of a seat in the wizard, after its password when it has one.
    fn edit(&mut self, seat: usize, world: &mut World) -> Answer {
        match self.subject(seat) {
            Ok(subject) if subject.salt != 0 => {
                self.asked = Some(Asked::Password(seat));
                let owner = corner_below(world);
                Answer::Open(Box::new(PasswordDialog::new(world, subject.salt, owner)))
            }
            Ok(subject) => {
                self.asked = Some(Asked::EditRace(seat));
                let wizard = RaceWizard::new(world, subject, false, self.corner);
                Answer::Open(Box::new(wizard))
            }
            Err(message) => MessageBox::stop(message),
        }
    }

    fn edited(&mut self, seat: usize, file: &str, world: &World) {
        let Some(race) = read_race(world, file) else {
            return;
        };
        match self.setup.slots[seat] {
            Slot::Custom(i) if self.setup.customs.get(i).is_some_and(|c| c.file == file) => {
                self.setup.customs[i] = race;
            }
            _ => self.place_new(seat, race),
        }
    }

    fn draw_victory(&mut self, canvas: &mut Canvas, world: &World) {
        let font = Font::Arial8Bold;
        let digit = font.width("9");
        self.spins.clear();
        let mut ids = OWNS;
        let mut condition = 0;
        let mut last = Rect::default();
        for (row, digits) in DIGITS.iter().enumerate() {
            let (mut x, y) = if row < 7 {
                let area = self
                    .form
                    .get(FIRST_CONDITION + u16::try_from(row).unwrap_or(0))
                    .area;
                last = area;
                (area.right + 2, area.top + area.height() / 2 - LINE / 2)
            } else {
                let down = if row == 7 { 6 } else { 6 + 3 * LINE / 2 };
                (last.left, last.bottom + down)
            };
            x += canvas.text(x, y, world.text(ids), font, TEXT);
            ids += 1;
            for width in digits {
                if *width == 0 {
                    ids += 1;
                    break;
                }
                let mut room = width.abs() * digit;
                let mut text = setting(&self.setup.victory, condition).to_string();
                if *width < 0 {
                    room += 3 * digit / 2;
                    text.push('%');
                }
                x += room;
                canvas.text_right(x, y, &text, font, TEXT);
                let up = Rect::at(x + 4, y - 3, 15, LINE / 2 + 3);
                let down = up.shift(0, up.height() - 1);
                for (i, place) in [up, down].into_iter().enumerate() {
                    let held = self
                        .held
                        .is_some_and(|(at, r)| at == self.spins.len() && r.down);
                    let arrow = if i == 0 { Arrow::Up } else { Arrow::Down };
                    arrow_btn(canvas, place, arrow, true, held, self.read_only);
                    self.spins.push(place);
                }
                condition += 1;
                x = down.right + 4;
                x += canvas.text(x, y, world.text(ids), font, TEXT);
                ids += 1;
            }
        }
    }

    /// Turns a number of step 3 up or down, by five with Shift or Control.
    fn spin(&mut self, at: usize, input: &Input) {
        let condition = at / 2;
        let mut step = if at.is_multiple_of(2) { 1 } else { -1 };
        if input.mods.shift || input.mods.ctrl {
            step *= 5;
        }
        let byte = &mut self.setup.victory[condition];
        let raw = (i32::from(*byte & 0x7f) + step).clamp(0, CONDITION_MOST[condition]);
        *byte = (*byte & 0x80) | u8::try_from(raw).unwrap_or(0);
        if condition == victory::MUST_MEET {
            let shown = setting(&self.setup.victory, condition);
            let byte = &mut self.setup.victory[condition];
            *byte = (*byte & 0x80) | u8::try_from(shown).unwrap_or(0);
        }
    }

    fn draw_players(&self, canvas: &mut Canvas, world: &World) {
        let font = Font::Arial8Bold;
        let (x, mut y) = self.diamonds(world);
        let count = if self.read_only { self.shown.len() } else { 16 };
        for seat in 0..count.min(16) {
            let label = world
                .text(PLAYER_NUMBER)
                .replacen("%d", &(seat + 1).to_string(), 1);
            canvas.text_right(x - 6, y, &format!("{label}:"), font, TEXT);
            let mark = Rect::at(x, y, LINE + 1, LINE + 1);
            diamond(canvas, mark, Color::BLUE);
            let (text, dead) = self.seat_text(seat, world);
            let color = if dead { Color::DARK_RED } else { TEXT };
            canvas.text(mark.right + 6, y, &text, font, color);
            y += LINE + 4;
        }
    }
}

/// The race in a file of the folder, with the names the file gives it.
fn read_race(world: &World, file: &str) -> Option<CustomRace> {
    let bytes = world.files.read(file)?;
    let subject = Subject::from_file(file, &bytes).ok()?;
    Some(CustomRace {
        file: file.to_string(),
        name: subject.name,
        plural: subject.plural,
        bytes,
    })
}

/// What a victory condition's byte means in the dialog's numbers (`GetVCVal`).
#[must_use]
pub fn setting(bytes: &[u8; victory::COUNT], condition: usize) -> i32 {
    let raw = i32::from(bytes[condition] & 0x7f);
    match condition {
        victory::PLANET_CONTROL => raw * 5 + 20,
        victory::TECH_LEVEL => raw + 8,
        victory::TECH_FIELDS => raw + 2,
        victory::SCORE => raw * 1000 + 1000,
        victory::SCORE_EXCESS => raw * 10 + 20,
        victory::PRODUCTION | victory::CAPITAL_SHIPS => raw * 10 + 10,
        victory::HIGH_SCORE_AT | victory::LEAST_YEARS => raw * 10 + 30,
        _ => {
            let active = (0..8)
                .filter(|c| *c != victory::TECH_FIELDS && bytes[*c] & 0x80 != 0)
                .count();
            raw.min(i32::try_from(active).unwrap_or(raw))
        }
    }
}

impl Window for AdvancedWizard {
    fn title(&self, world: &World) -> String {
        let format = world.text(if self.read_only {
            READ_ONLY_TITLE
        } else {
            TITLE
        });
        format.replacen("%d", &self.step.to_string(), 1)
    }

    fn size(&self) -> Pixels {
        self.form.size
    }

    fn place(&self, world: &World) -> Option<Point> {
        world.settings.place(PLACE)
    }

    fn moved(&mut self, corner: Point, world: &mut World) {
        world.settings.set_place(PLACE, corner);
    }

    fn draw(&mut self, canvas: &mut Canvas, world: &World) {
        match self.step {
            1 => {
                let font = Font::Arial8Bold;
                let frame = |first: u16, last: u16| {
                    around(self.form.get(first).area, self.form.get(last).area)
                };
                group_frame(canvas, frame(TINY, HUGE), world.text(UNIVERSE_SIZE), font);
                group_frame(canvas, frame(SPARSE, PACKED), world.text(DENSITY), font);
                group_frame(
                    canvas,
                    frame(CLOSE, DISTANT),
                    world.text(PLAYER_POSITIONS),
                    font,
                );
            }
            2 => self.draw_players(canvas, world),
            _ => self.draw_victory(canvas, world),
        }
        self.form.draw(canvas);
    }

    fn handle(&mut self, input: &Input, world: &mut World) -> Answer {
        if self.step == 3 && !self.read_only {
            if let Some((at, mut repeat)) = self.held {
                let inside = self.spins.get(at).is_some_and(|s| s.contains(input.at));
                if repeat.follow(input, inside) {
                    self.spin(at, input);
                }
                self.held = Some((at, repeat));
                if input.released() {
                    self.held = None;
                }
                return Answer::Nothing;
            }
            if input.pressed() {
                if let Some(at) = self.spins.iter().position(|s| s.contains(input.at)) {
                    self.held = Some((at, Repeat::start(input.now)));
                    self.spin(at, input);
                    return Answer::Nothing;
                }
            }
        }
        if self.step == 2 && matches!(input.event, Event::Press(_)) {
            if let Some(seat) = self.seat_at(input.at, world) {
                return self.open_menu(seat, input, world);
            }
        }
        let Some(Act { id, .. }) = self.form.handle(input) else {
            return Answer::Nothing;
        };
        super::remember(world, PLACE, input);
        let corner = Point::new(input.screen.x - input.at.x, input.screen.y - input.at.y);
        match id {
            CANCEL => Answer::Close(Reply::Cancel),
            HELP => guide::open(world, Some(TOPICS[self.step - 1])),
            BACK => self.leave(self.step - 1, world, corner),
            NEXT => self.leave(self.step + 1, world, corner),
            FINISH => self.leave(0, world, corner),
            id if self.step == 3 && (FIRST_CONDITION..FIRST_CONDITION + 7).contains(&id) => {
                let box_index = usize::from(id - FIRST_CONDITION);
                let condition = box_index + usize::from(box_index >= 2);
                let on = self.form.is_checked(id);
                let byte = &mut self.setup.victory[condition];
                *byte = (*byte & 0x7f) | if on { 0x80 } else { 0 };
                Answer::Nothing
            }
            _ => Answer::Nothing,
        }
    }

    fn reply(&mut self, reply: Reply, world: &mut World) -> Answer {
        match (self.asked.take(), reply) {
            (Some(Asked::Menu(seat)), Reply::Number(id)) => {
                self.chose(seat, u16::try_from(id).unwrap_or(0), world)
            }
            (Some(Asked::NewRace(seat) | Asked::OpenRace(seat)), Reply::Text(file)) => {
                if let Some(race) = read_race(world, &file) {
                    self.place_new(seat, race);
                }
                Answer::Nothing
            }
            (Some(Asked::Password(seat)), Reply::Ok) => match self.subject(seat) {
                Ok(subject) => {
                    self.asked = Some(Asked::EditRace(seat));
                    let wizard = RaceWizard::new(world, subject, false, self.corner);
                    Answer::Open(Box::new(wizard))
                }
                Err(_) => Answer::Nothing,
            },
            (Some(Asked::EditRace(seat)), Reply::Text(file)) => {
                self.edited(seat, &file, world);
                Answer::Nothing
            }
            (Some(Asked::Name), Reply::Text(file)) => match ask_saving(world) {
                Some(question) => {
                    self.asked = Some(Asked::Saving(file));
                    question
                }
                None => begin(world, &self.setup, &file),
            },
            (Some(Asked::Name), _) => {
                self.turn_to(1, world);
                Answer::Nothing
            }
            (Some(Asked::Saving(file)), reply) => match saved_as_answered(world, &reply) {
                Ok(()) => begin(world, &self.setup, &file),
                Err(trouble) => trouble,
            },
            _ => Answer::Nothing,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_read_as_the_dialog_shows_them() {
        let bytes = stars_core::newgame::default_victory(Size::Large);
        assert_eq!(setting(&bytes, victory::PLANET_CONTROL), 60);
        assert_eq!(setting(&bytes, victory::TECH_LEVEL), 22);
        assert_eq!(setting(&bytes, victory::TECH_FIELDS), 4);
        assert_eq!(setting(&bytes, victory::SCORE), 11000);
        assert_eq!(setting(&bytes, victory::LEAST_YEARS), 90);
        // Must meet never counts more conditions than are on.
        let mut all = bytes;
        all[victory::MUST_MEET] = 7;
        assert_eq!(setting(&all, victory::MUST_MEET), 3);
    }
}
