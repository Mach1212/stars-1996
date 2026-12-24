//! The graph of the score sheet: one of the figures of every player, year by year.

use super::{figure, FONT, GRAY, LABELS, LINE, SCORE};
use crate::game::Game;
use crate::gfx::{Canvas, Color, Font, Point, Rect, Size};
use crate::win::look::{diamond, HILITE, SHADOW, TEXT};
use crate::win::menu::Item;
use crate::win::popup::PopupMenu;
use crate::win::Answer;
use crate::world::World;

pub const SIZE: Size = Size::new(600, 400);
/// `History of `
const HISTORY_OF: u16 = 0x3b5;
const TITLE_FONT: Font = Font::Arial10Bold;
const TITLE_LINE: i32 = TITLE_FONT.height();
/// The black sheet, without the two pixels of its sunk edge.
const SHEET: Rect = Rect::new(
    48,
    TITLE_LINE + LINE,
    SIZE.width - 48,
    SIZE.height - 4 * LINE,
);
/// The year a game begins.
const BEGINNING: i32 = 2400;
/// Whose line is which, but for the player's own, which is white.
const COLORS: [Color; 16] = [
    Color::YELLOW,
    Color::RED,
    Color::GREEN,
    Color::BLUE,
    Color::YELLOW,
    Color(255, 0, 255),
    Color(0, 255, 255),
    Color::DARK_RED,
    Color::DARK_GREEN,
    Color::DARK_BLUE,
    GRAY,
    Color(0, 127, 127),
    Color::RED,
    Color::BLUE,
    Color::DARK_YELLOW,
    GRAY,
];

/// Whether a press there asks for another graph.
pub fn on_title(at: Point) -> bool {
    at.y > 2 && at.y < TITLE_LINE + LINE - 2
}

/// Opens the menu of the graphs.
pub fn choose(world: &World, shown: usize, at: Point) -> Answer {
    let items = (0..=SCORE).map(|graph| Item::Command {
        id: u16::try_from(graph).unwrap_or(0),
        text: title(world, graph),
        enabled: true,
        checked: graph == shown,
    });
    PopupMenu::answer(items.collect(), at)
}

fn title(world: &World, graph: usize) -> String {
    let label = world.text(LABELS + u16::try_from(graph).unwrap_or(0));
    format!("{}{}", world.text(HISTORY_OF), label.trim_end_matches(':'))
}

fn color(game: &Game, player: usize) -> Color {
    if player == game.me {
        Color::WHITE
    } else {
        COLORS[player % COLORS.len()]
    }
}

/// The first turn the graph shows, how many years it reaches, and how many lie between two lines.
fn years(turn: i32) -> (i32, i32, i32) {
    let reach = match (turn + 4) / 5 * 5 {
        reach @ ..=50 => reach,
        reach @ 51..=100 => (reach + 5) / 10 * 10,
        _ => 100,
    };
    ((turn - 100).max(0), reach, if reach <= 50 { 5 } else { 10 })
}

/// How far apart the lines across are, by the highest figure.
fn step(most: i32) -> i32 {
    const STEPS: [(i32, i32); 9] = [
        (12, 1),
        (25, 2),
        (60, 5),
        (120, 10),
        (300, 25),
        (600, 50),
        (1200, 100),
        (6000, 500),
        (12000, 1000),
    ];
    let fits = STEPS.iter().find(|(up_to, _)| most <= *up_to);
    fits.map_or(most / 12 / 500 * 500, |(_, step)| *step)
}

pub fn draw(canvas: &mut Canvas, world: &World, game: &Game, graph: usize) {
    let top = LINE / 2;
    let heading = Rect::new(SHEET.left, top, SHEET.right, top + TITLE_LINE);
    canvas.text_in(heading, &title(world, graph), TITLE_FONT, TEXT);
    diamond(
        canvas,
        Rect::at(15, top, TITLE_LINE, TITLE_LINE),
        Color::BLUE,
    );
    sheet(canvas);

    let area = SHEET.grow(-2, -2);
    let (first, reach, between) = years(i32::from(game.state.turn));
    // In the first year there is nothing to show, not even the year.
    if reach == 0 {
        return;
    }
    for at in (0..=reach).step_by(usize::try_from(between).unwrap_or(1)) {
        let x = area.left + area.width() * (at / between) / (reach / between);
        let year = (BEGINNING + first + at).to_string();
        canvas.text_centered(x, area.bottom + 6, &year, FONT, TEXT);
        if at > 0 && at < reach {
            canvas.fill(Rect::at(x, SHEET.top, 1, SHEET.height()), SHADOW);
        }
    }

    let years = game.state.timeline.iter().flatten();
    let Some(most) = years.map(|year| figure(&year.score, graph)).max() else {
        return;
    };
    let most = most.max(5);
    let height = |figure: i32| {
        let up = i64::from(figure) * i64::from(area.height()) / i64::from(most);
        area.bottom - i32::try_from(up).unwrap_or(0)
    };
    let lines = (1..).map(|n| n * step(most)).take_while(|n| *n < most);
    for figure in lines {
        let y = height(figure);
        if y < area.top + LINE / 2 {
            break;
        }
        canvas.text_right(area.left - 6, y - LINE / 2, &figure.to_string(), FONT, TEXT);
        canvas.fill(Rect::at(SHEET.left, y, SHEET.width(), 1), SHADOW);
    }

    let known = || game.state.timeline.iter().enumerate();
    let mut y = area.top + 6;
    for (player, _) in known().filter(|(_, years)| !years.is_empty()) {
        let name = game.race_name(player, true);
        canvas.text(area.left + 6, y, &name, FONT, color(game, player));
        y += LINE;
    }
    for (player, years) in known() {
        let shown = years.iter().filter_map(|year| {
            let at = i32::from(year.turn) - first;
            let x = area.left + at * area.width() / reach;
            (0..=reach)
                .contains(&at)
                .then(|| Point::new(x, height(figure(&year.score, graph))))
        });
        let shown: Vec<Point> = shown.collect();
        let color = color(game, player);
        if let [only] = shown[..] {
            canvas.fill(Rect::at(only.x, only.y, 1, 1), color);
        }
        for ends in shown.windows(2) {
            canvas.line(ends[0], ends[1], color);
        }
    }
}

/// The black sheet with its edge, two pixels wide, sunk into the dialog.
fn sheet(canvas: &mut Canvas) {
    let Rect {
        left,
        top,
        right,
        bottom,
    } = SHEET;
    let (width, height) = (SHEET.width(), SHEET.height());
    canvas.fill(SHEET, Color::BLACK);
    for (area, color) in [
        (Rect::at(left - 1, bottom, width + 3, 1), HILITE),
        (Rect::at(left - 2, bottom + 1, width + 4, 1), HILITE),
        (Rect::at(right, top - 1, 1, height + 3), HILITE),
        (Rect::at(right + 1, top - 2, 1, height + 4), HILITE),
        (Rect::at(left - 2, top - 2, width + 3, 1), SHADOW),
        (Rect::at(left - 2, top - 1, width + 2, 1), SHADOW),
        (Rect::at(left - 2, top - 2, 1, height + 3), SHADOW),
        (Rect::at(left - 1, top - 2, 1, height + 2), SHADOW),
    ] {
        canvas.fill(area, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_graph_reaches_a_hundred_years_back_at_most() {
        assert_eq!(years(1), (0, 5, 5));
        assert_eq!(years(25), (0, 25, 5));
        assert_eq!(years(51), (0, 60, 10));
        assert_eq!(years(157), (57, 100, 10));
    }

    #[test]
    fn the_lines_across_keep_apart() {
        assert_eq!([12, 13, 98, 148, 2469].map(step), [1, 2, 10, 25, 500]);
        assert_eq!(step(45000), 3500);
    }
}
