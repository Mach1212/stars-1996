//! How Windows 3.11 draws its frames and controls.

use crate::gfx::{Canvas, Color, Font, Paint, Point, Rect};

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
    push_button_on(canvas, area, label, state, FACE);
}

/// A push button of a dialog that gives its controls `paper` to stand on: [`FACE`], or
/// [`HILITE`] when it leaves that to Windows. The corners of the button have that color, and the
/// dots around its label go by it.
pub fn push_button_on(canvas: &mut Canvas, area: Rect, label: &str, state: State, paper: Color) {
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
    let font = Font::Dialog;
    let plain = without_mark(label);
    let width = font.width(&plain);
    let shift = i32::from(state.down);
    let x = area.left + (area.width() - width - 3) / 2 + shift;
    let y = area.top + (area.height() - font.height()) / 2 + shift;
    let color = if state.disabled { SHADOW } else { TEXT };
    marked_text(canvas, Point::new(x, y), label, font, color);
    if state.focused {
        // The dots end where the face of the button does.
        let bottom = (y + font.height() + 1).min(area.bottom - 4);
        let around = Rect::new(x - 2, y - 1, x + width + 3, bottom);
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
    if disabled {
        // One that cannot be used is carved in: the dark arrow stands a pixel up and left of a light one.
        draw_arrow(canvas, Point::new(x, y), arrow, HILITE);
        draw_arrow(canvas, Point::new(x - 1, y - 1), arrow, SHADOW);
    } else {
        draw_arrow(canvas, Point::new(x, y), arrow, TEXT);
    }
}

fn draw_arrow(canvas: &mut Canvas, Point { x, y }: Point, arrow: Arrow, color: Color) {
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
        canvas.fill(line, color);
    }
    if arrow == Arrow::Drop {
        canvas.fill(Rect::at(x + 1, y + 9, 7, 1), color);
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
