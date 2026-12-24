//! Stars! Progress: the gauge on the screen while years are generated.

use stars_core::ai::Control;

use crate::files::next_year;
use crate::gfx::{Canvas, Color, Point, Rect, Size};
use crate::input::{Event, Input};
use crate::win::look::{HILITE, SHADOW};
use crate::win::message::{Buttons, Icon, MessageBox};
use crate::win::{Answer, Form, Frame, Reply, Window};
use crate::world::World;

const TEMPLATE: u16 = 393;
const YEAR: u16 = 0x42f;
/// `Generating data for the Year %d`
const GENERATING: u16 = 0x48e;
/// `Are you sure you want to force generate %d turns in a row?`
const FORCE_GENERATE: u16 = 0x520;
/// How long the gauge takes to fill at least, in milliseconds: for a year of the tutorial, which is
/// made already, as long as in the original, and for others long enough to be seen.
const TUTORIAL: f64 = 500.0;
const SHORTEST: f64 = 250.0;

/// Asks whether to generate so many years in a row.
pub fn question(world: &World, years: u32) -> Answer {
    let text = world.text(FORCE_GENERATE);
    let text = text.replacen("%d", &years.to_string(), 1);
    MessageBox::new(Icon::Exclamation, text, Buttons::YesNo).open()
}

/// Generates years of a game whose files are in the folder, one each time the screen is drawn. It
/// replies [`Reply::Ok`], or what went wrong as a text.
pub struct Progress {
    form: Form,
    base: String,
    controls: Vec<Option<Control>>,
    /// The first year to make.
    first: i32,
    years: u32,
    made: u32,
    since: Option<f64>,
    /// How full the gauge is, of 1.
    full: f64,
}

impl Progress {
    /// Without years to make it only shows the gauge, for the year after `turn`.
    #[must_use]
    pub fn new(
        world: &World,
        base: &str,
        turn: i32,
        years: u32,
        controls: Vec<Option<Control>>,
    ) -> Self {
        let dialog = world.art.pack().dialog(TEMPLATE).unwrap_or_default();
        Self {
            form: Form::new(&dialog),
            base: base.to_string(),
            controls,
            first: 2401 + turn,
            years,
            made: 0,
            since: None,
            full: 0.0,
        }
    }

    /// Makes the next year. Holding down Shift and Ctrl leaves the rest out.
    fn go_on(&mut self, input: &Input, world: &mut World) -> Result<(), String> {
        if self.made > 0 && input.mods.shift && input.mods.ctrl {
            self.years = self.made;
        }
        if self.made < self.years {
            next_year(world, &self.base, &self.controls)?;
            self.made += 1;
        }
        Ok(())
    }

    fn gauge(&self) -> Rect {
        let Size { width, height } = self.form.size;
        Rect::new(8, height / 2 + 8, width - 8, height - 8)
    }
}

impl Window for Progress {
    fn frame(&self) -> Frame {
        Frame::Fixed
    }

    fn title(&self, world: &World) -> String {
        let dialog = world.art.pack().dialog(TEMPLATE);
        dialog.map_or_else(|_| String::new(), |d| d.caption)
    }

    fn size(&self) -> Size {
        self.form.size
    }

    fn draw(&mut self, canvas: &mut Canvas, world: &World) {
        let last = self.years.saturating_sub(1);
        let year = i64::from(self.first) + i64::from(self.made.min(last));
        let text = world.text(GENERATING).replacen("%d", &year.to_string(), 1);
        self.form.set_text(YEAR, &text);
        self.form.draw(canvas);
        let gauge = self.gauge();
        let around = gauge.grow(1, 1);
        canvas.fill(Rect::at(around.left, around.top, around.width(), 1), SHADOW);
        canvas.fill(
            Rect::at(around.left, around.top, 1, around.height()),
            SHADOW,
        );
        canvas.fill(
            Rect::new(gauge.left, gauge.bottom, around.right, around.bottom),
            HILITE,
        );
        canvas.fill(
            Rect::new(gauge.right, gauge.top, around.right, gauge.bottom),
            HILITE,
        );
        let inside = gauge.grow(-2, -2);
        let step = inside.height();
        #[allow(clippy::cast_possible_truncation)]
        let end = inside.left + (f64::from(inside.width()) * self.full) as i32;
        for left in (inside.left..end).step_by(usize::try_from(step).unwrap_or(1).max(1)) {
            let block = Rect::new(left, inside.top, end.min(left + step - 1), inside.bottom);
            canvas.fill(block, Color::DARK_BLUE);
        }
    }

    fn handle(&mut self, input: &Input, world: &mut World) -> Answer {
        if input.event != Event::Tick {
            return Answer::Nothing;
        }
        // It has to be on the screen before the first year holds everything up.
        let Some(since) = self.since else {
            self.since = Some(input.now);
            return Answer::Nothing;
        };
        if let Err(why) = self.go_on(input, world) {
            return Answer::Close(Reply::Text(why));
        }
        let (done, least) = match self.years {
            0 => (1.0, TUTORIAL),
            years => (f64::from(self.made) / f64::from(years), SHORTEST),
        };
        self.full = done.min((input.now - since) / least);
        if self.full >= 1.0 {
            return Answer::Close(Reply::Ok);
        }
        Answer::Nothing
    }

    fn pointer(&self, _at: Point, _world: &World) -> Option<&'static str> {
        Some("wait")
    }
}
