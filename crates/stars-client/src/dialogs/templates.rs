//! The templates for queues: what the player has planets build as far as they have use for it.

use stars_core::production::{import_template, item, QueueItem};
use stars_formats::{DefaultQueue, ProductionTemplate, TEMPLATE_SLOTS};

use super::rename::RenameDialog;
use crate::gfx::{Canvas, Font, Point, Rect, Size};
use crate::guide;
use crate::input::Input;
use crate::tutorial::{self, Dialog};
use crate::win::form::{from_units, CANCEL, HELP, OK};
use crate::win::look::{group_frame, HILITE, TEXT};
use crate::win::text::fill;
use crate::win::{Answer, Form, Reply, Window};
use crate::world::World;

const TEMPLATE: u16 = 89;
const TOPIC: u32 = 1106;
/// The four choices, one for each template.
const FIRST: u16 = 1073;
const LAST: u16 = 1076;
const CONTENTS: u16 = 1047;
const IMPORT: u16 = 2070;
const DELETE: u16 = 2071;
const RENAME: u16 = 1051;

/// Texts of the original.
const TITLE: u16 = 0x22c;
const DEFAULT: u16 = 0x22a;
const UNUSED: u16 = 0x4ad;
const CUSTOM: u16 = 0x4ae;
const CUSTOM_ORDERS: u16 = 0x4b0;
const NOTHING: u16 = 0x4b3;
const WITH_COUNT: u16 = 0x4b4;
/// Whether research gets its share, and the text after it that it does not.
const CONTRIBUTES: u16 = 0x4b5;
const ITEM_NAMES: u16 = 0x7e;

/// Where the settings keep the place of the dialog.
const PLACE: &str = "ZipProdDlg";

/// Where the settings keep a template, the first being the default one.
fn key(world: &World, slot: usize) -> String {
    let default = world.tutorial.default_template();
    ProductionTemplate::ini_key(if slot == 0 { default } else { slot })
}

/// The player's templates. The first is what new planets build, and is always there.
#[must_use]
pub fn templates(world: &World) -> Vec<ProductionTemplate> {
    let kept = |slot: usize| {
        let text: Option<String> = world.settings.get(&key(world, slot));
        text.and_then(|text| ProductionTemplate::decode_ini(&text))
    };
    let mut all: Vec<_> = (0..TEMPLATE_SLOTS)
        .map(|slot| kept(slot).unwrap_or_default())
        .collect();
    all[0].name = world.text(DEFAULT).to_string();
    all[0].queue.get_or_insert_with(DefaultQueue::default);
    all
}

pub struct TemplatesDialog {
    form: Form,
    all: Vec<ProductionTemplate>,
    /// Where it says below the list whether research gets its share.
    below: i32,
    /// What Import takes: what the planet's queue builds as far as the planet has use for it.
    offered: DefaultQueue,
    chosen: usize,
    /// Whether the name that is asked for is that of a template about to be imported.
    importing: bool,
}

impl TemplatesDialog {
    #[must_use]
    pub fn new(world: &World, queue: &[QueueItem], leftover: bool) -> Option<Self> {
        let template = world.art.pack().dialog(TEMPLATE).ok()?;
        let mut form = Form::new(&template);
        form.paper = HILITE;
        // The original measures the list while it still has lines as high as the system font's.
        let list = template.controls.iter().find(|c| c.id == CONTENTS)?;
        let list = from_units(list.place).grow(1, 1);
        let line = Font::System.height();
        let below = list.top + (list.height() - 2) / line * line + 2 + 2;
        form.size.height = below + Font::Arial8.height() + 4;
        form.check(FIRST, true);
        form.focus_first();
        let mut dialog = Self {
            form,
            all: templates(world),
            below,
            offered: import_template(queue, leftover),
            chosen: 0,
            importing: false,
        };
        for slot in 0..dialog.all.len() {
            dialog.label(world, slot);
        }
        dialog.choose(world, 0);
        Some(dialog)
    }

    fn choice(slot: usize) -> u16 {
        FIRST + u16::try_from(slot).unwrap_or(0)
    }

    fn label(&mut self, world: &World, slot: usize) {
        let template = &self.all[slot];
        let text = if template.queue.is_some() {
            template.name.replace('&', "&&")
        } else {
            fill(world.text(UNUSED), &[&(slot + 1)])
        };
        self.form.set_text(Self::choice(slot), &text);
    }

    /// Whether the chosen template can be deleted or renamed: the first one never.
    fn enable(&mut self) {
        let can = self.chosen > 0 && self.all[self.chosen].queue.is_some();
        self.form.enable(DELETE, can);
        self.form.enable(RENAME, can);
    }

    fn choose(&mut self, world: &World, slot: usize) {
        self.chosen = slot;
        self.enable();
        self.fill(world);
    }

    fn fill(&mut self, world: &World) {
        let queue = self.all[self.chosen].queue.as_ref();
        let lines = queue.map(|queue| {
            queue.items.iter().map(|entry| {
                let name = world.text(ITEM_NAMES + u16::from(entry.item));
                if entry.count == 1 || u16::from(entry.item) == item::AUTO_ALCHEMY {
                    name.to_string()
                } else {
                    fill(world.text(WITH_COUNT), &[&name, &entry.count])
                }
            })
        });
        let mut lines: Vec<String> = lines.map(Iterator::collect).unwrap_or_default();
        if lines.is_empty() {
            lines.push(world.text(NOTHING).to_string());
        }
        self.form.fill(CONTENTS, lines, None);
    }

    /// The name a template without one gets.
    fn custom(&self, world: &World) -> String {
        fill(world.text(CUSTOM), &[&self.chosen])
    }

    fn import(&mut self, world: &World) {
        self.all[self.chosen].queue = Some(self.offered.clone());
        self.label(world, self.chosen);
        self.fill(world);
    }

    fn ask_name(&mut self, world: &World, importing: bool) -> Answer {
        let template = &self.all[self.chosen];
        let name = if template.queue.is_some() {
            template.name.clone()
        } else {
            self.custom(world)
        };
        match RenameDialog::production_template(world, &name) {
            Some(dialog) => {
                self.importing = importing;
                Answer::Open(Box::new(dialog))
            }
            None => Answer::Nothing,
        }
    }

    /// Keeps the templates, and tells the open game what new planets are to build.
    fn keep(&self, world: &mut World) {
        for (slot, template) in self.all.iter().enumerate() {
            let key = key(world, slot);
            world.settings.set(&key, template.encode_ini());
        }
        if let Some(session) = &mut world.session {
            session.game.default_queue.clone_from(&self.all[0].queue);
        }
    }
}

impl Window for TemplatesDialog {
    fn title(&self, world: &World) -> String {
        world.text(TITLE).to_string()
    }

    fn size(&self) -> Size {
        self.form.size
    }

    fn place(&self, world: &World) -> Option<Point> {
        world.settings.place(PLACE)
    }

    fn moved(&mut self, corner: Point, world: &mut World) {
        world.settings.set_place(PLACE, corner);
    }

    fn draw(&mut self, canvas: &mut Canvas, world: &World) {
        let (first, last) = (self.form.get(FIRST).area, self.form.get(LAST).area);
        let line = Font::Arial8.height();
        let around = Rect::new(first.left, first.top, last.right, last.bottom).grow(line, line / 2);
        group_frame(canvas, around, world.text(CUSTOM_ORDERS), Font::Arial8Bold);
        self.form.draw(canvas);
        if let Some(queue) = &self.all[self.chosen].queue {
            let text = world.text(CONTRIBUTES + u16::from(queue.no_research));
            canvas.text(around.left, self.below, text, Font::Arial8Bold, TEXT);
        }
    }

    fn handle(&mut self, input: &Input, world: &mut World) -> Answer {
        let answer = self.answer(input, world);
        tutorial::watch(world, Dialog::Templates, &answer);
        answer
    }

    fn reply(&mut self, reply: Reply, world: &mut World) -> Answer {
        // The original sets the focus to the dialog itself after its orders, asked or not.
        self.form.settle();
        self.form.refocus();
        let Reply::Text(name) = reply else {
            return Answer::Nothing;
        };
        let name = if name.is_empty() {
            self.custom(world)
        } else {
            name
        };
        self.all[self.chosen].name = name;
        self.label(world, self.chosen);
        if self.importing {
            self.import(world);
        }
        self.enable();
        Answer::Nothing
    }
}

impl TemplatesDialog {
    fn answer(&mut self, input: &Input, world: &mut World) -> Answer {
        let Some(act) = self.form.handle(input) else {
            return Answer::Nothing;
        };
        match act.id {
            OK => {
                self.keep(world);
                return Answer::Close(Reply::Ok);
            }
            CANCEL => return Answer::Close(Reply::Cancel),
            HELP => return guide::open(world, Some(TOPIC)),
            // The first template keeps its name.
            IMPORT if self.chosen == 0 => {
                self.import(world);
                self.form.refocus();
            }
            IMPORT | RENAME => return self.ask_name(world, act.id == IMPORT),
            DELETE => {
                self.all[self.chosen].queue = None;
                self.label(world, self.chosen);
                self.fill(world);
            }
            id @ FIRST..=LAST => self.choose(world, usize::from(id - FIRST)),
            _ => {}
        }
        Answer::Nothing
    }
}
