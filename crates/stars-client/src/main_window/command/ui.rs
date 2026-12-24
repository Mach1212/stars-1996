//! What the tiles are made of: each thing is drawn and its place is noted in one go, so that the
//! mouse finds things where they are shown.

use stars_core::fleet::Fleet;
use stars_core::Planet;

use super::controls::{self, Item, ListLook, NumberField, Press, Style, BOLD};
use crate::game::Game;
use crate::gfx::{Canvas, Color, Rect};
use crate::view::{Aim, View};
use crate::win::look::{game_button, State as Look};
use crate::win::scroll::Scroll;
use crate::world::World;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Prev,
    Next,
    Rename,
    /// Takes command of the fleet chosen among those here.
    Goto,
    /// Moves ships between the commanded fleet and the one chosen.
    Merge,
    Cargo,
    Change,
    Clear,
    /// Takes command of the planet the fleet is at.
    Visit,
    /// Xfer at a planet, Jettison in space.
    Transfer,
    Split,
    SplitAll,
    MergeAll,
}

/// The lists that drop down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Drop {
    Others,
    Plan,
    Task,
    /// What a task needs to know: the cargo, how long, how far or to whom.
    Second,
    Action,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum List {
    Waypoints,
    Ships,
    Queue,
}

/// The bars that are set by pressing or dragging along them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gauge {
    Warp,
    PatrolWarp,
    DriverWarp,
    /// The fuel of the fleet chosen among those here.
    Fuel,
}

/// What a press shows a note about for as long as the button is held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Info {
    Mineral(usize),
    Mines,
    Factories,
    Resources,
    Population,
    Scanner,
    Defense,
    Starbase,
    Driver,
    ZipOrders,
    Target,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zone {
    Button(Button),
    /// A button that stays down until the map has been told a planet.
    Aim(Aim),
    Drop(Drop),
    List(List),
    Gauge(Gauge),
    /// The cargo of the commanded fleet or of the one chosen: a press opens the transfer.
    Hold {
        other: bool,
    },
    Info(Info),
    Check,
    Quantity,
}

/// Which control has the keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Drop(Drop),
    List(List),
    Quantity,
}

/// What of the pane changes without an order being given.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct State {
    /// Which of the fleets and packets here is chosen.
    pub other: usize,
    /// The chosen line of the queue. The original leaves none chosen once the queue was cleared or
    /// the production dialog accepted.
    pub queue: (Option<usize>, Scroll),
    pub waypoints: Scroll,
    pub ships: (Option<usize>, Scroll),
    /// The row of a list that the mouse holds. The list tells of it when the button is let go,
    /// as the original's do: until then only the row shows it.
    pub picked: Option<(List, usize)>,
    /// Which cargo the orders of a transport are shown for, fuel first.
    pub cargo: usize,
    pub quantity: NumberField,
    /// The order the field shows the amount of: the waypoint, the cargo, the task and what to do.
    pub quantity_of: Option<(usize, usize, u8, u8)>,
    /// What a bar shows while it is dragged, before the order is given, and what it showed before.
    pub dragged: Option<(Gauge, i32)>,
    pub dragged_from: i32,
}

impl State {
    /// The row a list shows as chosen: the one the mouse holds, or else the one it told of.
    #[must_use]
    pub fn shown(&self, list: List, told: Option<usize>) -> Option<usize> {
        let held = self.picked.filter(|(held, _)| *held == list);
        held.map(|(_, row)| row).or(told)
    }
}

/// What the tiles show.
pub struct Ctx<'a> {
    pub world: &'a World,
    pub game: &'a Game,
    pub view: &'a View,
    pub state: &'a State,
    /// Whether the tiles are those of the small layout.
    pub small: bool,
}

impl Ctx<'_> {
    #[must_use]
    pub fn text(&self, id: u16) -> &str {
        self.world.text(id)
    }

    #[must_use]
    pub fn planet(&self) -> Option<&Planet> {
        match self.view.command {
            crate::view::Command::Planet(id) => self.game.planet(id),
            crate::view::Command::Fleet(_) => None,
        }
    }

    #[must_use]
    pub fn fleet(&self) -> Option<&Fleet> {
        match self.view.command {
            crate::view::Command::Fleet(word) => self.game.fleet(word),
            crate::view::Command::Planet(_) => None,
        }
    }
}

/// Draws the tiles, or only notes where their things are when there is nothing to draw on.
pub struct Ui<'a> {
    canvas: Option<&'a mut Canvas>,
    pub zones: Vec<(Rect, Zone)>,
    /// What the mouse went down on, and whether the pointer is on it still.
    pub held: Option<(Zone, bool)>,
    pub focus: Option<Focus>,
}

impl<'a> Ui<'a> {
    #[must_use]
    pub fn new(canvas: Option<&'a mut Canvas>) -> Self {
        Self {
            canvas,
            zones: Vec::new(),
            held: None,
            focus: None,
        }
    }

    pub fn paint(&mut self, draw: impl FnOnce(&mut Canvas)) {
        if let Some(canvas) = &mut self.canvas {
            draw(canvas);
        }
    }

    pub fn zone(&mut self, area: Rect, zone: Zone) {
        self.zones.push((area, zone));
    }

    fn press(&self, zone: Zone) -> Press {
        match self.held {
            Some((held, inside)) if held == zone => Press {
                down: inside,
                held: true,
            },
            _ => Press::default(),
        }
    }

    pub fn label(&mut self, x: i32, y: i32, text: &str) {
        self.paint(|canvas| controls::label(canvas, x, y, text));
    }

    pub fn colored_label(&mut self, x: i32, y: i32, text: &str, color: Color) {
        self.paint(|canvas| {
            canvas.text(x, y, text, BOLD, color);
        });
    }

    pub fn figure(&mut self, right: i32, y: i32, text: &str, room: i32) {
        self.paint(|canvas| controls::figure(canvas, right, y, text, room));
    }

    pub fn rule(&mut self, tile: Rect, y: i32) {
        self.paint(|canvas| controls::rule(canvas, tile, y));
    }

    /// A push button of Windows. One that is not enabled does nothing.
    pub fn button(&mut self, area: Rect, label: &str, button: Button, enabled: bool) {
        let zone = Zone::Button(button);
        let press = self.press(zone);
        self.paint(|canvas| controls::push_button(canvas, area, label, enabled, press));
        if enabled {
            self.zone(area, zone);
        }
    }

    /// A button the game draws itself, which stays down while the map waits for a planet.
    pub fn aim_button(&mut self, area: Rect, label: &str, aim: Aim, on: bool, enabled: bool) {
        let zone = Zone::Aim(aim);
        let down = on != self.press(zone).down;
        let look = Look {
            down,
            disabled: !enabled,
            ..Look::default()
        };
        self.paint(|canvas| game_button(canvas, area, label, look));
        if enabled {
            self.zone(area, zone);
        }
    }

    pub fn gauge(&mut self, area: Rect, parts: &[(i32, Color)], total: i32, text: &str) {
        self.paint(|canvas| controls::gauge(canvas, area, parts, total, text));
    }

    pub fn drop(&mut self, area: Rect, which: Drop, item: Option<&Item>, style: Style) {
        let focus = self.focus == Some(Focus::Drop(which));
        self.paint(|canvas| controls::drop_field(canvas, area, item, style, focus));
        self.zone(area, Zone::Drop(which));
    }

    pub fn list(
        &mut self,
        area: Rect,
        which: List,
        items: &[Item],
        scroll: &Scroll,
        look: ListLook,
    ) {
        self.paint(|canvas| controls::draw_list(canvas, area, items, scroll, look));
        self.zone(area, Zone::List(which));
    }

    pub fn check(&mut self, at: crate::gfx::Point, text: &str, checked: bool) {
        let press = self.press(Zone::Check);
        self.paint(|canvas| controls::check_box(canvas, at, text, checked, press));
        let width = 17 + BOLD.width(text) + 2;
        self.zone(Rect::at(at.x, at.y, width, controls::LINE), Zone::Check);
    }
}
