//! The lower left of the designer: what the chosen component costs, or what an empty slot takes.

use stars_core::components::slot;
use stars_core::design::true_part_cost;
use stars_core::parts::{Builder, Part};

use crate::game::Game;
use crate::gfx::{Canvas, Color, Font, Rect};
use crate::names::MINERALS;
use crate::win::look::TEXT;
use crate::win::text::{fill, lines};
use crate::world::World;

const COST_OF: u16 = 0x2ef;
const ONE: u16 = 0x2ea;
const MASS: u16 = 0x26f;
const KT: u16 = 0x2ed;
const CAN_HOLD: u16 = 0x2e9;
const REQUIRES: u16 = 0x2e8;
const OR: u16 = 0x2eb;
/// The kinds a slot can take, in the order the words name them, each with the name of its kind.
const KINDS: [(u16, u16); 14] = [
    (slot::BEAM | slot::TORPEDO, 0x43f),
    (slot::SPECIAL_E | slot::SPECIAL_M, 0x440),
    (slot::ARMOR, 0x42f),
    (slot::BEAM, 0x430),
    (slot::BOMB, 0x431),
    (slot::ENGINE, 0x433),
    (slot::MINES, 0x435),
    (slot::MINING, 0x436),
    (slot::SCANNER, 0x439),
    (slot::SHIELD, 0x43a),
    (slot::SPECIAL_E, 0x432),
    (slot::SPECIAL_M, 0x434),
    (slot::TORPEDO, 0x43e),
    (slot::SPECIAL_SB, 0x437),
];

/// What the panel is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    Part { part: Part, count: i32 },
    Empty { allowed: u16, capacity: u8 },
}

/// Draws the panel from the top left of `area`, a line lower for a starbase, which has no mass.
pub fn draw(
    canvas: &mut Canvas,
    world: &World,
    game: &Game,
    choice: Choice,
    area: Rect,
    starbase: bool,
) {
    let (bold, plain) = (Font::Arial8Bold, Font::Arial8);
    let line = plain.height();
    let mut top = area.top;
    if starbase {
        top += line;
    }
    match choice {
        Choice::Empty { allowed, capacity } => {
            let words = words(world, allowed, capacity);
            for text in lines(&words, bold, area.width()) {
                canvas.text(area.left, top, &text, bold, TEXT);
                top += line;
            }
        }
        Choice::Part { part, count } => {
            let many = if count == 1 {
                format!("{}{}", world.text(ONE), part.name)
            } else {
                format!("{count} {}s", part.name)
            };
            let heading = fill(world.text(COST_OF), &[&many]);
            canvas.text(area.left, top, &heading, bold, TEXT);
            let (left, right) = (area.left + 8, area.right - 8);
            let kt = world.text(KT);
            // The original measures this in the bold letters, though it writes the regular ones.
            let end = right - bold.width(kt) - 64;
            let cost = true_part_cost(&part, &Builder::player(game.player()));
            let colors = [Color::BLUE, Color::DARK_GREEN, Color::YELLOW, TEXT];
            let rows = MINERALS.iter().copied().chain(["Resources"]).zip(colors);
            for (i, (name, color)) in rows.enumerate() {
                top += line;
                canvas.text(left, top, name, bold, color);
                let each = cost.minerals.get(i).copied().unwrap_or(cost.resources);
                canvas.text_right(end, top, &(each * count).to_string(), plain, TEXT);
                if i < 3 {
                    canvas.text(end, top, kt, plain, TEXT);
                }
            }
            if !starbase {
                top += line;
                let mass = fill(world.text(MASS), &[&(part.mass * count)]);
                canvas.text(area.left, top, &mass, bold, TEXT);
            }
        }
    }
}

/// What an empty slot takes: how many, and of which kinds, in the singular when only one.
#[must_use]
pub fn words(world: &World, allowed: u16, capacity: u8) -> String {
    let engine = allowed & slot::ENGINE != 0;
    let mut text = world
        .text(if engine { REQUIRES } else { CAN_HOLD })
        .to_string();
    if capacity == 1 {
        text.push_str(world.text(ONE));
    } else {
        text.push_str(&format!("{capacity} "));
    }
    let mut left = allowed;
    while left != 0 {
        let kind = KINDS.iter().find(|(mask, _)| left & mask == *mask);
        let Some((mask, name)) = kind else {
            break;
        };
        left &= !mask;
        let mut word = world.text(*name).to_string();
        if capacity == 1 {
            word = singular(&word);
        }
        text.push_str(&word);
        if left != 0 {
            text.push_str(if left & (left - 1) != 0 {
                ", "
            } else {
                world.text(OR)
            });
        }
    }
    text
}

/// A kind's name for one of it: without its last letter, or two for one that ends in "oes".
fn singular(name: &str) -> String {
    if let Some(stem) = name.strip_suffix("oes") {
        format!("{stem}o")
    } else if let Some(stem) = name.strip_suffix('s') {
        stem.to_string()
    } else {
        name.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_are_named_in_the_singular_without_their_last_letter() {
        assert_eq!(singular("Engines"), "Engine");
        assert_eq!(singular("Torpedoes"), "Torpedo");
        assert_eq!(singular("Armor"), "Armor");
        assert_eq!(singular("Mining Robots"), "Mining Robot");
    }
}
