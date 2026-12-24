//! Everything the map shows, in the order the original paints it.

use std::collections::HashMap;
use std::f64::consts::PI;

use stars_core::fleet::Fleet;
use stars_core::movement::Point as Place;
use stars_core::planet::{Detail, Planet};
use stars_core::race::Prt;
use stars_core::relations::{regard, Relation};
use stars_core::startup::FIRST_STARBASE_SLOT;
use stars_core::visibility::{fleet_scan, planet_scan};
use stars_formats::task;

use super::find::{self, Scan, FLEET, THING};
use super::geometry::{to_light_years, to_pixels, Frame, EDGE};
use super::marks::{Marks, Whose};
use super::mouse::Hold;
use super::status;
use crate::game::thing::{MINEFIELD, WORMHOLE};
use crate::game::Game;
use crate::gfx::{Canvas, Color, Disc, Font, Mix, Pattern, Point, Rect, Size, Stamp};
use crate::view::{MapMode, View, ZOOMS};
use crate::win::look::FACE;

/// The colors of what is the player's own, a friend's and anybody else's.
const RELATIONS: [Color; 3] = [Color::BLUE, Color::YELLOW, Color::RED];
const DETONATING: Color = Color(255, 0, 255);
/// The selected minefield, and the mystery traders.
const CYAN: Color = Color(0, 255, 255);
/// The colors names and counts take from their owners. The original asks for sixteen different ones,
/// and its screen of 256 colors shows the nearest solid ones, so that some players share theirs.
const PLAYERS: [Color; 16] = [
    Color::YELLOW,
    Color::RED,
    Color::GREEN,
    Color::BLUE,
    Color::YELLOW,
    Color(255, 0, 255),
    CYAN,
    Color::DARK_RED,
    Color::DARK_GREEN,
    Color::DARK_BLUE,
    Color::GRAY,
    Color(0, 127, 127),
    Color::RED,
    Color::BLUE,
    Color::DARK_YELLOW,
    Color::GRAY,
];
const MINERALS: [Color; 3] = [Color::BLUE, Color::DARK_GREEN, Color::YELLOW];
/// The bars of minerals beside a planet at full size and below it: how far left and up they start, how
/// long the axes are, how wide a bar is and how far the next is.
const BARS: [[i32; 5]; 2] = [[7, 12, 19, 4, 6], [3, 10, 11, 2, 3]];
/// Hundreds of colonists from which a planet's circle is a pixel larger.
const CROWDS: [i32; 19] = [
    25, 50, 100, 200, 400, 800, 1000, 1500, 2250, 3000, 4000, 5000, 6000, 7500, 9000, 11000, 14000,
    18000, 25000,
];
/// The patterns of standard, heavy and speed bump minefields.
const FIELDS: [[u8; 8]; 3] = [
    [0x08, 0x00, 0x22, 0x00, 0x80, 0x00, 0x22, 0x00],
    [0x02, 0x08, 0x20, 0x00, 0x14, 0x00, 0x01, 0x00],
    [0x04, 0x80, 0x00, 0x10, 0x08, 0x00, 0x01, 0x20],
];
const ORBITAL_FORT: i16 = 32;

/// What a drawing of the map needs.
pub struct Sight<'a> {
    pub game: &'a Game,
    pub view: &'a View,
    pub marks: &'a Marks,
    pub frame: Frame,
    /// How large the map is in the pane, without the bars and the status lines.
    pub size: Size,
    pub hold: Option<Hold>,
}

struct Painter<'a, 'c> {
    canvas: &'c mut Canvas,
    sight: &'a Sight<'a>,
    /// Where every planet is, and what the player knows of it, by its number.
    places: Vec<Place>,
    known: Vec<Option<&'a Planet>>,
    /// The places that are drawn: from the left and lower one up to the right and upper one.
    shown: (i32, i32, i32, i32),
    /// Where the commanded planet or fleet is, and what is selected.
    chosen: Option<Place>,
    selected: Option<Scan>,
}

pub fn draw(canvas: &mut Canvas, sight: &Sight) {
    let game = sight.game;
    let universe = game.universe.planets_resolved();
    let short = |length: u32| i16::try_from(length).unwrap_or(i16::MAX);
    let places = universe.iter();
    let places: Vec<Place> = places
        .map(|p| Place::new(short(p.x), short(u32::from(p.y))))
        .collect();
    let mut known = vec![None; places.len()];
    for planet in game.planets() {
        if let Some(slot) = usize::try_from(planet.id)
            .ok()
            .and_then(|id| known.get_mut(id))
        {
            *slot = Some(planet);
        }
    }
    let mut painter = Painter {
        canvas,
        sight,
        places,
        known,
        shown: shown(sight),
        chosen: find::commanded_place(game, sight.view),
        selected: find::selected(game, sight.view),
    };
    painter.all();
}

/// The places the original draws something for: those in the pane and a little beyond its edges, as
/// far as the largest marks of the mode reach.
fn shown(sight: &Sight) -> (i32, i32, i32, i32) {
    let (zoom, frame) = (sight.view.zoom, &sight.frame);
    let wide = match sight.view.mode {
        MapMode::Population => ZOOMS[zoom] >= 200,
        MapMode::SurfaceMinerals | MapMode::Concentrations => ZOOMS[zoom] >= 100,
        _ => false,
    };
    let beyond = if wide { 20 } else { 9 };
    let width = to_light_years(zoom, sight.size.width + 2 * beyond);
    let height = to_light_years(zoom, sight.size.height + status::HEIGHT + 2 * beyond + 14);
    let left = to_light_years(zoom, -beyond) + frame.corner.x;
    let top = frame.universe + 2 * EDGE - frame.corner.y - to_light_years(zoom, -beyond);
    (left, top - height, left + width, top)
}

impl<'a> Painter<'a, '_> {
    fn all(&mut self) {
        let area = Rect::at(0, 0, self.sight.size.width, self.sight.size.height);
        self.canvas.fill(area, Color::BLACK);
        let view = self.sight.view;
        if view.coverage {
            self.coverage();
        }
        if view.minefields != 0 {
            self.minefields();
        }
        if view.mode != MapMode::NoPlayers {
            self.things();
            if view.fleet_paths {
                self.paths();
            }
        }
        self.dots();
        self.arrow();
        if view.mode != MapMode::NoPlayers {
            self.planets();
            self.fleets();
        }
        super::lines::draw(self.canvas, self.sight, self.selected.as_ref());
    }

    fn me(&self) -> i16 {
        self.sight.game.owner()
    }

    fn at(&self, place: Place) -> Point {
        self.sight.frame.in_pane(place)
    }

    fn zoom(&self) -> i32 {
        ZOOMS[self.sight.view.zoom]
    }

    fn in_sight(&self, at: Place) -> bool {
        let (x, y) = (i32::from(at.x), i32::from(at.y));
        x >= self.shown.0 && x < self.shown.2 && y >= self.shown.1 && y < self.shown.3
    }

    /// Whose something is, as the map colors it: only friends are set apart from the others.
    fn whose(&self, owner: i16) -> Whose {
        let game = self.sight.game;
        let friend = |owner| regard(&game.state, game.me, owner) == Relation::Friend;
        if owner == self.me() {
            Whose::Mine
        } else if usize::try_from(owner).is_ok_and(friend) {
            Whose::Friends
        } else {
            Whose::Others
        }
    }

    /// The circle the original draws for something that reaches `range` light years around a place. The
    /// pen it draws the edge of a scanner's circle with makes that a pixel wider and higher than a
    /// minefield, which has none.
    fn disc(&self, at: Place, range: i32, pen: i32) -> Option<Disc> {
        let frame = &self.sight.frame;
        let zoom = self.sight.view.zoom;
        let x = i32::from(at.x) - frame.corner.x;
        let y = frame.universe + 2 * EDGE - i32::from(at.y) - frame.corner.y;
        let (left, right) = (to_pixels(zoom, x - range), to_pixels(zoom, x + range));
        let (top, bottom) = (to_pixels(zoom, y - range), to_pixels(zoom, y + range));
        let size = ((right - left) & !1) + pen;
        (right > left && bottom > top).then_some(Disc(Rect::at(left, top, size, size)))
    }

    /// A scanner's range as the toolbar's percentage has it.
    fn reach(&self, range: i32) -> i32 {
        let percent = self.sight.view.coverage_percent;
        if percent < 100 {
            (range * percent + 50) / 100
        } else {
            range
        }
    }

    fn coverage(&mut self) {
        let game = self.sight.game;
        let (state, me) = (&game.state, self.me());
        let planets: Vec<_> = game
            .own_planets()
            .filter_map(|planet| Some((planet.position?, planet_scan(state, planet))))
            .collect();
        let fleets: Vec<_> = game
            .own_fleets()
            .map(|fleet| (fleet.position, fleet_scan(state, fleet)))
            .collect();
        let far = planets.iter().map(|(at, range)| (*at, range.normal));
        let far = far.chain(
            fleets
                .iter()
                .filter(|(_, range)| range.normal > 0)
                .map(|(at, range)| (*at, range.normal)),
        );
        let discs: Vec<Disc> = far
            .filter_map(|(at, range)| self.disc(at, self.reach(range), 1))
            .collect();
        self.canvas.fill_discs(&discs, Color::DARK_RED);
        // A planet sees through others half as far as it sees, whatever its scanner says.
        let near = planets.iter().filter(|(_, range)| range.penetrating > 0);
        let near = near.map(|(at, range)| (*at, self.reach(range.normal >> 1)));
        let near = near.chain(
            fleets
                .iter()
                .filter(|(_, range)| range.penetrating > 0)
                .map(|(at, range)| (*at, self.reach(range.penetrating))),
        );
        let physics = game.player().race.prt() == Some(Prt::Pp);
        let packets = state.packets.iter().filter(|p| physics && p.owner == me);
        let packets = packets.filter(|p| p.warp != 0);
        let near = near.chain(packets.map(|p| (p.position, self.reach(p.range()))));
        let discs: Vec<Disc> = near
            .filter_map(|(at, range)| self.disc(at, range, 1))
            .collect();
        self.canvas.fill_discs(&discs, Color::DARK_YELLOW);
        if self.sight.view.mode != MapMode::NoPlayers {
            self.fleet_shadows();
        }
    }

    /// Fleets in space leave their shapes black on what scanners cover.
    fn fleet_shadows(&mut self) {
        let fleets = &self.sight.game.state.fleets;
        for fleet in fleets.iter().filter(|f| f.orbiting.is_none()) {
            if !self.is_shown(fleet) || !self.in_sight(fleet.position) {
                continue;
            }
            let at = self.at(fleet.position);
            let marks = self.sight.marks;
            if Some(fleet.position) == self.chosen {
                let corner = Point::new(at.x - 5, at.y - 5);
                self.canvas
                    .stamp(&marks.fleet_here[0], corner, Some(Color::BLACK));
            } else {
                let (stamp, size) = self.heading(fleet);
                let corner = Point::new(at.x - size / 2, at.y - size / 2);
                self.canvas.stamp(stamp, corner, Some(Color::BLACK));
            }
        }
    }

    fn minefields(&mut self) {
        let game = self.sight.game;
        let (shown, me) = (self.sight.view.minefields, self.me());
        let relation = |owner: i16| {
            let owner = usize::try_from(owner).unwrap_or(0);
            regard(&game.state, game.me, owner)
        };
        // The player's own, friends' and everybody else's, of whom neutrals and enemies can be left out.
        let group = |owner: i16| match (owner == me, relation(owner)) {
            (true, _) => (0, 1),
            (false, Relation::Friend) => (1, 2),
            (false, Relation::Neutral) => (2, 4),
            (false, Relation::Enemy) => (2, 8),
        };
        let origin = self.pattern_origin();
        for (whose, relation) in RELATIONS.into_iter().enumerate() {
            for kind in 0..3u8 {
                for detonating in [false, true] {
                    let fields = game.state.minefields.iter().filter(|f| {
                        let (group, bit) = group(f.owner);
                        group == whose
                            && shown & bit != 0
                            && f.kind == kind
                            && f.detonating == detonating
                    });
                    let fields: Vec<_> = fields.collect();
                    for field in &fields {
                        self.field_middle(field.position, relation);
                    }
                    let color = if detonating { DETONATING } else { relation };
                    self.fill_fields(
                        fields.iter().map(|f| (f.position, f.mines)),
                        kind,
                        color,
                        origin,
                    );
                }
            }
        }
        let chosen = self.selected.filter(|s| s.class == THING);
        let chosen = chosen
            .and_then(|s| s.thing)
            .filter(|w| w >> 13 == MINEFIELD);
        let field = chosen.and_then(|word| {
            let (owner, id) = (i16::try_from(word >> 9 & 0xf).ok(), word & 0x1ff);
            let mut fields = game.state.minefields.iter();
            fields.find(|f| Some(f.owner) == owner && f.id == id)
        });
        if let Some(field) = field {
            let one = std::iter::once((field.position, field.mines));
            self.fill_fields(one, field.kind, CYAN, origin);
        }
    }

    /// Where the patterns of minefields start: they stay on the universe as it is scrolled. Windows
    /// 3.1 counts that from the screen's corner, the canvas from the pane's.
    fn pattern_origin(&self) -> (u32, u32) {
        let (zoom, frame) = (self.sight.view.zoom, &self.sight.frame);
        let pane = self.canvas.origin();
        let start = |corner: i32, pane: i32| {
            let on_screen = to_pixels(zoom, 4 * EDGE - corner);
            (on_screen - pane).rem_euclid(8).unsigned_abs()
        };
        (start(frame.corner.x, pane.x), start(frame.corner.y, pane.y))
    }

    /// The small square in the middle of a minefield, unless a planet is there.
    fn field_middle(&mut self, at: Place, color: Color) {
        if self.places.contains(&at) {
            return;
        }
        let reach = to_pixels(self.sight.view.zoom, 1).clamp(1, 3);
        let middle = self.at(at);
        let size = 2 * reach + 1;
        self.canvas.fill(
            Rect::at(middle.x - reach, middle.y - reach, size, size),
            color,
        );
    }

    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        clippy::cast_sign_loss
    )]
    fn fill_fields(
        &mut self,
        fields: impl Iterator<Item = (Place, i32)>,
        kind: u8,
        color: Color,
        origin: (u32, u32),
    ) {
        let discs: Vec<Disc> = fields
            .filter_map(|(at, mines)| self.disc(at, f64::from(mines.max(0)).sqrt() as i32, 0))
            .collect();
        if discs.is_empty() {
            return;
        }
        let rows = FIELDS[usize::from(kind).min(2)];
        let mut shifted = [0; 8];
        for (y, row) in rows.iter().enumerate() {
            shifted[(y + origin.1 as usize) % 8] = row.rotate_right(origin.0);
        }
        let pattern = Pattern {
            rows: shifted,
            on: color,
            off: None,
        };
        self.canvas.fill_discs(&discs, pattern);
    }

    /// Packets, salvage, wormholes and the mystery traders.
    fn things(&mut self) {
        let game = self.sight.game;
        let (state, me) = (&game.state, self.me());
        let reach = match self.zoom() {
            ..=100 => 2,
            101..=150 => 3,
            _ => 5,
        };
        for packet in &state.packets {
            let at = self.at(packet.position);
            if packet.warp == 0 {
                let far = reach + 1;
                let corners = [(0, -far), (-far, 0), (0, far), (far, 0), (0, -far)];
                let corners = corners.map(|(dx, dy)| Point::new(at.x + dx, at.y + dy));
                for ends in corners.windows(2) {
                    line(self.canvas, ends[0], ends[1], Color::YELLOW);
                }
                continue;
            }
            let color = if packet.owner == me {
                Color::GREEN
            } else {
                Color::RED
            };
            let size = 2 * reach + 1;
            let (left, top) = (at.x - reach, at.y - reach);
            self.canvas.fill(Rect::at(left, top, size, 1), color);
            self.canvas.fill(Rect::at(left, top, 1, size), color);
            self.canvas
                .fill(Rect::at(left, at.y + reach, size, 1), color);
            self.canvas
                .fill(Rect::at(at.x + reach, top, 1, size), color);
        }
        for hole in &state.wormholes {
            let at = self.at(hole.position);
            let own = WORMHOLE << 13 | hole.id;
            let been = usize::try_from(me).is_ok_and(|me| hole.traversed_by >> me & 1 != 0);
            let mut others = state.wormholes.iter();
            let other = others.find(|w| WORMHOLE << 13 | w.id == hole.partner);
            if let Some(other) = other.filter(|_| own < hole.partner && been) {
                let end = self.at(other.position);
                line(self.canvas, at, end, Color::PURPLE);
                self.canvas
                    .fill(Rect::at(end.x, end.y, 1, 1), Color::PURPLE);
            }
            let corner = Point::new(at.x - 4, at.y - 4);
            self.canvas.stamp(&self.sight.marks.wormhole, corner, None);
        }
        for trader in &state.traders {
            let at = self.at(trader.position);
            let (dx, dy) = (
                i32::from(trader.destination.x) - i32::from(trader.position.x),
                i32::from(trader.destination.y) - i32::from(trader.position.y),
            );
            let (stamp, size) = self.arrow_to(dx, dy);
            let corner = Point::new(at.x - size / 2, at.y - size / 2);
            self.canvas.mixing(Mix::Or, |canvas| {
                canvas.stamp(stamp, corner, Some(CYAN));
            });
        }
    }

    /// The paths of the player's fleets, below everything else that is theirs. The commanded
    /// fleet's path lies above everything, and is drawn with its waypoints.
    fn paths(&mut self) {
        let commanded = find::commanded(self.sight.game, self.sight.view);
        for fleet in self.sight.game.own_fleets() {
            let above = commanded.is_some_and(|commanded| std::ptr::eq(commanded, fleet));
            if fleet.waypoints.len() < 2 || above || !self.is_shown(fleet) {
                continue;
            }
            for leg in fleet.waypoints.windows(2) {
                let (from, to) = (self.at(leg[0].position), self.at(leg[1].position));
                line(self.canvas, from, to, Color::BLUE);
            }
        }
    }

    /// How many of a fleet's ships the filters of the toolbar let through.
    fn ships_shown(&self, fleet: &Fleet) -> i32 {
        let (game, view) = (self.sight.game, self.sight.view);
        let mine = fleet.owner == self.me();
        if view.idle_fleets {
            let busy = [
                task::LAY_MINES,
                task::SCRAP,
                task::REMOTE_MINING,
                task::PATROL,
            ];
            let first = fleet.waypoints.first();
            let working =
                fleet.waypoints.len() != 1 || first.is_some_and(|w| busy.contains(&w.task));
            if (mine && working) || (!mine && fleet.warp.unwrap_or(0) == 0) {
                return 0;
            }
        }
        let stacks = fleet.stacks.iter().filter(|s| s.count > 0);
        if view.filter_designs && mine {
            let chosen = stacks.filter(|s| view.designs >> s.design & 1 != 0);
            chosen.map(|s| s.count).sum()
        } else if view.filter_classes && !mine {
            let owner = usize::try_from(fleet.owner).unwrap_or(0);
            let class = |slot: u8| {
                let hull = stars_core::components::hull(game.hull(owner, slot));
                hull.map(|hull| hull.category)
            };
            let chosen = stacks
                .filter(|s| class(s.design).is_some_and(|class| view.classes >> class & 1 != 0));
            chosen.map(|s| s.count).sum()
        } else {
            fleet.stacks.iter().map(|s| s.count).sum()
        }
    }

    /// Whether a fleet is on the map at all: the commanded and the selected one always are.
    fn is_shown(&self, fleet: &Fleet) -> bool {
        let game = self.sight.game;
        let commanded = find::commanded(game, self.sight.view);
        let selected = self.selected.filter(|s| s.class == FLEET);
        let selected = selected.and_then(|s| game.state.fleets.get(s.fleet?));
        self.ships_shown(fleet) > 0
            || commanded.is_some_and(|c| std::ptr::eq(c, fleet))
            || selected.is_some_and(|s| std::ptr::eq(s, fleet))
    }

    /// The dot at every planet's place, and the planets' names.
    fn dots(&mut self) {
        let view = self.sight.view;
        let marks = self.sight.marks;
        let font = match self.zoom() {
            400 => Font::Arial10Bold,
            200 => Font::Arial8Bold,
            75 => Font::Tiny,
            _ => Font::Arial8,
        };
        let named = view.planet_names && self.zoom() >= 75;
        let lower = self.name_shift();
        let starry = shows_orbits(view.mode);
        for id in 0..self.places.len() {
            let place = self.places[id];
            let at = self.at(place);
            if self.in_sight(place) {
                if Some(place) == self.chosen && starry {
                    let corner = Point::new(at.x - 5, at.y - 5);
                    self.canvas.stamp(&marks.chosen_unowned, corner, None);
                } else {
                    let corner = Point::new(at.x - 1, at.y - 1);
                    self.canvas.stamp(&marks.place, corner, None);
                }
            }
            let (x, y) = (i32::from(place.x), i32::from(place.y));
            let near = x >= self.shown.0 - 50
                && x < self.shown.2 + 50
                && y >= self.shown.1 - 20
                && y < self.shown.3 + 20;
            if named && near {
                let name = self.sight.game.planet_name(i16::try_from(id).unwrap_or(-1));
                let owner = self.known[id].and_then(|planet| planet.owner);
                let theirs = owner.filter(|owner| view.player_colors && *owner != self.me());
                let theirs = theirs.and_then(|owner| PLAYERS.get(usize::try_from(owner).ok()?));
                let color = theirs.copied().unwrap_or(Color::WHITE);
                let left = at.x - (font.width(name) >> 1);
                self.canvas.text(left, at.y + 5 + lower, name, font, color);
            }
        }
    }

    /// How much lower names and arrows are where the circles of the population view are large.
    fn name_shift(&self) -> i32 {
        if self.zoom() >= 200 && self.sight.view.mode == MapMode::Population {
            11
        } else {
            0
        }
    }

    /// The arrow below the commanded object, or the small one below what else is selected.
    fn arrow(&mut self) {
        let lower = self.name_shift();
        let marks = self.sight.marks;
        let selected = self.selected.map(|scan| scan.at);
        match (self.chosen, selected) {
            (Some(chosen), Some(selected)) if chosen == selected => {
                let at = self.at(chosen);
                let corner = Point::new(at.x - 5, at.y + 11 + lower);
                self.canvas.stamp(&marks.arrow, corner, None);
            }
            (_, Some(selected)) => {
                let at = self.at(selected);
                let corner = Point::new(at.x - 3, at.y + 7 + lower);
                self.canvas.stamp(&marks.small_arrow, corner, None);
            }
            _ => {}
        }
    }

    /// The starbase of a planet as far as the player knows it: its hull, and whether it has a
    /// stargate and a mass driver, which only a design known in full tells.
    fn starbase(&self, planet: &Planet) -> Option<(i16, bool, bool)> {
        let game = self.sight.game;
        let owner = usize::try_from(planet.owner?)
            .ok()
            .filter(|_| planet.starbase)?;
        let slot = FIRST_STARBASE_SLOT + planet.starbase_design?;
        let designs = game.state.designs.get(owner).map_or(&[][..], Vec::as_slice);
        let gate = stars_core::stargate::gate_of(planet, designs).is_some();
        let driver = stars_core::production::mass_driver_warp(planet, designs) > 0;
        Some((game.hull(owner, slot), gate, driver))
    }

    /// What the player knows of the planets, as the mode of the map shows it.
    fn planets(&mut self) {
        let mode = self.sight.view.mode;
        for id in 0..self.places.len() {
            let (place, Some(planet)) = (self.places[id], self.known[id]) else {
                continue;
            };
            if !self.in_sight(place) {
                continue;
            }
            let at = self.at(place);
            let scanned = planet.detail >= Detail::Scanned;
            match mode {
                MapMode::Value => {
                    if scanned {
                        self.value(planet, at);
                    }
                }
                MapMode::SurfaceMinerals => {
                    if planet.detail >= Detail::Surveyed {
                        self.bars(planet.surface_min.map(|kt| self.surface_bar(kt)), at);
                    }
                    self.planet(planet, place, at);
                }
                MapMode::Concentrations => {
                    if scanned {
                        let bars = planet.min_conc.map(|c| (i32::from(c) / 5).min(20));
                        self.bars(bars, at);
                    }
                    self.planet(planet, place, at);
                }
                MapMode::Population if planet.owner.is_some() => {
                    if scanned {
                        self.crowd(planet, at);
                    }
                }
                _ => self.planet(planet, place, at),
            }
        }
    }

    /// How long the bar of a mineral on the surface is.
    fn surface_bar(&self, kt: i32) -> i32 {
        let most = self.sight.view.mineral_scale;
        ((most / 40 + kt) / (most / 20).max(1)).min(20)
    }

    /// Three bars beside a planet, with the axes they stand on.
    fn bars(&mut self, lengths: [i32; 3], at: Point) {
        let small = self.zoom() < 100;
        let [left, up, axis, width, step] = BARS[usize::from(small)];
        let (mut x, y) = (at.x - left, at.y - up);
        self.canvas.fill(Rect::at(x - 2, y, axis, 1), FACE);
        self.canvas
            .fill(Rect::at(x - 2, y - axis + 1, 1, axis), FACE);
        for (length, color) in lengths.into_iter().zip(MINERALS) {
            let length = if small { length / 2 } else { length };
            self.canvas
                .fill(Rect::at(x, y - length, width, length.max(0)), color);
            x += step;
        }
    }

    /// How good a planet is for the player's race, or would be once it is terraformed.
    fn value(&mut self, planet: &Planet, at: Point) {
        let game = self.sight.game;
        let player = game.player();
        let race = &player.race;
        let adjuster = race.prt() == Some(Prt::Ca);
        let mut value = stars_core::pct_planet_desirability(planet, race);
        let mut after = false;
        if value < 0 || adjuster {
            let best = stars_core::terraform::optimal_env(planet, race, player.research.levels);
            value = stars_core::ai::colonise::pct_planet_opt_value(planet, race, best);
            after = value >= 0 && !adjuster;
        }
        let (outer, inner) = match (value < 0, after) {
            (true, _) => (Color::DARK_RED, Color::RED),
            (false, true) => (Color::DARK_YELLOW, Color::YELLOW),
            (false, false) => (Color::DARK_GREEN, Color::GREEN),
        };
        let value = i32::from(value);
        let radius = if value >= 0 {
            value / 11 + 2
        } else {
            -value / 5 + 2
        };
        let radius = radius.min(10);
        self.canvas.fill_discs(&[Disc::around(at, radius)], outer);
        let radius = match radius - 2 {
            small @ ..=2 => (small + 1).max(1),
            radius => radius,
        };
        self.canvas.fill_discs(&[Disc::around(at, radius)], inner);
        let Some(owner) = planet.owner else { return };
        self.canvas
            .fill(Rect::at(at.x - 1, at.y - 20, 9, 8), Color::BLACK);
        let relation = regard(&game.state, game.me, usize::try_from(owner).unwrap_or(0));
        let flag = match (owner == self.me(), relation) {
            (true, _) => Color::BLUE,
            (false, Relation::Friend) => Color::YELLOW,
            (false, Relation::Neutral) => Color::DARK_RED,
            (false, Relation::Enemy) => Color::RED,
        };
        self.canvas.fill(Rect::at(at.x, at.y - 19, 1, 21), flag);
        self.canvas.fill(Rect::at(at.x, at.y - 19, 7, 6), flag);
    }

    /// A circle as large as the people of a planet are many.
    fn crowd(&mut self, planet: &Planet, at: Point) {
        let Some(owner) = planet.owner else { return };
        let mine = owner == self.me();
        let people = if mine {
            planet.pop
        } else {
            i32::try_from(planet.pop_guess.unwrap_or(0) / 100).unwrap_or(i32::MAX)
        };
        let steps = CROWDS.iter().take_while(|crowd| **crowd <= people).count();
        let mut radius = i32::try_from(steps).unwrap_or(0) + 2;
        if self.zoom() < 200 {
            radius = (radius + 1) >> 1;
        }
        let (edge, inside) = match self.whose(owner) {
            Whose::Mine => (Color::DARK_GREEN, Color::GREEN),
            Whose::Friends => (Color::DARK_YELLOW, Color::YELLOW),
            Whose::Others => (Color::RED, Color::RED),
        };
        self.canvas.fill_discs(&[Disc::around(at, radius)], edge);
        if radius > 0 && edge != inside {
            let within = Disc::around(at, radius - 1);
            self.canvas.fill_discs(&[within], inside);
        }
    }

    /// A planet as the normal mode shows it, with the marks of what its starbase has.
    fn planet(&mut self, planet: &Planet, place: Place, at: Point) {
        let marks = self.sight.marks;
        let chosen = Some(place) == self.chosen;
        let Some(owner) = planet.owner else {
            if !chosen {
                let corner = Point::new(at.x - 1, at.y - 1);
                self.canvas.stamp(&marks.unowned, corner, None);
            }
            return;
        };
        let whose = self.whose(owner) as usize;
        let base = self.starbase(planet);
        let (gate, driver) = base.map_or((false, false), |(_, gate, driver)| (gate, driver));
        let base = base.map(|(hull, ..)| match hull {
            ORBITAL_FORT => Color::DARK_BLUE,
            _ => Color::YELLOW,
        });
        let canvas = &mut *self.canvas;
        if chosen {
            canvas.stamp(&marks.chosen[whose], Point::new(at.x - 5, at.y - 5), None);
            let mut large = |x: i32, y: i32, color: Color| {
                canvas.fill(Rect::at(x, y, 5, 5), Color::BLACK);
                canvas.fill(Rect::at(x + 1, y, 3, 5), color);
                canvas.fill(Rect::at(x, y + 1, 5, 3), color);
            };
            if let Some(color) = base {
                large(at.x + 4, at.y - 6, color);
            }
            if gate {
                large(at.x - 7, at.y - 6, Color::DARK_GREEN);
            }
            if driver {
                large(at.x - 2, at.y - 9, Color::PURPLE);
            }
            return;
        }
        canvas.stamp(&marks.planet[whose], Point::new(at.x - 2, at.y - 2), None);
        if let Some(color) = base {
            canvas.fill(Rect::at(at.x + 3, at.y - 4, 3, 3), color);
        }
        let mut cross = |x: i32, y: i32, color: Color| {
            canvas.fill(Rect::at(x, y, 3, 3), Color::BLACK);
            canvas.fill(Rect::at(x + 1, y, 1, 3), color);
            canvas.fill(Rect::at(x, y + 1, 3, 1), color);
        };
        if gate {
            cross(at.x - 5, at.y - 4, Color::DARK_GREEN);
        }
        if driver {
            cross(at.x - 1, at.y - 6, Color::PURPLE);
        }
    }

    /// The mark of a fleet that flies somewhere: one of eight directions, at one of two sizes.
    fn arrow_to(&self, dx: i32, dy: i32) -> (&'a Stamp, i32) {
        let marks = self.sight.marks;
        let large = self.zoom() >= 100;
        let size = if large { 9 } else { 7 };
        (&marks.fleets[usize::from(large)][direction(dx, dy)], size)
    }

    /// Where a fleet is headed: the player's own to its next waypoint, others as they were seen to fly.
    fn heading(&self, fleet: &Fleet) -> (&'a Stamp, i32) {
        let (dx, dy) = if fleet.owner == self.me() {
            let next = fleet.waypoints.get(1).filter(|next| next.warp != 0);
            next.map_or((0, 0), |next| {
                (
                    i32::from(next.position.x) - i32::from(fleet.position.x),
                    i32::from(next.position.y) - i32::from(fleet.position.y),
                )
            })
        } else {
            let heading = fleet.heading.filter(|_| fleet.warp.unwrap_or(0) != 0);
            heading.map_or((0, 0), |h| (i32::from(h.dx), i32::from(h.dy)))
        };
        self.arrow_to(dx, dy)
    }

    fn fleets(&mut self) {
        let game = self.sight.game;
        let (view, marks) = (self.sight.view, self.sight.marks);
        let me = self.me();
        let ringed = shows_orbits(view.mode);
        let mut counts = view.ship_counts.then(|| self.counts());
        // What orbits each planet: 1 for the player's fleets, 2 for others', 3 for both.
        let mut orbits: HashMap<u16, u8> = HashMap::new();
        for fleet in &game.state.fleets {
            if !self.is_shown(fleet) {
                continue;
            }
            let orbited = fleet
                .orbiting
                .and_then(|id| self.places.get(usize::from(id)));
            let place = orbited.copied().unwrap_or(fleet.position);
            if !self.in_sight(place) {
                continue;
            }
            let at = self.at(place);
            let theirs = u8::from(fleet.owner != me);
            let chosen = Some(fleet.position) == self.chosen;
            let mut count = |canvas: &mut Canvas, y: i32| {
                let spot = (fleet.position.x, fleet.position.y);
                if let Some(count) = counts.as_mut().and_then(|c| c.remove(&spot)) {
                    digits(canvas, marks, at.x, y, count, me);
                }
            };
            if let Some(planet) = fleet.orbiting {
                let state = orbits.entry(planet).or_insert(0);
                if *state == 3 || *state == theirs + 1 || !ringed {
                    continue;
                }
                *state += theirs + 1;
                let ring = usize::from(*state - 1);
                let (stamp, reach) = if chosen {
                    (&marks.large_ring[ring], 9)
                } else {
                    (&marks.ring[ring], 5)
                };
                self.canvas
                    .stamp(stamp, Point::new(at.x - reach, at.y - reach), None);
                count(self.canvas, at.y - reach - 2);
            } else if chosen {
                let corner = Point::new(at.x - 5, at.y - 5);
                let stamp = &marks.fleet_here[usize::from(theirs)];
                self.canvas
                    .mixing(Mix::Or, |canvas| canvas.stamp(stamp, corner, None));
                count(self.canvas, at.y - 7);
            } else {
                let color = RELATIONS[match self.whose(fleet.owner) {
                    Whose::Mine => 0,
                    Whose::Friends => 1,
                    Whose::Others => 2,
                }];
                let (stamp, size) = self.heading(fleet);
                let corner = Point::new(at.x - size / 2, at.y - size / 2);
                self.canvas.mixing(Mix::Or, |canvas| {
                    canvas.stamp(stamp, corner, Some(color));
                });
                count(self.canvas, at.y - size / 2 - 2);
            }
        }
    }

    /// How many ships are shown at every place with fleets, and whose they all are if they are one
    /// player's and players have their colors.
    fn counts(&self) -> HashMap<(i16, i16), (i32, Option<i16>)> {
        let colors = self.sight.view.player_colors;
        let mut counts: HashMap<(i16, i16), (i32, Option<i16>, bool)> = HashMap::new();
        for fleet in &self.sight.game.state.fleets {
            let ships = self.ships_shown(fleet);
            if ships <= 0 {
                continue;
            }
            let spot = (fleet.position.x, fleet.position.y);
            let (sum, owner, mixed) = counts.entry(spot).or_insert((0, None, !colors));
            *sum += ships;
            *mixed |= owner.is_some_and(|owner| owner != fleet.owner);
            *owner = Some(fleet.owner);
        }
        counts
            .into_iter()
            .map(|(at, (sum, owner, mixed))| (at, (sum, owner.filter(|_| !mixed))))
            .collect()
    }
}

/// Whether a mode shows the planets as the normal one does, with rings around those that are orbited.
fn shows_orbits(mode: MapMode) -> bool {
    matches!(
        mode,
        MapMode::Normal | MapMode::SurfaceMinerals | MapMode::Concentrations
    )
}

/// Which of the eight pictures of a fleet shows a direction; one that goes nowhere looks southwest.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn direction(dx: i32, dy: i32) -> usize {
    if (dx, dy) == (0, 0) {
        return 0;
    }
    let eighths = (f64::from(dy).atan2(f64::from(dx)) + PI) * 4.0 / PI + 0.5;
    (8 - (eighths as usize & 7) + 1) & 7
}

/// The number of ships at a place, in the small digits of the original, above `y`.
fn digits(canvas: &mut Canvas, marks: &Marks, x: i32, y: i32, count: (i32, Option<i16>), me: i16) {
    let (ships, owner) = (count.0.min(999), count.1);
    let color = owner.filter(|owner| *owner != me);
    let color = color.and_then(|owner| PLAYERS.get(usize::try_from(owner).ok()?));
    let color = color.copied().unwrap_or(Color::WHITE);
    let places: &[(i32, i32)] = match ships {
        100.. => &[(100, -6), (10, -1), (1, 4)],
        10.. => &[(10, -4), (1, 1)],
        _ => &[(1, -1)],
    };
    for (unit, left) in places {
        let digit = usize::try_from(ships / unit % 10).unwrap_or(0);
        canvas.stamp(
            &marks.digits[digit],
            Point::new(x + left, y - 7),
            Some(color),
        );
    }
}

/// A line as Windows draws it with a pen a pixel wide: from one pixel up to another, which is left out.
#[allow(clippy::cast_precision_loss)]
pub fn line(canvas: &mut Canvas, from: Point, to: Point, color: Color) {
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    let steps = dx.abs().max(dy.abs());
    if steps == 0 {
        return;
    }
    let short = (steps - 1) as f32 / steps as f32;
    let start = (from.x as f32 + 0.5, from.y as f32 + 0.5);
    let end = (start.0 + dx as f32 * short, start.1 + dy as f32 * short);
    canvas.stroke(start, end, color);
}
