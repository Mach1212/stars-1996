//! The Ship & Starbase Designer: the player's designs, the hulls and components they can build,
//! and the making of a design out of them.

mod catalog;
mod drop;
mod panel;

use stars_core::components::{hull as hull_of, slot, Hull};
use stars_core::design::{copied_name, ShipDesign, MAX_NAME};
use stars_core::parts::{availability, picture_cell, Builder, Part};
use stars_core::race::{lrt, Prt};
use stars_core::save::design_record;
use stars_core::startup::FIRST_STARBASE_SLOT;
use stars_formats::resources::art::{hull_picture, Cell};
use stars_formats::{LogRecord, ShipDesignChange};

use self::catalog::Listed;
use self::drop::{Carried, Outcome, Source, Target};
use self::panel::Choice;
use crate::art::pointer;
use crate::game::Game;
use crate::gfx::{Canvas, Font, Point, Rect, Size};
use crate::guide;
use crate::hull::{
    draw_slots, picture, plaque, plaque_corner, properties, slot_areas, Shown, SlotLook, Whose,
};
use crate::input::{Button, Event, Input, Key};
use crate::tutorial::{Deed, DesignerAction, DesignerList, DesignerState, DesignerView, Dialog};

use crate::win::form::{plain_item, Item, CANCEL, HELP, OK};
use crate::win::look::{group_frame, triangle_button, Arrow, FACE, HILITE, TEXT};
use crate::win::message::{Buttons, Icon, MessageBox};
use crate::win::popup::Popup;
use crate::win::text::{fill, lines};
use crate::win::{Act, Answer, Form, Reply, What, Window};
use crate::world::World;

pub use self::catalog::own_designs;

const TEMPLATE: u16 = 92;
const PARTS: u16 = 2060;
const SHIPS: u16 = 2064;
const STARBASES: u16 = 2065;
const EXISTING: u16 = 2066;
const HULLS: u16 = 2067;
const ENEMY: u16 = 2068;
const COMPONENTS: u16 = 2069;
const COPY: u16 = 2070;
const DELETE: u16 = 2071;
const EDIT: u16 = 2072;
const CHOICE: u16 = 2074;
const NAME: u16 = 2075;
const BROWSER_TOPIC: u32 = 1066;
const EDITOR_TOPIC: u32 = 3039;

const DONE: u16 = 0x2d2;
const CANCEL_TEXT: u16 = 0x2d3;
const DESIGN: u16 = 0x2d4;
const VIEW: u16 = 0x2d5;
const DELETE_DESIGN: u16 = 0x2d6;
const WORK_DONE: u16 = 0x2d7;
const NO_ENGINES: u16 = 0x0f0;
const CANT_COPY: u16 = 0x503;
const ONLY_MINI_COLONIZER: u16 = 0x108;
const ONLY_COLONIZER: u16 = 0x109;
const ONLY_UNARMED: u16 = 0x182;
/// The questions before a delete: with ships and some queued, with some queued, with ships;
/// those of starbases three further on.
const DELETE_QUESTIONS: u16 = 0x265;

/// The client of the dialog, as the original makes it at 800 by 600 and above.
const WIDTH: i32 = 610;
const HEIGHT: i32 = 492;
const PICTURE: Point = Point::new(WIDTH - 338, 6);
const GRID: Point = Point::new(WIDTH - 330, 32);
const SPIN: [Rect; 2] = [
    Rect::at(PICTURE.x + 21, PICTURE.y + 69, 14, 14),
    Rect::at(PICTURE.x + 35, PICTURE.y + 69, 14, 14),
];
const LIST_SIZE: Size = Size::new(240, 266);
const LIST_BROWSING: Point = Point::new(WIDTH - 256, 32);
const LIST_EDITING: Point = Point::new(16, 32);
const CHOICE_BROWSING: Rect = Rect::at(WIDTH - 264, 8, 240, 20);
const CHOICE_EDITING: Rect = Rect::at(16, 8, 240, 20);
const NAME_FIELD: Rect = Rect::at(WIDTH - 264, 8, 240, 21);
const BUTTON: Size = Size::new(60, 21);
const BUTTONS_TOP: i32 = HEIGHT - 27;
/// Where the cost of a component and that of the design begin, below the list.
const INFO_TOP: i32 = 340;
const SUMMARY: Rect = Rect::new(8, INFO_TOP, 264, HEIGHT - 8);
const PROPERTIES: Rect = Rect::new(WIDTH - 324, INFO_TOP, WIDTH - 4, HEIGHT - 32);
/// How long a name may be on the screen, in Arial 8.
const NAME_WIDTH: i32 = 160;
/// The arrows under the picture step again after this long, and then at this pace.
const FIRST_STEP: f64 = 240.0;
const STEP: f64 = 80.0;
/// The picture of a part in its list, and how high an item is.
const PART_PICTURE: i32 = 64;
const ITEM: i32 = 66;
/// A pop-up with a few words is this wide.
const WORDS_WIDTH: i32 = 180;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum View {
    Existing,
    Hulls,
    Enemy,
    Components,
}

impl View {
    const ALL: [(u16, Self); 4] = [
        (EXISTING, Self::Existing),
        (HULLS, Self::Hulls),
        (ENEMY, Self::Enemy),
        (COMPONENTS, Self::Components),
    ];

    fn radio(self) -> u16 {
        Self::ALL
            .iter()
            .find(|(_, view)| *view == self)
            .map_or(EXISTING, |(id, _)| *id)
    }
}

/// What the lower left panel is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Selection {
    Nothing,
    Part(usize),
    Slot(usize),
}

/// A design being made.
struct Editing {
    design: ShipDesign,
    slot: usize,
    /// Copy made it, so Cancel frees its slot again.
    copied: bool,
}

/// A component on its way across the window.
struct Drag {
    carried: Carried,
    cell: Cell,
    /// Where it was taken hold of, from the corner of its picture.
    grab: Point,
    at: Point,
}

pub struct Designer {
    form: Form,
    view: View,
    starbase: bool,
    listed: Listed,
    shown: Option<(ShipDesign, Whose)>,
    editing: Option<Editing>,
    selection: Selection,
    parts: Vec<Part>,
    drag: Option<Drag>,
    /// Which arrow under the picture is held, whether the pointer is still on it, and when it
    /// steps again.
    spin: Option<(usize, bool, f64)>,
    /// The design slot a question about deleting is open for.
    asking: Option<usize>,
}

impl Designer {
    /// Nothing without a game.
    #[must_use]
    pub fn new(world: &World) -> Option<Self> {
        let session = world.session.as_ref()?;
        let mut form = Form::new(&world.art.pack().dialog(TEMPLATE).ok()?);
        form.size = Size::new(WIDTH, HEIGHT);
        let list = form.list_mut(PARTS);
        list.line = ITEM;
        list.owner_drawn = true;
        form.get_mut(CHOICE).area = CHOICE_BROWSING;
        form.get_mut(NAME).area = NAME_FIELD;
        form.limit(NAME, MAX_NAME);
        for (id, x) in [(OK, WIDTH - 198), (CANCEL, WIDTH - 132), (HELP, WIDTH - 66)] {
            form.get_mut(id).area = Rect::at(x, BUTTONS_TOP, BUTTON.width, BUTTON.height);
        }
        form.check(SHIPS, true);
        form.check(EXISTING, true);
        let mut designer = Self {
            form,
            view: View::Existing,
            starbase: false,
            listed: Listed::Designs(Vec::new()),
            shown: None,
            editing: None,
            selection: Selection::Nothing,
            parts: Vec::new(),
            drag: None,
            spin: None,
            asking: None,
        };
        designer.show_face(world);
        designer.fill_parts(&session.game, None);
        designer.restart(world, View::Existing, 0);
        designer.form.focus(CANCEL);
        Some(designer)
    }

    /// Shows the controls of the browser or of the editor, and puts them where they go.
    fn show_face(&mut self, world: &World) {
        let editing = self.editing.is_some();
        let form = &mut self.form;
        for id in [SHIPS, STARBASES, COPY, DELETE, EDIT] {
            form.show(id, !editing);
        }
        for (id, _) in View::ALL {
            form.show(id, !editing);
        }
        form.show(OK, editing);
        form.show(NAME, editing);
        let leave = if editing { CANCEL_TEXT } else { DONE };
        form.set_text(CANCEL, world.text(leave));
        let (list, choice) = if editing {
            (LIST_EDITING, CHOICE_EDITING)
        } else {
            let mut choice = CHOICE_BROWSING;
            if self.view == View::Components {
                choice = choice.shift(8, 0);
            }
            (LIST_BROWSING, choice)
        };
        form.get_mut(PARTS).area = Rect::at(list.x, list.y, LIST_SIZE.width, LIST_SIZE.height);
        form.get_mut(CHOICE).area = choice;
        form.show(PARTS, editing || self.view == View::Components);
    }

    /// Fills the dropdown for a view and takes up its n-th entry, as the original does whenever it
    /// comes back to the browser.
    fn restart(&mut self, world: &World, view: View, n: usize) {
        let Some(game) = world.session.as_ref().map(|s| &s.game) else {
            return;
        };
        self.view = view;
        self.form.check(view.radio(), true);
        self.listed = match view {
            View::Existing => Listed::Designs(catalog::own_designs(game, self.starbase)),
            View::Hulls => Listed::Hulls(catalog::hulls(game, self.starbase)),
            View::Enemy => Listed::Enemy(catalog::enemy_designs(game, self.starbase)),
            View::Components => Listed::Categories,
        };
        self.fill_choice(world, game, n);
        self.show_face(world);
        self.choose(world, n);
    }

    /// Puts the names into the dropdown, which drops as far as they go, to 32 of them.
    fn fill_choice(&mut self, world: &World, game: &Game, n: usize) {
        let names = self.listed.names(world, game, self.starbase);
        let count = i32::try_from(names.len()).unwrap_or(32).min(32);
        let line = Font::Arial8.height() - 1;
        self.form.drop_height(CHOICE, (count + 1) * line + 8);
        self.form.fill(CHOICE, names, Some(n));
    }

    fn fill_parts(&mut self, game: &Game, category: Option<usize>) {
        self.parts = catalog::parts(game, self.starbase, category);
        let names = self.parts.iter().map(|p| p.name.to_string()).collect();
        self.form.fill(PARTS, names, None);
    }

    /// Takes up what the dropdown has chosen.
    fn choose(&mut self, world: &World, n: usize) {
        let Some(game) = world.session.as_ref().map(|s| &s.game) else {
            return;
        };
        self.selection = Selection::Nothing;
        if self.view == View::Components || self.editing.is_some() {
            self.fill_parts(game, Some(n));
            if self.editing.is_some() {
                return;
            }
        }
        self.shown = self.listed.design(game, n);
        self.enable_buttons(game, n);
    }

    /// Copy wants a free slot and a design or hull to copy; Edit and Delete one of the player's
    /// own designs, Edit one without ships. An Alternate Reality race keeps its first starbase.
    fn enable_buttons(&mut self, game: &Game, n: usize) {
        let any = self.shown.is_some();
        let free = catalog::free_slot(game, self.starbase).is_some();
        let own = matches!(self.listed, Listed::Designs(_)) && any;
        let proto = self.starbase && game.player().race.prt() == Some(Prt::Ar);
        let mut edit = false;
        if let Listed::Designs(slots) = &self.listed {
            if let Some(slot) = slots.get(n) {
                let (queued, progress) = queued(game, *slot);
                let exist = game.state.ships_of(game.me, *slot);
                edit = exist == 0 && !(queued > 0 && progress) && (!proto || n > 0);
            }
        }
        self.form
            .enable(COPY, free && any && self.view != View::Components);
        self.form.enable(DELETE, own && (!proto || n > 0));
        self.form.enable(EDIT, own && edit);
    }

    fn chosen(&self) -> Option<usize> {
        self.form.selected(CHOICE)
    }

    /// The design on the grid: the one being made, or the one shown.
    fn design(&self) -> Option<(&ShipDesign, Whose)> {
        match (&self.editing, &self.shown) {
            (Some(editing), _) => Some((&editing.design, Whose::Mine)),
            (None, Some((design, whose))) => Some((design, *whose)),
            (None, None) => None,
        }
    }

    fn slots(&self) -> Vec<Rect> {
        self.design()
            .and_then(|(design, _)| design.hull())
            .map_or_else(Vec::new, |hull| slot_areas(hull, GRID))
    }

    /// Writes a design into its slot, or takes it away, through the game, as the host will.
    fn give(game: &mut Game, slot: usize, design: Option<&ShipDesign>) {
        let starbase = slot >= usize::from(FIRST_STARBASE_SLOT);
        let number = if starbase {
            slot - usize::from(FIRST_STARBASE_SLOT)
        } else {
            slot
        };
        let record = design.map(|design| {
            let regenerating = game.player().race.has_lrt(lrt::REGENERATING_SHIELDS);
            let mut design = design.clone();
            design.stored_armor =
                u16::try_from(design.armor(regenerating).unwrap_or(0)).unwrap_or(u16::MAX);
            design.built = 0;
            design_record(&design, u8::try_from(number).unwrap_or(0), starbase, 0)
        });
        let change = ShipDesignChange {
            mode: u8::from(record.is_some()),
            player: u8::try_from(game.me).unwrap_or(0),
            design_index: u8::try_from(slot).unwrap_or(0),
            header_high: 0,
            design: record,
        };
        if let Ok(order) = LogRecord::ship_design(&change) {
            game.give(order);
        }
    }

    /// What the tutorial is told of the designer before it lets Copy, Edit or Delete go ahead.
    fn state(&self, game: &Game) -> DesignerState {
        DesignerState {
            starbase: self.starbase,
            hulls: self.view == View::Hulls,
            chosen: self.chosen().unwrap_or(0),
            designs: catalog::own_designs(game, false).len(),
            starbases: catalog::own_designs(game, true).len(),
        }
    }

    /// The tutorial's objection to a thing the designer is asked to do, if it has one.
    fn refused(&self, world: &World, action: DesignerAction) -> Option<Answer> {
        let game = &world.session.as_ref()?.game;
        let turn = game.state.turn;
        let text = world
            .tutorial
            .designer_allows(turn, action, &self.state(game))
            .err()?;
        Some(
            MessageBox::new(world.text(text), Buttons::Ok)
                .with_icon(Icon::Hand)
                .open(),
        )
    }

    /// Copies the chosen design or hull into a free slot and goes on to edit it.
    fn copy(&mut self, world: &mut World) -> Answer {
        if let Some(refused) = self.refused(world, DesignerAction::Copy) {
            return refused;
        }
        let Some(game) = world.session.as_ref().map(|s| &s.game) else {
            return Answer::Nothing;
        };
        let (Some(n), Some(slot)) = (self.chosen(), catalog::free_slot(game, self.starbase)) else {
            return Answer::Nothing;
        };
        let Some((mut design, whose)) = self.listed.design(game, n) else {
            return Answer::Nothing;
        };
        let who = Builder::player(game.player());
        let foreign = whose != Whose::Mine || design.gift;
        if foreign && whose != Whose::Hull {
            let (category, item) = if self.starbase {
                (slot::SB_HULL, design.hull_id - 32)
            } else {
                (slot::HULL, design.hull_id)
            };
            let item = usize::try_from(item).unwrap_or(usize::MAX);
            if !availability(&who, category, item).is_available() {
                return MessageBox::new(world.text(CANT_COPY), Buttons::Ok)
                    .with_icon(Icon::Hand)
                    .open();
            }
            design.gift = false;
            for fitted in &mut design.slots {
                let item = usize::from(fitted.item);
                if fitted.count > 0 && !availability(&who, fitted.category, item).is_available() {
                    fitted.count = 0;
                }
            }
        } else if whose == Whose::Mine {
            design.name = copied_name(&design.name);
        }
        design.designed = game.state.turn;
        design.built = 0;
        design.obsolete = false;
        if let Some(session) = &mut world.session {
            Self::give(&mut session.game, slot, Some(&design));
        }
        let Some(game) = world.session.as_ref().map(|s| &s.game) else {
            return Answer::Nothing;
        };
        self.view = View::Existing;
        self.form.check(EXISTING, true);
        self.listed = Listed::Designs(catalog::own_designs(game, self.starbase));
        let index = match &self.listed {
            Listed::Designs(slots) => slots.iter().position(|s| *s == slot).unwrap_or(0),
            _ => 0,
        };
        self.fill_choice(world, game, index);
        self.form.enable(EDIT, true);
        self.start_editing(world, design, slot, true);
        Answer::Nothing
    }

    /// Opens the chosen design for changes.
    fn edit(&mut self, world: &mut World) -> Answer {
        if let Some(refused) = self.refused(world, DesignerAction::Edit) {
            return refused;
        }
        let Some(game) = world.session.as_ref().map(|s| &s.game) else {
            return Answer::Nothing;
        };
        let (Listed::Designs(slots), Some(n)) = (&self.listed, self.chosen()) else {
            return Answer::Nothing;
        };
        let Some(slot) = slots.get(n).copied() else {
            return Answer::Nothing;
        };
        let proto = self.starbase && game.player().race.prt() == Some(Prt::Ar);
        if proto && slot == usize::from(FIRST_STARBASE_SLOT) {
            return Answer::Nothing;
        }
        let Some(design) = game.designs().get(slot).cloned() else {
            return Answer::Nothing;
        };
        self.start_editing(world, design, slot, false);
        Answer::Nothing
    }

    fn start_editing(&mut self, world: &World, design: ShipDesign, slot: usize, copied: bool) {
        let Some(game) = world.session.as_ref().map(|s| &s.game) else {
            return;
        };
        self.form.set_text(NAME, &design.name);
        self.editing = Some(Editing {
            design,
            slot,
            copied,
        });
        self.selection = Selection::Nothing;
        self.fill_parts(game, None);
        self.listed = Listed::Categories;
        self.fill_choice(world, game, 0);
        self.show_face(world);
    }

    /// Keeps the design being made, if it has an engine when it needs one, and is what the tutorial
    /// asked for while it runs.
    fn accept(&mut self, world: &mut World) -> Answer {
        let Some(editing) = &mut self.editing else {
            return Answer::Nothing;
        };
        let engine = editing.design.slots.first().is_some_and(|s| s.count > 0);
        if !self.starbase && !engine {
            return MessageBox::new(world.text(NO_ENGINES), Buttons::Ok)
                .with_icon(Icon::Hand)
                .open();
        }
        let turn = world.session.as_ref().map_or(0, |s| s.game.state.turn);
        let name = self.form.text(NAME);
        let asked = world
            .tutorial
            .design_accepted(turn, &editing.design, &name, &world.art);
        if let Err(text) = asked {
            return MessageBox::new(world.text(text), Buttons::Ok)
                .with_icon(Icon::Hand)
                .open();
        }
        editing.design.name = name;
        let slot = editing.slot;
        if let Some(session) = &mut world.session {
            Self::give(&mut session.game, slot, Some(&editing.design));
        }
        self.leave_editor(world, Some(slot))
    }

    /// Back to the browser, at the design that was kept, or at the first one.
    fn leave_editor(&mut self, world: &mut World, kept: Option<usize>) -> Answer {
        let Some(editing) = self.editing.take() else {
            return Answer::Nothing;
        };
        if let Some(session) = &mut world.session {
            if kept.is_none() && editing.copied {
                Self::give(&mut session.game, editing.slot, None);
            }
        }
        let n = match (kept, &world.session) {
            (Some(slot), Some(session)) => {
                let own = catalog::own_designs(&session.game, self.starbase);
                own.iter().position(|s| *s == slot).unwrap_or(0)
            }
            _ => 0,
        };
        self.restart(world, View::Existing, n);
        Answer::Nothing
    }

    /// Takes the chosen design away, after asking when ships of it exist or are being built.
    fn delete(&mut self, world: &mut World) -> Answer {
        if let Some(refused) = self.refused(world, DesignerAction::Delete) {
            return refused;
        }
        let Some(game) = world.session.as_ref().map(|s| &s.game) else {
            return Answer::Nothing;
        };
        let (Listed::Designs(slots), Some(n)) = (&self.listed, self.chosen()) else {
            return Answer::Nothing;
        };
        let Some(slot) = slots.get(n).copied() else {
            return Answer::Nothing;
        };
        let proto = self.starbase && game.player().race.prt() == Some(Prt::Ar);
        if proto && n == 0 {
            return Answer::Nothing;
        }
        let Some(design) = game.designs().get(slot) else {
            return Answer::Nothing;
        };
        let exist = game.state.ships_of(game.me, slot);
        let (in_queues, progress) = queued(game, slot);
        if exist == 0 && in_queues == 0 {
            self.remove(world, slot);
            return Answer::Nothing;
        }
        let kind = DELETE_QUESTIONS + if self.starbase { 3 } else { 0 };
        let plural = |count: u32| if count == 1 { "" } else { "s" };
        let work = if progress { world.text(WORK_DONE) } else { "" };
        let name = &design.name;
        let question = if exist > 0 && in_queues > 0 {
            fill(
                world.text(kind),
                &[&exist, name, &plural(exist), &in_queues, &work],
            )
        } else if in_queues > 0 {
            fill(
                world.text(kind + 1),
                &[&in_queues, name, &plural(in_queues), &work],
            )
        } else {
            fill(world.text(kind + 2), &[&exist, name, &plural(exist)])
        };
        self.asking = Some(slot);
        MessageBox::new(question, Buttons::YesNo)
            .titled(world.text(DELETE_DESIGN))
            .with_icon(Icon::Question)
            .open()
    }

    fn remove(&mut self, world: &mut World, slot: usize) {
        if let Some(session) = &mut world.session {
            Self::give(&mut session.game, slot, None);
        }
        self.restart(world, View::Existing, 0);
    }

    /// Steps the picture to the next or the previous of its hull's four.
    fn step_picture(&mut self, direction: i32) {
        let Some(editing) = &mut self.editing else {
            return;
        };
        let current = u16::from(editing.design.picture);
        let variant = (i32::from(current % 4) + 4 + direction) % 4;
        let next = hull_picture(current, u8::try_from(variant).unwrap_or(0));
        editing.design.picture = u8::try_from(next).unwrap_or(0);
    }

    /// The item of the parts list under a point, and whether its picture is.
    fn part_at(&self, at: Point) -> Option<(usize, bool)> {
        let control = self.form.get(PARTS);
        if !control.visible || !control.area.grow(-1, -1).contains(at) {
            return None;
        }
        let list = self.form.list(PARTS);
        let line = (at.y - control.area.top - 1) / ITEM;
        let index = usize::try_from(list.scroll.at + line).ok()?;
        let on_picture = at.x - control.area.left - 1 < PART_PICTURE;
        (index < self.parts.len()).then_some((index, on_picture))
    }

    /// Where the picture of an item of the parts list is.
    fn part_picture(&self, index: usize) -> Rect {
        let area = self.form.get(PARTS).area;
        let list = self.form.list(PARTS);
        let line = i32::try_from(index).unwrap_or(0) - list.scroll.at;
        Rect::at(
            area.left + 1 + 2,
            area.top + 1 + line * ITEM + 1,
            PART_PICTURE,
            PART_PICTURE,
        )
    }

    /// A press on the window itself: the arrows under the picture, a slot, or the picture of a
    /// part in the list.
    fn press(&mut self, input: &Input, button: Button, world: &World) -> Option<Answer> {
        let at = input.at;
        if let Some((index, on_picture)) = self.part_at(at) {
            let right = button == Button::Right;
            if !on_picture || !(right || self.editing.is_some()) {
                return None;
            }
            self.form.focus(PARTS);
            let list = self.form.list_mut(PARTS);
            list.selected = Some(index);
            let part = *self.parts.get(index)?;
            self.selection = Selection::Part(index);
            if right || self.editing.is_none() {
                return Some(component_popup(part, input.screen));
            }
            if let Some(words) = self.refusal(world, part) {
                return Some(words_popup(words, input.screen));
            }
            let carried = Carried {
                category: part.category,
                item: u8::try_from(part.item).unwrap_or(0),
                count: 1,
                from: Source::List,
            };
            let corner = self.part_picture(index);
            self.take(
                carried,
                part,
                Point::new(at.x - corner.left, at.y - corner.top),
                at,
            );
            return Some(Answer::Nothing);
        }
        if button != Button::Left {
            return self.press_slot(input, true);
        }
        if self.editing.is_some() {
            if let Some(i) = SPIN.iter().position(|area| area.contains(at)) {
                self.step_picture(if i == 0 { -1 } else { 1 });
                self.spin = Some((i, true, input.now + FIRST_STEP));
                return Some(Answer::Nothing);
            }
        }
        self.press_slot(input, false)
    }

    /// Three parts go only on some hulls, and the list says so instead of letting them go.
    fn refusal(&self, world: &World, part: Part) -> Option<String> {
        let hull_id = self.editing.as_ref()?.design.hull_id;
        let text = match (part.category, part.item) {
            (slot::ENGINE, 0) if hull_id != 14 => ONLY_MINI_COLONIZER,
            (slot::SPECIAL_M, 1) if hull_id != 15 => ONLY_COLONIZER,
            (slot::SPECIAL_E, 0) if hull_of(hull_id).is_some_and(Hull::can_attack) => ONLY_UNARMED,
            _ => return None,
        };
        Some(world.text(text).to_string())
    }

    fn press_slot(&mut self, input: &Input, right: bool) -> Option<Answer> {
        if self.view == View::Components && self.editing.is_none() {
            return None;
        }
        let i = self
            .slots()
            .iter()
            .position(|area| area.contains(input.at))?;
        let (design, _) = self.design()?;
        let fitted = design.slots.get(i).copied()?;
        self.selection = Selection::Slot(i);
        if fitted.count == 0 {
            return Some(Answer::Nothing);
        }
        let part = stars_core::design::slot_part(&fitted)?;
        if right {
            return Some(component_popup(part, input.screen));
        }
        if self.editing.is_none() {
            return Some(Answer::Nothing);
        }
        let carried = Carried {
            category: fitted.category,
            item: fitted.item,
            count: fitted.count,
            from: Source::Slot(i),
        };
        let corner = self.slots()[i];
        let grab = Point::new(input.at.x - corner.left, input.at.y - corner.top);
        self.take(carried, part, grab, input.at);
        Some(Answer::Nothing)
    }

    fn take(&mut self, carried: Carried, part: Part, grab: Point, at: Point) {
        if let Some(cell) = picture_cell(part.category, part.picture, 0) {
            self.drag = Some(Drag {
                carried,
                cell,
                grab,
                at,
            });
        }
    }

    /// What letting go here would do.
    fn outcome(&self, drag: &Drag, at: Point) -> Option<Outcome> {
        let target = drop::target(&self.slots(), at, WIDTH);
        let editing = self.editing.as_ref()?;
        let hull = editing.design.hull()?;
        let mut design = editing.design.clone();
        Some(drop::drop(&mut design, hull, drag.carried, target, false))
    }

    fn let_go(&mut self, drag: Drag, input: &Input) {
        let target = drop::target(&self.slots(), input.at, WIDTH);
        let carried = drag.carried.with_mods(input.mods);
        let Some(editing) = &mut self.editing else {
            return;
        };
        let Some(hull) = editing.design.hull() else {
            return;
        };
        match drop::drop(&mut editing.design, hull, carried, target, true) {
            Outcome::Placed => {
                if let Target::Slot(i) = target {
                    self.selection = Selection::Slot(i);
                }
            }
            Outcome::Removed => {
                if let Source::Slot(i) = carried.from {
                    self.selection = Selection::Slot(i);
                }
            }
            Outcome::Same | Outcome::Refused | Outcome::Nothing => {}
        }
    }

    /// The design's name as the field has it, cut to what fits on the screen.
    fn rename(&mut self) {
        let mut name = self.form.text(NAME);
        let too_long = |name: &str| Font::Arial8.width(name) > NAME_WIDTH;
        if too_long(&name) {
            while too_long(&name) {
                name.pop();
            }
            self.form.set_text(NAME, &name);
        }
        if let Some(editing) = &mut self.editing {
            editing.design.name = name;
        }
    }

    fn act(&mut self, act: Act, world: &mut World) -> Answer {
        match (act.id, act.what) {
            (CANCEL, _) if self.editing.is_some() => {
                if let Some(refused) = self.refused(world, DesignerAction::CancelEdit) {
                    return refused;
                }
                self.leave_editor(world, None)
            }
            (CANCEL, _) => Answer::Close(Reply::Ok),
            (OK, _) => self.accept(world),
            (HELP, _) => {
                let topic = if self.editing.is_some() {
                    EDITOR_TOPIC
                } else {
                    BROWSER_TOPIC
                };
                guide::open(world, Some(topic))
            }
            (SHIPS | STARBASES, What::Clicked) => {
                self.starbase = act.id == STARBASES;
                if let Some(game) = world.session.as_ref().map(|s| &s.game) {
                    self.fill_parts(game, None);
                }
                let view = self.view;
                self.restart(world, view, 0);
                Answer::Nothing
            }
            (EXISTING | HULLS | ENEMY | COMPONENTS, What::Clicked) => {
                let view = View::ALL
                    .iter()
                    .find(|(id, _)| *id == act.id)
                    .map_or(View::Existing, |(_, view)| *view);
                self.restart(world, view, 0);
                Answer::Nothing
            }
            (COPY, What::Clicked) => self.copy(world),
            (DELETE, What::Clicked) => self.delete(world),
            (EDIT, What::Clicked) => self.edit(world),
            (CHOICE, What::Changed) => {
                if let Some(n) = self.chosen() {
                    self.choose(world, n);
                }
                Answer::Nothing
            }
            (PARTS, What::Changed) => {
                if let Some(index) = self.form.selected(PARTS) {
                    self.selection = Selection::Part(index);
                }
                Answer::Nothing
            }
            (NAME, What::Changed) => {
                self.rename();
                Answer::Nothing
            }
            _ => Answer::Nothing,
        }
    }

    fn draw_browser(&self, canvas: &mut Canvas, world: &World) {
        let frame = |canvas: &mut Canvas, first: u16, last: u16, title: u16| {
            let (first, last) = (self.form.get(first).area, self.form.get(last).area);
            let around = Rect::new(first.left, first.top, last.right, last.bottom);
            let high = Font::Arial8.height();
            let around = around.grow(high, high / 2);
            group_frame(canvas, around, world.text(title), Font::Arial8Bold);
        };
        frame(canvas, SHIPS, STARBASES, DESIGN);
        frame(canvas, EXISTING, COMPONENTS, VIEW);
    }

    fn draw_design(&self, canvas: &mut Canvas, world: &World) {
        let Some(game) = world.session.as_ref().map(|s| &s.game) else {
            return;
        };
        let Some((design, whose)) = self.design() else {
            return;
        };
        if self.view == View::Components && self.editing.is_none() {
            return;
        }
        picture(canvas, &world.art, PICTURE, u16::from(design.picture), true);
        if self.editing.is_some() {
            for (i, area) in SPIN.iter().enumerate() {
                let arrow = if i == 0 { Arrow::Left } else { Arrow::Right };
                let down = self.spin.is_some_and(|(held, on, _)| held == i && on);
                triangle_button(canvas, *area, arrow, down);
            }
        }
        let look = SlotLook {
            editing: self.editing.is_some(),
            selected: match self.selection {
                Selection::Slot(i) => Some(i),
                _ => None,
            },
        };
        draw_slots(canvas, world, design, GRID, look);
        if let (View::Existing, None, Listed::Designs(slots)) =
            (self.view, &self.editing, &self.listed)
        {
            if let Some(slot) = self.chosen().and_then(|n| slots.get(n)) {
                let exist = game.state.ships_of(game.me, *slot);
                let built = design.built.max(exist);
                plaque(canvas, world, plaque_corner(GRID), exist, built);
            }
        }
        let shown = Shown {
            design,
            whose,
            damage: None,
        };
        let mut area = PROPERTIES;
        if self.starbase {
            area.top += Font::Arial8.height();
        }
        properties(canvas, world, shown, area, false);
    }

    fn draw_summary(&self, canvas: &mut Canvas, world: &World) {
        let Some(game) = world.session.as_ref().map(|s| &s.game) else {
            return;
        };
        let choice = match self.selection {
            Selection::Nothing => return,
            Selection::Part(index) => {
                let Some(part) = self.parts.get(index) else {
                    return;
                };
                Choice::Part {
                    part: *part,
                    count: 1,
                }
            }
            Selection::Slot(i) => {
                let Some((design, _)) = self.design() else {
                    return;
                };
                let (Some(hull), Some(fitted)) = (design.hull(), design.slots.get(i)) else {
                    return;
                };
                match stars_core::design::slot_part(fitted).filter(|_| fitted.count > 0) {
                    Some(part) => Choice::Part {
                        part,
                        count: i32::from(fitted.count),
                    },
                    None => Choice::Empty {
                        allowed: hull.slots[i].allowed,
                        capacity: hull.slots[i].capacity,
                    },
                }
            }
        };
        panel::draw(canvas, world, game, choice, SUMMARY, self.starbase);
    }

    fn draw_drag(&self, canvas: &mut Canvas, world: &World) {
        if let Some(drag) = &self.drag {
            let corner = Point::new(drag.at.x - drag.grab.x, drag.at.y - drag.grab.y);
            let to = Rect::at(corner.x, corner.y, PART_PICTURE, PART_PICTURE);
            world.art.draw(canvas, drag.cell, to);
        }
    }
}

/// How many ships of a design the player's planets are building, and whether any is begun.
fn queued(game: &Game, slot: usize) -> (u32, bool) {
    let (mut count, mut progress) = (0u32, false);
    for planet in game.own_planets().filter(|p| p.starbase) {
        for item in planet.queue.iter().filter(|q| q.ship) {
            if usize::from(item.item) == slot {
                count += u32::try_from(item.count).unwrap_or(0);
                progress |= item.completion != 0;
            }
        }
    }
    (count, progress)
}

/// A pop-up that tells of a component while the mouse button is held. It is the size the
/// original gives it; what it says is drawn by the component's own module.
fn component_popup(part: Part, pointer: Point) -> Answer {
    let line = Font::Arial8.height();
    let size = Size::new(344, Font::Arial10.height() + 72 + 12 * line + 6);
    let cell = picture_cell(part.category, part.picture, 0);
    let name = part.name;
    Popup::answer(pointer, size, FACE, move |canvas, world| {
        let top = Font::Arial10.height() + 5;
        if let Some(cell) = cell {
            world
                .art
                .draw(canvas, cell, Rect::at(5, top, PART_PICTURE, PART_PICTURE));
        }
        canvas.text(5, 3, name, Font::Arial10Bold, TEXT);
    })
}

/// A pop-up with a few words, wrapped to [`WORDS_WIDTH`].
fn words_popup(words: String, pointer: Point) -> Answer {
    let font = Font::Arial8;
    let lines = lines(&words, font, WORDS_WIDTH - 8);
    let widest = lines.iter().map(|l| font.width(l)).max().unwrap_or(0);
    let count = i32::try_from(lines.len()).unwrap_or(1);
    let size = Size::new(widest + 8 + 2, 2 + count * font.height() + 2 + 2);
    Popup::answer(pointer, size, FACE, move |canvas, _world| {
        for (i, line) in (0..).zip(&lines) {
            canvas.text(4, 2 + i * font.height(), line, font, TEXT);
        }
    })
}

impl Window for Designer {
    fn title(&self, world: &World) -> String {
        let dialog = world.art.pack().dialog(TEMPLATE);
        dialog.map_or_else(|_| String::new(), |d| d.caption)
    }

    fn size(&self) -> Size {
        self.form.size
    }

    fn draw(&mut self, canvas: &mut Canvas, world: &World) {
        if self.editing.is_none() {
            self.draw_browser(canvas, world);
        }
        self.draw_design(canvas, world);
        self.draw_summary(canvas, world);
        let focused = self.form.focused() == Some(PARTS);
        let parts = &self.parts;
        self.form.draw_items(canvas, &mut |canvas, item: &Item| {
            if item.list != PARTS {
                plain_item(canvas, item);
                return;
            }
            let dark = item.selected && focused;
            canvas.fill(item.area, if dark { TEXT } else { HILITE });
            let inner = item.area.grow(-2, -1);
            let cell = parts
                .get(item.index)
                .and_then(|p| picture_cell(p.category, p.picture, 0));
            if let Some(cell) = cell {
                let to = Rect::at(inner.left, inner.top, PART_PICTURE, PART_PICTURE);
                world.art.draw(canvas, cell, to);
            }
            let y = inner.top + PART_PICTURE / 2 - Font::Arial8.height() / 2;
            let color = if dark { HILITE } else { TEXT };
            canvas.text(inner.left + 66, y, item.text, Font::Dialog, color);
        });
        self.draw_drag(canvas, world);
    }

    fn handle(&mut self, input: &Input, world: &mut World) -> Answer {
        let answer = self.answer(input, world);
        self.tell_tutorial(world, matches!(answer, Answer::Close(_)));
        answer
    }

    fn reply(&mut self, reply: Reply, world: &mut World) -> Answer {
        if let Some(slot) = self.asking.take() {
            if reply == Reply::Yes {
                self.remove(world, slot);
            }
        }
        Answer::Nothing
    }

    fn pointer(&self, at: Point, _world: &World) -> Option<&'static str> {
        if let Some(drag) = &self.drag {
            return match self.outcome(drag, at)? {
                Outcome::Placed | Outcome::Same => None,
                Outcome::Removed if matches!(drag.carried.from, Source::Slot(_)) => {
                    Some(pointer::TRASH_CAN)
                }
                Outcome::Removed | Outcome::Refused | Outcome::Nothing => Some(pointer::NO_WAY),
            };
        }
        self.pointer_over(at)
    }
}

impl Designer {
    /// What the tutorial watches for: whether the designer is up, what it shows, and the parts of the
    /// design being made.
    fn tell_tutorial(&self, world: &mut World, closing: bool) {
        if closing {
            world.tutorial.did(Deed::Closed(Dialog::Designer));
            return;
        }
        let list = match (&self.editing, self.view) {
            (Some(_), _) => DesignerList::Editing,
            (None, View::Existing) => DesignerList::Existing,
            (None, View::Hulls) => DesignerList::Hulls,
            (None, View::Enemy) => DesignerList::Enemy,
            (None, View::Components) => DesignerList::Components,
        };
        let slots = self.editing.as_ref().map(|editing| {
            let slots = editing.design.slots.iter();
            slots.map(|s| (s.category, s.item, s.count)).collect()
        });
        world.tutorial.did(Deed::Opened(Dialog::Designer));
        world.tutorial.did(Deed::DesignerShows(DesignerView {
            list,
            starbase: self.starbase,
            chosen: self.chosen().unwrap_or(0),
            slots: slots.unwrap_or_default(),
        }));
    }

    fn answer(&mut self, input: &Input, world: &mut World) -> Answer {
        if let Some(drag) = &mut self.drag {
            match input.event {
                Event::Move => drag.at = input.at,
                Event::Release(_) => {
                    if let Some(drag) = self.drag.take() {
                        self.let_go(drag, input);
                    }
                }
                _ => {}
            }
            return Answer::Nothing;
        }
        if let Some((i, _, again)) = self.spin {
            match input.event {
                Event::Release(_) => self.spin = None,
                Event::Move | Event::Tick => {
                    let on = SPIN[i].contains(input.at);
                    let mut next = again;
                    if on && input.now >= again {
                        self.step_picture(if i == 0 { -1 } else { 1 });
                        next = input.now + STEP;
                    }
                    self.spin = Some((i, on, next));
                }
                _ => {}
            }
            return Answer::Nothing;
        }
        if let Event::Press(button) | Event::Double(button) = input.event {
            if self.form.dropped().is_none() {
                if let Some(answer) = self.press(input, button, world) {
                    return answer;
                }
            }
        }
        if input.event == Event::Key(Key::Enter) && self.editing.is_none() {
            let on_button = self
                .form
                .focused()
                .is_some_and(|id| matches!(id, OK | CANCEL | HELP | COPY | DELETE | EDIT));
            if !on_button {
                return Answer::Close(Reply::Ok);
            }
        }
        match self.form.handle(input) {
            Some(act) => self.act(act, world),
            None => Answer::Nothing,
        }
    }

    /// The pointer over the parts and the picture's arrows, when nothing is carried.
    fn pointer_over(&self, at: Point) -> Option<&'static str> {
        if self.editing.is_some() && SPIN.iter().any(|area| area.contains(at)) {
            return Some(pointer::HAND);
        }
        match self.part_at(at) {
            Some((_, true)) => Some(pointer::HAND),
            _ => None,
        }
    }
}
