//! The windows on the screen, one above the other.

use super::look::{raise, without_mark, Arrow, ACTIVE, FACE, HILITE, SHADOW, TEXT};
use crate::gfx::{Canvas, Font, Point, Rect, Size, SCREEN};
use crate::input::{Button, Event, Input, Key};
use crate::world::World;

/// What is around a window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Frame {
    /// Nothing: a pop-up, or what fills the screen.
    Bare,
    Dialog,
    /// A frame to change the size with, and buttons to make it as large as it gets.
    Sizable,
}

/// What a window tells the one below it as it closes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    Ok,
    Cancel,
    Yes,
    No,
    Text(String),
    Number(i32),
}

/// What comes of something the player did in a window.
pub enum Answer {
    Nothing,
    Open(Box<dyn Window>),
    Close(Reply),
    /// Closes the window and opens another in its place.
    Replace(Box<dyn Window>),
}

/// A window. All places are relative to the corner of what is inside its frame.
pub trait Window {
    fn frame(&self) -> Frame {
        Frame::Dialog
    }

    fn title(&self, world: &World) -> String;

    fn size(&self) -> Size;

    /// Where its frame opens, or nothing for the middle of the screen.
    fn place(&self, _world: &World) -> Option<Point> {
        None
    }

    /// Whether nothing below it can be used while it is open.
    fn is_modal(&self) -> bool {
        true
    }

    /// The smallest its frame may be made.
    fn least(&self) -> Size {
        Size::new(120, 80)
    }

    /// A name shared by windows of which only one may be open: opening another closes the one
    /// before.
    fn only_one(&self) -> Option<&'static str> {
        None
    }

    fn draw(&mut self, canvas: &mut Canvas, world: &World);

    fn handle(&mut self, input: &Input, world: &mut World) -> Answer;

    /// A window that this one opened has closed.
    fn reply(&mut self, _reply: Reply, _world: &mut World) -> Answer {
        Answer::Nothing
    }

    /// The name of the pointer over a place, or nothing for the arrow.
    fn pointer(&self, _at: Point, _world: &World) -> Option<&'static str> {
        None
    }

    /// The player gave a [`Frame::Sizable`] window another size.
    fn resize(&mut self, _size: Size) {}

    /// Where its frame was left, for the next time.
    fn moved(&mut self, _corner: Point, _world: &mut World) {}
}

const TITLE: i32 = 18;

impl Frame {
    /// How much it adds at the left and right, at the top, and below.
    const fn margins(self) -> (i32, i32, i32) {
        match self {
            Self::Bare => (0, 0, 0),
            Self::Dialog => (5, TITLE + 6, 5),
            Self::Sizable => (4, TITLE + 5, 4),
        }
    }
}

struct Open {
    window: Box<dyn Window>,
    corner: Point,
    /// What a [`Frame::Sizable`] window was before it was made as large as it gets.
    before: Option<(Point, Size)>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Held {
    Inside,
    /// By its title, this far from its corner.
    Title(Point),
    /// By an edge or a corner: which sides follow the pointer, left, top, right, bottom, and how
    /// far from them it was taken hold of.
    Edge([bool; 4], Point),
    Button(FrameButton),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FrameButton {
    System,
    Smaller,
    Larger,
}

/// All windows, the first at the bottom.
#[derive(Default)]
pub struct Desk {
    windows: Vec<Open>,
    held: Option<Held>,
}

impl Open {
    fn area(&self) -> Rect {
        let (side, top, bottom) = self.window.frame().margins();
        let size = self.window.size();
        Rect::at(
            self.corner.x,
            self.corner.y,
            size.width + 2 * side,
            size.height + top + bottom,
        )
    }

    fn inside(&self) -> Rect {
        let (side, top, bottom) = self.window.frame().margins();
        let area = self.area();
        Rect::new(
            area.left + side,
            area.top + top,
            area.right - side,
            area.bottom - bottom,
        )
    }

    fn title(&self) -> Rect {
        let inside = self.inside();
        let top = inside.top - TITLE - 1;
        Rect::new(inside.left, top, inside.right, top + TITLE)
    }

    fn button(&self, button: FrameButton) -> Option<Rect> {
        let title = self.title();
        let (left, right) = (title.left, title.right);
        match (button, self.window.frame()) {
            (_, Frame::Bare) => None,
            (FrameButton::System, Frame::Dialog) => {
                Some(Rect::at(left + 1, title.top, TITLE, TITLE))
            }
            (FrameButton::System, Frame::Sizable) => Some(Rect::at(left, title.top, TITLE, TITLE)),
            (_, Frame::Dialog) => None,
            (FrameButton::Smaller, Frame::Sizable) => {
                Some(Rect::at(right - 2 * TITLE - 1, title.top, TITLE, TITLE))
            }
            (FrameButton::Larger, Frame::Sizable) => {
                Some(Rect::at(right - TITLE, title.top, TITLE, TITLE))
            }
        }
    }

    fn draw_frame(&self, canvas: &mut Canvas, world: &World, active: bool, held: Option<Held>) {
        let bar = if active { ACTIVE } else { HILITE };
        let (area, inside, title) = (self.area(), self.inside(), self.title());
        match self.window.frame() {
            Frame::Bare => return,
            Frame::Dialog => {
                canvas.fill(area, bar);
                canvas.frame(area, TEXT);
                canvas.fill(
                    Rect::new(title.left, title.top - 1, title.right, title.top),
                    HILITE,
                );
                let (left, right) = (title.left, title.right);
                canvas.fill(
                    Rect::new(left, title.top, left + 1, title.bottom + 1),
                    HILITE,
                );
                canvas.fill(
                    Rect::new(right - 1, title.top, right, title.bottom + 1),
                    HILITE,
                );
                canvas.fill(
                    Rect::new(left + 1, title.bottom, right - 1, title.bottom + 1),
                    TEXT,
                );
            }
            Frame::Sizable => {
                canvas.fill(area, FACE);
                canvas.frame(area, TEXT);
                canvas.frame(area.grow(-3, -3), TEXT);
                let notch = 22;
                for x in [area.left + notch, area.right - notch - 1] {
                    canvas.fill(Rect::at(x, area.top + 1, 1, 2), TEXT);
                    canvas.fill(Rect::at(x, area.bottom - 3, 1, 2), TEXT);
                }
                for y in [area.top + notch, area.bottom - notch - 1] {
                    canvas.fill(Rect::at(area.left + 1, y, 2, 1), TEXT);
                    canvas.fill(Rect::at(area.right - 3, y, 2, 1), TEXT);
                }
                canvas.fill(title, bar);
                let line = Rect::new(inside.left, title.bottom, inside.right, title.bottom + 1);
                canvas.fill(line, TEXT);
            }
        }
        canvas.fill(inside, FACE);
        let mut writing = title;
        if let Some(system) = self.button(FrameButton::System) {
            canvas.fill(system, FACE);
            let right = Rect::at(system.right, title.top, 1, TITLE);
            canvas.fill(right, TEXT);
            let dash = Rect::at(system.left + 2, system.top + 7, 13, 3);
            canvas.fill(dash.shift(1, 1), SHADOW);
            canvas.fill(dash, HILITE);
            canvas.frame(dash, TEXT);
            writing.left = right.right;
        }
        for (button, arrow) in [
            (FrameButton::Smaller, Arrow::Down),
            (FrameButton::Larger, Arrow::Up),
        ] {
            if let Some(place) = self.button(button) {
                canvas.fill(Rect::at(place.left - 1, place.top, 1, TITLE), TEXT);
                let down = held == Some(Held::Button(button));
                title_button(canvas, place, arrow, down);
                if button == FrameButton::Smaller {
                    writing.right = place.left - 1;
                }
            }
        }
        let text = without_mark(&self.window.title(world));
        canvas.clipped(writing, |canvas| {
            canvas.text_in(writing, &text, Font::System, TEXT);
        });
    }
}

/// A button at the right of a title, with an arrow without a shaft.
fn title_button(canvas: &mut Canvas, place: Rect, arrow: Arrow, down: bool) {
    if down {
        canvas.fill(place, FACE);
    } else {
        raise(canvas, place, 1, 2);
    }
    let shift = i32::from(down);
    for row in 0..4 {
        let width = 7 - 2 * row;
        let y = if arrow == Arrow::Up {
            10 - row
        } else {
            7 + row
        };
        let line = Rect::at(
            place.left + 5 + row + shift,
            place.top + y - i32::from(arrow == Arrow::Up) + shift,
            width,
            1,
        );
        canvas.fill(line, TEXT);
    }
}

impl Desk {
    /// Puts a window on top, in place of one that may not be open beside it.
    pub fn open(&mut self, window: Box<dyn Window>, world: &World) {
        if let Some(name) = window.only_one() {
            self.windows
                .retain(|open| open.window.only_one() != Some(name));
        }
        let place = window.place(world);
        let mut open = Open {
            window,
            corner: Point::default(),
            before: None,
        };
        let area = open.area();
        let middle = Point::new(
            (SCREEN.width - area.width()) / 2,
            (SCREEN.height - area.height()) / 2,
        );
        let corner = place.unwrap_or(middle);
        open.corner = Point::new(
            corner.x.min(SCREEN.width - area.width()).max(0),
            corner.y.min(SCREEN.height - area.height()).max(0),
        );
        self.held = None;
        self.windows.push(open);
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.windows.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.windows.is_empty()
    }

    /// Closes every window but the lowest ones.
    pub fn keep(&mut self, count: usize) {
        self.windows.truncate(count);
        self.held = None;
    }

    pub fn draw(&mut self, canvas: &mut Canvas, world: &World) {
        let top = self.windows.len().saturating_sub(1);
        for (i, open) in self.windows.iter_mut().enumerate() {
            let held = self.held.filter(|_| i == top);
            open.draw_frame(canvas, world, i == top, held);
            canvas.within(open.inside(), |canvas| open.window.draw(canvas, world));
        }
    }

    #[must_use]
    pub fn pointer(&self, at: Point, world: &World) -> Option<&'static str> {
        let top = self.windows.last()?;
        let modal = top.window.is_modal();
        let mut below = self
            .windows
            .iter()
            .rev()
            .take(if modal { 1 } else { usize::MAX });
        let over = below.find(|open| open.area().contains(at))?;
        let inside = over.inside();
        if inside.contains(at) {
            return over.window.pointer(inside.relative(at), world);
        }
        None
    }

    /// Hands something the player did to the window it is meant for.
    pub fn handle(&mut self, input: &Input, world: &mut World) {
        if let Some(held) = self.held {
            self.go_on(held, input, world);
            return;
        }
        let Some(top) = self.windows.len().checked_sub(1) else {
            return;
        };
        let pointed = matches!(
            input.event,
            Event::Press(_) | Event::Double(_) | Event::Wheel(_) | Event::Move
        );
        let mut at = top;
        if pointed && !self.windows[top].window.is_modal() {
            let over = |open: &Open| open.area().contains(input.at);
            at = self.windows.iter().rposition(over).unwrap_or(top);
        }
        let pressed = matches!(input.event, Event::Press(_) | Event::Double(_));
        // What fills the screen stays below the windows that lie on it.
        let sits_below = self.windows[at].window.frame() == Frame::Bare;
        if pressed && at != top && !sits_below {
            let raised = self.windows.remove(at);
            self.windows.push(raised);
            at = top;
        }
        let open = &self.windows[at];
        let inside = open.inside();
        if !pointed || inside.contains(input.at) {
            if pressed {
                self.held = Some(Held::Inside);
            }
            // A key a window has no use for goes on down to the ones it lies on.
            let key = matches!(input.event, Event::Key(_) | Event::Text(_));
            let mut at = at;
            while !self.tell(at, input, world) && key && at > 0 {
                if self.windows[at].window.is_modal() {
                    break;
                }
                at -= 1;
            }
        } else if input.pressed() {
            self.press_frame(at, input, world);
        }
    }

    fn press_frame(&mut self, at: usize, input: &Input, world: &mut World) {
        let open = &self.windows[at];
        let all = [
            FrameButton::System,
            FrameButton::Smaller,
            FrameButton::Larger,
        ];
        let hit = |b: &FrameButton| open.button(*b).is_some_and(|p| p.contains(input.at));
        if let Some(button) = all.into_iter().find(hit) {
            if button == FrameButton::System && input.event == Event::Double(Button::Left) {
                let key = Event::Key(Key::Escape);
                self.tell(
                    at,
                    &Input {
                        event: key,
                        ..*input
                    },
                    world,
                );
            } else {
                self.held = Some(Held::Button(button));
            }
            return;
        }
        let area = open.area();
        if open.title().contains(input.at) {
            let from = Point::new(input.at.x - area.left, input.at.y - area.top);
            self.held = Some(Held::Title(from));
        } else if open.window.frame() == Frame::Sizable && area.contains(input.at) {
            let near = 22;
            let sides = [
                input.at.x < area.left + near,
                input.at.y < area.top + near,
                input.at.x >= area.right - near,
                input.at.y >= area.bottom - near,
            ];
            let on = [
                input.at.x < area.left + 4,
                input.at.y < area.top + 4,
                input.at.x >= area.right - 4,
                input.at.y >= area.bottom - 4,
            ];
            // Near a corner both of its sides move.
            let (across, down) = (on[0] || on[2], on[1] || on[3]);
            let moving = [
                on[0] || (down && sides[0]),
                on[1] || (across && sides[1]),
                on[2] || (down && sides[2]),
                on[3] || (across && sides[3]),
            ];
            let grab = Point::new(
                if moving[0] {
                    area.left - input.at.x
                } else {
                    area.right - input.at.x
                },
                if moving[1] {
                    area.top - input.at.y
                } else {
                    area.bottom - input.at.y
                },
            );
            self.held = Some(Held::Edge(moving, grab));
        }
    }

    fn go_on(&mut self, held: Held, input: &Input, world: &mut World) {
        let released = matches!(input.event, Event::Release(_));
        if released {
            self.held = None;
        }
        let Some(at) = self.windows.len().checked_sub(1) else {
            return;
        };
        let open = &mut self.windows[at];
        match held {
            Held::Inside => {
                let bare = |open: &Open| open.window.frame() == Frame::Bare;
                let at = if self.windows[at].window.is_modal() || at == 0 {
                    at
                } else {
                    let over = |open: &Open| open.area().contains(input.at) || bare(open);
                    self.windows.iter().rposition(over).unwrap_or(at)
                };
                self.tell(at, input, world);
            }
            Held::Title(from) => {
                open.corner = Point::new(
                    input.at.x - from.x,
                    (input.at.y - from.y).clamp(0, SCREEN.height - TITLE),
                );
                if released {
                    let corner = open.corner;
                    open.window.moved(corner, world);
                }
            }
            Held::Edge([left, top, right, bottom], grab) => {
                let area = open.area();
                let least = open.window.least();
                let (x, y) = (input.at.x + grab.x, input.at.y + grab.y);
                let moved = Rect::new(
                    if left {
                        x.min(area.right - least.width)
                    } else {
                        area.left
                    },
                    if top {
                        y.min(area.bottom - least.height)
                    } else {
                        area.top
                    },
                    if right {
                        x.max(area.left + least.width)
                    } else {
                        area.right
                    },
                    if bottom {
                        y.max(area.top + least.height)
                    } else {
                        area.bottom
                    },
                );
                open.fit(moved);
                if released {
                    let corner = open.corner;
                    open.window.moved(corner, world);
                }
            }
            Held::Button(button) => {
                let on = open.button(button).is_some_and(|p| p.contains(input.at));
                if released && on {
                    match (button, open.before.take()) {
                        (FrameButton::System, before) => open.before = before,
                        (_, Some((corner, size))) => {
                            open.corner = corner;
                            open.window.resize(size);
                        }
                        (FrameButton::Larger, None) => {
                            open.before = Some((open.corner, open.window.size()));
                            // As large as it gets, the frame lies off the screen.
                            let (side, _, _) = open.window.frame().margins();
                            let all =
                                Rect::new(-side, -side, SCREEN.width + side, SCREEN.height + side);
                            open.fit(all);
                        }
                        (FrameButton::Smaller, None) => {}
                    }
                }
            }
        }
    }

    /// Says whether the window made anything of it.
    fn tell(&mut self, at: usize, input: &Input, world: &mut World) -> bool {
        let open = &mut self.windows[at];
        let inside = open.inside();
        let corner = Point::new(inside.left, inside.top);
        let answer = open.window.handle(&input.relative_to(corner), world);
        let heard = !matches!(answer, Answer::Nothing);
        self.follow(at, answer, world);
        heard
    }

    fn follow(&mut self, at: usize, answer: Answer, world: &mut World) {
        match answer {
            Answer::Nothing => {}
            Answer::Open(window) => self.open(window, world),
            Answer::Replace(window) => {
                self.windows.remove(at);
                self.open(window, world);
            }
            Answer::Close(reply) => {
                self.windows.remove(at);
                self.held = None;
                if let Some(below) = at.checked_sub(1) {
                    let answer = self.windows[below].window.reply(reply, world);
                    self.follow(below, answer, world);
                }
            }
        }
    }
}

impl Open {
    fn fit(&mut self, area: Rect) {
        let (side, top, bottom) = self.window.frame().margins();
        self.corner = Point::new(area.left, area.top);
        self.window.resize(Size::new(
            area.width() - 2 * side,
            area.height() - top - bottom,
        ));
    }
}

/// The bar of a window that fills the screen, with its title and the buttons beside it.
pub fn main_title(canvas: &mut Canvas, text: &str, active: bool) {
    let bar = Rect::at(0, 0, SCREEN.width, TITLE);
    canvas.fill(bar, if active { ACTIVE } else { HILITE });
    canvas.fill(Rect::at(0, TITLE, SCREEN.width, 1), TEXT);
    let system = Rect::at(0, 0, TITLE, TITLE);
    canvas.fill(system, FACE);
    canvas.fill(Rect::at(TITLE, 0, 1, TITLE), TEXT);
    let dash = Rect::at(2, 7, 13, 3);
    canvas.fill(dash.shift(1, 1), SHADOW);
    canvas.fill(dash, HILITE);
    canvas.frame(dash, TEXT);
    let [smaller, larger] =
        [2 * TITLE + 1, TITLE].map(|x| Rect::at(SCREEN.width - x, 0, TITLE, TITLE));
    for place in [smaller, larger] {
        canvas.fill(Rect::at(place.left - 1, 0, 1, TITLE), TEXT);
    }
    title_button(canvas, smaller, Arrow::Down, false);
    raise(canvas, larger, 1, 2);
    for row in 0..4 {
        let width = 1 + 2 * row;
        canvas.fill(Rect::at(larger.left + 8 - row, 4 + row, width, 1), TEXT);
        canvas.fill(Rect::at(larger.left + 8 - row, 13 - row, width, 1), TEXT);
    }
    let writing = Rect::new(TITLE + 1, 0, smaller.left - 1, TITLE);
    canvas.text_in(writing, text, Font::System, TEXT);
}
