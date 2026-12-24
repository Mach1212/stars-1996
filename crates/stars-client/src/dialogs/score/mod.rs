//! The score sheet of Report > Score: how every player stands, which victory conditions each meets,
//! and the years behind them as a graph. Switch goes from one sheet to the next.
//!
//! The figures are what the host told this player in the turn and history files. They are never
//! worked out here.

mod tables;
mod timeline;

use stars_core::score::PlayerScore;

use crate::art::pointer;
use crate::game::Game;
use crate::gfx::{Canvas, Color, Font, Point, Rect, Size};
use crate::guide;
use crate::input::{Event, Input};
use crate::win::form::{CANCEL, HELP};
use crate::win::look::TEXT;
use crate::win::{Act, Answer, Form, Reply, Window};
use crate::world::World;

const TEMPLATE: u16 = 102;
const TOPIC: u32 = 1109;
const SWITCH: u16 = 198;
/// `Player Scores`, `Victory Conditions` and `Progress Timeline`.
const TITLES: u16 = 0x4a9;
/// `Planets:` and the eight labels after it, which name the graphs too.
const LABELS: u16 = 0x1af;
/// Which figure the graph follows, as `STARS.INI` keeps it.
const GRAPH: &str = "ReportDefGraph";
const SCORE: usize = 7;
const PLACE: &str = "ScoreXDlg";

const FONT: Font = Font::Arial8Bold;
const LINE: i32 = FONT.height();
/// A row of the tables is half a line higher than what is written in it.
const ROW: i32 = LINE * 3 / 2;
/// Where the first row is, below the slanted names.
const TOP: i32 = 88;
const GRAY: Color = Color(127, 127, 127);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Sheet {
    #[default]
    Scores,
    Conditions,
    Timeline,
}

impl Sheet {
    const fn next(self) -> Self {
        match self {
            Self::Scores => Self::Conditions,
            Self::Conditions => Self::Timeline,
            Self::Timeline => Self::Scores,
        }
    }
}

pub struct ScoreWindow {
    form: Form,
    sheet: Sheet,
    graph: usize,
    /// How wide the column of labels is on the tables.
    labels: i32,
}

impl ScoreWindow {
    /// Nothing without a turn open.
    #[must_use]
    pub fn new(world: &World) -> Option<Self> {
        world.session.as_ref()?;
        let dialog = world.art.pack().dialog(TEMPLATE).ok()?;
        let mut window = Self {
            form: Form::new(&dialog),
            sheet: world.score_sheet,
            graph: world.settings.get(GRAPH).unwrap_or(SCORE).min(SCORE),
            labels: 0,
        };
        window.arrange(world);
        Some(window)
    }

    /// Makes the window as large as its sheet and spreads the buttons along its lower edge.
    fn arrange(&mut self, world: &World) {
        let players = world.session.as_ref().map(|s| s.game.state.players.len());
        let players = i32::try_from(players.unwrap_or(0)).unwrap_or(0).max(4);
        let high = 11 * ROW + TOP;
        (self.form.size, self.labels) = match self.sheet {
            Sheet::Scores => tables::scores_size(world, players, high),
            Sheet::Conditions => tables::conditions_size(world, players, high),
            Sheet::Timeline => (timeline::SIZE, 0),
        };
        let Size { width, height } = self.form.size;
        let button = self.form.get(CANCEL).area;
        let gap = (width - button.width() * 3) / 4;
        for (i, id) in (0..).zip([SWITCH, CANCEL, HELP]) {
            let left = gap + i * (gap + button.width());
            let top = height - 4 - button.height();
            self.form.get_mut(id).area = Rect::at(left, top, button.width(), button.height());
        }
    }
}

/// A player's figure by its place among [`LABELS`], but for the last, the rank.
fn figure(score: &PlayerScore, at: usize) -> i32 {
    match at {
        0 => score.planets,
        1 => score.starbases,
        2 => score.unarmed_ships,
        3 => score.escort_ships,
        4 => score.capital_ships,
        5 => score.tech_levels,
        6 => score.resources,
        _ => score.score,
    }
}

/// Gray for who is out of the game, blue for a winner.
fn color_of(game: &Game, player: usize) -> Color {
    let won = game.state.standings.get(player).is_some_and(|s| s.winner);
    match game.state.players[player].dead {
        true => GRAY,
        false if won => Color::BLUE,
        false => TEXT,
    }
}

impl Window for ScoreWindow {
    fn title(&self, world: &World) -> String {
        world.text(TITLES + self.sheet as u16).to_string()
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
        if let Some(session) = &world.session {
            match self.sheet {
                Sheet::Scores => tables::scores(canvas, world, &session.game, self.labels),
                Sheet::Conditions => tables::conditions(canvas, world, &session.game, self.labels),
                Sheet::Timeline => timeline::draw(canvas, world, &session.game, self.graph),
            }
        }
        self.form.draw(canvas);
    }

    fn handle(&mut self, input: &Input, world: &mut World) -> Answer {
        let on_title = self.sheet == Sheet::Timeline && timeline::on_title(input.at);
        if on_title && matches!(input.event, Event::Press(_)) {
            return timeline::choose(world, self.graph, input.screen);
        }
        let Some(Act { id, .. }) = self.form.handle(input) else {
            return Answer::Nothing;
        };
        match id {
            SWITCH => {
                // The corner stays as the size changes, and the window opens there the next time.
                let inside = Point::new(input.screen.x - input.at.x, input.screen.y - input.at.y);
                let (side, top, _) = self.frame().margins();
                world
                    .settings
                    .set_place(PLACE, Point::new(inside.x - side, inside.y - top));
                self.sheet = self.sheet.next();
                world.score_sheet = self.sheet;
                self.arrange(world);
                Answer::Nothing
            }
            CANCEL => Answer::Close(Reply::Ok),
            HELP => guide::open(world, Some(TOPIC)),
            _ => Answer::Nothing,
        }
    }

    fn reply(&mut self, reply: Reply, world: &mut World) -> Answer {
        if let Reply::Number(graph) = reply {
            self.graph = usize::try_from(graph).unwrap_or(SCORE);
            world.settings.set(GRAPH, self.graph);
        }
        Answer::Nothing
    }

    fn pointer(&self, at: Point, _world: &World) -> Option<&'static str> {
        let on_title = self.sheet == Sheet::Timeline && timeline::on_title(at);
        on_title.then_some(pointer::HAND)
    }
}
