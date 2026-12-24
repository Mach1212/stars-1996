//! What the game tells about a part: its picture, what it costs and takes to build, and what it
//! does (`DisplayComponentInfo`). The Technology Browser shows it in its window, and a note shows
//! it wherever a part is named, for as long as the mouse button is held.

mod facts;
mod graphs;

use stars_core::bombing::{best_defence_part, FIRST_DEFENCE};
use stars_core::components::{slot, PLANETARY};
use stars_core::design::{costs_double, true_part_cost};
use stars_core::parts::{availability, part, picture_cell, Availability, Builder, Part};
use stars_core::research::cost_of_developing;
use stars_core::Player;

use crate::game::Game;
use crate::gfx::{Canvas, Color, Font, Point, Rect, Size};
use crate::names::MINERALS;
use crate::win::look::{thin_frame, widest_amount, FACE, HILITE, SHADOW, TEXT};
use crate::win::popup::Popup;
use crate::win::slant;
use crate::win::text::fill;
use crate::win::Answer;
use crate::world::World;

const NONE_AVAILABLE: u16 = 0x33c;
const TECH_REQ: u16 = 0x33d;
const NO_TECH: u16 = 0x33e;
const COST_IN_THOUSANDS: u16 = 0x33f;
const COST: u16 = 0x340;
const UNAVAILABLE: u16 = 0x341;
const AVAILABLE: u16 = 0x342;
const MASS: u16 = 0x343;
/// The names of the six fields, each with its colon.
const FIRST_FIELD: u16 = 0x05b;
const BLEEDING_EDGE: &str = "Bleeding Edge";
const RESOURCES: &str = "Resources";
const KT: &str = "kT";

const BOLD: Font = Font::Arial8Bold;
const PLAIN: Font = Font::Arial8;
/// A line of Arial 8 (`dyArial8`), and of the name's Arial 10 (`dyArial10`).
const LINE: i32 = PLAIN.height();
const NAME_LINE: i32 = Font::Arial10.height();
/// Where the part's picture is.
pub const PICTURE: Rect = Rect::at(5, NAME_LINE + 5, 64, 64);
/// The middle of the words under the levels a part asks for.
const STANDING_MIDDLE: i32 = 37;

/// How big the panel is in the browser's window. A note has its border around one that much
/// smaller.
pub const SIZE: Size = Size::new(344, NAME_LINE + 72 + 12 * LINE + 6);

/// What stands between the player and a part.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Standing {
    /// A trait of the race rules it out, or it asks for a level there is not.
    Never,
    /// So much research is still to pay for.
    Costs(i32),
    Available,
}

fn standing(game: &Game, part: &Part) -> Standing {
    let player = game.player();
    let who = Builder::player(player);
    if matches!(
        availability(&who, part.category, part.item),
        Availability::Missing | Availability::Forbidden
    ) {
        return Standing::Never;
    }
    let slow = game.state.slow_tech;
    match cost_of_developing(&part.tech, &player.research, &player.race, slow) {
        None => Standing::Never,
        Some(0) => Standing::Available,
        Some(cost) => Standing::Costs(cost),
    }
}

/// Draws what there is to tell about a part, or that there is none, from the corner of an area
/// of `size`.
pub fn draw(canvas: &mut Canvas, world: &World, size: Size, shown: Option<(u16, usize)>) {
    let Size { width, height } = size;
    canvas.fill(Rect::at(0, height - 1, width, 1), SHADOW);
    canvas.fill(Rect::at(width - 1, 0, 1, height), SHADOW);
    canvas.fill(Rect::at(0, 0, width, 1), HILITE);
    canvas.fill(Rect::at(0, 0, 1, height), HILITE);
    canvas.fill(Rect::at(4, height - LINE * 2 - 2, width - 8, 1), HILITE);
    let found = shown.and_then(|(category, item)| part(category, item));
    let (Some(part), Some(session)) = (found, &world.session) else {
        let area = Rect::new(5, 5, width - 5, height - 5);
        slant::draw(canvas, area, world.text(NONE_AVAILABLE), TEXT);
        return;
    };
    let game = &session.game;
    canvas.text_centered(width >> 1, 3, part.name, Font::Arial10Bold, TEXT);
    if let Some(cell) = picture_cell(part.category, part.picture, 0) {
        world.art.draw(canvas, cell, PICTURE);
    }
    let standing = standing(game, &part);
    let levels_end = requirements(canvas, world, game, &part, standing);
    price(canvas, world, game, &part);

    let left = (levels_end + 4).max(PICTURE.right + 4);
    let data = Rect::new(
        left,
        PICTURE.bottom + 2,
        width - 5,
        height - 5 - LINE * 2 - 4,
    );
    let frame = Rect::new(data.left, data.top, data.right - 1, data.bottom - 1);
    thin_frame(canvas, frame, true);
    let data = data.grow(-3, -3);
    let who = Builder::player(game.player());
    if standing == Standing::Available && costs_double(&part, &who) {
        slant::draw(canvas, data, BLEEDING_EDGE, HILITE);
    }
    let Some(note) = facts::draw(canvas, world, &part, data) else {
        return;
    };
    let foot = Rect::new(4, height - LINE * 2, width - 4, height - 5);
    let color = if standing == Standing::Never {
        Color::DARK_RED
    } else {
        TEXT
    };
    canvas.clipped(foot, |canvas| {
        facts::paragraph(canvas, foot, world.text(note), Font::Small, color);
    });
}

/// The levels a part asks for, those the player lacks in red, and under them what stands between
/// the player and the part. Says where the numbers of the levels end.
fn requirements(
    canvas: &mut Canvas,
    world: &World,
    game: &Game,
    part: &Part,
    standing: Standing,
) -> i32 {
    let mut y = PICTURE.bottom + 2;
    canvas.text(5, y, world.text(TECH_REQ), BOLD, TEXT);
    let names: Vec<&str> = (0..6)
        .map(|field| world.text(FIRST_FIELD + field))
        .collect();
    let widest = names.iter().map(|name| BOLD.width(name)).max();
    let names_end = widest.unwrap_or(0) + 5;
    let levels_end = names_end + BOLD.width("99");
    let reached = game.player().research.levels;
    let asked = (0..).zip(&names).filter(|(field, _)| part.tech[*field] > 0);
    let mut asks = false;
    for (field, name) in asked {
        y += LINE;
        let met = i16::from(part.tech[field]) <= i16::from(reached[field]);
        let color = if met { TEXT } else { Color::DARK_RED };
        canvas.text_right(names_end, y, name, BOLD, color);
        canvas.text_right(levels_end, y, &part.tech[field].to_string(), BOLD, TEXT);
        asks = true;
    }
    if !asks {
        y += LINE;
        canvas.text_centered(STANDING_MIDDLE, y, world.text(NO_TECH), BOLD, TEXT);
    }
    y += LINE + 4;
    match standing {
        Standing::Costs(cost) if cost > 99_999 => {
            let text = fill(world.text(COST_IN_THOUSANDS), &[&((cost + 500) / 1000)]);
            canvas.text(5, y, &text, BOLD, TEXT);
        }
        Standing::Costs(cost) => {
            canvas.text(5, y, &fill(world.text(COST), &[&cost]), BOLD, TEXT);
        }
        Standing::Never => {
            let text = world.text(UNAVAILABLE);
            canvas.text_centered(STANDING_MIDDLE, y, text, BOLD, Color::DARK_RED);
        }
        Standing::Available => {
            canvas.text_centered(STANDING_MIDDLE, y, world.text(AVAILABLE), BOLD, TEXT);
        }
    }
    levels_end
}

/// What one costs the player, beside the picture, and what it weighs. A starbase's hull and
/// what only a starbase carries show half their price, rounded up.
fn price(canvas: &mut Canvas, world: &World, game: &Game, part: &Part) {
    let top = PICTURE.top + (PICTURE.height() - 4 * LINE).max(0) / 2;
    let names_end = BOLD.width(MINERALS[2]) + 77;
    let amounts_end = names_end + widest_amount();
    let cost = true_part_cost(part, &Builder::player(game.player()));
    let halved = matches!(part.category, slot::SB_HULL | slot::SPECIAL_SB);
    let colors = [Color::BLUE, Color::DARK_GREEN, Color::YELLOW, TEXT];
    let names = MINERALS.iter().copied().chain([RESOURCES]);
    for (i, (name, color)) in (0..).zip(names.zip(colors)) {
        let y = top + i * LINE;
        canvas.text_right(names_end, y, name, BOLD, color);
        let whole = cost.minerals.get(i as usize).copied();
        let whole = whole.unwrap_or(cost.resources);
        let amount = if halved { whole - whole / 2 } else { whole };
        canvas.text_right(amounts_end, y, &amount.to_string(), PLAIN, TEXT);
        if i < 3 {
            canvas.text(amounts_end, y, KT, PLAIN, TEXT);
        }
    }
    if part.mass != 0 {
        let text = fill(world.text(MASS), &[&part.mass]);
        canvas.text(amounts_end + 32, top, &text, BOLD, TEXT);
    }
}

/// The defenses that a player's planets have, by their category and number.
#[must_use]
pub fn best_defense(player: &Player) -> (u16, usize) {
    let best = best_defence_part(&player.race, player.research.levels).map(|part| part.id);
    let item = PLANETARY.iter().position(|part| Some(part.id) == best);
    (slot::PLANETARY, item.unwrap_or(FIRST_DEFENCE))
}

/// The note about a part, above and to the left of a point on the screen, for as long as the
/// mouse button is held.
#[must_use]
pub fn popup(world: &World, category: u16, item: usize, pointer: Point) -> Answer {
    if world.session.is_none() || part(category, item).is_none() {
        return Answer::Nothing;
    }
    let inside = Size::new(SIZE.width - 2, SIZE.height - 2);
    // The original keeps where the part's facts are in the numbers its notes share.
    Popup::leaving(
        [Some(true); 2],
        pointer,
        SIZE,
        FACE,
        move |canvas, world| {
            draw(canvas, world, inside, Some((category, item)));
        },
    )
}
