//! Laying a topic out the way WinHelp 3.1 does, in the original's pixels.

use stars_formats::help::{self, Align, Block, Jump, Paragraph, Placement, Run, Table};

use crate::gfx::{Canvas, Color, Font, Mix, Point, Rect, Size};

/// How far the text stays from the left edge of the window, and from a picture beside it. At the
/// right it leaves only the last pixel free.
pub const MARGIN: i32 = 8;
const BESIDE: i32 = 9;
/// Where tabs stop when the paragraph names none further: every half inch.
const TAB: i32 = 48;
/// A rule stands this far from the text it belongs to.
const RULE_GAP: i32 = 4;
/// The text beside a line at its left stands this much further in.
const BESIDE_LINE: i32 = 5;
/// Words end this far before the end of a rule.
const BEFORE_EDGE: i32 = 3;
const BORDER_ABOVE: u8 = 2;
const BORDER_LEFT: u8 = 4;
const BORDER_BELOW: u8 = 8;

/// The measures of the file are half points; the screen has 96 dots to the inch.
#[must_use]
pub const fn px(half_points: i16) -> i32 {
    half_points as i32 * 2 / 3
}

/// The glyphs of the Symbol and Wingdings fonts the file uses, drawn as shapes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Symbol {
    Diamond,
    DoubleArrow,
    Degree,
    ArrowHead,
}

impl Symbol {
    #[must_use]
    pub fn of(face: &str, letter: char) -> Option<Self> {
        match (face, letter) {
            ("Symbol", '¨') => Some(Self::Diamond),
            ("Symbol", 'Þ') => Some(Self::DoubleArrow),
            ("SymbolProp BT", '°') => Some(Self::Degree),
            ("Wingdings", 'Ø') => Some(Self::ArrowHead),
            _ => None,
        }
    }

    /// The letter it stands for in its font.
    #[must_use]
    pub const fn letter(self) -> char {
        match self {
            Self::Diamond => '¨',
            Self::DoubleArrow => 'Þ',
            Self::Degree => '°',
            Self::ArrowHead => 'Ø',
        }
    }

    /// How far the next letter stands.
    #[must_use]
    pub const fn width(self) -> i32 {
        match self {
            Self::Diamond => 10,
            Self::DoubleArrow => 14,
            Self::Degree => 6,
            Self::ArrowHead => 12,
        }
    }
}

/// How one of the file's fonts is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Look {
    pub font: Font,
    pub color: Color,
    pub underline: bool,
}

/// The size a font is drawn at: a pixel more than its points come to at 96 dots an inch.
const fn ppem(half_points: u8) -> u8 {
    half_points * 2 / 3 + 1
}

impl Look {
    #[must_use]
    pub fn of(font: &help::Font) -> Self {
        let bold = font.bold;
        let italic = font.italic;
        let face = match (font.half_points, bold, italic) {
            (20, false, false) => Font::Arial10,
            (20, true, false) => Font::Arial10Bold,
            (20, false, true) => Font::Arial10Italic,
            (20, true, true) => Font::Arial10BoldItalic,
            (16, false, false) => Font::Arial8,
            (16, true, false) => Font::Arial8Bold,
            (16, false, true) => Font::Arial8Italic,
            (16, true, true) => Font::Arial8BoldItalic,
            (half_points, bold, italic) => Font::Arial {
                ppem: ppem(half_points),
                bold,
                italic,
            },
        };
        let [r, g, b] = font.colour;
        // The file's (1, 1, 0) stands for the window's own text color.
        let color = if (r, g, b) == (1, 1, 0) {
            Color::BLACK
        } else {
            Color(r, g, b)
        };
        Self {
            font: face,
            color,
            underline: font.underline,
        }
    }
}

/// What WinHelp draws under a hotspot: a line under a jump, dots under a pop-up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Underline {
    Solid,
    Dotted,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ink {
    Text {
        look: Look,
        text: String,
        underline: Option<Underline>,
    },
    Symbol(Symbol, Color),
    Picture(u16),
    Rule,
    /// The paper clip of an annotation.
    Clip,
}

/// The paper clip is as wide as it is high, and stands this far above the first line's baseline.
pub const CLIP: i32 = 14;
const CLIP_ABOVE: i32 = 13;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    pub area: Rect,
    pub ink: Ink,
}

/// A place that answers to a click.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hot {
    pub area: Rect,
    pub jump: Jump,
}

/// A hotspot where it is on a window, with a piece for every line it goes over.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spot {
    pub pieces: Vec<Rect>,
    /// What of the window shows it.
    within: Rect,
    pub jump: Jump,
}

impl Spot {
    /// The piece of it under a place.
    #[must_use]
    pub fn piece_at(&self, at: Point) -> Option<Rect> {
        let mut pieces = self.pieces.iter().filter(|_| self.within.contains(at));
        pieces.find(|piece| piece.contains(at)).copied()
    }

    #[must_use]
    pub fn is_visible(&self) -> bool {
        let shows = |piece: &Rect| !piece.intersect(self.within).is_empty();
        self.pieces.iter().any(shows)
    }

    pub fn invert(&self, canvas: &mut Canvas) {
        canvas.clipped(self.within, |canvas| {
            canvas.mixing(Mix::Xor, |canvas| {
                for piece in &self.pieces {
                    canvas.fill(*piece, Color::WHITE);
                }
            });
        });
    }
}

/// A part of a topic, laid out: as high as it comes, from the top left corner of its text area.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Page {
    pub height: i32,
    pub widest: i32,
    pub pieces: Vec<Piece>,
    pub hot: Vec<Hot>,
    /// Where tabs went: the top of their line and the stop they reached, for the check tool.
    pub tabs: Vec<(i32, i32)>,
    /// Where each line's pieces begin among the pieces, an empty line included.
    pub lines: Vec<usize>,
}

/// What the layout asks of the file: its fonts, and its pictures with their hotspots.
pub trait Source {
    fn look(&self, font: u16) -> Look;
    fn face(&self, font: u16) -> &str;
    fn picture(&self, number: u16) -> Option<&help::Picture>;
}

/// A run of the flowed text: where it is in the whole, and how it is written.
struct Segment {
    look: Look,
    symbol: Option<Symbol>,
    underline: Option<Underline>,
    jump: Option<Jump>,
    from: usize,
    to: usize,
}

/// One thing on a line, before the line is placed.
struct Item {
    x: i32,
    width: i32,
    ascent: i32,
    /// Below the baseline.
    descent: i32,
    ink: Ink,
    jump: Option<Jump>,
}

struct Line {
    items: Vec<Item>,
    /// Where the line ends.
    right: i32,
    /// Where the next item goes.
    x: i32,
}

/// A picture at the left of its paragraph, with the paragraph's lines beside it until they pass its foot.
struct Float {
    right: i32,
    bottom: i32,
}

/// Where the lines of a paragraph go, and to which side.
#[derive(Debug, Clone, Copy)]
struct Room {
    left: i32,
    right: i32,
    align: Align,
}

impl Page {
    /// The words of each line as laid out, as WinHelp copies them: a picture ends a line, with the
    /// words after it on another unless there are none.
    #[must_use]
    pub fn text_lines(&self) -> Vec<String> {
        let ends = self.lines.iter().skip(1).copied();
        let ranges = self.lines.iter().zip(ends.chain([self.pieces.len()]));
        let mut lines = Vec::new();
        for (from, to) in ranges {
            let mut line = String::new();
            let mut after_picture = false;
            for piece in &self.pieces[*from..to] {
                match &piece.ink {
                    Ink::Text { text, .. } => line.push_str(text),
                    Ink::Symbol(symbol, _) => line.push(symbol.letter()),
                    Ink::Picture(_) => {
                        lines.push(std::mem::take(&mut line));
                        after_picture = true;
                    }
                    Ink::Rule | Ink::Clip => {}
                }
            }
            if !(after_picture && line.is_empty()) {
                lines.push(line);
            }
        }
        lines
    }

    /// The hotspots, with the page's corner at `corner` and only what is `within` an area showing.
    #[must_use]
    pub fn spots(&self, corner: Point, within: Rect) -> Vec<Spot> {
        let spots = self.hot.chunk_by(|a, b| a.jump == b.jump);
        let spot = |hot: &[Hot]| Spot {
            pieces: hot
                .iter()
                .map(|h| h.area.shift(corner.x, corner.y))
                .collect(),
            within,
            jump: hot[0].jump.clone(),
        };
        spots.map(spot).collect()
    }
}

pub struct Layout<'a> {
    source: &'a dyn Source,
    page: Page,
    width: i32,
    y: i32,
    floats: Vec<Float>,
    /// How far the current line goes, the separating space of the last word included.
    pending_space: i32,
    /// Whether a paper clip has yet to go before the first line.
    clip: bool,
}

impl<'a> Layout<'a> {
    /// Lays blocks out in a text area `width` wide.
    #[must_use]
    pub fn new(source: &'a dyn Source) -> Self {
        Self {
            source,
            page: Page::default(),
            width: 0,
            y: 0,
            floats: Vec::new(),
            pending_space: 0,
            clip: false,
        }
    }

    /// With the paper clip of an annotation before the first line, which moves along by its width.
    #[must_use]
    pub fn annotated(mut self) -> Self {
        self.clip = true;
        self
    }

    pub fn lay(mut self, blocks: &[Block], width: i32) -> Page {
        self.width = width;
        for block in blocks {
            match block {
                Block::Text(paragraphs) => {
                    for paragraph in paragraphs {
                        self.paragraph(paragraph, 0, width);
                    }
                }
                Block::Table(table) => self.table(table, width),
            }
        }
        self.page.height = self.y;
        self.page
    }

    fn table(&mut self, table: &Table, width: i32) {
        let mut columns = Vec::with_capacity(table.columns.len());
        let mut x = 0;
        for column in &table.columns {
            let left = x + px(column.gap);
            let right = (left + px(column.width)).min(width);
            columns.push((left, right));
            x = right;
        }
        for row in &table.rows {
            let top = self.y;
            let mut bottom = top;
            for cell in row {
                let Some(&(left, right)) = columns.get(cell.column) else {
                    continue;
                };
                self.y = top;
                for paragraph in &cell.paragraphs {
                    self.paragraph(paragraph, left, right);
                }
                bottom = bottom.max(self.y);
            }
            self.y = bottom;
        }
    }

    fn paragraph(&mut self, paragraph: &Paragraph, left: i32, right: i32) {
        let style = &paragraph.style;
        let font = self.source.look(paragraph.font).font;
        self.y += px(style.above);
        let mut float_foot = 0;
        let (mut indent, edge) = (left + px(style.left), right - px(style.right));
        if style.border & BORDER_ABOVE != 0 {
            self.y += 1;
            self.rule(indent + 1, edge - 1);
            self.y += RULE_GAP - 1;
        }
        let beside = (style.border & BORDER_LEFT != 0).then_some((indent + 1, self.y));
        if beside.is_some() {
            indent += BESIDE_LINE;
        }
        let room = Room {
            left: indent,
            right: edge.min(self.width - BEFORE_EDGE),
            align: style.align,
        };
        let mut line = self.start(indent + px(style.first), room.right);
        if std::mem::take(&mut self.clip) {
            line.items.push(Item {
                x: line.x,
                width: CLIP,
                ascent: 0,
                descent: 0,
                ink: Ink::Clip,
                jump: None,
            });
            line.x += CLIP;
        }
        if paragraph.runs.is_empty() {
            self.page.lines.push(self.page.pieces.len());
            self.y += font.height() - font.leading();
        }
        let stops = style
            .tabs
            .iter()
            .map(|stop| left + px(*stop))
            .collect::<Vec<_>>();
        let mut first = true;
        let mut runs = paragraph.runs.iter().peekable();
        while let Some(run) = runs.next() {
            match run {
                Run::Text { .. } => {
                    let mut stretch = vec![run];
                    while let Some(next) = runs.next_if(|next| matches!(next, Run::Text { .. })) {
                        stretch.push(next);
                    }
                    self.flow(&mut line, &stretch, room);
                }
                Run::Tab => {
                    let next = stops.iter().copied().find(|stop| *stop > line.x);
                    let default = left + (line.x - left) / TAB * TAB + TAB;
                    line.x = next.unwrap_or(default).min(line.right);
                    self.page.tabs.push((self.y, line.x));
                    self.pending_space = 0;
                }
                Run::Break => {
                    self.break_line(&mut line, room);
                }
                Run::Picture { number, placement } => {
                    let size = self.picture_size(*number);
                    match placement {
                        Placement::Inline => {
                            self.inline_picture(&mut line, *number, size, room);
                        }
                        Placement::Left | Placement::Right => {
                            if !first || !line.items.is_empty() {
                                self.flush(&mut line, room.align, false);
                            }
                            float_foot = self.float_picture(*number, size, indent);
                            line = self.start(indent + px(style.first), room.right);
                        }
                    }
                }
            }
            first = false;
        }
        self.flush(&mut line, room.align, true);
        self.floats.clear();
        if style.border & BORDER_BELOW != 0 {
            // A picture beside the text counts up to its last row.
            self.y = (self.y - font.leading()).max(float_foot - 1) + RULE_GAP;
            self.rule(indent + 2, edge);
            self.y += 1;
        } else {
            self.y = self.y.max(float_foot);
        }
        if let Some((x, top)) = beside {
            self.page.pieces.push(Piece {
                area: Rect::new(x, top + 2, x + 1, self.y - 1),
                ink: Ink::Rule,
            });
        }
        self.y += px(style.below);
    }

    fn rule(&mut self, left: i32, right: i32) {
        self.page.pieces.push(Piece {
            area: Rect::new(left, self.y, right, self.y + 1),
            ink: Ink::Rule,
        });
        self.y += 1;
    }

    /// A new line at the current height, beside a picture if one is there.
    fn start(&mut self, left: i32, right: i32) -> Line {
        let y = self.y;
        self.floats.retain(|float| float.bottom > y);
        let beside = self.floats.iter().map(|f| f.right).max();
        let left = beside.map_or(left, |edge| left.max(edge + BESIDE));
        self.pending_space = 0;
        Line {
            items: Vec::new(),
            right: right.max(left + 1),
            x: left,
        }
    }

    fn picture_size(&self, number: u16) -> Size {
        let size = |n: u32| i32::try_from(n).unwrap_or(0);
        self.source.picture(number).map_or(Size::new(1, 1), |p| {
            Size::new(size(p.image.width), size(p.image.height))
        })
    }

    fn inline_picture(&mut self, line: &mut Line, number: u16, size: Size, room: Room) {
        if line.x + size.width > line.right && !line.items.is_empty() {
            self.break_line(line, room);
        }
        line.items.push(Item {
            x: line.x,
            width: size.width,
            ascent: size.height,
            descent: 0,
            ink: Ink::Picture(number),
            jump: None,
        });
        line.x += size.width;
        self.pending_space = 0;
    }

    /// Puts a picture at the left for the lines to come to stand beside, and says where its foot is.
    fn float_picture(&mut self, number: u16, size: Size, left: i32) -> i32 {
        let area = Rect::at(left, self.y, size.width, size.height);
        self.page.lines.push(self.page.pieces.len());
        self.place_picture(number, area);
        self.floats.push(Float {
            right: area.right,
            bottom: area.bottom,
        });
        area.bottom
    }

    fn place_picture(&mut self, number: u16, area: Rect) {
        self.page.pieces.push(Piece {
            area,
            ink: Ink::Picture(number),
        });
        self.page.widest = self.page.widest.max(area.right);
        let Some(picture) = self.source.picture(number) else {
            return;
        };
        for hotspot in &picture.hotspots {
            let (x, y, w, h) = hotspot.rect;
            let at = Rect::at(
                area.left + i32::from(x),
                area.top + i32::from(y),
                i32::from(w),
                i32::from(h),
            );
            self.page.hot.push(Hot {
                area: at,
                jump: hotspot.jump.clone(),
            });
        }
    }

    /// Adds the words of a stretch of text in one or more fonts to the line, breaking it where they do
    /// not fit: a word that changes font on the way stays whole.
    fn flow(&mut self, line: &mut Line, runs: &[&Run], room: Room) {
        let mut segments = Vec::new();
        let mut all = String::new();
        for run in runs {
            let Run::Text {
                font,
                text,
                jump,
                marked,
            } = run
            else {
                continue;
            };
            let look = self.source.look(*font);
            let underline = match (jump, marked) {
                (Some(Jump::Popup(_)), true) => Some(Underline::Dotted),
                (Some(_), true) => Some(Underline::Solid),
                _ => look.underline.then_some(Underline::Solid),
            };
            let symbol = Symbol::of(self.source.face(*font), text.chars().next().unwrap_or(' '));
            segments.push(Segment {
                look,
                symbol,
                underline,
                jump: jump.clone(),
                from: all.len(),
                to: all.len() + text.len(),
            });
            all.push_str(text);
        }
        for word in split_words(&all) {
            let from = word.as_ptr() as usize - all.as_ptr() as usize;
            let shown = word.trim_end_matches(' ');
            let width = self.stretch_width(&segments, &all, from, from + shown.len());
            let space = self.stretch_width(&segments, &all, from + shown.len(), from + word.len());
            if line.x + width > line.right && !line.items.is_empty() {
                self.break_line(line, room);
            }
            for segment in &segments {
                let (a, b) = (segment.from.max(from), segment.to.min(from + word.len()));
                if a < b {
                    self.put(line, segment, &all[a..b]);
                }
            }
            self.pending_space = space;
        }
    }

    /// How wide a stretch of the flowed text is, over the fonts it passes through.
    fn stretch_width(&self, segments: &[Segment], all: &str, from: usize, to: usize) -> i32 {
        segments
            .iter()
            .map(|segment| {
                let (a, b) = (segment.from.max(from), segment.to.min(to));
                if a >= b {
                    return 0;
                }
                match segment.symbol {
                    Some(symbol) => {
                        symbol.width() * i32::try_from(all[a..b].chars().count()).unwrap_or(1)
                    }
                    None => segment.look.font.width(&all[a..b]),
                }
            })
            .sum()
    }

    /// Adds a piece of a word to the line.
    fn put(&mut self, line: &mut Line, segment: &Segment, text: &str) {
        let look = &segment.look;
        if let Some(symbol) = segment.symbol {
            for _ in text.chars() {
                line.items.push(Item {
                    x: line.x,
                    width: symbol.width(),
                    ascent: look.font.baseline(),
                    descent: look.font.height() - look.font.baseline(),
                    ink: Ink::Symbol(symbol, look.color),
                    jump: segment.jump.clone(),
                });
                line.x += symbol.width();
            }
            return;
        }
        let width = look.font.width(text);
        self.put_text(
            line,
            look,
            text,
            width,
            segment.underline,
            segment.jump.as_ref(),
        );
    }

    /// Adds text to the line, onto the last item when it is written alike.
    fn put_text(
        &mut self,
        line: &mut Line,
        look: &Look,
        word: &str,
        width: i32,
        underline: Option<Underline>,
        jump: Option<&Jump>,
    ) {
        if let Some(Item {
            x: last_x,
            width: last_width,
            ink:
                Ink::Text {
                    look: last_look,
                    text,
                    underline: last_underline,
                },
            jump: last_jump,
            ..
        }) = line.items.last_mut()
        {
            let alike =
                last_look == look && *last_underline == underline && last_jump.as_ref() == jump;
            if alike && *last_x + *last_width == line.x {
                text.push_str(word);
                *last_width += width;
                line.x += width;
                return;
            }
        }
        line.items.push(Item {
            x: line.x,
            width,
            ascent: look.font.baseline(),
            descent: look.font.height() - look.font.baseline(),
            ink: Ink::Text {
                look: *look,
                text: word.to_string(),
                underline,
            },
            jump: jump.cloned(),
        });
        line.x += width;
    }

    fn break_line(&mut self, line: &mut Line, room: Room) {
        self.flush(line, room.align, false);
        *line = self.start(room.left, room.right);
    }

    /// Places a line's items at the current height and goes below it.
    fn flush(&mut self, line: &mut Line, align: Align, last: bool) {
        if line.items.is_empty() {
            if last {
                return;
            }
            self.y += Font::Arial10.height();
            return;
        }
        self.page.lines.push(self.page.pieces.len());
        let ascent = line.items.iter().map(|i| i.ascent).max().unwrap_or(0);
        let descent = line.items.iter().map(|i| i.descent).max().unwrap_or(0);
        let end = line.x - self.pending_space;
        let shift = match align {
            Align::Left => 0,
            Align::Right => (line.right - end).max(0),
            Align::Centre => (line.right - end).max(0) / 2,
        };
        let top = self.y;
        for item in line.items.drain(..) {
            let x = item.x + shift;
            let area = match &item.ink {
                Ink::Picture(_) => Rect::at(x, top + ascent - item.ascent, item.width, item.ascent),
                Ink::Clip => Rect::at(x, top + ascent - CLIP_ABOVE, CLIP, CLIP),
                _ => Rect::at(
                    x,
                    top + ascent - item.ascent,
                    item.width,
                    item.ascent + item.descent,
                ),
            };
            if let Some(jump) = item.jump {
                self.page.hot.push(Hot {
                    area: Rect::new(x, top, x + item.width, top + ascent + descent),
                    jump,
                });
            }
            match item.ink {
                Ink::Picture(number) => self.place_picture(number, area),
                ink => {
                    self.page.widest = self.page.widest.max(area.right);
                    self.page.pieces.push(Piece { area, ink });
                }
            }
        }
        self.y = top + ascent + descent;
        self.pending_space = 0;
    }
}

/// A text cut after each space, the spaces kept with the word before them.
fn split_words(text: &str) -> impl Iterator<Item = &str> {
    let mut rest = text;
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let letters = rest.char_indices().skip_while(|(_, c)| *c == ' ');
        let end = letters
            .skip_while(|(_, c)| *c != ' ')
            .find(|(_, c)| *c != ' ')
            .map_or(rest.len(), |(at, _)| at);
        let (word, after) = rest.split_at(end);
        rest = after;
        Some(word)
    })
}

#[cfg(test)]
mod tests {
    use stars_formats::help::Style;

    use super::*;

    #[test]
    fn words_keep_their_spaces() {
        let words: Vec<&str> = split_words("one two  three ").collect();
        assert_eq!(words, ["one ", "two  ", "three "]);
        let words: Vec<&str> = split_words("  led").collect();
        assert_eq!(words, ["  led"]);
    }

    struct Plain;

    impl Source for Plain {
        fn look(&self, _font: u16) -> Look {
            Look {
                font: Font::Arial10,
                color: Color::BLACK,
                underline: false,
            }
        }

        fn face(&self, _font: u16) -> &str {
            "Arial"
        }

        fn picture(&self, _number: u16) -> Option<&help::Picture> {
            None
        }
    }

    #[test]
    fn a_tab_keeps_its_gap_between_runs_written_alike() {
        let text = |text: &str| Run::Text {
            font: 0,
            text: text.to_string(),
            jump: None,
            marked: true,
        };
        let paragraph = Paragraph {
            style: Style {
                left: 36,
                first: -35,
                tabs: vec![36],
                ..Style::default()
            },
            font: 0,
            runs: vec![text("1."), Run::Tab, text("If necessary")],
        };
        let page = Layout::new(&Plain).lay(&[Block::Text(vec![paragraph])], 400);
        let lefts: Vec<(i32, i32)> = page
            .pieces
            .iter()
            .map(|p| (p.area.left, p.area.width()))
            .collect();
        assert_eq!(
            lefts,
            [
                (1, Font::Arial10.width("1.")),
                (24, Font::Arial10.width("If necessary"))
            ]
        );
        assert_eq!(page.tabs, [(0, 24)]);
    }

    #[test]
    fn measures_are_half_points() {
        assert_eq!(px(12), 8);
        assert_eq!(px(-35), -23);
        assert_eq!(ppem(20), 14);
        assert_eq!(ppem(28), 19);
        assert_eq!(ppem(24), 17);
    }
}
