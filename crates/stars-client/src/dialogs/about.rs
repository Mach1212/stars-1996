//! Help > About Stars!: the original's words, with its credits scrolling by, and what this is.

use stars_formats::resources::Name;

use crate::gfx::{Canvas, Font, Point, Rect, Size};
use crate::input::{Event, Input, Key};
use crate::main_window::TOP;
use crate::title::version;
use crate::win::form::{from_units, owned_corner, OK};
use crate::win::look::TEXT;
use crate::win::{Act, Answer, Form, Reply, Window};
use crate::world::World;

const TEMPLATE: u16 = 90;
const ORDERING_TEMPLATE: u16 = 97;
const ORDER_INFO: u16 = 118;
const VERSION: u16 = 1025;
const CREDITS: u16 = 1055;
/// `Design and Programming`, and how many lines the credits have with it.
const FIRST_CREDIT: u16 = 0x270;
const LINES: i32 = 69;
const REBUILD: &str = "This is a rebuild, not the original program.";
/// How much of the credits' place the line about the rebuild takes, with a gap below it.
const REBUILD_HEIGHT: i32 = 18;
const FONT: Font = Font::Arial8Bold;
/// The credits move two pixels at a time, whenever Windows 3.1 finds 50 milliseconds gone.
const STEP: i32 = 2;
const TICK: f64 = 55.0;
/// How many empty lines go by before the credits, and how many lines show at once.
const LEAD: i32 = 11;
const SHOWN: i32 = 10;

pub struct AboutDialog {
    form: Form,
    icon: Rect,
    /// The corner of its inside.
    corner: Point,
    opened: f64,
}

impl AboutDialog {
    /// Nothing when the pack has no such dialog.
    #[must_use]
    pub fn new(world: &World) -> Option<Self> {
        let dialog = world.art.pack().dialog(TEMPLATE).ok()?;
        let place = from_units(dialog.place);
        let icon = from_units(dialog.controls.first()?.place);
        let mut form = Form::new(&dialog);
        form.set_text(VERSION, &version(world));
        Some(Self {
            form,
            icon: Rect::at(icon.left, icon.top, 32, 32),
            corner: Point::new(place.left, place.top + TOP),
            opened: world.now,
        })
    }

    #[allow(clippy::cast_possible_truncation)]
    fn draw_credits(&self, canvas: &mut Canvas, world: &World, area: Rect) {
        let height = FONT.height();
        let steps = ((world.now - self.opened) / TICK) as i32;
        let first = steps / (height / STEP) % (LINES + LEAD + 2) - LEAD;
        let top = area.top - steps % (height / STEP) * STEP;
        canvas.clipped(area, |canvas| {
            for (i, line) in (0..).zip(first..first + SHOWN) {
                let credit = u16::try_from(line).ok().filter(|_| line < LINES);
                if let Some(credit) = credit {
                    let place = Rect::at(area.left, top + i * height, area.width(), height);
                    canvas.text_in(place, world.text(FIRST_CREDIT + credit), FONT, TEXT);
                }
            }
        });
    }
}

fn caption(world: &World, template: u16) -> String {
    let dialog = world.art.pack().dialog(template);
    dialog.map_or_else(|_| String::new(), |d| d.caption)
}

impl Window for AboutDialog {
    fn title(&self, world: &World) -> String {
        caption(world, TEMPLATE)
    }

    fn size(&self) -> Size {
        self.form.size
    }

    fn place(&self, _world: &World) -> Option<Point> {
        Some(owned_corner(self.corner))
    }

    fn draw(&mut self, canvas: &mut Canvas, world: &World) {
        self.form.draw(canvas);
        let icon = world.art.image(&Name::Text("StarsIco".to_string()));
        canvas.image(&icon, Rect::at(0, 0, 32, 32), self.icon);
        let mut area = self.form.get(CREDITS).area;
        let middle = area.left + area.width() / 2;
        canvas.text_centered(middle, area.top, REBUILD, Font::Dialog, TEXT);
        area.top += REBUILD_HEIGHT;
        self.draw_credits(canvas, world, area);
    }

    fn handle(&mut self, input: &Input, world: &mut World) -> Answer {
        match self.form.handle(input) {
            Some(Act { id: OK, .. }) => Answer::Close(Reply::Ok),
            Some(Act { id: ORDER_INFO, .. }) => OrderingDialog::open(world, self.corner),
            _ if input.event == Event::Key(Key::Escape) => Answer::Close(Reply::Ok),
            _ => Answer::Nothing,
        }
    }
}

/// Where the game could be bought in 1996.
struct OrderingDialog {
    form: Form,
    corner: Point,
}

impl OrderingDialog {
    /// Over a dialog whose inside has its corner at `owner`.
    fn open(world: &World, owner: Point) -> Answer {
        let Ok(dialog) = world.art.pack().dialog(ORDERING_TEMPLATE) else {
            return Answer::Nothing;
        };
        let place = from_units(dialog.place);
        Answer::Open(Box::new(Self {
            form: Form::new(&dialog),
            corner: Point::new(owner.x + place.left, owner.y + place.top),
        }))
    }
}

impl Window for OrderingDialog {
    fn title(&self, world: &World) -> String {
        caption(world, ORDERING_TEMPLATE)
    }

    fn size(&self) -> Size {
        self.form.size
    }

    fn place(&self, _world: &World) -> Option<Point> {
        Some(owned_corner(self.corner))
    }

    fn draw(&mut self, canvas: &mut Canvas, _world: &World) {
        self.form.draw(canvas);
    }

    fn handle(&mut self, input: &Input, _world: &mut World) -> Answer {
        match self.form.handle(input) {
            Some(Act { id: OK, .. }) => Answer::Close(Reply::Ok),
            _ if input.event == Event::Key(Key::Escape) => Answer::Close(Reply::Ok),
            _ => Answer::Nothing,
        }
    }
}
