//! Printing the map: the Print Map dialog and the pages it would send to the printer, as a PDF.

use std::fmt::Write as _;

use stars_core::Planet;

use crate::game::Game;
use crate::gfx::{Canvas, Point, Size};
use crate::guide;
use crate::input::Input;
use crate::win::form::{CANCEL, HELP, OK};
use crate::win::message::MessageBox;
use crate::win::{Act, Answer, Form, Reply, What, Window};
use crate::world::{Wish, World};

const TEMPLATE: u16 = 214;
const TOPIC: u32 = 3132;
/// The fields with the pages across and down.
const ACROSS: u16 = 268;
const DOWN: u16 = 269;
const NOT_A_PAGE_COUNT: u16 = 0x518;
const TITLE: u16 = 0x511;
const YEAR: u16 = 0x512;
/// The five lines of the legend, from "= Your Planet" on.
const LEGEND: u16 = 0x513;
/// The settings that keep the page counts and where the dialog was left.
const PAGES: &str = "PrintMapPages";
const STICKY: &str = "PrintMapWin";
/// The printer: US Letter at 300 dots an inch, and the points a PDF measures the same page in.
const PAGE: Size = Size::new(2550, 3300);
const DOTS_PER_INCH: i32 = 300;
const POINTS: (f32, f32) = (612.0, 792.0);
/// The margin around the map, in the printer's dots, and the most dots the map may span.
const MARGIN: i32 = 32;
const MOST: i32 = 32000;
/// The two fonts, in points, with the height of their lines in dots.
const FONT: f32 = 8.0;
const TINY_FONT: f32 = 5.0;
const LINE: i32 = 38;
const TINY_LINE: i32 = 24;
/// The hull of an orbital fort, which the map marks with a bar instead of a cross.
const ORBITAL_FORT: i16 = 32;

/// Where everything of a printed map goes, in the printer's dots of the first page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Layout {
    pub across: i32,
    pub down: i32,
    /// The side of the square the map is drawn in, frame included.
    pub square: i32,
    /// The side of the map itself, inside the margins.
    pub map: i32,
    pub legend_a: Point,
    pub legend_b: Point,
}

impl Layout {
    /// The pages a map of `across` by `down` pages takes, with the larger count along the longer
    /// side of the page and the text below the map or beside it.
    #[must_use]
    pub fn new(across: i32, down: i32) -> Self {
        let (mut across, mut down) = (across.max(1), down.max(1));
        if (across > down) == (PAGE.width > PAGE.height) {
            std::mem::swap(&mut across, &mut down);
        }
        let (mut width, mut height) = (
            (PAGE.width * across).min(MOST),
            (PAGE.height * down).min(MOST),
        );
        let (square, legend_a, legend_b);
        if width < height {
            if height - DOTS_PER_INCH < width {
                width = height - DOTS_PER_INCH;
            }
            square = width;
            legend_a = Point::new(MARGIN, square + MARGIN);
            legend_b = Point::new(square / 2, legend_a.y);
        } else {
            if width - 3 * DOTS_PER_INCH / 2 < height {
                height = width - 3 * DOTS_PER_INCH / 2;
            }
            square = height;
            legend_a = Point::new(square + MARGIN, MARGIN);
            legend_b = Point::new(legend_a.x, square / 2);
        }
        Self {
            across,
            down,
            square,
            map: square - 2 * MARGIN,
            legend_a,
            legend_b,
        }
    }

    /// Where a place of the universe lands, `galaxy` wide.
    fn at(&self, galaxy: i32, x: i32, y: i32) -> Point {
        let flipped = galaxy + 2000 - 1000 - y;
        Point::new(
            (x - 1000) * self.map / galaxy + MARGIN,
            flipped * self.map / galaxy + MARGIN,
        )
    }
}

/// The width of the galaxy in light years: the universe's size is a step of 400 from 400.
fn galaxy_width(game: &Game) -> i32 {
    400 * i32::from(game.state.galaxy_size) + 400
}

/// What goes on every page, in the dots of the whole print: lines, filled boxes, circles and text.
#[derive(Debug, Clone, PartialEq)]
enum Mark {
    Frame(i32, i32, i32, i32),
    Box(i32, i32, i32, i32),
    Text {
        x: i32,
        y: i32,
        text: String,
        size: f32,
        centered: bool,
    },
}

/// A planet's dot: a small or a large rounded square of black.
fn dot(marks: &mut Vec<Mark>, x: i32, y: i32, large: bool) {
    if large {
        marks.push(Mark::Box(x - 5, y - 2, 11, 5));
        marks.push(Mark::Box(x - 2, y - 5, 5, 11));
        marks.push(Mark::Box(x - 4, y - 3, 9, 7));
        marks.push(Mark::Box(x - 3, y - 4, 7, 9));
    } else {
        marks.push(Mark::Box(x - 3, y - 1, 7, 3));
        marks.push(Mark::Box(x - 1, y - 3, 3, 7));
        marks.push(Mark::Box(x - 2, y - 2, 5, 5));
    }
}

fn text(x: i32, y: i32, text: impl Into<String>, size: f32, centered: bool) -> Mark {
    Mark::Text {
        x,
        y,
        text: text.into(),
        size,
        centered,
    }
}

/// Everything the original draws of the map, placed on the whole print.
fn marks(world: &World, layout: &Layout) -> Vec<Mark> {
    let Some(session) = &world.session else {
        return Vec::new();
    };
    let (game, view) = (&session.game, &session.view);
    let galaxy = galaxy_width(game);
    let mut marks = vec![Mark::Frame(0, 0, layout.square, layout.square)];
    let (ax, mut y) = (layout.legend_a.x, layout.legend_a.y);
    for line in [
        world.text(TITLE).to_string(),
        game.info.name.clone(),
        format!("The {}", game.race_name(game.me, true)),
        world.text(YEAR).replacen("%d", &game.year().to_string(), 1),
    ] {
        marks.push(text(ax, y, line, FONT, false));
        y += LINE;
    }
    let (bx, by) = (layout.legend_b.x, layout.legend_b.y);
    let no_players = view.mode == crate::view::MapMode::NoPlayers;
    if !no_players {
        for i in 0..5 {
            marks.push(text(
                bx,
                by + LINE * i,
                world.text(LEGEND + u16::try_from(i).unwrap_or(0)),
                FONT,
                false,
            ));
        }
        marks.push(text(
            bx,
            3 * LINE / 2 + by - TINY_LINE / 2,
            "|",
            TINY_FONT,
            true,
        ));
        marks.push(text(
            bx,
            5 * LINE / 2 + by - TINY_LINE / 2,
            "+",
            TINY_FONT,
            true,
        ));
        marks.push(text(
            bx,
            9 * LINE / 2 + by + 8 - TINY_LINE,
            "2",
            TINY_FONT,
            true,
        ));
        dot(&mut marks, bx, by - 4 + LINE / 2, true);
        dot(&mut marks, bx, by - 4 + 7 * LINE / 2, false);
        dot(&mut marks, bx, 9 * LINE / 2 + by + 8, false);
        let mine = game.owner();
        for planet in game.planets() {
            let Some(at) = planet.position else {
                continue;
            };
            let at = layout.at(galaxy, i32::from(at.x), i32::from(at.y));
            match planet.owner {
                Some(owner) if owner == mine => {
                    if planet.starbase {
                        let fort = starbase_hull(game, planet) == Some(ORBITAL_FORT);
                        let sign = if fort { "|" } else { "+" };
                        marks.push(text(at.x, at.y + 4 - TINY_LINE, sign, TINY_FONT, true));
                    }
                    dot(&mut marks, at.x, at.y, true);
                }
                Some(owner) => {
                    let number = (owner + 1).to_string();
                    marks.push(text(at.x, at.y - TINY_LINE, number, TINY_FONT, true));
                }
                None => {}
            }
        }
    }
    for planet in game.universe.planets_resolved() {
        let at = layout.at(
            galaxy,
            i32::try_from(planet.x).unwrap_or(0),
            i32::from(planet.y),
        );
        dot(&mut marks, at.x, at.y, false);
        if view.planet_names {
            let name = planet.name.unwrap_or("");
            marks.push(text(at.x, at.y + 14, name, FONT, true));
        }
    }
    marks
}

fn starbase_hull(game: &Game, planet: &Planet) -> Option<i16> {
    stars_core::production::starbase_hull(planet, game.designs())
}

/// Writes a number as PDF content streams have them.
fn number(value: f32) -> String {
    let text = format!("{value:.2}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// The content stream of one page: what lands on it of the whole print, in points, up from the
/// bottom as PDF measures.
fn page_stream(marks: &[Mark], page_x: i32, page_y: i32) -> String {
    let scale = POINTS.0 / PAGE.width as f32;
    let (dx, dy) = (-PAGE.width * page_x, -PAGE.height * page_y);
    let px = |x: i32| number((x + dx) as f32 * scale);
    let py = |y: i32| number(POINTS.1 - (y + dy) as f32 * scale);
    // A pen a device pixel wide, on the pixels inside the rectangle, as GDI draws one.
    let mut out = String::from("0 g 0 G 0 w\n");
    let half = scale / 2.0;
    for mark in marks {
        match mark {
            Mark::Frame(x, y, w, h) => {
                let _ = writeln!(
                    out,
                    "{} {} {} {} re S",
                    number((x + dx) as f32 * scale + half),
                    number(POINTS.1 - (y + h + dy) as f32 * scale + half),
                    number((*w - 1) as f32 * scale),
                    number((*h - 1) as f32 * scale)
                );
            }
            Mark::Box(x, y, w, h) => {
                let _ = writeln!(
                    out,
                    "{} {} {} {} re f",
                    px(*x),
                    py(y + h),
                    number(*w as f32 * scale),
                    number(*h as f32 * scale)
                );
            }
            Mark::Text {
                x,
                y,
                text,
                size,
                centered,
            } => {
                let width = text.chars().map(helvetica_width).sum::<f32>() * size / 1000.0;
                let mut left = (x + dx) as f32 * scale;
                if *centered {
                    left -= width / 2.0;
                }
                let baseline = POINTS.1 - (y + dy) as f32 * scale - size * 0.93;
                let escaped = text
                    .replace('\\', "\\\\")
                    .replace('(', "\\(")
                    .replace(')', "\\)");
                let _ = writeln!(
                    out,
                    "BT /F1 {} Tf {} {} Td ({escaped}) Tj ET",
                    number(*size),
                    number(left),
                    number(baseline)
                );
            }
        }
    }
    out
}

/// The width of a letter of Helvetica, in thousandths of its size; enough for centering a name.
fn helvetica_width(letter: char) -> f32 {
    match letter {
        'i' | 'j' | 'l' | '\'' | '|' | '.' | ',' | ':' | ';' | '!' => 278.0,
        'f' | 't' | 'r' | 'I' | ' ' | '(' | ')' | '-' => 300.0,
        'm' | 'w' | 'M' | 'W' => 833.0,
        'A'..='Z' => 667.0,
        '0'..='9' | '+' | '=' | '#' => 556.0,
        _ => 556.0,
    }
}

/// A PDF of the pages, one object per page, written by hand.
#[must_use]
pub fn pdf(pages: &[String]) -> Vec<u8> {
    let mut objects: Vec<String> = Vec::new();
    let count = pages.len();
    let kids: Vec<String> = (0..count).map(|i| format!("{} 0 R", 4 + i * 2)).collect();
    objects.push("<< /Type /Catalog /Pages 2 0 R >>".to_string());
    objects.push(format!(
        "<< /Type /Pages /Kids [{}] /Count {count} >>",
        kids.join(" ")
    ));
    objects.push("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string());
    for (i, stream) in pages.iter().enumerate() {
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] /Resources << /Font << /F1 3 0 R >> >> /Contents {} 0 R >>",
            number(POINTS.0),
            number(POINTS.1),
            5 + i * 2
        ));
        objects.push(format!(
            "<< /Length {} >>\nstream\n{stream}endstream",
            stream.len()
        ));
    }
    let mut out = String::from("%PDF-1.4\n");
    let mut offsets = Vec::new();
    for (i, object) in objects.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{object}\nendobj\n", i + 1);
    }
    let xref = out.len();
    let _ = write!(out, "xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1);
    for offset in offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
        objects.len() + 1
    );
    out.into_bytes()
}

/// The printed map as a file: `across` by `down` pages.
#[must_use]
pub fn print(world: &World, across: i32, down: i32) -> Vec<u8> {
    let layout = Layout::new(across, down);
    let marks = marks(world, &layout);
    let mut pages = Vec::new();
    for x in 0..layout.across {
        for y in 0..layout.down {
            pages.push(page_stream(&marks, x, y));
        }
    }
    pdf(&pages)
}

pub struct PrintMapDialog {
    form: Form,
}

impl PrintMapDialog {
    /// Nothing when no game is open.
    #[must_use]
    pub fn new(world: &World) -> Option<Self> {
        world.session.as_ref()?;
        let mut form = Form::new(&world.art.pack().dialog(TEMPLATE).ok()?);
        let pages: String = world.settings.get(PAGES).unwrap_or_default();
        let mut counts = pages.split(' ').filter_map(|p| p.parse::<i32>().ok());
        for id in [ACROSS, DOWN] {
            form.limit(id, 1);
            form.set_text(id, &counts.next().unwrap_or(1).clamp(1, 9).to_string());
        }
        form.focus(ACROSS);
        Some(Self { form })
    }

    /// The page count in a field, when it is a figure from 1 to 9.
    fn count(&self, id: u16) -> Option<i32> {
        let text = self.form.text(id);
        let mut letters = text.chars();
        let (first, rest) = (letters.next()?, letters.next());
        let count = first.to_digit(10).filter(|d| *d > 0)?;
        rest.is_none().then_some(i32::try_from(count).unwrap_or(1))
    }

    fn print(&mut self, world: &mut World) -> Answer {
        let (Some(across), Some(down)) = (self.count(ACROSS), self.count(DOWN)) else {
            let bad = if self.count(ACROSS).is_none() {
                ACROSS
            } else {
                DOWN
            };
            self.form.focus(bad);
            return MessageBox::stop(world.text(NOT_A_PAGE_COUNT));
        };
        world.settings.set(PAGES, format!("{across} {down}"));
        let bytes = print(world, across, down);
        let name = world.session.as_ref().map_or("map", |s| s.name.as_str());
        let name = name.rsplit_once('.').map_or(name, |(base, _)| base);
        world.wishes.push(Wish::Download {
            name: format!("{name}-map.pdf"),
            kind: "application/pdf",
            bytes,
        });
        Answer::Close(Reply::Ok)
    }

    /// A field takes a figure from 1 to 9 and nothing else.
    fn typed(&mut self, id: u16, world: &mut World) {
        let text = self.form.text(id);
        let kept: String = text.chars().filter(|c| ('1'..='9').contains(c)).collect();
        if kept != text {
            world.wishes.push(Wish::Beep);
            self.form.set_text(id, &kept);
        }
    }
}

impl Window for PrintMapDialog {
    fn title(&self, world: &World) -> String {
        let dialog = world.art.pack().dialog(TEMPLATE);
        dialog.map_or_else(|_| String::new(), |d| d.caption)
    }

    fn size(&self) -> Size {
        self.form.size
    }

    fn place(&self, world: &World) -> Option<Point> {
        world.settings.window(STICKY).map(|(place, _)| place)
    }

    fn moved(&mut self, corner: Point, world: &mut World) {
        world.settings.keep_window(STICKY, corner, self.form.size);
    }

    fn draw(&mut self, canvas: &mut Canvas, _world: &World) {
        self.form.draw(canvas);
    }

    fn handle(&mut self, input: &Input, world: &mut World) -> Answer {
        let Some(Act { id, what }) = self.form.handle(input) else {
            return Answer::Nothing;
        };
        match (id, what) {
            (OK, _) => self.print(world),
            (CANCEL, _) => Answer::Close(Reply::Cancel),
            (HELP, _) => guide::open(world, Some(TOPIC)),
            (ACROSS | DOWN, What::Changed) => {
                self.typed(id, world);
                Answer::Nothing
            }
            _ => Answer::Nothing,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_map_is_a_square_that_leaves_room_for_the_text() {
        let one = Layout::new(1, 1);
        assert_eq!((one.across, one.down), (1, 1));
        assert_eq!(one.square, 2550);
        assert_eq!(one.map, 2550 - 64);
        assert_eq!(one.legend_a, Point::new(32, 2582));
        let wide = Layout::new(1, 2);
        assert_eq!((wide.across, wide.down), (2, 1));
        assert_eq!(wide.square, 3300);
        assert_eq!(wide.legend_a, Point::new(3332, 32));
        let many = Layout::new(9, 9);
        assert_eq!(many.square, 22950);
    }

    #[test]
    fn a_pdf_has_one_page_object_per_page_and_a_table_of_offsets() {
        let bytes = pdf(&["0 g\n".to_string(), "0 g\n".to_string()]);
        let text = String::from_utf8(bytes).unwrap();
        assert!(text.starts_with("%PDF-1.4\n"));
        assert_eq!(text.matches("/Type /Page ").count(), 2);
        assert!(text.contains("/Count 2"));
        let xref = text.rfind("startxref\n").unwrap() + "startxref\n".len();
        let offset: usize = text[xref..].lines().next().unwrap().parse().unwrap();
        assert!(text[offset..].starts_with("xref\n0 8\n"));
    }
}
