//! The menus of the two diamonds: what a waypoint is aimed at, and orders that are set in one go.

use stars_core::fleet::{grobj, Waypoint};
use stars_core::orders::packet_word;
use stars_formats::{ItemAction, TransportTask, XferAction};

use super::ui::Ctx;
use crate::dialogs::zip_orders::{self, ZipOrder};
use crate::view::Object;
use crate::win::menu::Item;

const CUSTOMIZE: u16 = 0x4af;
const DEEP_SPACE: u16 = 0x351;
/// The orders the game has of its own, as it calls them.
const BUILT_IN: [(&str, Zip); 4] = [
    ("QuikLoad", Zip::QuikLoad),
    ("QuikDrop", Zip::QuikDrop),
    ("WaitLoad", Zip::WaitLoad),
    ("Clear", Zip::Clear),
];
const WORMHOLE: u16 = 2;
const TRADER: u16 = 3;
/// The cargo that fuel is, and how many there are before it.
const FUEL: usize = 4;

/// What a waypoint can be aimed at where it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Planet(u16),
    Space,
    /// By [`stars_core::fleet::Fleet::word`].
    Fleet(u16),
    /// By its number with its kind and owner.
    Thing(u16),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zip {
    QuikLoad,
    QuikDrop,
    WaitLoad,
    Clear,
    /// One the player made, by its place among the four.
    Kept(usize),
    Customize,
}

fn line(id: usize, text: &str, checked: bool) -> Item {
    Item::Command {
        id: u16::try_from(id).unwrap_or(0),
        text: text.replace('&', "&&"),
        enabled: true,
        checked,
    }
}

/// The menu of everything at the chosen waypoint: the planet or space, then the other fleets,
/// then what else is there. The lines answer with their place in the list of targets.
pub fn targets(ctx: &Ctx) -> Option<(Vec<Item>, Vec<Target>)> {
    let fleet = ctx.fleet()?;
    let waypoint = fleet.waypoints.get(ctx.view.waypoint)?;
    let (game, at) = (ctx.game, waypoint.position);
    // Every planet has its place in the universe, whether the player knows more of it or not.
    let planets = game.universe.planets_resolved();
    let there = |planet: &&stars_formats::Planet| {
        i16::try_from(planet.x) == Ok(at.x) && i16::try_from(planet.y) == Ok(at.y)
    };
    let planet = planets.iter().find(there).map(|planet| planet.id);
    let place = planet.map_or(Target::Space, Target::Planet);
    let fleets = game.state.fleets.iter();
    let fleets = fleets.filter(|other| other.position == at && other.word() != fleet.word());
    let fleets = fleets.map(|other| Target::Fleet(other.word()));
    let state = &game.state;
    let thing = |kind: u16, id: u16| Target::Thing(kind << 13 | id & 0x1ff);
    let fields = state.minefields.iter().filter(|field| field.position == at);
    let fields = fields.map(|field| {
        let owner = u16::try_from(field.owner).unwrap_or(0) & 0xf;
        Target::Thing(owner << 9 | field.id & 0x1ff)
    });
    let packets = state.packets.iter().filter(|packet| packet.position == at);
    let packets = packets.map(|packet| Target::Thing(packet_word(packet.owner, packet.id)));
    let holes = state.wormholes.iter().filter(|hole| hole.position == at);
    let traders = state.traders.iter().filter(|trader| trader.position == at);
    let things = fields
        .chain(packets)
        .chain(holes.map(|hole| thing(WORMHOLE, hole.id)))
        .chain(traders.map(|trader| thing(TRADER, trader.id)));
    let groups: [Vec<Target>; 3] = [vec![place], fleets.collect(), things.collect()];
    let aimed_at = match (waypoint.target_class, waypoint.target) {
        (grobj::PLANET | grobj::POSITION, _) => Some(place),
        (grobj::FLEET, Some(word)) => Some(Target::Fleet(word)),
        _ => None,
    };
    let (mut items, mut targets) = (Vec::new(), Vec::new());
    for group in groups.into_iter().filter(|group| !group.is_empty()) {
        if !items.is_empty() {
            items.push(Item::Separator);
        }
        for target in group {
            let name = match target {
                Target::Space => ctx.text(DEEP_SPACE).to_string(),
                Target::Planet(id) => game.planet_name(id.cast_signed()).to_string(),
                Target::Fleet(word) => game.place_name(Object::Fleet(word), &ctx.world.art),
                Target::Thing(word) => game.place_name(Object::Thing(word), &ctx.world.art),
            };
            items.push(line(targets.len(), &name, aimed_at == Some(target)));
            targets.push(target);
        }
    }
    Some((items, targets))
}

pub fn aim_at(waypoint: &mut Waypoint, target: Target) {
    (waypoint.target_class, waypoint.target) = match target {
        Target::Planet(id) => (grobj::PLANET, Some(id)),
        Target::Space => (grobj::POSITION, Some(u16::MAX)),
        Target::Fleet(word) => (grobj::FLEET, Some(word)),
        Target::Thing(word) => (grobj::THING, Some(word)),
    };
}

/// The menu of orders for a transport: the game's own, the player's, and the way to make those.
pub fn zips(ctx: &Ctx) -> (Vec<Item>, Vec<Zip>) {
    let (mut items, mut zips) = (Vec::new(), Vec::new());
    for (name, zip) in BUILT_IN {
        items.push(line(zips.len(), name, false));
        zips.push(zip);
    }
    items.push(Item::Separator);
    let kept = zip_orders::kept(&ctx.world.settings);
    for (slot, order) in kept.iter().enumerate() {
        if let Some(order) = order {
            items.push(line(zips.len(), &order.name, false));
            zips.push(Zip::Kept(slot));
        }
    }
    if kept.iter().any(Option::is_some) {
        items.push(Item::Separator);
    }
    items.push(line(zips.len(), ctx.text(CUSTOMIZE), false));
    zips.push(Zip::Customize);
    (items, zips)
}

/// Sets the orders of a transport in one go. The game's own orders leave the amounts alone that
/// they have no use for.
pub fn apply(orders: &mut TransportTask, zip: Zip, kept: &[Option<ZipOrder>; 4]) {
    let mut act = |kinds: std::ops::Range<usize>, action: XferAction| {
        for item in &mut orders.items[kinds] {
            item.action = action;
        }
    };
    match zip {
        Zip::QuikLoad => {
            act(0..3, XferAction::LoadAll);
            act(3..FUEL, XferAction::None);
            act(FUEL..5, XferAction::LoadDunnage);
        }
        Zip::QuikDrop => {
            act(0..FUEL, XferAction::UnloadAll);
            act(FUEL..5, XferAction::LoadDunnage);
        }
        Zip::WaitLoad => {
            act(0..3, XferAction::WaitPercent);
            act(3..FUEL, XferAction::None);
            act(FUEL..5, XferAction::LoadDunnage);
            for item in &mut orders.items[..3] {
                item.quantity = 100;
            }
        }
        Zip::Clear => {
            let nothing = ItemAction {
                quantity: 0,
                action: XferAction::None,
            };
            orders.items = [nothing; 5];
        }
        Zip::Kept(slot) => {
            if let Some(Some(order)) = kept.get(slot) {
                *orders = order.orders;
            }
        }
        Zip::Customize => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_games_own_orders_keep_other_amounts() {
        let mut orders = TransportTask::decode(&[]);
        orders.items[3].quantity = 250;
        apply(&mut orders, Zip::WaitLoad, &[None, None, None, None]);
        assert_eq!(orders.items[0].action, XferAction::WaitPercent);
        assert_eq!(orders.items[2].quantity, 100);
        assert_eq!(orders.items[3].quantity, 250);
        assert_eq!(orders.items[4].action, XferAction::LoadDunnage);
        apply(&mut orders, Zip::QuikDrop, &[None, None, None, None]);
        assert_eq!(orders.items[3].action, XferAction::UnloadAll);
        assert_eq!(orders.items[0].quantity, 100);
        apply(&mut orders, Zip::Clear, &[None, None, None, None]);
        assert_eq!(orders, TransportTask::decode(&[]));
    }
}
