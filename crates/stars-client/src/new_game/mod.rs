//! The New Game dialog, and what it gathers for the advanced wizard behind it.

pub mod advanced;

use stars_core::newgame::{default_victory, simple_game_opponents, Density, Size};
use stars_core::presets;
use stars_core::rng::Rng;
use stars_formats::victory;

use self::advanced::AdvancedWizard;
use crate::dialogs::file::{FileDialog, UNIVERSE_FILTERS, UNIVERSE_NAME};
use crate::dialogs::save_turn::{save_as_answered, SaveTurnDialog};
use crate::files::TUTORIAL_AGAIN;
use crate::gfx::{Canvas, Font, Point, Rect, Size as Pixels};
use crate::guide;
use crate::input::Input;
use crate::race_wizard::{RaceWizard, Subject};
use crate::win::form::{CANCEL, HELP};
use crate::win::look::{group_frame, TEXT};
use crate::win::message::{Buttons, MessageBox};
use crate::win::text::lines;
use crate::win::{Act, Answer, Form, Reply, Window};
use crate::world::World;

const TEMPLATE: u16 = 209;
const TOPIC: u32 = 1002;
const EASY: u16 = 200;
const EXPERT: u16 = 203;
const TINY: u16 = 1000;
const HUGE: u16 = 1004;
const RACE: u16 = 2074;
const CUSTOMIZE: u16 = 210;
const ADVANCED: u16 = 211;
const TUTORIAL: u16 = 212;
const OK: u16 = 1072;
const DIFFICULTY_LEVEL: u16 = 0x1c0;
const UNIVERSE_SIZE: u16 = 0x1c1;
const PLAYER_RACE: u16 = 0x1c2;
const ADVANCED_GAME: u16 = 0x1c5;
const ADVANCED_EXPLAINED: u16 = 0x1c6;
/// The first of twenty game names, five a difficulty, one a size.
const GAME_NAMES: u16 = 0x1c7;
/// Where the dialog was left, as `StickyDlgPos` keeps it for every page of the New Game.
pub const PLACE: &str = "NewDlg";
pub const CHOOSE_NAME: &str = "Choose New Game Name";
/// A line of Arial 8 (`dyArial8`).
const LINE: i32 = 14;
/// How many letters a game's name may have.
pub const NAME_LIMIT: usize = 31;

/// The seven check boxes of the advanced wizard's first step, in their order there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Flags {
    pub max_minerals: bool,
    pub slow_tech: bool,
    pub accelerated_bbs: bool,
    pub no_random_events: bool,
    pub computer_alliances: bool,
    pub public_scores: bool,
    pub clumping: bool,
}

/// A race somebody made, as a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomRace {
    pub file: String,
    pub name: String,
    pub plural: String,
    pub bytes: Vec<u8>,
}

/// Who plays a seat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Slot {
    #[default]
    Nobody,
    /// One of the six predefined races, 6 for a random race and 7 for an expansion player.
    Preset(usize),
    /// A race of [`Setup::customs`].
    Custom(usize),
    /// A computer player: one of the six kinds, or 6 for any; a strength of four, or 4 for any.
    Computer { kind: usize, strength: usize },
}

/// The sixth predefined race, which the game rolls afresh.
pub const RANDOM_RACE: usize = 6;
/// A seat kept for somebody who comes later.
pub const EXPANSION_PLAYER: usize = 7;
pub const RANDOM_KIND: usize = 6;
pub const RANDOM_STRENGTH: usize = 4;
/// The player positions, as the wizard's buttons count them: close, moderate, farther, distant.
pub const MODERATE: usize = 1;
pub const FARTHER: usize = 2;

/// Everything the New Game dialogs gather.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Setup {
    pub name: String,
    pub size: Size,
    pub density: Density,
    /// From 0, close, to 3, distant.
    pub positions: usize,
    pub flags: Flags,
    pub victory: [u8; victory::COUNT],
    pub slots: [Slot; 16],
    pub customs: Vec<CustomRace>,
    pub after_deal: Option<Rng>,
}

impl Setup {
    /// The game the simple dialog asks for: the player's race in the first seat, computer players
    /// of the difficulty's kinds after it, and the name of the difficulty and size.
    #[must_use]
    pub fn simple(
        world: &World,
        difficulty: usize,
        size: Size,
        first: Slot,
        customs: Vec<CustomRace>,
    ) -> Self {
        let mut setup = Self {
            name: String::new(),
            size,
            density: Density::Normal,
            positions: if difficulty < 2 { MODERATE } else { FARTHER },
            flags: Flags {
                computer_alliances: difficulty == 3,
                ..Flags::default()
            },
            victory: default_victory(size),
            slots: [Slot::Nobody; 16],
            customs,
            after_deal: None,
        };
        setup.slots[0] = first;
        let name = GAME_NAMES + u16::try_from(5 * difficulty + size as usize).unwrap_or(0);
        setup.name = world.text(name).to_string();
        setup.deal(world, difficulty);
        setup
    }

    /// Fills the seats after the first with the computer players of a difficulty.
    pub fn deal(&mut self, world: &World, difficulty: usize) {
        let mut rng = Rng::randomize(seed(world));
        let opponents = simple_game_opponents(self.size, difficulty, &mut rng);
        self.after_deal = Some(rng);
        for slot in &mut self.slots[1..] {
            *slot = Slot::Nobody;
        }
        for (slot, (kind, strength)) in self.slots[1..].iter_mut().zip(opponents) {
            *slot = Slot::Computer {
                kind: kind.unwrap_or(RANDOM_KIND),
                strength: strength.unwrap_or(RANDOM_STRENGTH),
            };
        }
    }

    /// Seats a player, and everybody before them who was nobody; nobody empties the seats after.
    pub fn seat(&mut self, seat: usize, slot: Slot) {
        if self.slots[seat] == slot {
            return;
        }
        self.slots[seat] = slot;
        if slot == Slot::Nobody {
            for later in &mut self.slots[seat + 1..] {
                *later = Slot::Nobody;
            }
        } else {
            for earlier in self.slots[..seat].iter_mut().rev() {
                if *earlier != Slot::Nobody {
                    break;
                }
                *earlier = slot;
            }
        }
    }

    /// How many seats are taken: the first empty one ends the game's players.
    #[must_use]
    pub fn players(&self) -> usize {
        self.slots
            .iter()
            .position(|slot| *slot == Slot::Nobody)
            .unwrap_or(self.slots.len())
    }
}

/// Keeps where a dialog stands under a name, as `StickyDlgPos` does when one closes: the corner
/// of its frame, from where the input says its inside is.
pub fn remember(world: &mut World, key: &'static str, input: &Input) {
    let (side, top, _) = crate::win::Frame::Dialog.margins();
    let corner = Point::new(
        input.screen.x - input.at.x - side,
        input.screen.y - input.at.y - top,
    );
    world.settings.set_place(key, corner);
}

/// What a dialog about to roll dice seeds them with.
#[must_use]
pub fn seed(world: &World) -> u32 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let now = world.now as u64;
    world.chance.wrapping_add(now as u32)
}

/// Writes a text in as many lines of a font as it takes, and says how high it came.
pub fn paragraph(canvas: &mut Canvas, area: Rect, text: &str, font: Font) -> i32 {
    let mut y = area.top;
    for line in lines(text, font, area.width()) {
        canvas.text(area.left, y, &line, font, TEXT);
        y += font.height();
    }
    y - area.top
}

/// The frame the game draws around controls that belong together, a line of Arial 8 wider than they
/// are at both sides and half a line higher and lower.
#[must_use]
pub fn around(first: Rect, last: Rect) -> Rect {
    Rect::new(first.left, first.top, last.right, last.bottom).grow(LINE, LINE / 2)
}

/// What the dialog is waiting for.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Asked {
    Race,
    Name,
    /// Whether to save the open turn, before the game under this name is made.
    Saving(String),
    Tutorial,
}

pub struct NewGameDialog {
    form: Form,
    /// The race the player made with Customize Race, which the list offers after the seven.
    custom: Option<CustomRace>,
    /// Where the explanation of the advanced game ends, and its frame.
    explained: Rect,
    asked: Option<Asked>,
    setup: Option<Setup>,
}

impl NewGameDialog {
    #[must_use]
    pub fn new(world: &World) -> Self {
        let dialog = world.art.pack().dialog(TEMPLATE).unwrap_or_default();
        let mut form = Form::new(&dialog);
        form.check(EASY + 1, true);
        form.check(TINY + 1, true);
        let names = presets::ALL.iter().map(|p| p.name.to_string()).collect();
        form.fill(RACE, names, Some(0));
        let race = form.get(RACE).area;
        let text = world.text(ADVANCED_EXPLAINED);
        let height = i32::try_from(lines(text, Font::Arial8Bold, race.width()).len()).unwrap_or(1);
        let height = height * LINE;
        let top = race.bottom + LINE / 2 + 2 * LINE + 3 * LINE;
        let explained = Rect::new(race.left, top, race.right, top + height);
        let button = form.get_mut(ADVANCED);
        let size = Pixels::new(button.area.width(), button.area.height());
        button.area = Rect::at(
            race.left,
            explained.bottom + LINE / 2,
            size.width,
            size.height,
        );
        form.focus_first();
        Self {
            form,
            custom: None,
            explained,
            asked: None,
            setup: None,
        }
    }

    fn chosen(&self, first: u16, last: u16) -> usize {
        (first..=last)
            .position(|id| self.form.is_checked(id))
            .unwrap_or(0)
    }

    fn size(&self) -> Size {
        Size::ALL[self.chosen(TINY, HUGE)]
    }

    /// What the list's choice means for the first seat.
    fn first(&self) -> Slot {
        match self.form.selected(RACE) {
            Some(7) if self.custom.is_some() => Slot::Custom(0),
            Some(at) => Slot::Preset(at),
            None => Slot::Preset(0),
        }
    }

    fn setup(&self, world: &World) -> Setup {
        let customs = self.custom.iter().cloned().collect();
        let difficulty = self.chosen(EASY, EXPERT);
        Setup::simple(world, difficulty, self.size(), self.first(), customs)
    }

    fn customize(&mut self, world: &World, corner: Point) -> Answer {
        let subject = match (self.form.selected(RACE), &self.custom) {
            (Some(7), Some(custom)) => Subject::from_file(&custom.file, &custom.bytes),
            (Some(at), _) => Ok(Subject::preset(at)),
            (None, _) => Ok(Subject::preset(0)),
        };
        match subject {
            Ok(subject) => {
                self.asked = Some(Asked::Race);
                Answer::Open(Box::new(RaceWizard::new(world, subject, false, corner)))
            }
            Err(message) => MessageBox::answer(message, Buttons::Ok),
        }
    }

    fn begin(&mut self, file: &str, world: &mut World) -> Answer {
        match self.setup.take() {
            Some(setup) => begin(world, &setup, file),
            None => Answer::Nothing,
        }
    }

    fn took_race(&mut self, file: &str, world: &World) {
        let Some(bytes) = world.files.read(file) else {
            return;
        };
        let Ok(subject) = Subject::from_file(file, &bytes) else {
            return;
        };
        self.custom = Some(CustomRace {
            file: file.to_string(),
            name: subject.name.clone(),
            plural: subject.plural,
            bytes,
        });
        let mut names: Vec<String> = presets::ALL.iter().map(|p| p.name.to_string()).collect();
        names.push(subject.name);
        self.form.fill(RACE, names, Some(7));
    }
}

/// Asks for the name of the files of a game about to be made.
pub fn ask_name(world: &World, owner: Point) -> Answer {
    let suggestion = world.text(UNIVERSE_NAME).to_string();
    let filters = world.text(UNIVERSE_FILTERS).to_string();
    FileDialog::save(world, CHOOSE_NAME, &filters, &suggestion, "xy", owner)
}

/// Makes the game of a setup under a file name: the dialog closes on its first turn, or gives way
/// to the host dialog when several people play.
pub fn begin(world: &mut World, setup: &Setup, file: &str) -> Answer {
    match crate::files::create_game(world, setup, file) {
        Ok(None) => Answer::Close(Reply::Ok),
        Ok(Some(host)) => Answer::Replace(host),
        Err(message) => MessageBox::answer(message, Buttons::Ok),
    }
}

/// The question about saving the open turn, which the original asks once the new game is named.
pub fn ask_saving(world: &World) -> Option<Answer> {
    let question = SaveTurnDialog::ask(world)?;
    Some(Answer::Open(Box::new(question)))
}

/// Saves the open turn as the question was answered, before the new game takes its place.
pub fn saved_as_answered(world: &mut World, reply: &Reply) -> Result<(), Answer> {
    save_as_answered(world, reply).map_err(|message| MessageBox::answer(message, Buttons::Ok))
}

/// Starts the tutorial afresh; the dialog closes on its first turn.
fn tutorial(world: &mut World) -> Answer {
    let begun = crate::files::begin_tutorial(world).and_then(|()| crate::tutorial::start(world));
    match begun {
        Ok(()) => Answer::Close(Reply::Ok),
        Err(message) => MessageBox::answer(message, Buttons::Ok),
    }
}

impl Window for NewGameDialog {
    fn title(&self, world: &World) -> String {
        let dialog = world.art.pack().dialog(TEMPLATE);
        dialog.map_or_else(|_| String::new(), |d| d.caption)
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
        let font = Font::Arial8Bold;
        let frame =
            |first: u16, last: u16| around(self.form.get(first).area, self.form.get(last).area);
        group_frame(
            canvas,
            frame(EASY, EXPERT),
            world.text(DIFFICULTY_LEVEL),
            font,
        );
        group_frame(canvas, frame(TINY, HUGE), world.text(UNIVERSE_SIZE), font);
        let race = self.form.get(RACE).area;
        let mut player_race = race.grow(LINE, LINE / 2);
        player_race.bottom += 2 * LINE;
        group_frame(canvas, player_race, world.text(PLAYER_RACE), font);
        let advanced = Rect::new(
            self.explained.left - LINE,
            self.explained.top - LINE / 2,
            self.explained.right + LINE,
            self.explained.bottom + 2 * LINE + LINE / 2,
        );
        group_frame(canvas, advanced, world.text(ADVANCED_GAME), font);
        paragraph(canvas, self.explained, world.text(ADVANCED_EXPLAINED), font);
        self.form.draw(canvas);
    }

    fn handle(&mut self, input: &Input, world: &mut World) -> Answer {
        let Some(Act { id, .. }) = self.form.handle(input) else {
            return Answer::Nothing;
        };
        remember(world, PLACE, input);
        let corner = Point::new(input.screen.x - input.at.x, input.screen.y - input.at.y);
        match id {
            CANCEL => Answer::Close(Reply::Cancel),
            HELP => guide::open(world, Some(TOPIC)),
            CUSTOMIZE => self.customize(world, corner),
            ADVANCED => {
                let setup = self.setup(world);
                let difficulty = self.chosen(EASY, EXPERT);
                Answer::Replace(Box::new(AdvancedWizard::new(world, setup, difficulty)))
            }
            OK => {
                self.setup = Some(self.setup(world));
                self.asked = Some(Asked::Name);
                ask_name(world, corner)
            }
            TUTORIAL => {
                if crate::files::tutorial_exists(world) {
                    self.asked = Some(Asked::Tutorial);
                    return MessageBox::answer(world.text(TUTORIAL_AGAIN), Buttons::YesNo);
                }
                tutorial(world)
            }
            _ => Answer::Nothing,
        }
    }

    fn reply(&mut self, reply: Reply, world: &mut World) -> Answer {
        match (self.asked.take(), reply) {
            (Some(Asked::Race), Reply::Text(file)) => {
                self.took_race(&file, world);
                Answer::Nothing
            }
            (Some(Asked::Name), Reply::Text(file)) => match ask_saving(world) {
                Some(question) => {
                    self.asked = Some(Asked::Saving(file));
                    question
                }
                None => self.begin(&file, world),
            },
            // Giving up on the name gives up on the game.
            (Some(Asked::Name), _) => Answer::Close(Reply::Cancel),
            (Some(Asked::Saving(file)), reply) => match saved_as_answered(world, &reply) {
                Ok(()) => self.begin(&file, world),
                Err(trouble) => trouble,
            },
            (Some(Asked::Tutorial), Reply::Yes) => tutorial(world),
            _ => Answer::Nothing,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seats_fill_up_to_the_one_taken_and_empty_after_the_one_given_up() {
        let mut setup = Setup {
            name: String::new(),
            size: Size::Small,
            density: Density::Normal,
            positions: MODERATE,
            flags: Flags::default(),
            victory: default_victory(Size::Small),
            slots: [Slot::Nobody; 16],
            customs: Vec::new(),
            after_deal: None,
        };
        setup.slots[0] = Slot::Preset(0);
        let computer = Slot::Computer {
            kind: 1,
            strength: 2,
        };
        setup.seat(3, computer);
        assert_eq!(setup.players(), 4);
        assert_eq!(setup.slots[1..4], [computer; 3]);
        setup.seat(2, Slot::Nobody);
        assert_eq!(setup.players(), 2);
        assert_eq!(setup.slots[3], Slot::Nobody);
    }
}
