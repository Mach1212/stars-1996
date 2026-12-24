//! The two tables of the score sheet, with a column for each player.

use stars_core::victory;
use stars_formats::resources::Name;
use stars_formats::victory as condition;

use super::{color_of, figure, FONT, GRAY, LABELS, LINE, ROW, TOP};
use crate::game::Game;
use crate::gfx::{Canvas, Color, Point, Rect, Size};
use crate::reports::count_text;
use crate::win::look::{FACE, SHADOW, TEXT};
use crate::world::World;

/// `Unarmed Ships:`, the label that says how wide their column is.
const WIDEST_LABEL: u16 = LABELS + 2;
const RANK: usize = 8;
/// `Owns `, `of all planets.` and so on: three texts for each of the nine lines of conditions.
const CONDITIONS: u16 = 0x399;
/// `Exceeds second place score by `, the line that says how wide their column is, which is too
/// narrow for some of the others.
const WIDEST_CONDITION: u16 = CONDITIONS + 9;
/// ` planets.`
const PLANETS: u16 = 0x3b4;
/// `The %s`
const THE: u16 = 0x2ff;
/// The marks of the message filter, of which the first says that a condition is met.
const MARKS: u16 = 199;
const MARK: Rect = Rect::at(0, 0, 14, 12);
/// Where a mark is in its cell.
const MARK_AT: Point = Point::new((ROW - 12) / 2, (ROW - 11) / 2 - LINE / 4);
/// The settings that the lines of conditions speak of. Only the first seven are conditions.
const LINES: [&[usize]; 9] = [
    &[condition::PLANET_CONTROL],
    &[condition::TECH_LEVEL, condition::TECH_FIELDS],
    &[condition::SCORE],
    &[condition::SCORE_EXCESS],
    &[condition::PRODUCTION],
    &[condition::CAPITAL_SHIPS],
    &[condition::HIGH_SCORE_AT],
    &[condition::MUST_MEET],
    &[condition::LEAST_YEARS],
];
const COUNTED: usize = 7;

fn digit() -> i32 {
    FONT.width("9")
}

/// How large the window is for a number of players, and how wide its labels.
pub fn scores_size(world: &World, players: i32, high: i32) -> (Size, i32) {
    let labels = FONT.width(world.text(WIDEST_LABEL)) + 8;
    (Size::new(players * digit() * 5 + labels + 8, high), labels)
}

pub fn conditions_size(world: &World, players: i32, high: i32) -> (Size, i32) {
    let labels = FONT.width(world.text(WIDEST_CONDITION)) + 6 * digit();
    (Size::new(players * ROW + labels + 8, high), labels)
}

pub fn scores(canvas: &mut Canvas, world: &World, game: &Game, labels: i32) {
    let column = 5 * digit();
    names(canvas, world, game, labels + (column - ROW) / 2, column);
    let left = labels + 4;
    grid(canvas, game, left, column, RANK + 1);
    let mut y = TOP;
    for row in 0..=RANK {
        let label = world.text(LABELS + u16::try_from(row).unwrap_or(0));
        canvas.text_right(labels, y, label, FONT, TEXT);
        let figures: Vec<Option<i32>> = (0..game.state.players.len())
            .map(|player| {
                let standing = game.state.standings.get(player).filter(|s| s.known)?;
                Some(match row {
                    RANK => i32::from(standing.rank),
                    _ => figure(&standing.score, row),
                })
            })
            .collect();
        let best = match row {
            RANK => 1,
            _ => figures.iter().flatten().copied().max().unwrap_or(0),
        };
        let mut x = labels + column + 2;
        for (player, figure) in game.state.players.iter().zip(figures) {
            if let Some(figure) = figure.filter(|_| !player.dead) {
                let color = if figure == best { Color::BLUE } else { TEXT };
                canvas.text_right(x, y, &count_text(figure.into()), FONT, color);
            }
            x += column;
        }
        y += ROW;
    }
}

pub fn conditions(canvas: &mut Canvas, world: &World, game: &Game, labels: i32) {
    names(canvas, world, game, labels, ROW);
    let left = labels + 4;
    grid(canvas, game, left, ROW, COUNTED);
    let settings = game.info.victory_bytes();
    let mut y = TOP;
    for (row, spoken_of) in LINES.iter().enumerate() {
        let counted = row < COUNTED;
        let active = !counted || victory::active(&settings, spoken_of[0]);
        if counted {
            marks(canvas, world, game, Point::new(left, y), spoken_of[0]);
        } else if row == COUNTED {
            y += LINE / 2;
        }
        let line = line(world, game, row);
        let width: i32 = line.iter().map(|(text, gap)| FONT.width(text) + gap).sum();
        let mut x = if counted { labels - width } else { 8 };
        let color = if active { TEXT } else { GRAY };
        for (text, gap) in line {
            x += canvas.text(x, y, &text, FONT, color) + gap;
        }
        y += ROW;
    }
}

/// The players' names, slanting down to their columns.
fn names(canvas: &mut Canvas, world: &World, game: &Game, mut left: i32, column: i32) {
    for player in 0..game.state.players.len() {
        let mut name = game.race_name(player, true);
        if !game.state.players[player].name.is_empty() {
            name = world.text(THE).replacen("%s", &name, 1);
        }
        let slant = FONT.width(&name) * 10000 / 14142;
        let at = Point::new(left - slant + ROW, TOP - slant - LINE / 2 - 4);
        canvas.text_turned(at, &name, FONT, -45.0, color_of(game, player));
        left += column;
    }
}

fn grid(canvas: &mut Canvas, game: &Game, left: i32, column: i32, rows: usize) {
    let count = |n: usize| i32::try_from(n).unwrap_or(0);
    let (players, rows) = (count(game.state.players.len()), count(rows));
    let top = TOP - LINE / 4;
    for i in 0..=players {
        canvas.fill(Rect::at(left + i * column, top, 1, rows * ROW + 1), SHADOW);
    }
    for i in 0..=rows {
        canvas.fill(Rect::at(left, top + i * ROW, players * column, 1), SHADOW);
    }
}

/// Marks who meets a condition: in gray where it does not count, in blue for a winner.
fn marks(canvas: &mut Canvas, world: &World, game: &Game, at: Point, which: usize) {
    let marks = world.art.image(&Name::Id(MARKS));
    let active = victory::active(&game.info.victory_bytes(), which);
    let mut to = MARK.shift(at.x + MARK_AT.x, at.y + MARK_AT.y);
    for player in 0..game.state.players.len() {
        let standing = game.state.standings.get(player);
        if standing.is_some_and(|s| s.victory & victory::bit(which) != 0) {
            let color = match color_of(game, player) {
                GRAY => SHADOW,
                _ if !active => SHADOW,
                color => color,
            };
            let ink = |dot| if dot == Color::BLACK { color } else { FACE };
            canvas.image_with(&marks, MARK, to, ink);
        }
        to = to.shift(ROW, 0);
    }
}

/// The words and figures of a line of conditions, with the gap that follows each.
fn line(world: &World, game: &Game, row: usize) -> Vec<(String, i32)> {
    let settings = game.info.victory_bytes();
    let first = CONDITIONS + 3 * u16::try_from(row).unwrap_or(0);
    let word = |n: u16| world.text(first + n).to_string();
    let mut line = vec![(word(0), 0)];
    for (n, which) in (1..).zip(LINES[row]) {
        let value = victory::value(&settings, *which);
        let (figure, gap, after) = match *which {
            condition::PLANET_CONTROL => {
                let planets = value * i32::from(game.info.planets) / 100;
                (planets.to_string(), 4, world.text(PLANETS).to_string())
            }
            condition::SCORE => (value.to_string(), 0, word(n)),
            condition::SCORE_EXCESS => (format!("{value}%"), 0, word(n)),
            _ => (value.to_string(), 4, word(n)),
        };
        line.extend([(figure, gap), (after, 0)]);
    }
    line
}
