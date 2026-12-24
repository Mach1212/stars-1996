//! What the player thinks of the others: friends, neutrals and enemies.

use stars_core::relations::{others, Relation};
use stars_formats::{LogRecord, Relations};

use crate::gfx::{Canvas, Font, Point, Rect, Size};
use crate::guide;
use crate::input::Input;
use crate::win::form::{CANCEL, HELP};
use crate::win::look::{group_frame, FACE};
use crate::win::{Answer, Form, Reply, Window};
use crate::world::World;

const TEMPLATE: u16 = 2008;
const TOPIC: u32 = 1083;
/// The original's name for where the dialog was left.
const PLACE: &str = "RelationsDlg";
const PLAYERS: u16 = 2003;
const FRIEND: u16 = 2005;
const NEUTRAL: u16 = 2004;
const ENEMY: u16 = 2006;
/// The title of the frame around the choices.
const RELATION: u16 = 0x377;
const CHOICES: [(u16, Relation); 3] = [
    (FRIEND, Relation::Friend),
    (NEUTRAL, Relation::Neutral),
    (ENEMY, Relation::Enemy),
];

pub struct RelationsDialog {
    form: Form,
    players: Vec<usize>,
    /// What the player thinks of each. It becomes an order as the dialog closes.
    toward: Vec<u8>,
    changed: bool,
}

impl RelationsDialog {
    /// Nothing when there is nobody else in the game.
    #[must_use]
    pub fn new(world: &World) -> Option<Self> {
        let game = &world.session.as_ref()?.game;
        let players = others(&game.state, game.me);
        let mut form = Form::new(&world.art.pack().dialog(TEMPLATE).ok()?);
        form.paper = FACE;
        let names = players.iter().map(|p| game.race_name(*p, false)).collect();
        form.fill(PLAYERS, names, Some(0));
        let mut toward = game.player().relations.clone();
        toward.resize(game.state.players.len(), 0);
        let mut dialog = Self {
            form,
            players,
            toward,
            changed: false,
        };
        dialog.show_choice();
        (!dialog.players.is_empty()).then_some(dialog)
    }

    fn selected(&self) -> Option<usize> {
        let selected = self.form.selected(PLAYERS)?;
        self.players.get(selected).copied()
    }

    fn show_choice(&mut self) {
        let Some(player) = self.selected() else {
            return;
        };
        let now = Relation::from_value(self.toward[player]);
        for (id, relation) in CHOICES {
            self.form.check(id, relation == now);
        }
    }
}

impl Window for RelationsDialog {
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
        let (first, last) = (self.form.get(FRIEND).area, self.form.get(ENEMY).area);
        let around = Rect::new(first.left, first.top, last.right, last.bottom).grow(14, 7);
        group_frame(canvas, around, world.text(RELATION), Font::Arial8Bold);
        self.form.draw(canvas);
    }

    fn handle(&mut self, input: &Input, world: &mut World) -> Answer {
        let Some(act) = self.form.handle(input) else {
            return Answer::Nothing;
        };
        match act.id {
            CANCEL => {
                let toward = std::mem::take(&mut self.toward);
                if let (true, Some(session)) = (self.changed, &mut world.session) {
                    let order = LogRecord::relations(&Relations { toward });
                    session.game.give(order);
                }
                return Answer::Close(Reply::Ok);
            }
            HELP => return guide::open(world, Some(TOPIC)),
            PLAYERS => self.show_choice(),
            id => {
                let choice = CHOICES.iter().find(|(choice, _)| *choice == id);
                if let (Some((_, relation)), Some(player)) = (choice, self.selected()) {
                    self.toward[player] = relation.value();
                    self.changed = true;
                }
            }
        }
        Answer::Nothing
    }
}
