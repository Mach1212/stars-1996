//! How Windows 3.11 draws its frames and controls.

use crate::gfx::{Canvas, Color, Font, Paint, Point, Rect};

pub const FACE: Color = Color::LIGHT_GRAY;
pub const SHADOW: Color = Color::GRAY;
pub const HILITE: Color = Color::WHITE;
pub const TEXT: Color = Color::BLACK;
/// The bar and frame of the window that has the keyboard, and what is selected in a list.
pub const ACTIVE: Color = Color(166, 202, 240);

/// How wide a scroll bar is, and the button of a list that drops down.
pub const BAR: i32 = 17;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct State {
    pub down: bool,
    pub focused: bool,
    pub disabled: bool,
    pub default: bool,
    /// Whether the dialog tells Windows that the color behind the labels of its buttons is that
    /// of their faces, which changes the colors of the frame around the label that has the keyboard.
    pub face_behind: bool,
}

/// What a dot of the frame around the label of a focused button makes of the color it falls on.
/// Windows changes the number the color has among its twenty by that of the color behind the label.
fn turned(Color(r, g, b): Color, face_behind: bool) -> Color {
    let light = (u16::from(r) + u16::from(g) + u16::from(b)) / 3;
    let colors = [TEXT, SHADOW, FACE, HILITE];
    let before = match light {
        0..64 => 0,
        64..160 => 1,
        160..224 => 2,
        _ => 3,
    };
    let after = if face_behind {
        [2, 3, 0, 1]
    } else {
        [3, 2, 1, 0]
    };
    colors[after[before]]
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

/// Takes every other pixel of a label away, which is how Windows shows that it cannot be used.
fn gray_out(canvas: &mut Canvas, area: Rect) {
    for y in area.top..area.bottom {
        for x in area.left..area.right {
            if (x - area.left + y - area.top) % 2 != 0 {
                canvas.fill(Rect::at(x, y, 1, 1), FACE);
            }
        }
    }
}

/// A push button of a dialog.
pub fn push_button(canvas: &mut Canvas, area: Rect, label: &str, state: State) {
    let thick = if state.default { 2 } else { 1 };
    if !state.face_behind {
        // What Windows paints behind a button shows at the corners its outline leaves out.
        for (x, y) in [area.left, area.right - 1]
            .into_iter()
            .flat_map(|x| [(x, area.top), (x, area.bottom - 1)])
        {
            canvas.fill(Rect::at(x, y, 1, 1), HILITE);
        }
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
    // Windows takes a label for three pixels wider than its letters are.
    let x = area.left + (area.width() - width - 3) / 2 + shift;
    let y = area.top + (area.height() - font.height()) / 2 + shift;
    marked_text(canvas, Point::new(x, y), label, font, TEXT);
    if state.disabled {
        gray_out(canvas, Rect::at(x, y, width + 1, font.height()));
    }
    if state.focused {
        let frame = Rect::at(x - 2, y - 1, width + 5, font.height() + 2);
        let inside = Rect::new(area.left + 3, area.top + 3, area.right - 4, area.bottom - 4);
        let frame = frame.intersect(inside.shift(shift, shift));
        let even = (frame.left - area.left + frame.top - area.top) % 2 != 0;
        canvas.turn_frame(frame, even, |color| turned(color, state.face_behind));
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
            Rect::new(inner.left, inner.top, inner.right - 1, inner.top + 1),
            SHADOW,
        );
        canvas.fill(
            Rect::new(inner.left, inner.top, inner.left + 1, inner.bottom - 1),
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

/// The frame of white and black dots around the line of a list the game draws itself, when that
/// list has the keyboard.
pub fn dotted_frame(canvas: &mut Canvas, area: Rect) {
    let color = |x: i32, y: i32| {
        if (x - area.left + y - area.top) % 2 == 0 {
            HILITE
        } else {
            TEXT
        }
    };
    for x in area.left..area.right {
        for y in [area.top, area.bottom - 1] {
            canvas.fill(Rect::at(x, y, 1, 1), color(x, y));
        }
    }
    for y in area.top..area.bottom {
        for x in [area.left, area.right - 1] {
            canvas.fill(Rect::at(x, y, 1, 1), color(x, y));
        }
    }
}

/// A button of the game's own windows with a triangle on it, such as the two beside a number that
/// make it more or less.
pub fn triangle_button(canvas: &mut Canvas, area: Rect, arrow: Arrow, down: bool) {
    game_button_blank(canvas, area, down);
    // The original draws its triangles for a button 16 wide and makes them as large as this one's.
    let scaled = |n: i32| n * (area.width() - 5) / 11;
    let (long, short) = (scaled(8), scaled(4));
    let shift = i32::from(down);
    let across = ((area.width() - long) >> 1) + shift;
    let along = ((area.height() - short) >> 1) + shift;
    // One that points sideways is placed as if the button were as high as it is wide.
    let (left, top) = match arrow {
        Arrow::Up | Arrow::Down | Arrow::Drop => (area.left + across, area.top + along),
        Arrow::Left | Arrow::Right => (area.left + along, area.top + across + long - 2 * short),
    };
    for row in 0..=short {
        let (from, length) = (short - row, 2 * row + 1);
        let line = match arrow {
            Arrow::Up => Rect::at(left + from, top + row, length, 1),
            Arrow::Down | Arrow::Drop => Rect::at(left + from, top + short - row, length, 1),
            Arrow::Left => Rect::at(left + row, top + from, 1, length),
            Arrow::Right => Rect::at(left + short - row, top + from, 1, length),
        };
        canvas.fill(line, TEXT);
    }
}

/// The raised diamond that marks something to press for more.
pub fn diamond(canvas: &mut Canvas, area: Rect, color: Color) {
    let center = area.left + area.width() / 2;
    let (top, bottom) = (area.top + 1, area.bottom - 2);
    let rows = (bottom - top) / 2;
    for row in 0..=rows {
        for y in [top + row, bottom - row] {
            canvas.fill(Rect::at(center - 1 - row, y, 2, 1), HILITE);
        }
    }
    canvas.fill(Rect::at(center, area.top, 1, 1), SHADOW);
    canvas.fill(Rect::at(center, area.bottom - 1, 1, 1), SHADOW);
    for row in 0..=rows {
        for y in [top + row, bottom - row] {
            canvas.fill(Rect::at(center + row, y, 2, 1), SHADOW);
        }
    }
    let (top, bottom) = (area.top + 4, area.bottom - 5);
    for row in 0..=(bottom - top) / 2 {
        for y in [top + row, bottom - row] {
            canvas.fill(Rect::at(center - row, y, 2 * row + 1, 1), color);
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
            // The font of dialogs is made bold by Windows, which makes its line a pixel longer.
            let longer = i32::from(font == Font::Dialog);
            canvas.fill(Rect::at(x, y, width + longer, 1), color);
        }
        x += width;
    }
    x - at.x
}
