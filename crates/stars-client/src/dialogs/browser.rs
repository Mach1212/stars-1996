//! Help > Technology Browser: one part after the other, with all there is to tell about it. It
//! stays open beside the main window.

use stars_core::browser::{choose, step, Place};
use stars_core::components::{hull, slot, Hull};
use stars_core::parts::Builder;

use crate::art::pointer;
use crate::gfx::{Canvas, Font, Point, Rect, Size};
use crate::hull::hull_popup;
use crate::input::{Button, Event, Input, Key};
use crate::part;
use crate::tutorial::{self, Dialog};
use crate::win::form::{Kind, CANCEL};
use crate::win::look::HILITE;
use crate::win::{Answer, Form, Reply, Window};
use crate::world::World;

const TEMPLATE: u16 = 128;
const PREV: u16 = 1070;
const NEXT: u16 = 1071;
const KIND: u16 = 267;
const ONLY_AVAILABLE: u16 = 266;
/// The lines of the list: all parts, and then the sixteen kinds.
const KINDS: std::ops::RangeInclusive<u16> = 0x42e..=0x43e;
/// Under which name its place is kept.
const PLACE: &str = "BrowserDlg";

const LINE: i32 = Font::Arial8.height();
/// How high a button is, and how much room there is around everything.
const HIGH: i32 = 3 * LINE / 2;
const MARGIN: i32 = 6;
/// Where the panel about the part is.
const PANEL: Rect = Rect::at(
    MARGIN,
    HIGH + 2 * MARGIN,
    part::SIZE.width,
    part::SIZE.height,
);

/// The window. What it shows is in the [view](crate::view::View::browser): a message can change
/// it there, and the menu closes the window by taking it away.
pub struct Browser {
    form: Form,
}

/// Opens the browser, or closes the one that is open.
pub fn toggle(world: &mut World) -> Answer {
    let session = world.session.as_mut();
    match session.and_then(|session| session.view.browser.take()) {
        Some(_) => Answer::Nothing,
        None => show(world, Place::FIRST),
    }
}

/// Shows a part, in the browser that is open or else in a new one.
pub fn show(world: &mut World, place: Place) -> Answer {
    let form = arranged(world);
    let (Some(session), Some(form)) = (&mut world.session, form) else {
        return Answer::Nothing;
    };
    match session.view.browser.replace(place) {
        Some(_) => Answer::Nothing,
        None => Answer::Open(Box::new(Browser { form })),
    }
}

/// The controls of the template, where the original puts them around its panel.
fn arranged(world: &World) -> Option<Form> {
    let mut form = Form::new(&world.art.pack().dialog(TEMPLATE).ok()?);
    form.paper = HILITE;
    form.beside = true;
    form.leave_default(PREV);
    let wide = Font::Arial8Bold.width(&form.text(PREV)) + 14;
    let (right, foot) = (PANEL.right - wide, PANEL.bottom + MARGIN);
    form.size = Size::new(PANEL.right + MARGIN, foot + HIGH + MARGIN);
    form.get_mut(PREV).area = Rect::at(MARGIN, MARGIN, wide, HIGH);
    form.get_mut(NEXT).area = Rect::at(right, MARGIN, wide, HIGH);
    form.get_mut(CANCEL).area = Rect::at(right, foot, wide, HIGH);
    form.get_mut(ONLY_AVAILABLE).area = Rect::at(MARGIN, foot, PANEL.width() - wide, HIGH);
    let list = Rect::new(
        wide + 2 * MARGIN,
        MARGIN,
        right - MARGIN,
        MARGIN + 18 * LINE,
    );
    form.place_combo(KIND, list);
    if let Kind::Combo(combo) = &mut form.get_mut(KIND).kind {
        combo.on_face = true;
    }
    let kinds = KINDS.map(|id| world.text(id).to_string()).collect();
    form.fill(KIND, kinds, Some(0));
    Some(form)
}

/// The hull whose picture is under a point of the window: pressed, it shows its slots.
fn hull_under(place: Place, at: Point) -> Option<&'static Hull> {
    let id = match place.part()? {
        (slot::HULL, item) => item,
        (slot::SB_HULL, item) => item + 32,
        _ => return None,
    };
    let picture = part::PICTURE.shift(PANEL.left, PANEL.top);
    let id = i16::try_from(id).ok().filter(|_| picture.contains(at))?;
    hull(id)
}

impl Browser {
    fn answer(&mut self, input: &Input, world: &mut World) -> Answer {
        let in_dialog = world.in_dialog;
        let Some(session) = &mut world.session else {
            return Answer::Close(Reply::Cancel);
        };
        let browser = &mut session.view.browser;
        let Some(place) = *browser else {
            return Answer::Close(Reply::Cancel);
        };
        match input.event {
            // The game closes it for this key, which beside a dialog the game does not hear.
            Event::Key(Key::Escape) if !in_dialog => {
                *browser = None;
                return Answer::Close(Reply::Cancel);
            }
            Event::Key(_) | Event::Text(_) if self.passes_keys(input) => return Answer::Nothing,
            Event::Press(Button::Left) | Event::Double(Button::Left)
                if self.form.dropped().is_none() =>
            {
                if let Some(hull) = hull_under(place, input.at) {
                    return hull_popup(hull, input.screen);
                }
            }
            _ => {}
        }
        let Some(act) = self.form.handle(input) else {
            return Answer::Nothing;
        };
        let who = Builder::player(session.game.player());
        let line = self.form.selected(KIND).unwrap_or(0);
        let only_available = self.form.is_checked(ONLY_AVAILABLE);
        match act.id {
            KIND => *browser = Some(choose(&who, line, only_available)),
            PREV | NEXT => {
                let forward = act.id == NEXT;
                *browser = Some(step(&who, place, line == 0, forward, only_available));
            }
            CANCEL => {
                *browser = None;
                return Answer::Close(Reply::Cancel);
            }
            _ => {}
        }
        Answer::Nothing
    }
}

impl Window for Browser {
    fn title(&self, world: &World) -> String {
        let dialog = world.art.pack().dialog(TEMPLATE);
        dialog.map_or_else(|_| String::new(), |d| d.caption)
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

    fn is_modal(&self) -> bool {
        false
    }

    fn only_one(&self) -> Option<&'static str> {
        Some("browser")
    }

    fn beside_dialogs(&self) -> bool {
        true
    }

    /// The keys of the menu, and those that the game hears in whatever window of its own: all but
    /// those of the map are the list's while that has the keyboard.
    fn passes_keys(&self, input: &Input) -> bool {
        let in_list = self.form.focused() == Some(KIND);
        match input.event {
            Event::Key(Key::F(_)) | Event::Text('+' | '-' | 'v' | 'V') => true,
            Event::Key(Key::Char(_)) if input.mods.ctrl => true,
            Event::Key(Key::Up | Key::Down | Key::Home | Key::End) => !in_list,
            Event::Key(Key::Backspace | Key::Delete) => !in_list,
            Event::Key(Key::Char(sign)) | Event::Text(sign) => {
                !in_list && (sign.is_ascii_digit() || ",.[]".contains(sign))
            }
            _ => false,
        }
    }

    fn draw(&mut self, canvas: &mut Canvas, world: &World) {
        if canvas.is_idle() {
            self.form.rest();
        }
        let place = world.session.as_ref().and_then(|s| s.view.browser);
        let shown = place.and_then(Place::part);
        canvas.within(PANEL, |canvas| part::draw(canvas, world, part::SIZE, shown));
        self.form.draw(canvas);
    }

    fn handle(&mut self, input: &Input, world: &mut World) -> Answer {
        let answer = self.answer(input, world);
        tutorial::watch(world, Dialog::TechnologyBrowser, &answer);
        answer
    }

    fn pointer(&self, at: Point, world: &World) -> Option<&'static str> {
        let place = world.session.as_ref()?.view.browser?;
        let hull = hull_under(place, at).filter(|_| self.form.dropped().is_none());
        hull.map(|_| pointer::HELP)
    }
}
