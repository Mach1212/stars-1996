//! The orders for a transport that the player keeps under a name, and the dialog they are kept in.

use stars_formats::{ItemAction, TransportTask, XferAction};

use super::rename::RenameDialog;
use crate::gfx::{Canvas, Color, Font, Point, Rect, Size};
use crate::guide;
use crate::input::Input;
use crate::names::MINERALS;
use crate::tutorial::{self, Dialog};
use crate::win::form::{CANCEL, HELP, OK};
use crate::win::look::{group_frame, TEXT};
use crate::win::{Answer, Form, Reply, Window};
use crate::world::{Settings, World};

const TEMPLATE: u16 = 89;
const TOPIC: u32 = 1098;
const FIRST: u16 = 1073;
const QUEUE: u16 = 1047;
const IMPORT: u16 = 2070;
const DELETE: u16 = 2071;
const RENAME: u16 = 1051;
const TITLE: u16 = 0x22b;
const UNUSED: u16 = 0x4ad;
const CUSTOM: u16 = 0x4ae;
const CUSTOM_ORDERS: u16 = 0x4b0;
const EMPTY: u16 = 0x4b7;
const ACTIONS: u16 = 0x6d;
/// How many orders the player can keep.
pub const SLOTS: usize = 4;
/// What they are kept under, with their number from 1, and where the dialog was left.
const KEPT: &str = "ZipOrders";
const PLACE: &str = "ZipOrderDlg";
/// Each cargo takes four letters from `a` on: what to do, and the amount in three parts of 16.
const LETTERS: usize = 20;
const LONGEST: usize = LETTERS + 12;
const COLORS: [Color; 5] = [
    Color::BLUE,
    Color::DARK_GREEN,
    Color::YELLOW,
    Color::WHITE,
    Color::RED,
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZipOrder {
    pub name: String,
    pub orders: TransportTask,
}

impl ZipOrder {
    fn read(text: &str) -> Option<Self> {
        let letters = text.as_bytes();
        let coded = letters.get(..LETTERS)?;
        if text.len() > LONGEST || coded.iter().any(|letter| !(b'a'..=b'p').contains(letter)) {
            return None;
        }
        let part = |at: usize| u16::from(coded[at] - b'a');
        let items = std::array::from_fn(|kind| ItemAction {
            action: XferAction::from_raw(coded[4 * kind] - b'a'),
            quantity: part(4 * kind + 1) | part(4 * kind + 2) << 4 | part(4 * kind + 3) << 8,
        });
        Some(Self {
            name: text.get(LETTERS..)?.to_string(),
            orders: TransportTask { items },
        })
    }

    fn write(&self) -> String {
        let mut text = String::new();
        for item in &self.orders.items {
            let parts = [
                u16::from(item.action.to_raw()),
                item.quantity & 0xf,
                item.quantity >> 4 & 0xf,
                item.quantity >> 8 & 0xf,
            ];
            text.extend(parts.map(|part| char::from(b'a' + u8::try_from(part).unwrap_or(0))));
        }
        text + &self.name
    }
}

/// The orders the player keeps, by their places.
#[must_use]
pub fn kept(settings: &Settings) -> [Option<ZipOrder>; SLOTS] {
    std::array::from_fn(|slot| {
        let text: Option<String> = settings.get(&format!("{KEPT}{}", slot + 1));
        text.as_deref().and_then(ZipOrder::read)
    })
}

fn keep(settings: &mut Settings, orders: &[Option<ZipOrder>; SLOTS]) {
    for (slot, order) in orders.iter().enumerate() {
        let text = order.as_ref().map_or_else(String::new, ZipOrder::write);
        settings.set(&format!("{KEPT}{}", slot + 1), text);
    }
}

/// Keeps what is to be done with each cargo under a name, and leaves the amounts of the orders that
/// were there.
pub fn set(settings: &mut Settings, slot: usize, actions: &[XferAction; 5], name: &str) {
    let mut orders = kept(settings);
    let Some(place) = orders.get_mut(slot) else {
        return;
    };
    let before = place.take().map(|order| order.orders);
    let mut task = before.unwrap_or_else(|| TransportTask::decode(&[]));
    for (item, action) in task.items.iter_mut().zip(actions) {
        item.action = *action;
    }
    *place = Some(ZipOrder {
        name: name.to_string(),
        orders: task,
    });
    keep(settings, &orders);
}

/// A place for orders while the dialog is open. One that was emptied can still be given a name,
/// which shows until the dialog closes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Slot {
    name: String,
    orders: Option<TransportTask>,
}

pub struct ZipOrdersDialog {
    form: Form,
    slots: [Slot; SLOTS],
    selected: usize,
    /// The orders of the waypoint the dialog was opened from, which Import takes.
    now: Option<TransportTask>,
    /// Whether the name that is being asked for is that of orders taken anew.
    importing: bool,
    place: Option<Point>,
}

impl ZipOrdersDialog {
    #[must_use]
    pub fn new(world: &World, now: Option<TransportTask>) -> Option<Self> {
        let mut form = Form::new(&world.art.pack().dialog(TEMPLATE).ok()?);
        form.show(QUEUE, false);
        form.check(FIRST, true);
        form.focus(FIRST);
        let slots = kept(&world.settings).map(|order| {
            order.map_or_else(Slot::default, |order| Slot {
                name: order.name,
                orders: Some(order.orders),
            })
        });
        let mut dialog = Self {
            form,
            slots,
            selected: 0,
            now,
            importing: false,
            place: world.settings.place(PLACE),
        };
        dialog.name_choices(world);
        dialog.enable_buttons();
        Some(dialog)
    }

    fn name_choices(&mut self, world: &World) {
        for ((number, slot), id) in (1..).zip(&self.slots).zip(FIRST..) {
            let name = if slot.name.is_empty() {
                world.text(UNUSED).replace("%d", &number.to_string())
            } else {
                slot.name.replace('&', "&&")
            };
            self.form.set_text(id, &name);
        }
    }

    fn enable_buttons(&mut self) {
        let used = self.slots[self.selected].orders.is_some();
        self.form.enable(DELETE, used);
        self.form.enable(RENAME, used);
        self.form.enable(IMPORT, self.now.is_some());
    }

    fn choice(&self) -> u16 {
        FIRST + u16::try_from(self.selected).unwrap_or(0)
    }

    fn default_name(&self, world: &World) -> String {
        world.text(CUSTOM).replace("%d", &self.selected.to_string())
    }

    fn ask_name(&mut self, world: &World, importing: bool) -> Answer {
        self.importing = importing;
        let name = match self.slots[self.selected].name.as_str() {
            "" => self.default_name(world),
            name => name.to_string(),
        };
        let dialog = RenameDialog::zip_order(world, &name);
        dialog.map_or(Answer::Nothing, |dialog| Answer::Open(Box::new(dialog)))
    }
}

/// What an order does with a cargo, with the amount in place of the dots of its name.
fn action_text(world: &World, item: &ItemAction) -> String {
    let name = world.text(ACTIONS + u16::from(item.action.to_raw()));
    match name.strip_suffix("...") {
        Some(start) => format!("{start} {}kT", item.quantity),
        None => name.to_string(),
    }
}

impl Window for ZipOrdersDialog {
    fn title(&self, world: &World) -> String {
        world.text(TITLE).to_string()
    }

    fn size(&self) -> Size {
        self.form.size
    }

    fn place(&self, _world: &World) -> Option<Point> {
        self.place
    }

    fn draw(&mut self, canvas: &mut Canvas, world: &World) {
        let font = Font::Arial8Bold;
        let (first, last) = (self.form.get(FIRST).area, self.form.get(FIRST + 3).area);
        let around = Rect::new(first.left, first.top, last.right, last.bottom).grow(14, 7);
        group_frame(canvas, around, world.text(CUSTOM_ORDERS), font);
        self.form.draw(canvas);
        let mut y = around.bottom + 8;
        let Some(orders) = &self.slots[self.selected].orders else {
            canvas.text(12, y, world.text(EMPTY), font, TEXT);
            return;
        };
        let column = font.width(MINERALS[2]) + 8;
        let names = MINERALS.into_iter().chain(["Colonists", "Fuel"]);
        for ((name, item), color) in names.zip(&orders.items).zip(COLORS) {
            canvas.text_right(column, y, name, font, color);
            canvas.text(column + 6, y, &action_text(world, item), font, TEXT);
            y += font.height();
        }
    }

    fn handle(&mut self, input: &Input, world: &mut World) -> Answer {
        let answer = self.answer(input, world);
        tutorial::watch(world, Dialog::ZipOrders, &answer);
        answer
    }

    fn reply(&mut self, reply: Reply, world: &mut World) -> Answer {
        // The keyboard goes back to the choice, whether or not a name was given.
        self.form.focus(self.choice());
        let Reply::Text(name) = reply else {
            return Answer::Nothing;
        };
        let name = if name.is_empty() {
            self.default_name(world)
        } else {
            name
        };
        let slot = &mut self.slots[self.selected];
        slot.name = name;
        if self.importing {
            slot.orders = self.now;
        }
        self.name_choices(world);
        self.enable_buttons();
        Answer::Nothing
    }

    fn moved(&mut self, corner: Point, world: &mut World) {
        world.settings.set_place(PLACE, corner);
    }
}

impl ZipOrdersDialog {
    fn answer(&mut self, input: &Input, world: &mut World) -> Answer {
        let Some(act) = self.form.handle(input) else {
            return Answer::Nothing;
        };
        match act.id {
            OK => {
                let kept = self.slots.clone().map(|slot| {
                    let name = slot.name;
                    slot.orders.map(|orders| ZipOrder { name, orders })
                });
                keep(&mut world.settings, &kept);
                return Answer::Close(Reply::Ok);
            }
            CANCEL => return Answer::Close(Reply::Cancel),
            HELP => return guide::open(world, Some(TOPIC)),
            IMPORT => return self.ask_name(world, true),
            RENAME => return self.ask_name(world, false),
            // The original leaves Delete and Rename as they are until another choice is made.
            DELETE => self.slots[self.selected] = Slot::default(),
            id => {
                if let Some(slot) = (FIRST..).take(SLOTS).position(|choice| choice == id) {
                    self.selected = slot;
                }
                self.enable_buttons();
            }
        }
        self.name_choices(world);
        Answer::Nothing
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orders_are_kept_as_letters_before_their_name() {
        let mut orders = TransportTask::decode(&[]);
        orders.items[0] = ItemAction {
            action: XferAction::WaitPercent,
            quantity: 100,
        };
        orders.items[4].action = XferAction::LoadDunnage;
        let order = ZipOrder {
            name: "Ore run".to_string(),
            orders,
        };
        let text = order.write();
        assert_eq!(text, "gegaaaaaaaaaaaaahaaaOre run");
        assert_eq!(ZipOrder::read(&text), Some(order));
        assert_eq!(ZipOrder::read("gegaaaaa"), None);
        assert_eq!(ZipOrder::read("zegaaaaaaaaaaaaahaaaOre run"), None);
    }

    #[test]
    fn kept_orders_are_found_by_their_place() {
        let mut settings = Settings::default();
        settings.set("ZipOrders3", "baaabaaabaaaaaaahaaaLoad");
        let kept = kept(&settings);
        assert!(kept[0].is_none() && kept[1].is_none() && kept[3].is_none());
        let third = kept[2].as_ref().map(|order| order.name.as_str());
        assert_eq!(third, Some("Load"));
        let mut again = Settings::default();
        keep(&mut again, &kept);
        assert_eq!(
            again.get::<String>("ZipOrders3"),
            settings.get("ZipOrders3")
        );
    }
}
