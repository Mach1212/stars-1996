//! The dialogs of the game.

pub mod merge;
pub mod production;
pub mod relations;
pub mod rename;
pub mod research;
pub mod split;
pub mod templates;
pub mod transfer;
pub mod zip_orders;

use crate::gfx::Point;
use crate::world::World;

/// The pointer with a question mark, over what says more when it is pressed: its number among the
/// original's cursors.
pub const ARROW_HELP: &str = "264";

/// Where a dialog was left the last time, by the name the settings keep its place under.
#[must_use]
pub fn place(world: &World, name: &str) -> Option<Point> {
    let kept: String = world.settings.get(name)?;
    let (x, y) = kept.split_once(',')?;
    Some(Point::new(x.parse().ok()?, y.parse().ok()?))
}

/// Remembers where a dialog was left.
pub fn stick(world: &mut World, name: &str, corner: Point) {
    world
        .settings
        .set(name, format!("{},{}", corner.x, corner.y));
}
