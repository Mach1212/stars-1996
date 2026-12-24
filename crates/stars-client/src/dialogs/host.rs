//! Stars! Host Mode: who has turned in, and the generation of the next year.

use stars_core::ai::{AiPersonality, Control};
use stars_core::GameState;
use stars_formats::resources::Name;
use stars_formats::{password, FileType, StarsFile, Universe};

use super::password::{NewPasswordDialog, PasswordDialog, IN_MAIN_WINDOW};
use super::progress::{self, Progress};
use crate::files::{next_year, orders_in, set_host_password};
use crate::gfx::{Canvas, Color, Font, Point, Rect, Size};
use crate::guide;
use crate::input::{Event, Input};
use crate::win::form::{CANCEL, HELP};
use crate::win::look::{diamond, FACE, TEXT};
use crate::win::menu::{Item, Menu};
use crate::win::message::MessageBox;
use crate::win::popup::PopupMenu;
use crate::win::{Act, Answer, Form, Reply, Window};
use crate::world::World;

const TEMPLATE: u16 = 115;
const TOPIC: u32 = 1088;
const GAME_NAME: u16 = 1033;
const FILE_NAME: u16 = 1034;
const NEXT_YEAR: u16 = 2016;
const GENERATE_NOW: u16 = 1031;
const AUTO_GENERATE: u16 = 1032;
const PASSWORD: u16 = 2015;
const SINCE: u16 = 2017;
/// `#%d:` and `#16:`, the widest.
const NUMBER: u16 = 0x2e0;
const WIDEST_NUMBER: u16 = 0x2e1;
/// `%s are %s.`
const ARE: u16 = 0x2ec;
/// `dead`, then `turned in`, `still out`, `partially done`, `corrupted`, `not on the right year`
/// and `not in the right game`.
const DEAD: u16 = 0x2bb;
const HUMAN_CONTROLLED: u16 = 0x209;
const SURE_TO_GENERATE: u16 = 0x264;
/// `%d seconds`, `%d:%02d`, `%d:%02d:%02d`, `%d days, %d:%02d:%02d`.
const SECONDS: u16 = 0x2e4;
/// Where the dialog was left.
pub const PLACE: &str = "HostModeDlg";
/// A line of Arial 8 (`dyArial8`).
const LINE: i32 = 14;
const FIRST_ROW: i32 = 48;
const MENU_ITEM: u16 = 15000;

/// How a player's orders stand, as the list words it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Standing {
    Dead,
    In,
    Out,
    Partly,
    Corrupted,
    OtherYear,
    OtherGame,
}

impl Standing {
    fn text(self) -> u16 {
        DEAD + match self {
            Self::Dead => 0,
            Self::In => 1,
            Self::Out => 2,
            Self::Partly => 3,
            Self::Corrupted => 4,
            Self::OtherYear => 5,
            Self::OtherGame => 6,
        }
    }

    fn is_waited_for(self) -> bool {
        !matches!(self, Self::Dead | Self::In)
    }
}

struct Seat {
    plural: String,
    control: Control,
    dead: bool,
    standing: Standing,
}

/// What the dialog is waiting for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Asked {
    Menu(usize),
    /// Whether to generate while players are out, and then how many years.
    Generate(u32),
    /// Several years, which show how far they are.
    Years,
    /// The password the host file is under, at the dialog's corner, and then a new one.
    OldPassword(Point),
    NewPassword,
}

pub struct HostDialog {
    form: Form,
    base: String,
    turn: u16,
    /// What the host's password folds to, 0 for none.
    password: u32,
    seats: Vec<Seat>,
    /// Who gives the orders from now on where the host changed it.
    controls: Vec<Option<Control>>,
    /// When the standings last changed, on the world's clock.
    changed_at: f64,
    asked: Option<Asked>,
}

impl HostDialog {
    /// The dialog for the game whose files are called `base`.
    ///
    /// # Errors
    /// When the host file or the universe is missing or damaged.
    pub fn new(world: &World, base: &str) -> Result<Self, String> {
        let read = |extension: &str| {
            let name = format!("{base}.{extension}");
            world
                .files
                .read(&name)
                .ok_or_else(|| world.text(0x004).replacen("\\w", &name, 1))
        };
        let universe = Universe::decode(&read("xy")?).map_err(|e| e.to_string())?;
        let info = universe.game().map_err(|e| e.to_string())?;
        let host = StarsFile::decode(&read("hst")?).map_err(|e| e.to_string())?;
        if host.header.file_type != FileType::Host {
            return Err(format!("{base}.hst is not a host file"));
        }
        let (state, _) = GameState::from_file(&host);
        let seats = state
            .players
            .iter()
            .map(|player| Seat {
                plural: crate::names::plural_of(&player.name, &player.plural_name),
                control: player.control,
                dead: player.dead,
                standing: Standing::Out,
            })
            .collect();
        let dialog = world.art.pack().dialog(TEMPLATE).unwrap_or_default();
        let mut form = Form::new(&dialog);
        form.paper = FACE;
        form.set_text(GAME_NAME, &info.name);
        form.set_text(FILE_NAME, &format!("S:\\{}", base.to_ascii_uppercase()));
        let mut dialog = Self {
            form,
            base: base.to_string(),
            turn: host.header.turn,
            password: state.host_password,
            controls: vec![None; state.players.len()],
            seats,
            changed_at: world.now,
            asked: None,
        };
        dialog.look(world, true);
        Ok(dialog)
    }

    /// Reads the players' orders files anew and tells what each is worth.
    fn look(&mut self, world: &World, first: bool) {
        let base = &self.base;
        let turns: Vec<Vec<u8>> = (1..=self.seats.len())
            .map(|player| {
                world
                    .files
                    .read(&format!("{base}.m{player}"))
                    .unwrap_or_default()
            })
            .collect();
        let in_hand = orders_in(world, base, &turns);
        let mut changed = first;
        for (i, seat) in self.seats.iter_mut().enumerate() {
            let control = self.controls[i].unwrap_or(seat.control);
            let standing = if control.is_computer() {
                Standing::In
            } else {
                match world.files.read(&format!("{base}.x{}", i + 1)) {
                    None if seat.dead => Standing::Dead,
                    None => Standing::Out,
                    Some(_) if in_hand[i].is_none() => standing_of_wrong(&turns[i], base, i, world),
                    Some(orders) => match StarsFile::decode(&orders) {
                        Ok(file) if file.latest_segment().header.flag_done => Standing::In,
                        _ => Standing::Partly,
                    },
                }
            };
            changed |= standing != seat.standing;
            seat.standing = standing;
        }
        if changed {
            self.changed_at = world.now;
        }
        let waited = self.seats.iter().any(|s| s.standing.is_waited_for());
        let people = self
            .seats
            .iter()
            .enumerate()
            .any(|(i, s)| !self.controls[i].unwrap_or(s.control).is_computer());
        self.form.enable(AUTO_GENERATE, people && !waited);
        self.form
            .set_text(NEXT_YEAR, &(2401 + u32::from(self.turn)).to_string());
        self.form.set_text(SINCE, &since(world, self.changed_at));
    }

    fn outstanding(&self) -> usize {
        self.seats
            .iter()
            .filter(|s| s.standing.is_waited_for())
            .count()
    }

    fn generate(&mut self, years: u32, world: &mut World) -> Answer {
        if years > 1 {
            self.asked = Some(Asked::Years);
            let (turn, controls) = (self.turn.into(), self.controls.clone());
            let progress = Progress::new(world, &self.base, turn, years, controls);
            return Answer::Open(Box::new(progress));
        }
        if let Err(message) = next_year(world, &self.base, &self.controls) {
            return MessageBox::stop(message);
        }
        self.renew(world)
    }

    /// Reads the files anew after years were generated.
    fn renew(&mut self, world: &mut World) -> Answer {
        self.controls.fill(None);
        match HostDialog::new(world, &self.base) {
            Ok(fresh) => {
                self.seats = fresh.seats;
                self.turn = fresh.turn;
                self.look(world, true);
                Answer::Nothing
            }
            Err(message) => MessageBox::stop(message),
        }
    }

    /// Where the diamonds are: a column after the widest number.
    fn column(world: &World) -> i32 {
        LINE + 10 + Font::Arial8Bold.width(world.text(WIDEST_NUMBER))
    }

    fn seat_at(&self, at: Point) -> Option<usize> {
        if at.x < 6 || at.x > LINE + 6 || at.y < FIRST_ROW {
            return None;
        }
        let row = (at.y - FIRST_ROW) / (LINE + 4);
        let within = (at.y - FIRST_ROW) % (LINE + 4) < LINE + 1;
        let row = usize::try_from(row).ok()?;
        (row < self.seats.len() && within).then_some(row)
    }

    /// Who may play a seat: a person, the computer that was made for it, or the computer standing in
    /// for a person who is away.
    fn menu(&self, seat: usize, world: &World) -> Vec<Item> {
        let control = self.controls[seat].unwrap_or(self.seats[seat].control);
        let stand_in = matches!(
            control,
            Control::Computer {
                personality: Some(AiPersonality::Maid),
                ..
            }
        );
        let computer = control.is_computer() && !stand_in;
        let current = if !control.is_computer() {
            0
        } else if stand_in {
            2
        } else {
            1
        };
        (0..3u16)
            .map(|i| Item::Command {
                id: MENU_ITEM + i,
                text: world.text(HUMAN_CONTROLLED + i).to_string(),
                enabled: if i == 1 { computer } else { !computer },
                checked: usize::from(i) == current,
            })
            .collect()
    }

    fn draw_seats(&self, canvas: &mut Canvas, world: &World) {
        let font = Font::Arial8Bold;
        let x = Self::column(world);
        let mut y = FIRST_ROW;
        for (i, seat) in self.seats.iter().enumerate() {
            diamond(canvas, Rect::at(6, y, LINE + 1, LINE + 1), Color::BLUE);
            let number = world.text(NUMBER).replacen("%d", &(i + 1).to_string(), 1);
            canvas.text_right(x, y, &number, font, TEXT);
            let color = if seat.standing.is_waited_for() {
                Color::DARK_RED
            } else {
                Color::DARK_GREEN
            };
            let the = format!("The {}", seat.plural);
            let text = world.text(ARE).replacen("%s", &the, 1).replacen(
                "%s",
                world.text(seat.standing.text()),
                1,
            );
            canvas.text(x + 4, y, text.trim_end(), font, color);
            y += LINE + 4;
        }
    }
}

/// Why orders that are there do not count: the wrong year or game, or a damaged file.
fn standing_of_wrong(turn: &[u8], base: &str, player: usize, world: &World) -> Standing {
    let Some(orders) = world.files.read(&format!("{base}.x{}", player + 1)) else {
        return Standing::Out;
    };
    let (Ok(orders), Ok(turn)) = (StarsFile::decode(&orders), StarsFile::decode(turn)) else {
        return Standing::Corrupted;
    };
    let (orders, turn) = (
        &orders.latest_segment().header,
        &turn.latest_segment().header,
    );
    if orders.game_id != turn.game_id {
        Standing::OtherGame
    } else if orders.turn != turn.turn {
        Standing::OtherYear
    } else {
        Standing::Corrupted
    }
}

/// How long ago something was, as the dialog tells it.
fn since(world: &World, then: f64) -> String {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let seconds = ((world.now - then).max(0.0) / 1000.0) as u64;
    let (minutes, seconds) = (seconds / 60, seconds % 60);
    let (hours, minutes) = (minutes / 60, minutes % 60);
    let (days, hours) = (hours / 24, hours % 24);
    let (format, values): (u16, Vec<u64>) = if days > 0 {
        (SECONDS + 3, vec![days, hours, minutes, seconds])
    } else if hours > 0 {
        (SECONDS + 2, vec![hours, minutes, seconds])
    } else if minutes > 0 {
        (SECONDS + 1, vec![minutes, seconds])
    } else {
        (SECONDS, vec![seconds])
    };
    fill(world.text(format), &values)
}

/// Puts numbers into a format of the original with `%d` and `%02d` holes, in order.
fn fill(format: &str, values: &[u64]) -> String {
    let mut text = String::new();
    let mut values = values.iter();
    let mut rest = format;
    while let Some(at) = rest.find('%') {
        text.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        let value = values.next().copied().unwrap_or(0);
        if let Some(after) = after.strip_prefix("02d") {
            text.push_str(&format!("{value:02}"));
            rest = after;
        } else if let Some(after) = after.strip_prefix('d') {
            text.push_str(&value.to_string());
            rest = after;
        } else {
            text.push('%');
            rest = after;
        }
    }
    text.push_str(rest);
    text
}

impl Window for HostDialog {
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
        self.form.set_text(SINCE, &since(world, self.changed_at));
        self.draw_seats(canvas, world);
        self.form.draw(canvas);
        // The host's icon, which the template puts on a static control.
        let icon = self.form.controls.iter().find(|c| c.text.ends_with("Ico"));
        if let Some(control) = icon {
            let image = world.art.image(&Name::Text(control.text.clone()));
            let size = image.size;
            let place = Rect::at(control.area.left, control.area.top, size.width, size.height);
            canvas.image(&image, Rect::at(0, 0, size.width, size.height), place);
        }
    }

    fn handle(&mut self, input: &Input, world: &mut World) -> Answer {
        if input.event == Event::Tick {
            self.look(world, false);
        }
        if matches!(input.event, Event::Press(_)) {
            if let Some(seat) = self.seat_at(input.at) {
                let items = self.menu(seat, world);
                let width = Menu::open(items.clone(), Point::default()).area().width();
                self.asked = Some(Asked::Menu(seat));
                let at = Point::new(input.screen.x - width / 2, input.screen.y);
                return PopupMenu::answer(items, at);
            }
        }
        let Some(Act { id, .. }) = self.form.handle(input) else {
            return Answer::Nothing;
        };
        let corner = Point::new(input.screen.x - input.at.x, input.screen.y - input.at.y);
        match id {
            CANCEL => Answer::Close(Reply::Cancel),
            HELP => guide::open(world, Some(TOPIC)),
            GENERATE_NOW => {
                let years = match (input.mods.shift, input.mods.ctrl) {
                    (true, true) => 1000,
                    (false, true) => 100,
                    (true, false) => 10,
                    (false, false) => 1,
                };
                if years > 1 {
                    self.asked = Some(Asked::Generate(years));
                    return progress::question(world, years);
                }
                if self.outstanding() > 0 {
                    self.asked = Some(Asked::Generate(1));
                    return MessageBox::question(world.text(SURE_TO_GENERATE));
                }
                self.generate(1, world)
            }
            AUTO_GENERATE => self.generate(1, world),
            PASSWORD => {
                if world.is_locked(self.password) {
                    self.asked = Some(Asked::OldPassword(corner));
                    let asking = PasswordDialog::new(world, self.password, IN_MAIN_WINDOW);
                    return Answer::Open(Box::new(asking));
                }
                self.asked = Some(Asked::NewPassword);
                Answer::Open(Box::new(NewPasswordDialog::new(world, Some(corner))))
            }
            _ => Answer::Nothing,
        }
    }

    fn reply(&mut self, reply: Reply, world: &mut World) -> Answer {
        match (self.asked.take(), reply) {
            (Some(Asked::Menu(seat)), Reply::Number(id)) => {
                let control = match u16::try_from(id).unwrap_or(0).wrapping_sub(MENU_ITEM) {
                    0 => Control::Human,
                    1 => self.seats[seat].control,
                    _ => Control::Computer {
                        personality: Some(AiPersonality::Maid),
                        skill_bits: 0,
                    },
                };
                self.controls[seat] = Some(control);
                self.look(world, false);
                Answer::Nothing
            }
            (Some(Asked::Generate(years)), Reply::Yes) => self.generate(years, world),
            (Some(Asked::Years), Reply::Text(message)) => MessageBox::stop(message),
            (Some(Asked::Years), _) => self.renew(world),
            (Some(Asked::OldPassword(corner)), Reply::Ok) => {
                self.asked = Some(Asked::NewPassword);
                Answer::Open(Box::new(NewPasswordDialog::new(world, Some(corner))))
            }
            (Some(Asked::NewPassword), Reply::Text(password)) => {
                let salt = password::salt(&password);
                match set_host_password(world, &self.base, salt) {
                    Ok(()) => {
                        (self.password, world.password) = (salt, password);
                        Answer::Nothing
                    }
                    Err(message) => MessageBox::stop(message),
                }
            }
            _ => Answer::Nothing,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fill;

    #[test]
    fn numbers_fill_the_holes_of_a_format() {
        assert_eq!(fill("%d seconds", &[7]), "7 seconds");
        assert_eq!(fill("%d:%02d:%02d", &[1, 2, 3]), "1:02:03");
        assert_eq!(
            fill("%d days, %d:%02d:%02d", &[2, 0, 5, 9]),
            "2 days, 0:05:09"
        );
    }
}
