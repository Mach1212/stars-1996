//! How Windows 3.11 draws its frames and controls.

use crate::gfx::{Canvas, Color, Font, Paint, Pattern, Point, Rect};

pub const FACE: Color = Color::LIGHT_GRAY;
pub const SHADOW: Color = Color::GRAY;
pub const HILITE: Color = Color::WHITE;
pub const TEXT: Color = Color::BLACK;
/// The bar and frame of the window that has the keyboard, and what is selected in a list.
pub const ACTIVE: Color = Color(166, 202, 240);
/// The dots around what is selected in the list that has the keyboard.
pub const CREAM: Color = Color(255, 251, 240);

/// How wide a scroll bar is, and the button of a list that drops down.
pub const BAR: i32 = 17;

/// How wide the game takes the widest amount to be wherever it lines amounts up: six digits and
/// their unit in Arial 8 (`dxMaxMineralQuan` of 2.60i).
#[must_use]
pub fn widest_amount() -> i32 {
    Font::Arial8.width("888888kT")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct State {
    pub down: bool,
    pub focused: bool,
    pub disabled: bool,
    pub default: bool,
}

/// Edges that make an area stand out, `width` pixels of shadow at the right and below.
pub fn raise(canvas: &mut Canvas, area: Rect, light: i32, dark: i32) {
    let Rect {
        left,
        top,
        right,
        bottom,
    } = area;
    canvas.fill(area, FACE);
    for i in 0..light {
        canvas.fill(Rect::new(left, top + i, right - i, top + i + 1), HILITE);
        canvas.fill(Rect::new(left + i, top, left + i + 1, bottom - i), HILITE);
    }
    for i in 0..dark {
        canvas.fill(
            Rect::new(left + i, bottom - i - 1, right, bottom - i),
            SHADOW,
        );
        canvas.fill(Rect::new(right - i - 1, top + i, right - i, bottom), SHADOW);
    }
}

/// The black outline of a push button, without its corner pixels.
fn outline(canvas: &mut Canvas, area: Rect, thick: i32) {
    let Rect {
        left,
        top,
        right,
        bottom,
    } = area;
    canvas.fill(Rect::new(left + 1, top, right - 1, top + thick), TEXT);
    canvas.fill(Rect::new(left + 1, bottom - thick, right - 1, bottom), TEXT);
    canvas.fill(Rect::new(left, top + 1, left + thick, bottom - 1), TEXT);
    canvas.fill(Rect::new(right - thick, top + 1, right, bottom - 1), TEXT);
}

/// A push button of a dialog.
pub fn push_button(canvas: &mut Canvas, area: Rect, label: &str, state: State) {
    push_button_with(canvas, area, label, Font::Dialog, state, FACE);
}

/// A push button with its label in another font, as a message box has the system's.
pub fn push_button_in(canvas: &mut Canvas, area: Rect, label: &str, font: Font, state: State) {
    push_button_with(canvas, area, label, font, state, FACE);
}

/// A push button of a dialog that gives its controls `paper` to stand on: [`FACE`], or
/// [`HILITE`] when it leaves that to Windows. The corners of the button have that color, and the
/// dots around its label go by it.
pub fn push_button_on(canvas: &mut Canvas, area: Rect, label: &str, state: State, paper: Color) {
    push_button_with(canvas, area, label, Font::Dialog, state, paper);
}

/// A push button with its label in a font of its window's choice, on the `paper` that window gives
/// its controls.
pub fn push_button_with(
    canvas: &mut Canvas,
    area: Rect,
    label: &str,
    font: Font,
    state: State,
    paper: Color,
) {
    let thick = if state.default { 2 } else { 1 };
    let (right, bottom) = (area.right - 1, area.bottom - 1);
    for x in [area.left, right] {
        canvas.fill(Rect::at(x, area.top, 1, 1), paper);
        canvas.fill(Rect::at(x, bottom, 1, 1), paper);
    }
    outline(canvas, area, thick);
    let inner = area.grow(-thick, -thick);
    if state.down {
        canvas.fill(inner, FACE);
        canvas.fill(
            Rect::new(inner.left, inner.top, inner.right, inner.top + 1),
            SHADOW,
        );
        canvas.fill(
            Rect::new(inner.left, inner.top, inner.left + 1, inner.bottom),
            SHADOW,
        );
    } else {
        raise(canvas, inner, 2, 2);
    }
    let plain = without_mark(label);
    // Windows makes these bold fonts itself, which makes a text a pixel wider than its
    // letters say, and it takes two pixels more for a label than that.
    let made_bold = matches!(font, Font::Dialog | Font::System);
    let width = font.width(&plain) + i32::from(made_bold);
    let shift = i32::from(state.down);
    let x = area.left + (area.width() - width - 2) / 2 + shift;
    let y = area.top + (area.height() - font.height()) / 2 + shift;
    let at = Point::new(x, y);
    if state.disabled {
        // Windows grays a text by every other pixel, counted from its corner.
        marked_text(canvas, at, label, font, Pattern::every_other(at, TEXT));
    } else {
        marked_text(canvas, at, label, font, TEXT);
    }
    if state.focused {
        // The dots end where the face of the button does.
        let bottom = (y + font.height() + 2).min(area.bottom - 4);
        let around = Rect::new(x - 2, y - 1, x + width + 2, bottom);
        let corner = Point::new(area.left, area.top);
        let (on_face, on_light) = if paper == FACE {
            (TEXT, SHADOW)
        } else {
            (SHADOW, TEXT)
        };
        canvas.dotted_frame(around, corner, on_face);
        if !state.down {
            // Those of a wide or high label lie on the light edges.
            let above = Rect::new(inner.left, inner.top, inner.right, inner.top + 2);
            let beside = Rect::new(inner.left, inner.top, inner.left + 2, inner.bottom);
            for light in [above, beside] {
                canvas.clipped(light, |canvas| {
                    canvas.dotted_frame(around, corner, on_light);
                });
            }
        }
        // Where the dots lie on the letters, those have the color of the paper.
        let on_letters = Pattern::every_other(Point::new(corner.x + 1, corner.y), paper);
        canvas.on_edge(around, |canvas| {
            marked_text(canvas, at, label, font, on_letters);
        });
    }
}

/// A button of the game's own windows, which it draws itself.
pub fn game_button(canvas: &mut Canvas, area: Rect, label: &str, state: State) {
    game_button_blank(canvas, area, state.down);
    let shift = i32::from(state.down);
    let place = area.shift(shift, shift);
    if state.disabled {
        canvas.text_in(place, label, Font::Arial8Bold, HILITE);
        canvas.text_in(place.shift(-1, -1), label, Font::Arial8Bold, SHADOW);
    } else {
        canvas.text_in(place, label, Font::Arial8Bold, TEXT);
    }
}

pub fn game_button_blank(canvas: &mut Canvas, area: Rect, down: bool) {
    canvas.frame(area, TEXT);
    let inner = area.grow(-1, -1);
    let deep = inner.width() >= 15 && inner.height() >= 15;
    if down {
        canvas.fill(inner, FACE);
        canvas.fill(
            Rect::new(inner.left, inner.top, inner.right, inner.top + 1),
            SHADOW,
        );
        canvas.fill(
            Rect::new(inner.left, inner.top, inner.left + 1, inner.bottom),
            SHADOW,
        );
    } else {
        raise(canvas, inner, 1, if deep { 2 } else { 1 });
    }
}

/// A button of the game's own windows with an arrow to the left or the right on it.
pub fn game_arrow(canvas: &mut Canvas, area: Rect, arrow: Arrow, state: State) {
    // How high the arrow is in each of its seven columns, from its shaft to its point.
    const COLUMNS: [i32; 7] = [3, 3, 3, 7, 5, 3, 1];
    game_button_blank(canvas, area, state.down);
    if state.down {
        // The shadow of a button the game draws itself ends a pixel before the far edges.
        let inner = area.grow(-1, -1);
        canvas.fill(Rect::at(inner.right - 1, inner.top, 1, 1), FACE);
        canvas.fill(Rect::at(inner.left, inner.bottom - 1, 1, 1), FACE);
    }
    let shift = i32::from(state.down);
    let corner = Point::new(
        area.left + (area.width() - 6) / 2 + shift,
        area.top + (area.height() - 6) / 2 + shift,
    );
    let mut draw = |by: i32, color: Color| {
        for (i, high) in (0..).zip(COLUMNS) {
            let column = if arrow == Arrow::Left { 6 - i } else { i };
            let from = Point::new(corner.x + column + by, corner.y + (7 - high) / 2 + by);
            canvas.fill(Rect::at(from.x, from.y, 1, high), color);
        }
    };
    if state.disabled {
        draw(0, HILITE);
        draw(-1, SHADOW);
    } else {
        draw(0, TEXT);
    }
}

/// A frame raised or sunk by one pixel, on the game's own windows. The lines at the right and below
/// lie outside `area`.
pub fn thin_frame(canvas: &mut Canvas, area: Rect, sunk: bool) {
    let (first, second) = if sunk {
        (SHADOW, HILITE)
    } else {
        (HILITE, SHADOW)
    };
    let Rect {
        left,
        top,
        right,
        bottom,
    } = area;
    canvas.fill(Rect::new(left, top, right, top + 1), first);
    canvas.fill(Rect::new(left, top, left + 1, bottom), first);
    canvas.fill(Rect::new(left, bottom, right + 1, bottom + 1), second);
    canvas.fill(Rect::new(right, top, right + 1, bottom), second);
}

/// A frame around things that belong together, with a title in its upper edge, as the game draws it
/// on its dialogs. Its lines at the right and below lie outside `area`.
pub fn group_frame(canvas: &mut Canvas, area: Rect, title: &str, font: Font) {
    thin_frame(canvas, area, true);
    let inner = Rect::new(area.left + 1, area.top + 1, area.right - 1, area.bottom - 1);
    thin_frame(canvas, inner, false);
    canvas.fill(
        Rect::new(area.left + 2, area.top + 2, area.right - 1, area.bottom - 1),
        FACE,
    );
    let top = area.top - font.height() / 2;
    let place = Rect::at(area.left + 8, top, font.width(title), font.height());
    canvas.fill(place, FACE);
    canvas.text(place.left, top, title, font, TEXT);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arrow {
    Up,
    Down,
    Left,
    Right,
    /// The one with a line below it, of a list that drops down.
    Drop,
}

/// The button at the end of a scroll bar, or of a list that drops down.
pub fn arrow_button(canvas: &mut Canvas, area: Rect, arrow: Arrow, down: bool, disabled: bool) {
    canvas.frame(area, TEXT);
    let inner = area.grow(-1, -1);
    if down {
        canvas.fill(inner, FACE);
        canvas.fill(
            Rect::new(inner.left, inner.top, inner.right, inner.top + 1),
            SHADOW,
        );
        canvas.fill(
            Rect::new(inner.left, inner.top, inner.left + 1, inner.bottom),
            SHADOW,
        );
    } else {
        raise(canvas, inner, 1, 2);
    }
    let shift = i32::from(down);
    let high = if arrow == Arrow::Drop { 9 } else { 7 };
    let (x, y) = (
        area.left + 4 + shift,
        area.top + (area.height() - high) / 2 - 1 + shift,
    );
    if disabled && arrow == Arrow::Drop {
        // The arrow of a list that cannot drop down is black and white dots.
        let dots = Pattern {
            off: Some(HILITE),
            ..canvas.screen_dots(TEXT)
        };
        draw_arrow(canvas, Point::new(x, y), arrow, dots.into());
    } else if disabled {
        // One that cannot be used is carved in: the dark arrow stands a pixel up and left of a light one.
        draw_arrow(canvas, Point::new(x, y), arrow, HILITE.into());
        draw_arrow(canvas, Point::new(x - 1, y - 1), arrow, SHADOW.into());
    } else {
        draw_arrow(canvas, Point::new(x, y), arrow, TEXT.into());
    }
}

fn draw_arrow(canvas: &mut Canvas, Point { x, y }: Point, arrow: Arrow, paint: Paint) {
    // Widths of the arrow's rows from its point on, in a square of 7 pixels.
    let rows: &[i32] = &[1, 3, 5, 7, 3, 3, 3];
    for (i, width) in rows.iter().enumerate() {
        let i = i32::try_from(i).unwrap_or(0);
        let from = (7 - width) / 2;
        let line = match arrow {
            Arrow::Up => Rect::at(x + 1 + from, y + 1 + i, *width, 1),
            Arrow::Down => Rect::at(x + 1 + from, y + 7 - i, *width, 1),
            Arrow::Drop => Rect::at(x + 1 + from, y + 7 - i, *width, 1),
            Arrow::Left => Rect::at(x + 1 + i, y + 1 + from, 1, *width),
            Arrow::Right => Rect::at(x + 7 - i, y + 1 + from, 1, *width),
        };
        canvas.fill(line, paint);
    }
    if arrow == Arrow::Drop {
        canvas.fill(Rect::at(x + 1, y + 9, 7, 1), paint);
    }
}

/// A button of the game's own with a plain triangle on it, like the pair under the designer's
/// picture. The triangle is 8 by 4 on an eleventh of the button's face, as the game scales it.
pub fn triangle_button(canvas: &mut Canvas, area: Rect, arrow: Arrow, down: bool) {
    game_button_blank(canvas, area, down);
    let face = area.width() - 5;
    let scale = |v: i32| v * face / 11;
    // The point, one corner of the base, and that corner mirrored.
    let mut points = [(scale(4), 0), (0, scale(4)), (0, scale(4))];
    points[2].0 = points[0].0 * 2 - points[1].0;
    let (wide, high) = (scale(8), scale(4));
    let shift = i32::from(down);
    let mut offset = (
        (area.width() - wide) / 2 + shift,
        (area.height() - high) / 2 + shift,
    );
    let sideways = matches!(arrow, Arrow::Left | Arrow::Right);
    if sideways {
        offset = (offset.1, offset.0);
    }
    for (x, y) in &mut points {
        if matches!(arrow, Arrow::Down | Arrow::Drop) {
            *y = high - *y;
        }
        if sideways {
            (*x, *y) = (*y, wide - *x);
            if arrow == Arrow::Right {
                *x = high - *x;
            }
        }
        *x += area.left + offset.0;
        *y += area.top + offset.1;
    }
    let [_, base, mirror] = points;
    if sideways {
        let step = if arrow == Arrow::Left { -1 } else { 1 };
        let (mut x, mut y, mut length) = (base.0, mirror.1, base.1 - mirror.1 + 1);
        while length > 0 {
            canvas.fill(Rect::at(x, y, 1, length), TEXT);
            (x, y, length) = (x + step, y + 1, length - 2);
        }
    } else {
        let step = if arrow == Arrow::Up { -1 } else { 1 };
        let (mut x, mut y, mut length) = (base.0, base.1, mirror.0 - base.0 + 1);
        while length > 0 {
            canvas.fill(Rect::at(x, y, length, 1), TEXT);
            (x, y, length) = (x + 1, y + step, length - 2);
        }
    }
}

/// The frame and face of one of the game's own small buttons (`DrawBtn`): a second line of shadow
/// when it is 16 pixels or more each way, unless it is a spin button.
fn small_button(canvas: &mut Canvas, area: Rect, down: bool, spin: bool) {
    canvas.frame(area, TEXT);
    let inner = area.grow(-1, -1);
    let (light, dark) = if down {
        (SHADOW, FACE)
    } else {
        (HILITE, SHADOW)
    };
    canvas.fill(inner, FACE);
    canvas.fill(
        Rect::new(inner.left, inner.top, inner.right - 1, inner.top + 1),
        light,
    );
    canvas.fill(
        Rect::new(inner.left, inner.top, inner.left + 1, inner.bottom - 1),
        light,
    );
    canvas.fill(
        Rect::new(inner.left, inner.bottom - 1, inner.right, inner.bottom),
        dark,
    );
    canvas.fill(
        Rect::new(inner.right - 1, inner.top, inner.right, inner.bottom),
        dark,
    );
    if !spin && inner.width() >= 15 && inner.height() >= 15 {
        canvas.fill(
            Rect::new(
                inner.left + 1,
                inner.bottom - 2,
                inner.right - 1,
                inner.bottom - 1,
            ),
            dark,
        );
        canvas.fill(
            Rect::new(
                inner.right - 2,
                inner.top + 1,
                inner.right - 1,
                inner.bottom - 1,
            ),
            dark,
        );
    }
}

/// One of the game's own arrow buttons (`DrawBtn`): a triangle, with a shaft unless `spin`, scaled to
/// the button's width, which the shift and width buttons of the race wizard and the spin buttons of
/// its numbers are.
pub fn arrow_btn(
    canvas: &mut Canvas,
    area: Rect,
    arrow: Arrow,
    spin: bool,
    down: bool,
    disabled: bool,
) {
    small_button(canvas, area, down, spin);
    // Points of an arrow pointing up, in elevenths of the face: the tip, the two ends of the head, and
    // the two corners of the shaft.
    let shape: &[(i32, i32)] = if spin {
        &[(4, 0), (0, 4), (8, 4)]
    } else {
        &[(3, 0), (0, 3), (6, 3), (2, 3), (4, 6)]
    };
    let (width, height) = if spin { (8, 4) } else { (6, 6) };
    let face = area.width() - 5;
    let scale = |n: i32| n * face / 11;
    let mut points: Vec<Point> = shape
        .iter()
        .map(|(x, y)| Point::new(scale(*x), scale(*y)))
        .collect();
    let (width, height) = (scale(width), scale(height));
    let shift = i32::from(down);
    let (mut dx, mut dy) = (
        (area.width() - width) / 2 + shift,
        (area.height() - height) / 2 + shift,
    );
    let sideways = matches!(arrow, Arrow::Left | Arrow::Right);
    if sideways {
        std::mem::swap(&mut dx, &mut dy);
    }
    for point in &mut points {
        match arrow {
            Arrow::Down | Arrow::Drop => point.y = height - point.y,
            Arrow::Left | Arrow::Right => {
                let turned = width - point.x;
                point.x = point.y;
                point.y = turned;
                if arrow == Arrow::Right {
                    point.x = height - point.x;
                }
            }
            Arrow::Up => {}
        }
        *point = Point::new(point.x + area.left + dx, point.y + area.top + dy);
    }
    let color = if disabled { HILITE } else { TEXT };
    let draw = |canvas: &mut Canvas, points: &[Point], color: Color| {
        if sideways {
            let step = if arrow == Arrow::Left { -1 } else { 1 };
            let (mut x, mut y) = (points[1].x, points[2].y);
            let mut length = points[1].y - y + 1;
            while length > 0 {
                canvas.fill(Rect::at(x, y, 1, length), color);
                y += 1;
                length -= 2;
                x += step;
            }
        } else {
            let step = if arrow == Arrow::Up { -1 } else { 1 };
            let (mut x, mut y) = (points[1].x, points[1].y);
            let mut length = points[2].x - x + 1;
            while length > 0 {
                canvas.fill(Rect::at(x, y, length, 1), color);
                x += 1;
                length -= 2;
                y += step;
            }
        }
        if let [.., a, b] = points {
            if !spin {
                let shaft = Rect::new(
                    a.x.min(b.x),
                    a.y.min(b.y),
                    a.x.max(b.x) + 1,
                    a.y.max(b.y) + 1,
                );
                canvas.fill(shaft, color);
            }
        }
    };
    draw(canvas, &points, color);
    if disabled {
        let moved: Vec<Point> = points
            .iter()
            .map(|p| Point::new(p.x - 1, p.y - 1))
            .collect();
        draw(canvas, &moved, SHADOW);
    }
}

/// One of the game's own buttons with words on it, the game's small kind.
pub fn word_button(canvas: &mut Canvas, area: Rect, label: &str, down: bool, disabled: bool) {
    small_button(canvas, area, down, false);
    let shift = i32::from(down);
    let place = area.shift(shift, shift);
    if disabled {
        canvas.text_in(place, label, Font::Arial8Bold, HILITE);
        canvas.text_in(place.shift(-1, -1), label, Font::Arial8Bold, SHADOW);
    } else {
        canvas.text_in(place, label, Font::Arial8Bold, TEXT);
    }
}

/// The small diamond the game marks a line of a list with (`DrawDiamond`), lit from the upper left.
pub fn diamond(canvas: &mut Canvas, area: Rect, color: Color) {
    let center = area.left + area.width() / 2;
    let (mut top, mut bottom, mut x) = (area.top + 1, area.bottom - 2, center - 1);
    while top <= bottom {
        canvas.fill(Rect::at(x, top, 2, 1), HILITE);
        canvas.fill(Rect::at(x, bottom, 2, 1), HILITE);
        top += 1;
        bottom -= 1;
        x -= 1;
    }
    canvas.fill(Rect::at(center, area.top, 1, 1), SHADOW);
    canvas.fill(Rect::at(center, area.bottom - 1, 1, 1), SHADOW);
    (top, bottom, x) = (area.top + 1, area.bottom - 2, center);
    while top <= bottom {
        canvas.fill(Rect::at(x, top, 2, 1), SHADOW);
        canvas.fill(Rect::at(x, bottom, 2, 1), SHADOW);
        top += 1;
        bottom -= 1;
        x += 1;
    }
    (top, bottom, x) = (area.top + 4, area.bottom - 5, center);
    let mut width = 1;
    while top <= bottom {
        canvas.fill(Rect::at(x, top, width, 1), color);
        canvas.fill(Rect::at(x, bottom, width, 1), color);
        top += 1;
        bottom -= 1;
        x -= 1;
        width += 2;
    }
}

/// One of the game's own buttons while it is held down (`FTrackBtn`): it acts at once, again after a
/// while, and then steadily while the pointer stays on it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Repeat {
    pub down: bool,
    again: f64,
}

impl Repeat {
    /// How many milliseconds the button is held before it acts again, and how many pass between its
    /// acts then. The game asks for 80, but the clock of Windows 3.1 goes in steps of 55.
    pub const FIRST: f64 = 240.0;
    pub const NEXT: f64 = 110.0;

    #[must_use]
    pub fn start(now: f64) -> Self {
        Self {
            down: true,
            again: now + Self::FIRST,
        }
    }

    /// Whether to act once more.
    pub fn follow(&mut self, input: &crate::input::Input, inside: bool) -> bool {
        match input.event {
            crate::input::Event::Move => {
                self.down = inside;
                false
            }
            crate::input::Event::Tick if self.down && input.now >= self.again => {
                self.again = input.now + Self::NEXT;
                true
            }
            _ => false,
        }
    }
}

/// The raised part of a scroll bar that shows how far it is.
pub fn thumb(canvas: &mut Canvas, area: Rect) {
    canvas.frame(area, TEXT);
    raise(canvas, area.grow(-1, -1), 1, 2);
}

/// Where the letter is that `&` marks as the one to press with Alt.
#[must_use]
pub fn mark(label: &str) -> Option<char> {
    let mut letters = label.chars();
    while let Some(letter) = letters.next() {
        if letter == '&' {
            match letters.next() {
                Some('&') => {}
                marked => return marked.map(|m| m.to_ascii_lowercase()),
            }
        }
    }
    None
}

#[must_use]
pub fn without_mark(label: &str) -> String {
    let mut plain = String::new();
    let mut letters = label.chars();
    while let Some(letter) = letters.next() {
        if letter == '&' {
            plain.extend(letters.next());
        } else {
            plain.push(letter);
        }
    }
    plain
}

/// Writes a label with the letter underlined that `&` marks, and says how wide it is.
pub fn marked_text(
    canvas: &mut Canvas,
    at: Point,
    label: &str,
    font: Font,
    paint: impl Into<Paint>,
) -> i32 {
    let color = paint.into();
    let mut x = at.x;
    let mut letters = label.chars();
    while let Some(letter) = letters.next() {
        let (letter, marked) = match letter {
            '&' => match letters.next() {
                Some('&') => ('&', false),
                Some(next) => (next, true),
                None => break,
            },
            letter => (letter, false),
        };
        let width = canvas.text(x, at.y, letter.encode_utf8(&mut [0; 4]), font, color);
        if marked {
            let y = at.y + font.baseline() + 1;
            // Windows makes the bold font of dialogs itself, a pixel wider than its letters say.
            let wider = i32::from(font == Font::Dialog);
            canvas.fill(Rect::at(x, y, width + wider, 1), color);
        }
        x += width;
    }
    x - at.x
}
