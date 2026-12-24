//! The Battle VCR: a battle of the year played back on its board.

mod board;

use stars_core::race::lrt;
use stars_core::ShipDesign;
use stars_formats::resources::art::{self, EmblemSize, ShipSize};
use stars_formats::resources::Name;

use self::board::{Board, Token, SQUARES};
use crate::art::pointer;
use crate::art::Art;
use crate::game::Game;
use crate::gfx::{Canvas, Color, Font, Point, Rect, Size};
use crate::guide;
use crate::hull::{stack_popup, Damage, Stack};
use crate::input::{Button, Event, Input, Key};
use crate::tutorial::{self, Dialog};
use crate::win::form::{CANCEL, HELP, OK};
use crate::win::look::{arrow_btn, raise, Arrow, Repeat, HILITE, SHADOW, TEXT};
use crate::win::menu::Item;
use crate::win::popup::PopupMenu;
use crate::win::text::fill;
use crate::win::{Answer, Form, Reply, Window};
use crate::world::World;

const TEMPLATE: u16 = 160;
/// The setting that keeps where the window was left.
const STICKY: &str = "VCRWin";
const TOPIC: u32 = 1082;
/// The buttons, left to right: to the start, back, play or pause, forward, to the end.
const START: u16 = 161;
const BACK: u16 = 162;
const PLAY: u16 = 163;
const FORWARD: u16 = 164;
const END: u16 = 165;
/// The board: its side, a square's side, and a square's side with the line between squares.
const BOARD: i32 = 673;
const SQUARE: i32 = 64;
const CELL: i32 = SQUARE + 3;
/// What is right of the board, and what is below it to the buttons.
const SIDE: i32 = 250;
const BELOW: i32 = 24;
/// Where the text at the right begins, and where the selection's block does.
const TEXT_LEFT: i32 = BOARD + 14;
const SELECTION_TOP: i32 = 200;
/// A line of text, and the gap after the first two.
const LINE: i32 = 14;
const GAP: i32 = 4;
const SPEEDS: i32 = 5;
/// A phase lasts this long at speed 0, less `SPEED_STEP` for each speed above it.
const PHASE: f64 = 570.0;
const SPEED_STEP: f64 = 120.0;
/// A phase at speed 0 once an arrow of the speed was let go while the recording plays.
const PHASE_AFTER_ARROW: f64 = 470.0;
/// A torpedo's frame lasts this long at speed 0, less `FRAME_STEP` for each speed above it.
const FRAME: f64 = 35.0;
const FRAME_STEP: f64 = 10.0;
/// How many frames a torpedo flies for each square between the ships.
const FRAMES_PER_SQUARE: i32 = 8;
const ICON: i32 = 32;
const SPIN: i32 = 14;
/// The pens of beams: the lesser kind, and the better.
const BEAM: Color = Color::RED;
const BEAM_HIGH: Color = Color::BLUE;
const FOCUS: Color = Color::DARK_BLUE;
const ACTING: Color = Color::DARK_BLUE;
const HURT: Color = Color::DARK_RED;
const PHASE_TEXT: u16 = 0x4e3;
const SPEED_TEXT: u16 = 0x4e4;
const DESIGN_COUNT: u16 = 0x355;
const DOING: u16 = 0x4a3;
const SHIELD_DAMAGE: u16 = 0x491;
const ARMOR_DAMAGE: u16 = 0x492;
const DESTROYING: u16 = 0x490;
const AND: u16 = 0x253;
const NO_DAMAGE: u16 = 0x50e;
const SOME_DEFLECTED: u16 = 0x4bf;
const ALL_DEFLECTED: u16 = 0x50d;
const SELECTION: u16 = 0x493;
const INITIATIVE: u16 = 0x4fa;
const MOVEMENT: u16 = 0x49a;
const ARMOR: u16 = 0x499;
const DAMAGE_NONE: u16 = 0x498;
const DAMAGE_SHIPS: u16 = 0x496;
const DAMAGE_BASE: u16 = 0x497;
const SHIELDS: u16 = 0x494;
const SHIELDS_NONE: u16 = 0x495;
const JAMMING: u16 = 0x4c0;
const TACTIC: u16 = 0x4f5;
const TACTIC_MOVES: u16 = 0x4f6;
const PRIMARY: u16 = 0x4f7;
const SECONDARY: u16 = 0x4f8;
const DEAD: u16 = 0x4a8;
const TARGETS: u16 = 0x18c;
const TACTICS: u16 = 0x194;
/// Texts the program has as plain constants.
const ATTACKS: &str = "attacks ";
const MOVES: [&str; 10] = [
    "--", "\u{bd}", "\u{be}", "1", "1\u{bc}", "1\u{bd}", "1\u{be}", "2", "2\u{bc}", "2\u{bd}",
];
/// The weapon flags of a hit.
const BEAM_LOW: u8 = 0x01;
const BEAM_HIGH_FLAG: u8 = 0x02;
const TORPEDO: u8 = 0x04;
const NO_HIT: u8 = 0x40;
const DEFLECTED: u8 = 0x80;

/// What a token looks like and is called.
#[derive(Debug, Clone)]
struct Look {
    picture: u16,
    logo: u8,
    design: String,
}

/// A torpedo in flight, drawn frame by frame.
#[derive(Debug, Clone, Copy)]
struct Flight {
    from: Point,
    to: Point,
    frames: i32,
    frame: i32,
    due: f64,
}

pub struct BattleWindow {
    form: Form,
    board: Board,
    looks: Vec<Look>,
    speed: i32,
    playing: Option<Timer>,
    /// The torpedoes still to fly before the phase's hits show.
    flights: Vec<Flight>,
    spinning: Option<Spin>,
    /// Whether the arrows of the speed do nothing. The designer's panel, which draws the note about
    /// a stack's design, forgets in the original where they are, until the window draws itself
    /// anew: at a step, or a press on a square.
    arrows_lost: bool,
    menu_square: Option<u8>,
}

/// The timer of a recording that plays.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Timer {
    /// When the next phase is due.
    due: f64,
    /// How long after it the one after that is.
    every: f64,
}

/// An arrow of the speed that is held. The original's loop for it takes all that happens until
/// the left button of the mouse is let go, the time of the recording too.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Spin {
    /// The left arrow, which slows the recording down, or the right one.
    slower: bool,
    repeat: Repeat,
}

/// How long a phase lasts once an arrow of the speed was let go while the recording plays, until
/// Play is pressed again. The original sets its timer anew then, with less time than Play does:
/// less than none at the highest speed, which Windows takes for a little over a minute.
fn after_arrow(speed: i32) -> f64 {
    (PHASE_AFTER_ARROW - SPEED_STEP * f64::from(speed)).rem_euclid(65536.0)
}

/// The design of a token: the owner's own, or as it was seen.
fn design_of(game: &Game, owner: usize, slot: u8) -> Option<ShipDesign> {
    let own = game
        .state
        .designs
        .get(owner)
        .and_then(|d| d.get(usize::from(slot)));
    if let Some(own) = own.filter(|d| d.hull_id >= 0) {
        return Some(own.clone());
    }
    let seen = game.designs_seen.get(&(owner, usize::from(slot)))?;
    let mut design = stars_core::load::design_from_record(seen);
    design.hull_id = game.hull(owner, slot);
    Some(design)
}

impl BattleWindow {
    /// The recording `battle_index` of `game.battles`, or nothing when there is no such battle.
    #[must_use]
    pub fn new(world: &World, battle_index: usize) -> Option<Self> {
        let game = &world.session.as_ref()?.game;
        let record = game.battles.get(battle_index)?.clone();
        let mut looks = Vec::new();
        let mut tokens = Vec::new();
        for token in &record.tokens {
            let owner = usize::from(token.player);
            let player = game.state.players.get(owner);
            let regenerating = player.is_some_and(|p| p.race.has_lrt(lrt::REGENERATING_SHIELDS));
            let design = design_of(game, owner, token.design);
            // What another race has is only known as the plans tell it.
            let armor = design.as_ref().map_or(0, |d| i32::from(d.stored_armor));
            let shields = design.as_ref().map_or(0, |d| d.shields(regenerating));
            tokens.push(Board::token(token, armor, shields));
            looks.push(Look {
                picture: design.as_ref().map_or(0, |d| u16::from(d.picture)),
                logo: player.map_or(0, |p| p.logo),
                design: game
                    .design_name(owner, token.design)
                    .unwrap_or("")
                    .to_string(),
            });
        }
        let mut form = Form::new(&world.art.pack().dialog(TEMPLATE).ok()?);
        let buttons = [START, BACK, PLAY, FORWARD, END, OK, HELP];
        for (i, id) in buttons.into_iter().enumerate() {
            let area = form.get(id).area;
            let width = area.width();
            let left =
                BOARD / 2 + 8 - 7 * width / 2 - 24 + (width + 8) * i32::try_from(i).unwrap_or(0);
            form.get_mut(id).area = Rect::at(left, BOARD + 16, width, area.height());
        }
        form.size = Size::new(
            BOARD + SIDE - 10,
            BELOW + BOARD + form.get(OK).area.height(),
        );
        let mut window = Self {
            form,
            board: Board::new(record, tokens),
            looks,
            speed: world
                .settings
                .get("VCRSpeed")
                .unwrap_or(1)
                .clamp(0, SPEEDS - 1),
            playing: None,
            flights: Vec::new(),
            spinning: None,
            arrows_lost: false,
            menu_square: None,
        };
        window.enable();
        // As it opens, the first button that can be used has the keyboard and looks like it.
        window.form.focus_first();
        Some(window)
    }

    /// The buttons that can be used at this phase. At either end the original moves the keyboard
    /// itself, off the button that brought the phase about and is disabled now: that one keeps the
    /// look of the button Enter presses, which a disabled button does not show.
    fn enable(&mut self) {
        let (step, last) = (self.board.step, self.board.last);
        for id in [START, BACK] {
            self.form.enable(id, step > -1);
        }
        for id in [PLAY, FORWARD, END] {
            self.form.enable(id, step < last);
        }
        if step == -1 {
            self.form.hand_keyboard(PLAY);
        } else if step == last {
            self.form.hand_keyboard(OK);
        }
    }

    fn interval(&self) -> f64 {
        PHASE - SPEED_STEP * f64::from(self.speed)
    }

    fn frame_time(&self) -> f64 {
        FRAME - FRAME_STEP * f64::from(self.speed)
    }

    /// Shows a phase, and sets the torpedoes of its hits flying when the speed allows.
    fn show(&mut self, step: i32, animate: bool, now: f64) {
        self.arrows_lost = false;
        self.board.go(step.clamp(-1, self.board.last));
        self.flights.clear();
        if animate && self.speed < SPEEDS - 1 {
            self.flights = self.torpedoes(now);
        }
        self.enable();
    }

    fn press(&mut self, id: u16, input: &Input, world: &mut World) -> Answer {
        let by = if input.mods.ctrl {
            100
        } else if input.mods.shift {
            10
        } else {
            1
        };
        let step = self.board.step;
        let was_playing = self.playing.take().is_some();
        match id {
            START => self.show(-1, false, input.now),
            BACK => self.show(step - by, false, input.now),
            PLAY if !was_playing => {
                let every = self.interval();
                let due = input.now + every;
                self.playing = Some(Timer { due, every });
                self.show(step + 1, true, input.now);
            }
            FORWARD => self.show(step + by, true, input.now),
            END => self.show(self.board.last, false, input.now),
            OK | CANCEL => return Answer::Close(Reply::Ok),
            HELP => return guide::open(world, Some(TOPIC)),
            _ => {}
        }
        Answer::Nothing
    }

    fn tick(&mut self, now: f64) {
        let frame_time = self.frame_time();
        if let Some(flight) = self.flights.first_mut() {
            if now >= flight.due {
                flight.frame += 1;
                flight.due = now + frame_time;
                if flight.frame >= flight.frames {
                    self.flights.remove(0);
                }
            }
            return;
        }
        if let Some(timer) = self.playing.filter(|timer| now >= timer.due) {
            if self.board.step >= self.board.last {
                self.playing = None;
            } else {
                let due = (timer.due + timer.every).max(now);
                self.playing = Some(Timer { due, ..timer });
                self.show(self.board.step + 1, true, now);
            }
        }
    }

    /// One speed down or up, if there is one.
    fn change_speed(&mut self, slower: bool, world: &mut World) {
        self.speed = (self.speed + if slower { -1 } else { 1 }).clamp(0, SPEEDS - 1);
        world.settings.set("VCRSpeed", self.speed);
    }

    /// Goes on with an arrow of the speed that is held: it acts again while the pointer is on it.
    /// When the left button is let go, the timer of a recording that plays starts anew.
    fn follow_spin(&mut self, mut spin: Spin, input: &Input, world: &mut World) {
        if input.released() {
            self.spinning = None;
            if let Some(timer) = &mut self.playing {
                let every = after_arrow(self.speed);
                let due = input.now + every;
                *timer = Timer { due, every };
            }
            return;
        }
        let area = self.spin_areas(&world.art)[usize::from(!spin.slower)];
        if spin.repeat.follow(input, area.contains(input.at)) {
            self.change_speed(spin.slower, world);
        }
        self.spinning = Some(spin);
    }

    /// The middle of a square.
    fn middle(square: u8) -> Point {
        let (x, y) = (i32::from(square & 0xf), i32::from(square >> 4));
        Point::new(
            CELL * x + 10 + SQUARE / 2 + 1,
            CELL * y + 10 + SQUARE / 2 + 1,
        )
    }

    /// Whether a point is on the board, and which square.
    fn square_at(at: Point) -> Option<u8> {
        if at.x <= 8 || at.y < 8 {
            return None;
        }
        let (x, y) = ((at.x - 8) / CELL, (at.y - 8) / CELL);
        let on = (0..i32::from(SQUARES)).contains(&x) && (0..i32::from(SQUARES)).contains(&y);
        on.then(|| u8::try_from(y << 4 | x).unwrap_or(0))
    }

    fn spin_areas(&self, art: &Art) -> [Rect; 2] {
        let text = speed_text(art, self.speed);
        let left = TEXT_LEFT + Font::Arial8Bold.width(&text);
        let top = 8 + LINE + GAP;
        [
            Rect::at(left, top, SPIN, SPIN),
            Rect::at(left + SPIN, top, SPIN, SPIN),
        ]
    }

    /// The targets of the phase's hits, each with its weapons together.
    fn targets(&self) -> Vec<(usize, u8, bool)> {
        let mut targets: Vec<(usize, u8, bool)> = Vec::new();
        for kill in self.board.action().map(|a| &a.kills).into_iter().flatten() {
            let token = usize::from(kill.token);
            let killed = kill.ships_killed != 0;
            match targets.last_mut() {
                Some((last, weapons, dead)) if *last == token => {
                    *weapons |= kill.weapon;
                    *dead |= killed;
                }
                _ => targets.push((token, kill.weapon, killed)),
            }
        }
        targets
    }

    /// The torpedoes of the phase's hits, each from its launcher's edge to the target's middle.
    fn torpedoes(&self, now: f64) -> Vec<Flight> {
        let Some(action) = self.board.action() else {
            return Vec::new();
        };
        let source = self.board.tokens[usize::from(action.token)].square;
        let mut flights = Vec::new();
        for (target, weapons, _) in self.targets() {
            let square = self.board.tokens[target].square;
            if weapons & TORPEDO == 0 || square == source {
                continue;
            }
            let (from, to) = (points(source, square).2, Self::middle(square));
            let (dx, dy) = squares_apart(source, square);
            flights.push(Flight {
                from,
                to,
                frames: dx.abs().max(dy.abs()) * FRAMES_PER_SQUARE,
                frame: 0,
                due: now + self.frame_time(),
            });
        }
        flights
    }

    fn race(game: &Game, owner: u8, capital: bool) -> String {
        let owner = usize::from(owner);
        let named = game
            .state
            .players
            .get(owner)
            .is_some_and(|p| !p.name.is_empty());
        let article = match (named, capital) {
            (false, _) => "",
            (true, true) => "The ",
            (true, false) => "the ",
        };
        format!("{article}{}", game.race_name(owner, true))
    }

    fn design_text(&self, art: &Art, token: usize, ships: i32) -> String {
        let name = &self.looks[token].design;
        if ships > 1 {
            fill(art.string(DESIGN_COUNT), &[name, &ships])
        } else {
            name.clone()
        }
    }

    fn draw_board(&self, canvas: &mut Canvas, art: &Art) {
        canvas.fill(Rect::at(8, 8, BOARD, 2), SHADOW);
        canvas.fill(Rect::at(8, 8, 2, BOARD), SHADOW);
        canvas.fill(Rect::at(9, BOARD + 6, BOARD - 1, 1), HILITE);
        canvas.fill(Rect::at(8, BOARD + 7, BOARD, 1), HILITE);
        canvas.fill(Rect::at(BOARD + 6, 9, 1, BOARD - 3), HILITE);
        canvas.fill(Rect::at(BOARD + 7, 8, 1, BOARD - 2), HILITE);
        for i in 1..i32::from(SQUARES) {
            canvas.fill(Rect::at(CELL * i + 9, 10, 1, BOARD - 4), SHADOW);
            canvas.fill(Rect::at(10, CELL * i + 9, BOARD - 4, 1), SHADOW);
        }
        for square in 0..SQUARES * SQUARES {
            self.draw_square(canvas, art, ((square / SQUARES) << 4) | (square % SQUARES));
        }
    }

    fn draw_square(&self, canvas: &mut Canvas, art: &Art, square: u8) {
        let (x, y) = (i32::from(square & 0xf), i32::from(square >> 4));
        let area = Rect::at(CELL * x + 10, CELL * y + 10, SQUARE + 2, SQUARE + 2);
        canvas.fill(area, TEXT);
        let on: Vec<(usize, &Token)> = self.board.on(square).collect();
        if let Some((first, _)) = on.first() {
            let shown = on
                .iter()
                .find(|(i, _)| Some(*i) == self.board.focus)
                .map_or(*first, |(i, _)| *i);
            let ships: i32 = on.iter().map(|(_, t)| t.ships).sum();
            let stacks = i32::try_from(on.len()).unwrap_or(0);
            self.draw_token(
                canvas,
                art,
                Point::new(area.left + 1, area.top + 1),
                shown,
                stacks,
                ships,
            );
        }
        let focused = match self.board.focus {
            Some(token) => {
                self.board.tokens[token].square == square && self.board.tokens[token].ships > 0
            }
            None => self.board.focus_square == Some(square),
        };
        if focused {
            canvas.fill(Rect::at(area.left, area.top, SQUARE + 1, 2), FOCUS);
            canvas.fill(Rect::at(area.left, area.top, 2, SQUARE + 1), FOCUS);
            canvas.fill(Rect::at(area.left, area.top + SQUARE, SQUARE + 1, 2), FOCUS);
            canvas.fill(Rect::at(area.left + SQUARE, area.top, 2, SQUARE + 1), FOCUS);
        }
    }

    fn draw_token(
        &self,
        canvas: &mut Canvas,
        art: &Art,
        at: Point,
        token: usize,
        stacks: i32,
        ships: i32,
    ) {
        let look = &self.looks[token];
        let picture = art::ship(look.picture, ShipSize::Large);
        art.draw(canvas, picture, Rect::at(at.x, at.y, SQUARE, SQUARE));
        if let Some(emblem) = art::emblem(look.logo, EmblemSize::Medium) {
            art.draw(canvas, emblem, Rect::at(at.x, at.y + 48, 16, 16));
        }
        let font = Font::Small;
        if stacks > 1 {
            canvas.text(at.x + 1, at.y + 1, &stacks.to_string(), font, HILITE);
        }
        if ships > 1 {
            let text = ships.to_string();
            canvas.text(
                at.x + SQUARE - 1 - font.width(&text),
                at.y + 1,
                &text,
                font,
                HILITE,
            );
        }
    }

    fn draw_spin(&self, canvas: &mut Canvas, art: &Art) {
        let arrows = [(Arrow::Left, true), (Arrow::Right, false)];
        for (area, (arrow, slower)) in self.spin_areas(art).into_iter().zip(arrows) {
            let held = self.spinning.filter(|spin| spin.slower == slower);
            let down = held.is_some_and(|spin| spin.repeat.down);
            arrow_btn(canvas, area, arrow, true, down, false);
        }
    }

    /// The lines about the phase's attack, from `y` down; where they end.
    fn draw_attack(&self, canvas: &mut Canvas, art: &Art, game: &Game, mut y: i32) -> i32 {
        let font = Font::Arial8Bold;
        let Some(action) = self.board.action() else {
            return y;
        };
        let acting = usize::from(action.token);
        let token = &self.board.tokens[acting];
        canvas.text(
            TEXT_LEFT,
            y,
            &Self::race(game, token.owner, true),
            font,
            TEXT,
        );
        y += LINE;
        let ink = if Some(acting) == self.board.focus {
            ACTING
        } else {
            TEXT
        };
        canvas.text(
            TEXT_LEFT,
            y,
            &self.design_text(art, acting, token.ships),
            font,
            ink,
        );
        y += LINE;
        let mut deflected = 0;
        let (mut armor_lost, mut shields_lost, mut killed) = (0, 0, 0);
        if let Some(first) = action.kills.first() {
            let target = usize::from(action.target);
            let hit = &self.board.tokens[target];
            let who = Self::race(game, hit.owner, false);
            canvas.text(TEXT_LEFT, y, &format!("{ATTACKS}{who}"), font, TEXT);
            y += LINE;
            let damaged = board::Damage::unpack(first.damage);
            let ink = if damaged.is_none() { TEXT } else { HURT };
            canvas.text(
                TEXT_LEFT,
                y,
                &self.design_text(art, target, hit.ships),
                font,
                ink,
            );
            y += LINE;
            let mut seen = Vec::new();
            for kill in action.kills.iter().rev() {
                let struck = usize::from(kill.token);
                if struck == target && deflected == 0 {
                    deflected |= kill.weapon & (NO_HIT | DEFLECTED);
                }
                killed += i32::from(kill.ships_killed);
                if !seen.contains(&struck) {
                    seen.push(struck);
                    let stats = self.board.stats(struck);
                    armor_lost += self.board.armor[struck] - stats.armor;
                    shields_lost += stats.shields_hit;
                }
            }
            let (x, sy) = (i32::from(hit.square & 0xf), i32::from(hit.square >> 4));
            let doing = fill(art.string(DOING), &[&x, &sy]);
            canvas.text(TEXT_LEFT, y, &doing, font, TEXT);
            y += LINE;
            if shields_lost != 0 {
                let tail = if armor_lost > 0 {
                    art.string(AND)
                } else if killed > 0 {
                    ","
                } else {
                    "."
                };
                let line = fill(art.string(SHIELD_DAMAGE), &[&shields_lost, &tail]);
                canvas.text(TEXT_LEFT, y, &line, font, TEXT);
                y += LINE;
            }
            if armor_lost != 0 {
                let tail = if killed > 0 { "," } else { "." };
                let line = fill(art.string(ARMOR_DAMAGE), &[&armor_lost, &tail]);
                canvas.text(TEXT_LEFT, y, &line, font, TEXT);
                y += LINE;
            }
            if deflected & NO_HIT != 0 && shields_lost == 0 && armor_lost == 0 {
                canvas.text(TEXT_LEFT, y, art.string(NO_DAMAGE), font, TEXT);
                y += LINE;
            }
            if killed > 0 {
                let tail = if killed == 1 { "." } else { "s." };
                let line = fill(art.string(DESTROYING), &[&killed]);
                canvas.text(TEXT_LEFT, y, &format!("{line}{tail}"), font, TEXT);
                y += LINE;
            }
        }
        if deflected != 0 {
            let all = deflected & NO_HIT != 0 && armor_lost == 0;
            let id = if all { ALL_DEFLECTED } else { SOME_DEFLECTED };
            canvas.text(TEXT_LEFT, y, art.string(id), font, HURT);
            y += LINE;
        }
        y
    }

    /// The block about the square and token looked at.
    fn draw_selection(&self, canvas: &mut Canvas, art: &Art, game: &Game, width: i32) {
        let font = Font::Arial8Bold;
        let Some(square) = self.board.focus_square.filter(|s| *s != board::GONE) else {
            return;
        };
        let mut y = SELECTION_TOP;
        let (x, sy) = (i32::from(square & 0xf), i32::from(square >> 4));
        let line = fill(art.string(SELECTION), &[&x, &sy]);
        canvas.text(TEXT_LEFT, y, &line, font, TEXT);
        y += LINE;
        let Some(focus) = self.board.focus else {
            return;
        };
        let token = &self.board.tokens[focus];
        canvas.text(
            TEXT_LEFT,
            y,
            &Self::race(game, token.owner, true),
            font,
            TEXT,
        );
        y += LINE;
        let stats = self.board.stats(focus);
        let lost = token.ships - stats.ships;
        let mut name = if token.ships > 1 || lost != 0 {
            self.design_text(art, focus, token.ships.max(2))
        } else {
            self.looks[focus].design.clone()
        };
        if token.ships <= 1 && lost != 0 {
            let design = &self.looks[focus].design;
            name = fill(art.string(DESIGN_COUNT), &[design, &token.ships]);
        }
        if lost != 0 {
            name.push_str(&format!(" (-{lost})"));
        }
        canvas.text(TEXT_LEFT, y, &name, font, ACTING);
        y += LINE;
        let right = TEXT_LEFT + (width - TEXT_LEFT) / 2;
        if stats.ships <= 0 {
            canvas.text(TEXT_LEFT, y, art.string(DEAD), font, TEXT);
            y += 5 * LINE;
        } else {
            let text = |id: u16, value: i32| fill(art.string(id), &[&value]);
            let initiative = if token.initiative == 0xff {
                0
            } else {
                i32::from(token.initiative)
            };
            canvas.text(TEXT_LEFT, y, &text(INITIATIVE, initiative), font, TEXT);
            let moves = if token.starbase {
                0
            } else {
                usize::from(token.speed) + 1
            };
            let movement = fill(art.string(MOVEMENT), &[&MOVES[moves.min(9)]]);
            canvas.text(right, y, &movement, font, TEXT);
            y += LINE;
            canvas.text(TEXT_LEFT, y, &text(ARMOR, stats.armor), font, TEXT);
            if stats.damage.is_none() {
                canvas.text(right, y, art.string(DAMAGE_NONE), font, TEXT);
            } else {
                let hit = (stats.damage.ships_pct * stats.ships / 100).max(1);
                let depth = (stats.damage.armor_pct / 5).max(1);
                let line = if token.starbase {
                    fill(art.string(DAMAGE_BASE), &[&depth])
                } else {
                    fill(art.string(DAMAGE_SHIPS), &[&hit, &depth])
                };
                canvas.text(right, y, &line, font, HURT);
            }
            y += LINE;
            let shields = token.shields * stats.ships - stats.shields_hit;
            let line = if shields <= 0 {
                art.string(SHIELDS_NONE).to_string()
            } else {
                text(SHIELDS, shields)
            };
            canvas.text(TEXT_LEFT, y, &line, font, TEXT);
            y += LINE;
            if token.jamming != 0 {
                canvas.text(
                    TEXT_LEFT,
                    y,
                    &text(JAMMING, i32::from(token.jamming)),
                    font,
                    TEXT,
                );
                y += LINE;
            }
            if !token.starbase {
                let tactic = art.string(TACTICS + u16::from(token.tactic));
                let line = if token.tactic == 0 {
                    fill(art.string(TACTIC_MOVES), &[&tactic, &token.disengage])
                } else {
                    fill(art.string(TACTIC), &[&tactic])
                };
                canvas.text(TEXT_LEFT, y, &line, font, TEXT);
                y += LINE;
            }
            for (id, target) in [
                (PRIMARY, token.primary_target),
                (SECONDARY, token.secondary_target),
            ] {
                let line = fill(art.string(id), &[&art.string(TARGETS + u16::from(target))]);
                canvas.text(TEXT_LEFT, y, &line, font, TEXT);
                y += LINE;
            }
        }
        let button = Rect::at(TEXT_LEFT, y + GAP, LINE + GAP, LINE + GAP);
        canvas.frame(button, TEXT);
        raise(canvas, button.grow(-1, -1), 1, 2);
        canvas.text_in(button, "?", font, TEXT);
    }

    /// The beams, torpedoes and bursts of the phase's hits.
    fn draw_attack_marks(&self, canvas: &mut Canvas, art: &Art) {
        let Some(action) = self.board.action() else {
            return;
        };
        let source = self.board.tokens[usize::from(action.token)].square;
        let icon = |canvas: &mut Canvas, name: &str, at: Point| {
            let image = art.image(&Name::Text(name.to_string()));
            let to = Rect::at(at.x - ICON / 2, at.y - ICON / 2, ICON, ICON);
            canvas.image(&image, Rect::at(0, 0, ICON, ICON), to);
        };
        let targets = self.targets();
        let flying = !self.flights.is_empty();
        for (target, weapons, _) in &targets {
            let square = self.board.tokens[*target].square;
            if square == source {
                continue;
            }
            let (beam1, beam2, _) = points(source, square);
            let middle = Self::middle(square);
            if weapons & (BEAM_LOW | BEAM_HIGH_FLAG) != 0 {
                let pen = if weapons & BEAM_HIGH_FLAG != 0 {
                    BEAM_HIGH
                } else {
                    BEAM
                };
                canvas.line(beam1, middle, pen);
                canvas.line(beam2, middle, pen);
                icon(canvas, art::VCR_ICONS[0], middle);
            }
            if weapons & TORPEDO != 0 && weapons & NO_HIT == 0 && !flying {
                icon(canvas, art::VCR_ICONS[1], middle);
            }
        }
        if let Some(flight) = self.flights.first() {
            let at = Point::new(
                flight.from.x - (flight.from.x - flight.to.x) * flight.frame / flight.frames,
                flight.from.y - (flight.from.y - flight.to.y) * flight.frame / flight.frames,
            );
            let frame = usize::try_from(flight.frame & 3).unwrap_or(0);
            icon(canvas, art::VCR_ICONS[3 + frame], at);
            return;
        }
        for kill in &action.kills {
            let square = self.board.tokens[usize::from(kill.token)].square;
            let burst = if kill.ships_killed > 0 { 2 } else { 0 };
            icon(canvas, art::VCR_ICONS[burst], Self::middle(square));
        }
    }

    /// The menu of the tokens on a square.
    fn square_menu(&mut self, square: u8, at: Point, game: &Game, art: &Art) -> Answer {
        let attacked = self
            .board
            .action()
            .filter(|a| !a.kills.is_empty())
            .map(|a| self.board.tokens[usize::from(a.target)].square);
        let mut items = Vec::new();
        for (i, token) in self.board.on(square) {
            let owner = game.race_name(usize::from(token.owner), false);
            let mut text = format!("{owner} {}", self.design_text(art, i, token.ships.max(2)));
            if token.ships <= 1 {
                text = format!("{owner} {} * {}", self.looks[i].design, token.ships);
            }
            if attacked == Some(square) {
                let killed: i32 = self
                    .board
                    .action()
                    .map(|a| a.kills.iter().filter(|k| usize::from(k.token) == i))
                    .into_iter()
                    .flatten()
                    .map(|k| i32::from(k.ships_killed))
                    .sum();
                if killed > 0 {
                    text.push_str(&format!(" (-{killed})"));
                }
            }
            items.push(Item::Command {
                id: u16::try_from(i).unwrap_or(0),
                text,
                enabled: true,
                checked: false,
            });
        }
        if items.is_empty() {
            return Answer::Nothing;
        }
        self.menu_square = Some(square);
        PopupMenu::answer(items, at)
    }
}

/// The two points beams leave from, and the one torpedoes do, for a shot from `from` to `to`.
/// What a press on the window itself is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Spot {
    Square(u8),
    /// Right of the board, from its third row down: where the chosen stack is told of.
    Beside,
    Elsewhere,
}

/// The squares are counted from eight pixels in, and what is left of the first one and above it
/// belongs to it, as the original divides.
fn spot(at: Point) -> Spot {
    let squares = i32::from(SQUARES);
    let (x, y) = ((at.x - 8) / CELL, (at.y - 8) / CELL);
    let square = u8::try_from(y << 4 | x).ok();
    match (x < squares, y < squares) {
        (true, true) => square.map_or(Spot::Elsewhere, Spot::Square),
        (false, true) if y >= 2 => Spot::Beside,
        _ => Spot::Elsewhere,
    }
}

fn points(from: u8, to: u8) -> (Point, Point, Point) {
    let third = SQUARE / 3;
    let middle = BattleWindow::middle(from);
    let (top, bottom) = (
        Point::new(middle.x, middle.y - third),
        Point::new(middle.x, middle.y + third),
    );
    let (left, right) = (
        Point::new(middle.x - third, middle.y),
        Point::new(middle.x + third, middle.y),
    );
    let (dx, dy) = squares_apart(from, to);
    let (dx, dy) = (-dx, -dy);
    if dx == 0 || (dx.abs() == 1 && dy.abs() > 2) {
        (right, left, if dy > 0 { top } else { bottom })
    } else if dy == 0 || (dy.abs() == 1 && dx.abs() > 2) {
        (top, bottom, if dx > 0 { left } else { right })
    } else if dx > 0 {
        let beam1 = if dy > 0 { top } else { bottom };
        (beam1, left, Point::new(left.x, beam1.y))
    } else {
        let beam1 = if dy > 0 { top } else { bottom };
        (beam1, right, Point::new(right.x, beam1.y))
    }
}

/// How many squares `to` lies from `from`, across and down.
fn squares_apart(from: u8, to: u8) -> (i32, i32) {
    (
        i32::from(to & 0xf) - i32::from(from & 0xf),
        i32::from(to >> 4) - i32::from(from >> 4),
    )
}

fn speed_text(art: &Art, speed: i32) -> String {
    fill(art.string(SPEED_TEXT), &[&(speed + 1)])
}

impl Window for BattleWindow {
    fn title(&self, world: &World) -> String {
        let dialog = world.art.pack().dialog(TEMPLATE);
        dialog.map_or_else(|_| String::new(), |d| d.caption)
    }

    fn size(&self) -> Size {
        self.form.size
    }

    fn place(&self, world: &World) -> Option<Point> {
        world.settings.window(STICKY).map(|(place, _)| place)
    }

    fn moved(&mut self, corner: Point, world: &mut World) {
        world.settings.keep_window(STICKY, corner, self.form.size);
    }

    fn draw(&mut self, canvas: &mut Canvas, world: &World) {
        let Some(session) = &world.session else {
            return;
        };
        let (art, game) = (&world.art, &session.game);
        let font = Font::Arial8Bold;
        self.draw_board(canvas, art);
        self.draw_attack_marks(canvas, art);
        let mut y = 8;
        let (step, last) = (self.board.step + 2, self.board.last + 2);
        let (round, rounds) = (self.board.round + 1, self.board.rounds + 1);
        let phase = fill(art.string(PHASE_TEXT), &[&step, &last, &round, &rounds]);
        canvas.text(TEXT_LEFT, y, &phase, font, TEXT);
        y += LINE + GAP;
        canvas.text(TEXT_LEFT, y, &speed_text(art, self.speed), font, TEXT);
        self.draw_spin(canvas, art);
        if self.board.step >= 0 {
            y += LINE + GAP;
            self.draw_attack(canvas, art, game, y);
        }
        self.draw_selection(canvas, art, game, self.form.size.width);
        self.form.draw(canvas);
    }

    fn handle(&mut self, input: &Input, world: &mut World) -> Answer {
        let answer = self.answer(input, world);
        tutorial::watch(world, Dialog::Battle, &answer);
        answer
    }

    fn reply(&mut self, reply: Reply, _world: &mut World) -> Answer {
        match (self.menu_square.take(), reply) {
            (Some(square), Reply::Number(token)) => {
                self.board.focus_square = Some(square);
                self.board.focus = usize::try_from(token).ok();
                self.arrows_lost = false;
            }
            (Some(_), _) => {}
            // A note took the window out of use. When it is in use again, the button with the
            // keyboard is the one that looks like Enter presses it.
            (None, _) => self.form.settle(),
        }
        Answer::Nothing
    }

    fn left(&mut self) {
        self.form.rest();
    }

    /// A held arrow of the speed has the mouse wherever the pointer is.
    fn captures(&self) -> bool {
        self.spinning.is_some()
    }

    /// The recording plays on under the note and the menu of a square.
    fn plays_on(&self) -> bool {
        true
    }

    fn pointer(&self, at: Point, _world: &World) -> Option<&'static str> {
        Self::square_at(at).map(|_| pointer::HAND)
    }
}

impl BattleWindow {
    fn answer(&mut self, input: &Input, world: &mut World) -> Answer {
        if let Some(spin) = self.spinning {
            self.follow_spin(spin, input, world);
            return Answer::Nothing;
        }
        if input.event == Event::Tick {
            self.tick(input.now);
        }
        if let Some(act) = self.form.handle(input) {
            return self.press(act.id, input, world);
        }
        match input.event {
            Event::Key(Key::Escape) => Answer::Close(Reply::Ok),
            // The second press of two in a row is none to the window itself, as in the original.
            Event::Press(button @ (Button::Left | Button::Right)) => {
                self.pressed(button == Button::Left, input, world)
            }
            _ => Answer::Nothing,
        }
    }

    /// A press on the window itself: on an arrow of the speed, beside the board for the note about
    /// the design of the stack that is chosen, or on a square. Either button of the mouse holds an
    /// arrow, which acts at once.
    fn pressed(&mut self, left: bool, input: &Input, world: &mut World) -> Answer {
        let spins = self.spin_areas(&world.art);
        let spin = spins.iter().position(|a| a.contains(input.at));
        if let Some(i) = spin.filter(|_| !self.arrows_lost) {
            let repeat = Repeat::start(input.now);
            self.spinning = Some(Spin {
                slower: i == 0,
                repeat,
            });
            self.change_speed(i == 0, world);
            return Answer::Nothing;
        }
        let Some(session) = &world.session else {
            return Answer::Nothing;
        };
        match (spot(input.at), self.board.focus, left) {
            (Spot::Beside, Some(stack), _) => self.design_note(stack, input.screen, world),
            (Spot::Square(square), _, true) => {
                self.board.look(square);
                self.arrows_lost = false;
                Answer::Nothing
            }
            (Spot::Square(square), _, false) => {
                self.square_menu(square, input.screen, &session.game, &world.art)
            }
            _ => Answer::Nothing,
        }
    }

    /// The note about the design of a stack, with what the stack has left at this phase.
    fn design_note(&mut self, index: usize, pointer: Point, world: &World) -> Answer {
        let token = &self.board.tokens[index];
        let stats = self.board.stats(index);
        let damage = (!stats.damage.is_none()).then(|| Damage {
            ships: stats.ships * stats.damage.ships_pct / 100,
            percent: stats.damage.armor_pct,
        });
        let stack = Stack {
            ships: stats.ships,
            armor: stats.armor,
            shields: (token.shields - stats.shields_hit).max(0) * stats.ships,
            mass: token.mass,
            damage,
        };
        let (owner, slot) = (usize::from(token.owner), usize::from(token.design));
        let answer = stack_popup(world, owner, slot, stack, pointer);
        self.arrows_lost |= matches!(answer, Answer::Open(_));
        answer
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_press_is_on_a_square_or_beside_the_board_from_its_third_row_down() {
        let spots = [
            ((4, 311), Spot::Square(0x40)),
            ((300, 4), Spot::Square(0x04)),
            ((677, 142), Spot::Square(0x29)),
            ((678, 142), Spot::Beside),
            ((678, 141), Spot::Elsewhere),
            ((700, 677), Spot::Beside),
            ((700, 678), Spot::Elsewhere),
            ((300, 678), Spot::Elsewhere),
        ];
        for ((x, y), on) in spots {
            assert_eq!(spot(Point::new(x, y)), on, "{x},{y}");
        }
    }

    #[test]
    fn an_arrow_let_go_while_playing_shortens_the_phases_and_stalls_the_highest_speed() {
        let times: Vec<f64> = (0..SPEEDS).map(after_arrow).collect();
        assert_eq!(times, [470.0, 350.0, 230.0, 110.0, 65526.0]);
    }

    #[test]
    fn squares_are_found_under_the_pointer() {
        assert_eq!(BattleWindow::square_at(Point::new(9, 8)), Some(0));
        assert_eq!(
            BattleWindow::square_at(Point::new(8 + CELL * 3 + 1, 8 + CELL * 2)),
            Some(0x23)
        );
        assert_eq!(BattleWindow::square_at(Point::new(8 + CELL * 10, 8)), None);
        assert_eq!(BattleWindow::square_at(Point::new(5, 5)), None);
    }

    #[test]
    fn beams_leave_from_the_sides_facing_across() {
        let (a, b, torpedo) = points(0x00, 0x30);
        let middle = BattleWindow::middle(0x00);
        assert_eq!((a.y, b.y), (middle.y, middle.y));
        assert_eq!(torpedo, Point::new(middle.x, middle.y + SQUARE / 3));
        let (a, b, _) = points(0x00, 0x03);
        assert_eq!((a.x, b.x), (middle.x, middle.x));
    }
}
