//! What is selected on the map, in short.

mod fleet;
mod here;
mod planet;
mod popups;
mod thing;
mod things;

use stars_core::components::slot;
use stars_core::startup::FIRST_STARBASE_SLOT;
use stars_formats::resources::Name;
use stars_formats::{LogRecord, ThingParam};

use self::here::Here;
use self::planet::Layout;
pub use self::popups::{
    mineral_in_report as report_mineral_note, planet as people_note, ships as ships_note,
};
use self::things::Thing;
use super::messages::fill;
use super::messages::marks::{self, Cut};
use super::object_at;
use super::pane::Pane;
use crate::art::pointer;
use crate::gfx::{Canvas, Font, Image, Point, Rect, Size};
use crate::hull::{design_popup, design_popup_with, Damage};
use crate::input::{Button, Event, Input};
use crate::part;
use crate::view::Object;
use crate::win::look::{thin_frame, TEXT};
use crate::win::menu::Item;
use crate::win::popup::PopupMenu;
use crate::win::{Answer, Reply};
use crate::world::{Session, World};

const SUMMARY: &str = " Summary";
const DEEP_SPACE: &str = "Deep Space";
/// What is left of ships, whose name the original writes with the blank it ends in.
const SALVAGE: u16 = 0x385;
/// The mine layer that a press on each kind of field tells of: the Mine Dispenser 40, the Heavy
/// Dispenser 50 and the Speed Trap 20.
const LAYERS: [usize; 3] = [0, 4, 7];
const FONT: Font = Font::System;
const BOX_FONT: Font = Font::Arial8Bold;
const LINE: i32 = Font::Arial8.height();
/// The most kT the mineral bars can be made to show.
const SCALES: [i32; 9] = [100, 500, 1000, 2500, 5000, 7500, 10000, 20000, 30000];
/// The sheet with the arrow to what else is here: its outline, and it bright and dim.
const ARROWS: &str = "ScannerBmp";
const ARROW: Cut = Cut {
    picture: (24, 57),
    outline: (35, 57),
    size: (11, 12),
};
const ARROW_DIM: Cut = Cut {
    picture: (0, 45),
    ..ARROW
};

/// What a place in the pane tells about when the mouse is pressed on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Spot {
    /// The arrow to what else is at the place.
    Next,
    Owner,
    FieldKind,
    Ships,
    Starbase,
    Planet,
    Environment(usize),
    Mineral(usize),
    Scale,
}

/// The menu that is open, and what its lines stand for.
enum Asked {
    Choices(Vec<Object>),
    Scale,
    /// The designs of a fleet of a player, and where the mouse was pressed for them.
    Designs(usize, Vec<u8>, Point),
}

#[derive(Default)]
pub struct SummaryPane {
    arrows: Option<[Image; 2]>,
    asked: Option<Asked>,
    /// Whether the box that sets a minefield off was pressed last, and so shows that keys are for it.
    box_focused: bool,
}

/// The bar with the name of what is selected, the arrow in it, and what is below.
struct Places {
    title: Rect,
    arrow: Point,
    body: Rect,
}

impl Places {
    fn new(size: Size) -> Self {
        let title = Rect::new(4, 4, size.width - 4, 2 * LINE - 4);
        let around = Rect::new(
            title.right - title.height() + 2,
            title.top + 3,
            title.right - 4,
            title.bottom - 2,
        );
        let arrow = Point::new(
            around.left + around.width() / 2 - 5,
            around.top + around.height() / 2 - 5,
        );
        Self {
            title,
            arrow,
            body: Rect::new(0, 2 * LINE - 4, size.width, size.height),
        }
    }
}

/// What the pane tells of: what is selected, or for a stop of a fleet what is at its place.
fn told(session: &Session) -> Object {
    match session.view.selected {
        Object::Space(at) => object_at(&session.game, &session.view, at),
        object => object,
    }
}

/// The name of what the pane tells of, as the bar has it.
fn name(world: &World, session: &Session) -> String {
    let game = &session.game;
    let named = match told(session) {
        Object::Space(_) => return DEEP_SPACE.to_string(),
        Object::Thing(word) => match game.thing(word) {
            Some(Thing::Packet(packet)) if packet.warp == 0 => world.text(SALVAGE).to_string(),
            _ => game.thing_name(word, &world.art),
        },
        object => game.place_name(object, &world.art),
    };
    format!("{named}{SUMMARY}")
}

/// The minefield that is selected, if the player can set it off.
fn armed_field(session: &Session) -> Option<&stars_core::minefield::Minefield> {
    let Object::Thing(word) = told(session) else {
        return None;
    };
    match session.game.thing(word) {
        Some(Thing::Field(field)) if thing::can_detonate(&session.game, field) => Some(field),
        _ => None,
    }
}

impl SummaryPane {
    fn draw_title(
        &mut self,
        canvas: &mut Canvas,
        places: &Places,
        world: &World,
        session: &Session,
    ) {
        let title = places.title;
        thin_frame(canvas, title, false);
        let mut text = name(world, session);
        while FONT.width(&text) > title.width() - 24 && text.pop().is_some() {}
        let middle = Rect::new(title.left, title.top, title.right - 8, title.bottom);
        canvas.text_in(middle, &text, FONT, TEXT);
        if self.arrows.is_none() {
            let sheet = world
                .art
                .pack()
                .bitmap(&Name::Text(ARROWS.to_string()))
                .ok();
            let cut = |cut| {
                sheet
                    .as_ref()
                    .and_then(|sheet| marks::through(sheet, sheet, cut))
            };
            self.arrows = cut(ARROW)
                .zip(cut(ARROW_DIM))
                .map(|(bright, dim)| [bright, dim]);
        }
        let others = Here::of(&session.game, session.view.selected).has_others();
        if let Some([bright, dim]) = &self.arrows {
            marks::draw(canvas, if others { bright } else { dim }, places.arrow);
        }
    }

    /// What is at a place of the pane, as the original tells it.
    fn spot(at: Point, size: Size, world: &World, session: &Session) -> Option<Spot> {
        let game = &session.game;
        let selected = session.view.selected;
        let top = 2 * LINE;
        let in_bar = at.y < top - 5 && at.y > 4 && at.x < size.width - 4 && at.x > size.width - top;
        if in_bar && Here::of(game, selected).has_others() {
            return Some(Spot::Next);
        }
        let on_picture = (9..73).contains(&at.x) && (top + 9..top + 73).contains(&at.y);
        let on_emblem = (25..57).contains(&at.x) && (top + 71..top + 103).contains(&at.y);
        let on_count = at.x >= 92 && (top + 4..top + 7 + LINE).contains(&at.y);
        match told(session) {
            Object::Space(_) => None,
            // What lies at a stop of a fleet is told of, and answers nothing.
            Object::Thing(_) if matches!(selected, Object::Space(_)) => None,
            Object::Fleet(_) if on_emblem => Some(Spot::Owner),
            Object::Fleet(_) => (on_picture || on_count).then_some(Spot::Ships),
            Object::Thing(word) => match game.thing(word)? {
                Thing::Wormhole(_) | Thing::Trader(_) => None,
                _ if on_emblem => Some(Spot::Owner),
                Thing::Field(_) if on_picture => Some(Spot::FieldKind),
                _ => None,
            },
            Object::Planet(id) => {
                let planet = game.planet(id)?;
                let body = Places::new(size).body;
                let layout = Layout::new(body, world);
                let (boxes, row) = (layout.environment(), layout.row);
                if at.y < boxes {
                    if at.y <= body.top {
                        return None;
                    }
                    if at.x >= size.width - 24 {
                        return planet.starbase.then_some(Spot::Starbase);
                    }
                    let theirs = planet.owner.is_some() && !game.is_mine(planet);
                    let at_name = at.x > 3 * size.width / 5 && at.y >= boxes - LINE;
                    return Some(if theirs && at_name {
                        Spot::Owner
                    } else {
                        Spot::Planet
                    });
                }
                if at.y < boxes + 3 * row {
                    return usize::try_from((at.y - boxes) / row)
                        .ok()
                        .map(Spot::Environment);
                }
                let minerals = layout.minerals() + 1;
                if at.y < minerals + 3 * row {
                    let mineral = (at.y - minerals).max(0) / row;
                    return usize::try_from(mineral).ok().map(Spot::Mineral);
                }
                Some(Spot::Scale)
            }
        }
    }

    /// Opens the note about what the mouse went down on.
    fn tell(spot: Spot, input: &Input, world: &World, session: &Session) -> Answer {
        let game = &session.game;
        let pointer = input.screen;
        let player = |owner: i16| usize::try_from(owner).unwrap_or(0);
        match (spot, told(session)) {
            (Spot::Owner, Object::Planet(id)) => {
                let owner = game.planet(id).and_then(|planet| planet.owner);
                owner.map_or(Answer::Nothing, |owner| {
                    popups::owner(world, game, player(owner), pointer)
                })
            }
            (Spot::Owner, Object::Fleet(word)) => {
                game.fleet(word).map_or(Answer::Nothing, |fleet| {
                    popups::owner(world, game, player(fleet.owner), pointer)
                })
            }
            (Spot::Owner, Object::Thing(word)) => match game.thing(word) {
                Some(Thing::Field(field)) => {
                    popups::owner(world, game, player(field.owner), pointer)
                }
                Some(Thing::Packet(packet)) => {
                    popups::owner(world, game, player(packet.owner), pointer)
                }
                _ => Answer::Nothing,
            },
            (Spot::FieldKind, Object::Thing(word)) => match game.thing(word) {
                Some(Thing::Field(field)) => {
                    let layer = LAYERS[usize::from(field.kind).min(2)];
                    part::popup(world, slot::MINES, layer, pointer)
                }
                _ => Answer::Nothing,
            },
            (Spot::Ships, Object::Fleet(word)) => {
                game.fleet(word).map_or(Answer::Nothing, |fleet| {
                    popups::ships(world, game, fleet, pointer)
                })
            }
            (Spot::Planet, Object::Planet(id)) => {
                game.planet(id).map_or(Answer::Nothing, |planet| {
                    popups::planet(world, game, planet, pointer)
                })
            }
            (Spot::Environment(variable), Object::Planet(id)) => {
                game.planet(id).map_or(Answer::Nothing, |planet| {
                    popups::environment(world, game, planet, variable, pointer)
                })
            }
            (Spot::Mineral(kind), Object::Planet(id)) => {
                game.planet(id).map_or(Answer::Nothing, |planet| {
                    popups::mineral(world, game, planet, kind, pointer)
                })
            }
            _ => Answer::Nothing,
        }
    }

    /// Opens the menu of everything at the place of what is selected.
    fn ask_choices(&mut self, input: &Input, world: &World, session: &Session) -> Answer {
        let game = &session.game;
        let selected = session.view.selected;
        let mut objects = Vec::new();
        let mut items = Vec::new();
        for choice in Here::of(game, selected).choices() {
            let Some(object) = choice else {
                items.push(Item::Separator);
                continue;
            };
            items.push(Item::Command {
                id: u16::try_from(objects.len()).unwrap_or(0),
                text: game.place_name(object, &world.art).replace('&', "&&"),
                enabled: true,
                checked: object == selected,
            });
            objects.push(object);
        }
        self.asked = Some(Asked::Choices(objects));
        PopupMenu::answer(items, input.screen)
    }

    /// Shows a design of the fleet that is selected: the only one it has, or the one chosen from a
    /// menu of them.
    fn ask_design(&mut self, input: &Input, world: &World, session: &Session) -> Answer {
        let game = &session.game;
        let Object::Fleet(word) = told(session) else {
            return Answer::Nothing;
        };
        let Some(fleet) = game.fleet(word) else {
            return Answer::Nothing;
        };
        let owner = usize::try_from(fleet.owner).unwrap_or(0);
        let stacks = fleet.stacks.iter().filter(|stack| stack.count > 0);
        let designs: Vec<u8> = stacks.map(|stack| stack.design).collect();
        if let [only] = designs[..] {
            return design_popup(world, owner, usize::from(only), input.screen);
        }
        let item = |(id, slot): (u16, &u8)| Item::Command {
            id,
            text: game
                .design_name(owner, *slot)
                .unwrap_or("")
                .replace('&', "&&"),
            enabled: true,
            checked: false,
        };
        let items = (0..).zip(&designs).map(item).collect();
        self.asked = Some(Asked::Designs(owner, designs, input.screen));
        PopupMenu::answer(items, input.screen)
    }

    /// Shows the design of the starbase of the planet that is selected, with how badly it is hurt.
    fn tell_starbase(input: &Input, world: &World, session: &Session) -> Answer {
        let Object::Planet(id) = told(session) else {
            return Answer::Nothing;
        };
        let planet = session.game.planet(id);
        let base = planet.and_then(|planet| Some((planet, planet.owner?, planet.starbase_design?)));
        let Some((planet, owner, design)) = base else {
            return Answer::Nothing;
        };
        let damage = (planet.starbase_damage > 0).then(|| Damage {
            ships: 1,
            percent: (i32::from(planet.starbase_damage) / 5).max(1),
        });
        let slot = usize::from(FIRST_STARBASE_SLOT) + usize::from(design);
        let owner = usize::try_from(owner).unwrap_or(0);
        design_popup_with(world, owner, slot, damage, input.screen)
    }

    fn ask_scale(&mut self, input: &Input, session: &Session) -> Answer {
        let item = |(id, most): (u16, &i32)| Item::Command {
            id,
            text: format!("{most}kT"),
            enabled: true,
            checked: *most == session.view.mineral_scale,
        };
        self.asked = Some(Asked::Scale);
        let items = (0..).zip(&SCALES).map(item).collect();
        PopupMenu::at_rest(items, input.screen, Button::Right)
    }

    fn draw_detonate(&self, canvas: &mut Canvas, size: Size, world: &World, on: bool) {
        let area = thing::detonate_box(size);
        let mark = Rect::at(area.left, area.top + (area.height() - 13) / 2, 13, 13);
        canvas.frame(mark, TEXT);
        if on {
            let (right, bottom) = (mark.right - 1, mark.bottom - 1);
            canvas.line(
                Point::new(mark.left, mark.top),
                Point::new(right, bottom),
                TEXT,
            );
            canvas.line(
                Point::new(mark.left, bottom),
                Point::new(right, mark.top),
                TEXT,
            );
        }
        let at = Point::new(area.left + 18, mark.top + 1);
        let width = canvas.text(at.x, at.y, world.text(thing::DETONATE), BOX_FONT, TEXT);
        if self.box_focused {
            let around = Rect::at(at.x - 2, at.y - 1, width + 4, BOX_FONT.height() + 2);
            canvas.dotted_frame(around, Point::new(area.left, area.top), TEXT);
        }
    }
}

impl Pane for SummaryPane {
    fn draw(&mut self, canvas: &mut Canvas, size: Size, world: &World) {
        let Some(session) = &world.session else {
            return;
        };
        let places = Places::new(size);
        self.draw_title(canvas, &places, world, session);
        let game = &session.game;
        match told(session) {
            Object::Space(_) => {}
            Object::Planet(id) => match game.planet(id) {
                Some(planet) => planet::draw(canvas, places.body, world, session, planet),
                None => planet::draw_unknown(canvas, places.body, world),
            },
            Object::Fleet(word) => {
                if let Some(fleet) = game.fleet(word) {
                    fleet::draw(canvas, places.body, world, session, fleet);
                }
            }
            Object::Thing(word) => {
                if let Some(thing) = game.thing(word) {
                    thing::draw(canvas, places.body, world, session, thing);
                }
            }
        }
        if let Some(field) = armed_field(session) {
            self.draw_detonate(canvas, size, world, field.detonating);
        }
    }

    fn handle(&mut self, input: &Input, size: Size, world: &mut World) -> Answer {
        let button = match input.event {
            Event::Press(button) | Event::Double(button) => button,
            _ => return Answer::Nothing,
        };
        let Some(session) = &world.session else {
            return Answer::Nothing;
        };
        let on_box = button == Button::Left && thing::detonate_box(size).contains(input.at);
        let order = armed_field(session)
            .filter(|_| on_box)
            .map(|field| ThingParam {
                id_full: things::thing_word(things::MINEFIELD, field.owner, field.id),
                param: i16::from(!field.detonating),
            });
        self.box_focused |= order.is_some();
        if let (Some(order), Some(session)) = (order, &mut world.session) {
            session.game.give(LogRecord::thing_param(order));
            return Answer::Nothing;
        }
        let Some(session) = &world.session else {
            return Answer::Nothing;
        };
        let Some(spot) = Self::spot(input.at, size, world, session) else {
            return Answer::Nothing;
        };
        match (spot, button) {
            (Spot::Next, Button::Right) => self.ask_choices(input, world, session),
            (Spot::Next, Button::Left) => {
                let next =
                    Here::of(&session.game, session.view.selected).next(session.view.selected);
                if let Some(session) = &mut world.session {
                    here::select(&mut session.view, &session.game, next);
                }
                Answer::Nothing
            }
            (Spot::Scale, Button::Left) => self.ask_scale(input, session),
            (Spot::Ships, Button::Right) => self.ask_design(input, world, session),
            (Spot::Starbase, Button::Left) => Self::tell_starbase(input, world, session),
            (spot, Button::Left) => Self::tell(spot, input, world, session),
            _ => Answer::Nothing,
        }
    }

    fn reply(&mut self, reply: Reply, world: &mut World) -> Answer {
        let chosen = match reply {
            Reply::Number(chosen) => usize::try_from(chosen).ok(),
            _ => None,
        };
        let (Some(asked), Some(chosen)) = (self.asked.take(), chosen) else {
            return Answer::Nothing;
        };
        let Some(session) = &mut world.session else {
            return Answer::Nothing;
        };
        match asked {
            Asked::Choices(objects) => {
                if let Some(object) = objects.get(chosen) {
                    here::select(&mut session.view, &session.game, *object);
                }
            }
            Asked::Designs(owner, designs, pointer) => {
                if let Some(slot) = designs.get(chosen) {
                    return design_popup(world, owner, usize::from(*slot), pointer);
                }
            }
            Asked::Scale => {
                if let Some(most) = SCALES.get(chosen) {
                    session.view.mineral_scale = *most;
                    session.view.remember(&mut world.settings);
                }
            }
        }
        Answer::Nothing
    }

    fn pointer(&self, at: Point, size: Size, world: &World) -> Option<&'static str> {
        let session = world.session.as_ref()?;
        let spot = Self::spot(at, size, world, session)?;
        Some(if spot == Spot::Next {
            pointer::HAND
        } else {
            pointer::HELP
        })
    }

    fn took_keyboard(&self) -> bool {
        self.box_focused
    }

    fn blur(&mut self) {
        self.box_focused = false;
    }
}
