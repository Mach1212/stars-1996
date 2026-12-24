//! The map of the universe, with its bars and the lines below it that tell what is selected.

mod draw;
mod find;
mod geometry;
mod lines;
mod marks;
mod mouse;
mod note;
mod status;

use stars_core::movement::Point as Place;

use self::draw::Sight;
use self::find::{nearest, ANYTHING, HERE, WAYPOINT};
use self::geometry::{Frame, EDGE};
use self::marks::Marks;
use self::mouse::{Asked, Hold};
use self::status::Told;
use crate::game::Game;
use crate::gfx::{Canvas, Point, Rect, Size};
use crate::input::{Button, Event, Input, Mods};
use crate::main_window::pane::Pane;
use crate::main_window::toolbar::ship_designs;
use crate::view::{Command, Object, View, ZOOMS};
use crate::win::look::{BAR, FACE};
use crate::win::scroll::Scroll;
use crate::win::{Answer, Reply};
use crate::world::{Session, World};

/// How long the cross that shows where the selection is stays, in milliseconds.
const FLASH: f64 = 150.0;

/// What the map was last laid out for. When one of these changes it goes where the original puts it.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Seen {
    /// The game by its number, its year and the player.
    game: (u32, i16, usize),
    zoom: usize,
    pane: Size,
    /// The place somebody asked to have in the middle.
    center: Place,
}

/// Where the parts of the pane are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Parts {
    map: Rect,
    status: Rect,
    across: Option<Rect>,
    down: Option<Rect>,
}

pub struct MapPane {
    frame: Frame,
    seen: Option<Seen>,
    across: Scroll,
    down: Scroll,
    marks: Option<Marks>,
    hold: Option<Hold>,
    asked: Option<Asked>,
    /// The keys that were held when the mouse was last heard of.
    mods: Mods,
    /// The commanded fleet's chosen stop and how many it has, as the map last left them.
    stop: Option<(Command, usize, usize)>,
    /// When the cross at the selection was asked for.
    flashed: Option<f64>,
}

impl Default for MapPane {
    fn default() -> Self {
        Self {
            frame: Frame {
                zoom: 0,
                corner: Point::new(EDGE, EDGE),
                universe: 0,
            },
            seen: None,
            across: Scroll::default(),
            down: Scroll::default(),
            marks: None,
            hold: None,
            asked: None,
            mods: Mods::default(),
            stop: None,
            flashed: None,
        }
    }
}

/// The parts of a pane: a bar shows along a side where the universe does not fit, and takes room
/// from the other side.
fn parts(frame: &Frame, pane: Size) -> Parts {
    let (mut across, mut down) = (false, false);
    let map = loop {
        let width = pane.width - if down { BAR } else { 0 };
        let height = pane.height - status::HEIGHT - if across { BAR } else { 0 };
        let map = Size::new(width.max(0), height.max(0));
        let far = frame.furthest(map);
        let needed = (across || far.x > EDGE, down || far.y > EDGE);
        if needed == (across, down) {
            break map;
        }
        (across, down) = needed;
    };
    let both = across && down;
    let (right, bottom) = (pane.width, pane.height);
    Parts {
        map: Rect::at(0, 0, map.width, map.height),
        status: Rect::at(0, map.height, map.width, status::HEIGHT),
        across: across.then(|| {
            let right = if both { right - BAR + 1 } else { right };
            Rect::new(0, bottom - BAR, right, bottom)
        }),
        down: down.then(|| {
            let bottom = if both { bottom - BAR + 1 } else { bottom };
            Rect::new(right - BAR, 0, right, bottom)
        }),
    }
}

/// What a search of the map finds at a place: a planet, else a fleet, a waypoint or a thing.
#[must_use]
pub fn object_at(game: &Game, view: &View, at: Place) -> Object {
    nearest(game, view, at, ANYTHING | HERE).object(game)
}

impl MapPane {
    /// Brings the map to where it belongs after the game, the zoom, the pane's size or the place asked
    /// for has changed, and says where its parts are.
    fn settle(&mut self, session: &Session, pane: Size) -> Parts {
        let (game, view) = (&session.game, &session.view);
        let now = Seen {
            game: (game.info.id, game.state.turn, game.me),
            zoom: view.zoom,
            pane,
            center: view.center,
        };
        self.frame.zoom = view.zoom.min(ZOOMS.len() - 1);
        self.frame.universe = 400 * i32::from(game.info.size) + 400;
        let parts = parts(&self.frame, pane);
        let map = Size::new(parts.map.width(), parts.map.height());
        let before = self.seen.filter(|seen| seen.game == now.game);
        let selected = view.position(game, view.selected);
        match before {
            Some(seen) if seen == now => {}
            Some(seen) if (seen.zoom, seen.pane) != (now.zoom, now.pane) => {
                let middle = selected.unwrap_or_else(|| self.frame.middle(map));
                self.frame.center(middle, map);
            }
            _ => self.frame.center(view.center, map),
        }
        self.seen = Some(now);
        self.set_bars(map);
        parts
    }

    /// Sets the bars to where the map is.
    fn set_bars(&mut self, map: Size) {
        let (far, (line, page)) = (self.frame.furthest(map), self.frame.steps(map));
        for (bar, at, far) in [
            (&mut self.across, self.frame.corner.x, far.x),
            (&mut self.down, self.frame.corner.y, far.y),
        ] {
            bar.at = at - EDGE;
            bar.shown = page + 1;
            bar.total = far - EDGE + bar.shown;
            bar.line = line;
        }
    }

    /// Where the parts of the pane were when it was last laid out.
    fn parts(&self) -> Option<Parts> {
        self.seen.map(|seen| parts(&self.frame, seen.pane))
    }

    /// The commanded fleet's chosen stop and how many it has.
    fn chosen_stop(session: &Session) -> (Command, usize, usize) {
        let (game, view) = (&session.game, &session.view);
        let stops = find::commanded(game, view).map_or(0, |fleet| fleet.waypoints.len());
        (view.command, view.waypoint, stops)
    }

    /// Goes where the chosen stop of the commanded fleet is when something else chose another, and
    /// selects what is there: the stop itself, or after one was taken out whatever lies there.
    fn follow(&mut self, session: &mut Session, map: Size) {
        let now = Self::chosen_stop(session);
        let before = self.stop.replace(now);
        let Some(before) = before.filter(|before| *before != now && before.0 == now.0) else {
            return;
        };
        let (game, view) = (&session.game, &session.view);
        let stop = find::commanded(game, view).and_then(|fleet| fleet.waypoints.get(now.1));
        let Some(at) = stop.map(|stop| stop.position) else {
            return;
        };
        let scan = if now.2 < before.2 {
            nearest(game, view, at, ANYTHING | HERE)
        } else {
            let mut scan = nearest(game, view, at, WAYPOINT);
            scan.waypoint = Some(now.1);
            scan
        };
        self.select(session, scan, false, map);
        self.frame.reveal(at, map);
        self.scrolled(map, &mut session.view);
    }

    /// Scrolls with a bar that the mouse is on or holds. Whether the mouse was meant for the bars.
    fn scroll(&mut self, input: &Input, parts: &Parts, world: &mut World) -> bool {
        // The line a bar shares with the map is not a part of it.
        let pressed = |bar: Option<Rect>, dx: i32, dy: i32| {
            let inside =
                bar.map(|bar| Rect::new(bar.left + dx, bar.top + dy, bar.right, bar.bottom));
            inside.is_some_and(|inside| inside.contains(input.at))
        };
        let held = self.across.is_held() || self.down.is_held();
        let on_bar = pressed(parts.across, 0, 1) || pressed(parts.down, 1, 0);
        if !held && !(input.pressed() && on_bar) {
            return false;
        }
        let map = Size::new(parts.map.width(), parts.map.height());
        let far = self.frame.furthest(map);
        if let Some(area) = parts.across {
            if self.across.handle(input, area) {
                self.frame.corner.x = (EDGE + (self.across.at & !3)).min(far.x);
            }
        }
        if let Some(area) = parts.down {
            if self.down.handle(input, area) {
                self.frame.corner.y = (EDGE + (self.down.at & !3)).min(far.y);
            }
        }
        if let Some(session) = &mut world.session {
            self.scrolled(map, &mut session.view);
        }
        true
    }

    /// Tells the view where the map has gone by itself, so that it is not taken there again.
    fn scrolled(&mut self, map: Size, view: &mut View) {
        let middle = self.frame.middle(map);
        view.center = middle;
        if let Some(seen) = &mut self.seen {
            seen.center = middle;
        }
        self.set_bars(map);
    }

    /// What the lines below the map tell: of what the mouse holds something over, or of what is
    /// selected.
    fn told(&self, session: &Session, world: &World) -> Told {
        let (game, view, art) = (&session.game, &session.view, &world.art);
        let selection = Told::of_selection(game, view, art);
        match self.hold {
            Some(Hold::Stop {
                over: Some(target), ..
            }) => match selection.distance {
                Some(from) => Told::of_target(game, view, art, (&target.scan, target.at), from),
                None => selection,
            },
            Some(Hold::Tape {
                from,
                over: Some(target),
            }) => Told::of_target(game, view, art, (&target.scan, target.at), (from, None)),
            _ => selection,
        }
    }
}

impl Pane for MapPane {
    fn draw(&mut self, canvas: &mut Canvas, size: Size, world: &World) {
        let Some(session) = &world.session else {
            return;
        };
        let parts = self.settle(session, size);
        if !self.marks.as_ref().is_some_and(|marks| marks.fit(canvas)) {
            self.marks = Marks::new(&world.art, canvas);
        }
        let Some(marks) = &self.marks else { return };
        let sight = Sight {
            game: &session.game,
            view: &session.view,
            marks,
            frame: self.frame,
            size: Size::new(parts.map.width(), parts.map.height()),
            hold: self.hold,
        };
        let flash = self.flashed.is_some_and(|since| world.now < since + FLASH);
        canvas.within(parts.map, |canvas| {
            draw::draw(canvas, &sight);
            if flash {
                lines::cross(canvas, &sight);
            }
        });
        status::draw(canvas, parts.status, &self.told(session, world));
        if let Some(area) = parts.across {
            self.across.draw(canvas, area);
        }
        if let Some(area) = parts.down {
            self.down.draw(canvas, area);
        }
        if parts.across.is_some() && parts.down.is_some() {
            let corner = Rect::new(
                size.width - BAR + 1,
                size.height - BAR + 1,
                size.width,
                size.height,
            );
            canvas.fill(corner, FACE);
        }
    }

    fn handle(&mut self, input: &Input, size: Size, world: &mut World) -> Answer {
        let Some(session) = &mut world.session else {
            return Answer::Nothing;
        };
        let parts = self.settle(session, size);
        let map = Size::new(parts.map.width(), parts.map.height());
        // The view hears where the map has settled, so that it can be asked to go there again.
        if session.view.center != self.frame.middle(map) {
            self.scrolled(map, &mut session.view);
        }
        self.follow(session, map);
        if let Some(at) = session.view.reveal.take() {
            self.reveal(at, map, &mut session.view);
        }
        // The filter forgets a design that is gone, and does not let another through in its place.
        let there = ship_designs(&session.game).fold(0, |all, (slot, _)| all | 1 << slot);
        if session.view.designs & !there != 0 {
            session.view.designs &= there;
            session.view.remember(&mut world.settings);
        }
        self.mods = input.mods;
        if self.hold.is_none() && self.scroll(input, &parts, world) {
            return Answer::Nothing;
        }
        let answer = match input.event {
            Event::Press(button) => self.press(button, input, world),
            Event::Double(Button::Left) => self.press(Button::Left, input, world),
            Event::Release(button) => self.release(button, world),
            Event::Move => {
                self.drag(input, world);
                Answer::Nothing
            }
            // The original measures on and on, so that Shift alone changes what it measures to.
            Event::Tick if matches!(self.hold, Some(Hold::Tape { .. })) => {
                self.drag(input, world);
                Answer::Nothing
            }
            Event::Text(sign) => {
                self.typed(sign, input.now, world);
                Answer::Nothing
            }
            _ => Answer::Nothing,
        };
        self.stop = world.session.as_ref().map(Self::chosen_stop);
        answer
    }

    fn reply(&mut self, reply: Reply, world: &mut World) -> Answer {
        self.answered(&reply, world);
        self.stop = world.session.as_ref().map(Self::chosen_stop);
        Answer::Nothing
    }

    /// The bars belong to the frame of the original's window, where a press gives nothing the keyboard.
    fn took_keyboard(&self) -> bool {
        !self.across.is_held() && !self.down.is_held()
    }

    fn pointer(&self, at: Point, _size: Size, world: &World) -> Option<&'static str> {
        self.pointer_at(at, world.session.as_ref()?)
    }
}

impl MapPane {
    /// The keys of the map: the two that zoom, and the one that shows where the selection is.
    fn typed(&mut self, sign: char, now: f64, world: &mut World) {
        let Some(session) = &mut world.session else {
            return;
        };
        let zoom = session.view.zoom;
        session.view.zoom = match sign {
            '-' => zoom.saturating_sub(1),
            '+' => (zoom + 1).min(ZOOMS.len() - 1),
            'v' | 'V' => {
                self.flashed = Some(now);
                return;
            }
            _ => return,
        };
        session.view.remember(&mut world.settings);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bars_show_where_the_universe_does_not_fit() {
        let frame = |zoom| Frame {
            zoom,
            corner: Point::new(EDGE, EDGE),
            universe: 800,
        };
        let pane = Size::new(620, 494);
        let small = parts(&frame(2), pane);
        assert_eq!((small.across, small.down), (None, None));
        assert_eq!(small.status, Rect::at(0, 442, 620, 52));
        let high = parts(&frame(3), pane);
        assert_eq!(
            (high.across, high.down),
            (None, Some(Rect::new(603, 0, 620, 494)))
        );
        let full = parts(&frame(4), pane);
        assert_eq!(full.map, Rect::at(0, 0, 603, 425));
        assert_eq!(full.across, Some(Rect::new(0, 477, 604, 494)));
        assert_eq!(full.down, Some(Rect::new(603, 0, 620, 478)));
    }
}
