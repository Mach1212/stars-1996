//! Help > About Help...: the box Windows for Workgroups 3.11 shows for WinHelp, which says what WinHelp
//! was, what the help file's copyright is, and what room the program has.

use stars_formats::resources::window::{Class, Place};

use super::opens_at;
use super::search::{button, control, label, paper};
use crate::gfx::{Canvas, Point, Rect, Size};
use crate::input::{Event, Input, Key};
use crate::win::form::{Act, OK};
use crate::win::look::TEXT;
use crate::win::message::{draw_icon, Icon};
use crate::win::{Answer, Form, Frame, Reply, Window};
use crate::world::World;

const ICON: u16 = 101;
const OTHER: u16 = 106;
const LINE_ABOVE: u16 = 107;
const LINE_BELOW: u16 = 113;
const MEMORY: u16 = 115;
const RESOURCES: u16 = 116;
/// `SS_ICON`, and `SS_BLACKRECT` for a line.
const PICTURE: u32 = 3;
const RULE: u32 = 4;
/// What WinHelp of Windows for Workgroups 3.11 says of itself.
const VERSION: &str = "Help Version 3.10.425";
/// Kilobytes a WebAssembly program may grow to: four gigabytes less what it has.
const ALL_KB: u64 = 4 << 20;

pub struct AboutDialog {
    form: Form,
    place: Place,
}

impl AboutDialog {
    #[must_use]
    pub fn new(copyright: &str) -> Self {
        let place = Place {
            x: 20,
            y: 20,
            width: 220,
            height: 155,
        };
        let text = |id, place, text: &str| control(Class::Static, id, place, 0x0002_0080, text);
        let rule = |id, place| control(Class::Static, id, place, RULE, "");
        let template = super::search::dialog(
            "About Help",
            (place.width, place.height),
            vec![
                control(Class::Static, ICON, (10, 3, 18, 20), PICTURE, ""),
                text(0xffff, (45, 5, 127, 10), "Help"),
                text(
                    0xffff,
                    (45, 20, 145, 10),
                    "Microsoft Windows for Workgroups",
                ),
                text(0xffff, (45, 30, 145, 10), "Version 3.11"),
                text(
                    0xffff,
                    (45, 40, 161, 10),
                    "Copyright \u{a9} 1985-1993 Microsoft Corporation",
                ),
                text(OTHER, (45, 50, 170, 18), &format!("{VERSION}\n{copyright}")),
                rule(LINE_ABOVE, (45, 75, 170, 1)),
                label((45, 80, 145, 8), "This product is licensed to:"),
                text(0xffff, (45, 90, 145, 10), "Unknown User"),
                text(0xffff, (45, 100, 145, 10), "Unknown Organization"),
                label((45, 110, 56, 8), "Product Number:"),
                text(0xffff, (120, 110, 80, 10), ""),
                rule(LINE_BELOW, (45, 125, 170, 1)),
                text(0xffff, (45, 130, 70, 10), "Memory:"),
                text(MEMORY, (120, 130, 74, 10), &memory_line()),
                text(0xffff, (45, 140, 70, 10), "System Resources:"),
                text(RESOURCES, (120, 140, 65, 10), &resources_line()),
                button(OK, (177, 5, 40, 14), "OK", true),
            ],
        );
        Self {
            form: Form::new(&template),
            place,
        }
    }
}

/// How much is left of what the program may have, in kilobytes: known only in the browser.
fn free_kb() -> Option<u64> {
    #[cfg(target_arch = "wasm32")]
    {
        let pages = u64::try_from(core::arch::wasm32::memory_size(0)).ok()?;
        Some(ALL_KB.saturating_sub(pages * 64))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        None
    }
}

fn memory_line() -> String {
    let free = free_kb().map(|kb| crate::win::text::with_commas(i64::try_from(kb).unwrap_or(0)));
    format!("{} KB Free", free.unwrap_or_default())
}

fn resources_line() -> String {
    let percent = free_kb().map(|kb| (kb * 100 / ALL_KB).to_string());
    format!("{}% Free", percent.unwrap_or_default())
}

impl Window for AboutDialog {
    fn title(&self, _world: &World) -> String {
        "About Help".to_string()
    }

    fn size(&self) -> Size {
        self.form.size
    }

    fn place(&self, world: &World) -> Option<Point> {
        Some(opens_at(world, self.place, Frame::Dialog))
    }

    fn draw(&mut self, canvas: &mut Canvas, _world: &World) {
        paper(canvas, self.form.size);
        self.form.draw(canvas);
        let icon = self.form.get(ICON).area;
        draw_icon(
            canvas,
            Icon::Question,
            Rect::at(icon.left, icon.top, 32, 32),
        );
        for id in [LINE_ABOVE, LINE_BELOW] {
            canvas.fill(self.form.get(id).area, TEXT);
        }
    }

    fn handle(&mut self, input: &Input, _world: &mut World) -> Answer {
        match self.form.handle(input) {
            Some(Act { id: OK, .. }) => Answer::Close(Reply::Ok),
            _ if input.event == Event::Key(Key::Escape) => Answer::Close(Reply::Cancel),
            _ => Answer::Nothing,
        }
    }
}
