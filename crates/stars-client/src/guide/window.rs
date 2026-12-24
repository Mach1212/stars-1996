//! WinHelp's main window: the menu, the button bar, the non-scrolling region and the text.

use std::rc::Rc;

use stars_formats::help::{Jump, Topic};

use super::about::AboutDialog;
use super::annotate::{annotation, AnnotateDialog};
use super::bookmark::{bookmarks, Bookmark, DefineDialog, GoToDialog, IN_MENU};
use super::copy::{words, CopyDialog};
use super::find::{marks, Find, FindDialog};
use super::history::HistoryWindow;
use super::index::IndexWindow;
use super::layout::{Ink, Layout, Page, Spot, Symbol, Underline, MARGIN};
use super::popup::PopupWindow;
use super::search::SearchDialog;
use super::{kept_corner, Guide, Loaded, BOX_TITLE, NO_SUCH_TOPIC};
use crate::art::pointer;
use crate::gfx::{Canvas, Color, Font, Path, Point, Rect, Size, SCREEN};
use crate::input::{Event, Input, Key};
use crate::win::look::{mark, push_button, State, ACTIVE, BAR, HILITE, SHADOW, TEXT};
use crate::win::menu::{Item, MenuBar, Outcome};
use crate::win::message::{Buttons, Icon, MessageBox};
use crate::win::scroll::Scroll;
use crate::win::{Answer, Frame, Reply, Window};
use crate::world::{Wish, World};

/// What the desk knows the window by.
pub(super) const NAME: &str = "guide";
/// WinHelp measures its window in 1024ths of the screen.
const SCREEN_UNITS: i32 = 1024;
const BUTTON: Size = Size::new(59, 21);
/// How many pixels one step of the scroll bar is.
const LINE: i32 = 16;
/// The window's place and size between runs, as WinHelp keeps them in `WIN.INI`.
pub(super) const SETTING: &str = "M_WindowPosition";

/// The lines of the menus, numbered as nobody but this window sees them.
const OPEN: u16 = 1;
const PRINT_TOPIC: u16 = 2;
const PRINT_SETUP: u16 = 3;
const FIND_PLUS: u16 = 4;
const EXIT: u16 = 5;
const COPY: u16 = 6;
const ANNOTATE: u16 = 7;
const DEFINE: u16 = 8;
const HOW_TO_USE: u16 = 9;
const ALWAYS_ON_TOP: u16 = 10;
const ABOUT: u16 = 11;
const MORE: u16 = 12;
/// The bookmarks in the menu, by their numbers.
const FIRST_BOOKMARK: u16 = 100;
/// The dark green of WinHelp's paper clip.
const CLIP_GREEN: Color = Color(0, 128, 0);
/// The paper clip, row by row.
const PAPER_CLIP: [&str; 14] = [
    "..............",
    "........###...",
    ".......#...#..",
    "......#....#..",
    ".....#.#...#..",
    "....#.#.#.#...",
    "...#.#.#.#....",
    "..#.#.#.#.....",
    ".#.#...#......",
    ".#.#..#.......",
    ".#....#.......",
    "..#..#........",
    "...##.........",
    "..............",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ButtonKind {
    Contents,
    Search,
    Back,
    History,
    Previous,
    Next,
    FindPlus,
    Index,
}

const BUTTONS: [(ButtonKind, &str); 8] = [
    (ButtonKind::Contents, "&Contents"),
    (ButtonKind::Search, "&Search"),
    (ButtonKind::Back, "&Back"),
    (ButtonKind::History, "His&tory"),
    (ButtonKind::Previous, "&<<"),
    (ButtonKind::Next, "&>>"),
    (ButtonKind::FindPlus, "Fi&nd+"),
    (ButtonKind::Index, "&Index"),
];

/// A topic laid out for a width.
struct Shown {
    topic: i32,
    width: i32,
    /// Whether it was laid out with the paper clip of an annotation.
    annotated: bool,
    browse: (Option<i32>, Option<i32>),
    band: Page,
    body: Page,
    scrolls: bool,
}

pub struct GuideWindow {
    loaded: Rc<Loaded>,
    menu: MenuBar,
    size: Size,
    shown: Option<Shown>,
    scroll: Scroll,
    /// The button of the bar the mouse went down on, and whether it is still over it.
    held: Option<(usize, bool)>,
    /// The hotspot the Tab key came to, among [`Self::spots`].
    marked: Option<usize>,
    /// Help > Always on Top, which WinHelp forgets as it closes.
    on_top: bool,
    /// Whether the Bookmark dialog is open, whose number is a bookmark's and not a topic's.
    asked_bookmark: bool,
}

fn command(id: u16, text: &str, enabled: bool) -> Item {
    Item::Command {
        id,
        text: text.to_string(),
        enabled,
        checked: false,
    }
}

/// The menus. Open and Print Setup stay gray: there is no other help file here and no printer, and
/// How to Use Help too, as the help on help is not here either (docs/ui/help.md).
fn menus(bookmarks: &[Bookmark], on_top: bool) -> Vec<(String, Vec<Item>)> {
    let file = vec![
        command(OPEN, "&Open...", false),
        Item::Separator,
        command(PRINT_TOPIC, "&Print Topic", true),
        command(PRINT_SETUP, "P&rint Setup...", false),
        command(FIND_PLUS, "Fi&nd+", true),
        Item::Separator,
        command(EXIT, "E&xit", true),
    ];
    let edit = vec![
        command(COPY, "&Copy...", true),
        Item::Separator,
        command(ANNOTATE, "&Annotate...", true),
    ];
    let help = vec![
        command(HOW_TO_USE, "&How to Use Help", false),
        Item::Command {
            id: ALWAYS_ON_TOP,
            text: "Always on &Top".to_string(),
            enabled: true,
            checked: on_top,
        },
        Item::Separator,
        command(ABOUT, "&About Help...", true),
    ];
    vec![
        ("&File".to_string(), file),
        ("&Edit".to_string(), edit),
        ("Book&mark".to_string(), bookmark_menu(bookmarks)),
        ("&Help".to_string(), help),
    ]
}

/// Define..., then the first nine bookmarks by number, and More... when there are others.
fn bookmark_menu(bookmarks: &[Bookmark]) -> Vec<Item> {
    let mut items = vec![command(DEFINE, "&Define...", true)];
    if !bookmarks.is_empty() {
        items.push(Item::Separator);
    }
    for (n, mark) in (1..).zip(bookmarks.iter().take(IN_MENU)) {
        let id = FIRST_BOOKMARK + n - 1;
        items.push(command(id, &format!("&{n} {}", mark.name), true));
    }
    if bookmarks.len() > IN_MENU {
        items.push(Item::Separator);
        items.push(command(MORE, "&More...", true));
    }
    items
}

impl GuideWindow {
    pub fn new(world: &World, loaded: Rc<Loaded>) -> Self {
        let size = world
            .settings
            .get::<String>(SETTING)
            .and_then(|kept| {
                let mut parts = kept.split(',').filter_map(|n| n.trim().parse::<i32>().ok());
                Some(Size::new(parts.nth(2)?, parts.next()?))
            })
            .unwrap_or_else(|| Self::first_size(&loaded));
        Self {
            loaded,
            menu: MenuBar::new(menus(&bookmarks(world), false)),
            size,
            shown: None,
            scroll: Scroll::default(),
            held: None,
            marked: None,
            on_top: false,
            asked_bookmark: false,
        }
    }

    fn refresh_menus(&mut self, world: &World) {
        self.menu.menus = menus(&bookmarks(world), self.on_top);
    }

    /// The size the file asks for, inside the frame.
    fn first_size(loaded: &Loaded) -> Size {
        let window = loaded.file.window();
        let (width, height) =
            window.map_or((710, 909), |w| (i32::from(w.width), i32::from(w.height)));
        let (side, top, bottom) = Frame::Sizable.margins();
        Size::new(
            width * SCREEN.width / SCREEN_UNITS - 2 * side,
            height * SCREEN.height / SCREEN_UNITS - top - bottom,
        )
    }

    fn bar(&self) -> Rect {
        Rect::new(
            0,
            MenuBar::HEIGHT,
            self.size.width,
            MenuBar::HEIGHT + BUTTON.height,
        )
    }

    fn button(&self, i: usize) -> Rect {
        let i = i32::try_from(i).unwrap_or(0);
        Rect::at(
            i * BUTTON.width,
            MenuBar::HEIGHT,
            BUTTON.width,
            BUTTON.height,
        )
    }

    fn enabled(&self, kind: ButtonKind, guide: &Guide) -> bool {
        let browse = self.shown.as_ref().map_or((None, None), |s| s.browse);
        match kind {
            ButtonKind::Back => guide.can_go_back(),
            ButtonKind::Previous => browse.0.is_some(),
            ButtonKind::Next => browse.1.is_some(),
            _ => true,
        }
    }

    /// The non-scrolling region, rule included, and the text below it.
    fn regions(&self) -> (Rect, Rect) {
        let top = self.bar().bottom;
        let band_height = self.shown.as_ref().map_or(0, |s| {
            if s.band.height > 0 {
                s.band.height + 1
            } else {
                0
            }
        });
        let band = Rect::new(0, top, self.size.width, top + band_height);
        let body = Rect::new(0, band.bottom, self.size.width, self.size.height);
        (band, body)
    }

    /// The text below the non-scrolling region, beside the scroll bar if there is one.
    fn text_area(&self) -> Rect {
        let (_, body) = self.regions();
        self.scrollbar().map_or(body, |bar| {
            Rect::new(body.left, body.top, bar.left, body.bottom)
        })
    }

    /// Scrolls to the match Find+ turned to, once.
    fn go_to_mark(&mut self, world: &World) {
        let Some(find) = world.guide.find() else {
            return;
        };
        let (Some(within), Some(shown)) = (self.current_mark(world), &self.shown) else {
            return;
        };
        if !find.go.take() {
            return;
        }
        let marks = marks(&shown.body, find);
        if let Some(mark) = marks.get(within.min(marks.len().saturating_sub(1))) {
            let room = self.text_area().height();
            self.scroll.go((mark.top - room / 2) / LINE);
        }
    }

    /// Which of the marked matches in the topic Find+ looks at.
    fn current_mark(&self, world: &World) -> Option<usize> {
        let find = world.guide.find()?;
        let (_, within) = find.current?;
        (find.topic() == world.guide.topic()).then_some(within)
    }

    fn scrollbar(&self) -> Option<Rect> {
        let (_, body) = self.regions();
        let scrolls = self.shown.as_ref().is_some_and(|s| s.scrolls);
        scrolls.then(|| Rect::new(body.right - BAR, body.top, body.right, body.bottom))
    }

    /// Lays the topic out when it, the window's width, or its annotation changed.
    fn lay_out(&mut self, world: &World) {
        let guide = &world.guide;
        let Some(topic) = guide.topic() else {
            return;
        };
        let width = self.size.width;
        let annotated = annotation(world, topic).is_some();
        let same = |s: &Shown| s.topic == topic && s.width == width && s.annotated == annotated;
        if self.shown.as_ref().is_some_and(same) {
            return;
        }
        let Ok(read) = self.loaded.file.topic(topic) else {
            return;
        };
        let text_width = width - MARGIN - 1;
        let band = Layout::new(&*self.loaded).lay(&read.band, text_width);
        let band_height = if band.height > 0 { band.height + 1 } else { 0 };
        let room = self.size.height - self.bar().bottom - band_height;
        let body_layout = |width| {
            let layout = Layout::new(&*self.loaded);
            let layout = if annotated {
                layout.annotated()
            } else {
                layout
            };
            layout.lay(&read.body, width)
        };
        let mut body = body_layout(text_width);
        let scrolls = body.height > room;
        if scrolls {
            body = body_layout(text_width - BAR);
        }
        self.scroll.total = (body.height + LINE - 1) / LINE;
        self.scroll.shown = (room / LINE).max(1);
        self.scroll.go(guide.scrolled());
        self.marked = None;
        self.shown = Some(Shown {
            topic,
            width,
            annotated,
            browse: (read.browse_back, read.browse_forward),
            band,
            body,
            scrolls,
        });
    }

    fn draw_bar(&self, canvas: &mut Canvas, guide: &Guide) {
        let bar = self.bar();
        canvas.fill(bar, SHADOW);
        canvas.fill(
            Rect::new(bar.left, bar.bottom - 1, bar.right, bar.bottom),
            TEXT,
        );
        for (i, (kind, label)) in BUTTONS.iter().enumerate() {
            let state = State {
                down: self.held == Some((i, true)),
                focused: false,
                disabled: !self.enabled(*kind, guide),
                default: false,
            };
            push_button(canvas, self.button(i), label, Font::Dialog, state, SHADOW);
        }
    }

    fn press_button(&mut self, kind: ButtonKind, world: &mut World) -> Answer {
        if !self.enabled(kind, &world.guide) {
            return Answer::Nothing;
        }
        let browse = self.shown.as_ref().map_or((None, None), |s| s.browse);
        match kind {
            ButtonKind::Contents => world.guide.show(self.loaded.file.contents()),
            ButtonKind::Search => return Answer::Open(Box::new(SearchDialog::new(&self.loaded))),
            ButtonKind::Back => world.guide.go_back(),
            ButtonKind::History => return Answer::Open(Box::new(HistoryWindow::new(&self.loaded))),
            ButtonKind::Previous => world.guide.show(browse.0.unwrap_or_default()),
            ButtonKind::Next => world.guide.show(browse.1.unwrap_or_default()),
            ButtonKind::FindPlus => return Answer::Open(Box::new(FindDialog::new(&self.loaded))),
            ButtonKind::Index => return Answer::Open(Box::new(IndexWindow::new(&self.loaded))),
        }
        Answer::Nothing
    }

    fn choose(&mut self, command: u16, world: &mut World) -> Answer {
        match command {
            PRINT_TOPIC => self.print(world),
            FIND_PLUS => self.press_button(ButtonKind::FindPlus, world),
            EXIT => self.close(world),
            COPY => self.copy(world),
            ANNOTATE => Answer::Open(Box::new(AnnotateDialog::new(world))),
            DEFINE => Answer::Open(Box::new(DefineDialog::new(world, &self.loaded))),
            MORE => {
                self.asked_bookmark = true;
                Answer::Open(Box::new(GoToDialog::new(world)))
            }
            ALWAYS_ON_TOP => {
                self.on_top = !self.on_top;
                self.refresh_menus(world);
                Answer::Nothing
            }
            ABOUT => {
                let copyright = self.loaded.file.copyright().to_string();
                Answer::Open(Box::new(AboutDialog::new(&copyright)))
            }
            _ if (FIRST_BOOKMARK..FIRST_BOOKMARK + 9).contains(&command) => {
                self.go_to_bookmark(usize::from(command - FIRST_BOOKMARK), world);
                Answer::Nothing
            }
            _ => Answer::Nothing,
        }
    }

    fn copy(&self, world: &World) -> Answer {
        let Some(topic) = world.guide.topic() else {
            return Answer::Nothing;
        };
        let Ok(read) = self.loaded.file.topic(topic) else {
            return Answer::Nothing;
        };
        let width = self.shown.as_ref().map_or(self.size.width, |s| s.width);
        let scrolls = self.shown.as_ref().is_some_and(|s| s.scrolls);
        let text_width = width - MARGIN - 1 - if scrolls { BAR } else { 0 };
        let copyright = self.loaded.file.copyright();
        let words = words(&*self.loaded, &read, text_width, copyright);
        Answer::Open(Box::new(CopyDialog::new(world, &words)))
    }

    /// Shows a bookmark's topic, scrolled as it was when the bookmark was made.
    fn go_to_bookmark(&mut self, at: usize, world: &mut World) {
        let Some(mark) = bookmarks(world).into_iter().nth(at) else {
            return;
        };
        if self.loaded.file.topic(mark.topic).is_err() {
            return;
        }
        world.guide.show(mark.topic);
        world.guide.scroll(mark.scrolled);
        self.lay_out(world);
        self.scroll.go(mark.scrolled);
    }

    /// The paper clip, where the topic has one.
    fn clip(&self) -> Option<Rect> {
        let shown = self.shown.as_ref().filter(|s| s.annotated)?;
        let text = self.text_area();
        let corner = Point::new(MARGIN, text.top - self.scroll.at * LINE);
        let piece = shown.body.pieces.iter().find(|p| p.ink == Ink::Clip)?;
        let area = piece.area.shift(corner.x, corner.y);
        Some(area).filter(|area| !area.intersect(text).is_empty())
    }

    fn close(&mut self, world: &mut World) -> Answer {
        world.guide.closed();
        Answer::Close(Reply::Ok)
    }

    /// The topic as a text file to keep.
    fn print(&self, world: &mut World) -> Answer {
        let Some(topic) = world.guide.topic() else {
            return Answer::Nothing;
        };
        let Ok(read) = self.loaded.file.topic(topic) else {
            return Answer::Nothing;
        };
        let title = read.title.clone();
        let text = printed(&read);
        let name: String = title
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || c == ' ' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        world.wishes.push(Wish::Download {
            name: format!("{}.txt", name.trim()),
            kind: "text/plain",
            bytes: text.into_bytes(),
        });
        Answer::Nothing
    }

    /// The hotspots of the topic, first those of the region that does not scroll.
    fn spots(&self) -> Vec<Spot> {
        let Some(shown) = &self.shown else {
            return Vec::new();
        };
        let (band, _) = self.regions();
        let text = self.text_area();
        let corner = Point::new(MARGIN, text.top - self.scroll.at * LINE);
        let mut spots = shown.band.spots(Point::new(MARGIN, band.top), band);
        spots.extend(shown.body.spots(corner, text));
        spots
    }

    /// The hotspot under a place, with the piece of it that is there.
    fn spot_at(&self, at: Point) -> Option<(Spot, Rect)> {
        let mut spots = self.spots().into_iter();
        spots.find_map(|spot| spot.piece_at(at).map(|piece| (spot, piece)))
    }

    /// Does what a hotspot is for. A pop-up hangs from the `line` of it.
    fn follow(&self, jump: &Jump, line: Rect, input: &Input, world: &mut World) -> Answer {
        match *jump {
            Jump::Topic(topic) => {
                if self.loaded.file.topic(topic).is_ok() {
                    world.guide.show(topic);
                }
                Answer::Nothing
            }
            Jump::Popup(topic) => {
                let (x, y) = (input.screen.x - input.at.x, input.screen.y - input.at.y);
                let popup =
                    PopupWindow::new(&self.loaded, topic, line.shift(x, y), self.size.width);
                popup.map_or(Answer::Nothing, |popup| Answer::Open(Box::new(popup)))
            }
            Jump::Macro(_) | Jump::Missing => Answer::Nothing,
        }
    }

    /// Marks the next or the previous hotspot that shows, for Enter to follow.
    fn mark_next(&mut self, back: bool) {
        let spots = self.spots();
        let visible = (0..spots.len()).filter(|at| spots[*at].is_visible());
        let mut visible: Vec<usize> = visible.collect();
        if back {
            visible.reverse();
        }
        let beyond = |at: &&usize| {
            self.marked
                .is_some_and(|now| if back { **at < now } else { **at > now })
        };
        let next = visible.iter().find(beyond).or(visible.first());
        self.marked = next.copied();
    }

    fn key(&mut self, key: Key, input: &Input, world: &mut World) -> Answer {
        let page = (self.scroll.shown - 1).max(1);
        match key {
            Key::Char(letter) if !input.mods.ctrl => {
                let hit = BUTTONS
                    .iter()
                    .position(|(_, label)| mark(label) == Some(letter));
                if let Some(i) = hit {
                    return self.press_button(BUTTONS[i].0, world);
                }
            }
            Key::Tab => self.mark_next(input.mods.shift),
            Key::Enter => {
                let marked = self.marked.and_then(|at| self.spots().into_iter().nth(at));
                if let Some(Spot { pieces, jump, .. }) = marked {
                    return self.follow(&jump, pieces[0], input, world);
                }
            }
            Key::Up => self.scroll.go(self.scroll.at - 1),
            Key::Down => self.scroll.go(self.scroll.at + 1),
            Key::PageUp => self.scroll.go(self.scroll.at - page),
            Key::PageDown => self.scroll.go(self.scroll.at + page),
            Key::Home => self.scroll.go(0),
            Key::End => self.scroll.go(self.scroll.furthest()),
            _ => {}
        }
        world.guide.scroll(self.scroll.at);
        Answer::Nothing
    }
}

impl Window for GuideWindow {
    fn frame(&self) -> Frame {
        Frame::Sizable
    }

    fn title(&self, _world: &World) -> String {
        self.loaded.file.title().to_string()
    }

    fn size(&self) -> Size {
        self.size
    }

    fn place(&self, world: &World) -> Option<Point> {
        Some(kept_corner(world, SETTING).unwrap_or_default())
    }

    fn is_modal(&self) -> bool {
        false
    }

    fn only_one(&self) -> Option<&'static str> {
        Some(NAME)
    }

    /// While a menu is open, a press anywhere is for it: beside it, it puts the menu away.
    fn captures(&self) -> bool {
        self.menu.is_open()
    }

    fn left(&mut self) {
        self.menu.close();
    }

    /// Close of the system menu is File > Exit.
    fn shut(&mut self, _input: &Input, world: &mut World) -> Answer {
        self.close(world)
    }

    /// A book with a question mark, in place of WinHelp's icon.
    fn draw_icon(&self, canvas: &mut Canvas, area: Rect, _world: &World) {
        let book = Rect::new(area.left + 3, area.top + 5, area.right - 3, area.bottom - 4);
        canvas.fill(book.shift(2, 2), TEXT);
        canvas.fill(book, Color(255, 255, 128));
        canvas.frame(book, TEXT);
        let spine = Rect::new(book.left + 12, book.top, book.left + 14, book.bottom);
        canvas.fill(spine, TEXT);
        let middle = book.left + 20;
        canvas.text(middle - 4, book.top + 3, "?", Font::Arial10Bold, TEXT);
    }

    fn stays_on_top(&self) -> bool {
        self.on_top
    }

    fn draw(&mut self, canvas: &mut Canvas, world: &World) {
        self.lay_out(world);
        self.go_to_mark(world);
        let (band, _) = self.regions();
        canvas.fill(Rect::at(0, 0, self.size.width, self.size.height), HILITE);
        if let Some(shown) = &self.shown {
            if shown.band.height > 0 {
                canvas.within(band, |canvas| {
                    canvas.within(
                        Rect::at(MARGIN, 0, band.width() - MARGIN, band.height()),
                        |canvas| {
                            draw_page(canvas, &shown.band, &self.loaded);
                        },
                    );
                });
                canvas.fill(
                    Rect::new(band.left, band.bottom - 1, band.right, band.bottom),
                    TEXT,
                );
            }
            let text = self.text_area();
            let scrolled = self.scroll.at * LINE;
            canvas.within(text, |canvas| {
                let inner = Rect::new(MARGIN, 0, text.width(), text.height());
                canvas.within(inner, |canvas| {
                    let page = Rect::new(0, -scrolled, inner.width(), scrolled + inner.height());
                    canvas.within(page, |canvas| {
                        draw_marks(
                            canvas,
                            &shown.body,
                            world.guide.find(),
                            self.current_mark(world),
                        );
                        draw_page(canvas, &shown.body, &self.loaded);
                    });
                });
            });
            if let Some(marked) = self.marked.and_then(|at| self.spots().into_iter().nth(at)) {
                marked.invert(canvas);
            }
            if let Some(bar) = self.scrollbar() {
                self.scroll.draw(canvas, bar);
            }
        }
        let bar = Rect::at(0, 0, self.size.width, MenuBar::HEIGHT);
        canvas.clipped(bar, |canvas| self.menu.draw(canvas, 0));
        self.draw_bar(canvas, &world.guide);
    }

    fn menu_bar(&mut self) -> Option<(&mut MenuBar, i32)> {
        Some((&mut self.menu, 0))
    }

    fn draw_above(&self, canvas: &mut Canvas) {
        self.menu.draw_open(canvas);
    }

    fn handle(&mut self, input: &Input, world: &mut World) -> Answer {
        self.lay_out(world);
        match self.menu.handle(input, 0) {
            Some(Outcome::Chosen(command)) => return self.choose(command, world),
            Some(_) => return Answer::Nothing,
            None => {}
        }
        if let Some(bar) = self.scrollbar() {
            let was = self.scroll.at;
            if self.scroll.is_held() || (input.pressed() && bar.contains(input.at)) {
                self.scroll.handle(input, bar);
                if self.scroll.at != was {
                    world.guide.scroll(self.scroll.at);
                }
                return Answer::Nothing;
            }
        }
        let over = (0..BUTTONS.len()).find(|i| self.button(*i).contains(input.at));
        match input.event {
            Event::Press(_) | Event::Double(_) => {
                if let Some(i) = over {
                    self.held = Some((i, true));
                    return Answer::Nothing;
                }
                if input.pressed() {
                    if self.clip().is_some_and(|clip| clip.contains(input.at)) {
                        return Answer::Open(Box::new(AnnotateDialog::new(world)));
                    }
                    if let Some((spot, line)) = self.spot_at(input.at) {
                        return self.follow(&spot.jump, line, input, world);
                    }
                }
            }
            Event::Move => {
                if let Some((i, on)) = &mut self.held {
                    *on = over == Some(*i);
                }
            }
            Event::Release(_) => {
                if let Some((i, _)) = self.held.take() {
                    if over == Some(i) {
                        return self.press_button(BUTTONS[i].0, world);
                    }
                }
            }
            Event::Wheel(notches) => {
                self.scroll.go(self.scroll.at - notches * 3);
                world.guide.scroll(self.scroll.at);
            }
            Event::Key(key) => return self.key(key, input, world),
            Event::Tick if std::mem::take(&mut world.guide.missing) => {
                let text = MessageBox::new(Icon::Information, NO_SUCH_TOPIC, Buttons::Ok);
                return text.titled(BOX_TITLE).open();
            }
            Event::Text(_) | Event::Tick => {}
        }
        Answer::Nothing
    }

    fn reply(&mut self, reply: Reply, world: &mut World) -> Answer {
        match reply {
            Reply::Number(number) if self.asked_bookmark => {
                self.asked_bookmark = false;
                if let Ok(at) = usize::try_from(number) {
                    self.go_to_bookmark(at, world);
                }
            }
            Reply::Number(topic) => world.guide.show(topic),
            _ => self.asked_bookmark = false,
        }
        self.refresh_menus(world);
        Answer::Nothing
    }

    fn pointer(&self, at: Point, _world: &World) -> Option<&'static str> {
        let on_clip = self.clip().is_some_and(|clip| clip.contains(at));
        (on_clip || self.spot_at(at).is_some()).then_some(pointer::HAND)
    }

    fn resize(&mut self, size: Size) {
        self.size = size;
    }

    fn moved(&mut self, corner: Point, world: &mut World) {
        let Size { width, height } = self.size;
        let kept = format!("{},{},{width},{height}", corner.x, corner.y);
        world.settings.set(SETTING, kept);
    }
}

/// Draws a laid-out page from the corner of its text area.
pub(super) fn draw_page(canvas: &mut Canvas, page: &Page, loaded: &Loaded) {
    for piece in &page.pieces {
        match &piece.ink {
            Ink::Text {
                look,
                text,
                underline,
            } => {
                let (x, y) = (piece.area.left, piece.area.top);
                canvas.text(x, y, text, look.font, look.color);
                if let Some(underline) = underline {
                    let line = Rect::at(x, y + look.font.baseline() + 1, piece.area.width(), 1);
                    match underline {
                        Underline::Solid => canvas.fill(line, look.color),
                        Underline::Dotted => dotted(canvas, line, look.color),
                    }
                }
            }
            Ink::Symbol(symbol, color) => draw_symbol(canvas, piece.area, *symbol, *color),
            Ink::Picture(number) => {
                if let Some(image) = loaded.image(*number) {
                    let from = Rect::at(0, 0, piece.area.width(), piece.area.height());
                    canvas.image(&image, from, piece.area);
                }
            }
            Ink::Rule => canvas.fill(piece.area, TEXT),
            Ink::Clip => draw_clip(canvas, piece.area),
        }
    }
}

fn draw_clip(canvas: &mut Canvas, area: Rect) {
    for (y, row) in (0..).zip(PAPER_CLIP) {
        for (x, dot) in (0..).zip(row.chars()) {
            if dot == '#' {
                canvas.fill(Rect::at(area.left + x, area.top + y, 1, 1), CLIP_GREEN);
            }
        }
    }
}

/// The words Find+ looked for, on a light ground, the one looked at framed.
fn draw_marks(canvas: &mut Canvas, page: &Page, find: Option<&Find>, current: Option<usize>) {
    let Some(find) = find else {
        return;
    };
    for (i, mark) in marks(page, find).iter().enumerate() {
        canvas.fill(*mark, ACTIVE);
        if current == Some(i) {
            canvas.frame(mark.grow(1, 1), TEXT);
        }
    }
}

fn dotted(canvas: &mut Canvas, line: Rect, color: Color) {
    let mut x = line.left;
    while x < line.right {
        canvas.fill(Rect::at(x, line.top, 1, 1), color);
        x += 2;
    }
}

fn draw_symbol(canvas: &mut Canvas, area: Rect, symbol: Symbol, color: Color) {
    let base = area.top + Font::Arial10.baseline();
    let left = area.left;
    match symbol {
        Symbol::Diamond => {
            #[allow(clippy::cast_precision_loss)]
            let (cx, cy) = ((left + 5) as f32, (base - 5) as f32);
            let corners = vec![
                (cx, cy - 5.0),
                (cx + 5.0, cy),
                (cx, cy + 5.0),
                (cx - 5.0, cy),
            ];
            canvas.fill_path(&Path::new(vec![corners]), color);
        }
        Symbol::DoubleArrow => {
            let y = base - 5;
            canvas.fill(Rect::at(left + 1, y - 2, 8, 1), color);
            canvas.fill(Rect::at(left + 1, y + 1, 8, 1), color);
            for i in 0..5 {
                canvas.fill(Rect::at(left + 8 + i, y - 4 + i, 1, 1), color);
                canvas.fill(Rect::at(left + 8 + i, y + 4 - i, 1, 1), color);
            }
        }
        Symbol::Degree => canvas.ellipse(Rect::at(left + 1, base - 10, 4, 4), color),
        Symbol::ArrowHead => {
            let y = base - 5;
            for i in 0..5 {
                canvas.fill(Rect::at(left + 2 + i, y - i, 1, 1 + 2 * i), color);
            }
        }
    }
}

/// A topic as plain text, the tables' cells tab-separated.
fn printed(topic: &Topic) -> String {
    let mut out = format!("{}\r\n\r\n", topic.title);
    for block in topic.band.iter().chain(&topic.body) {
        match block {
            stars_formats::help::Block::Text(paragraphs) => {
                for paragraph in paragraphs {
                    out.push_str(&plain(paragraph));
                    out.push_str("\r\n");
                }
            }
            stars_formats::help::Block::Table(table) => {
                for row in &table.rows {
                    let cells: Vec<String> = row
                        .iter()
                        .map(|c| c.plain().trim_end().replace('\n', " "))
                        .collect();
                    out.push_str(&cells.join("\t"));
                    out.push_str("\r\n");
                }
            }
        }
    }
    out
}

fn plain(paragraph: &stars_formats::help::Paragraph) -> String {
    use stars_formats::help::Run;
    let mut out = String::new();
    for run in &paragraph.runs {
        match run {
            Run::Text { text, .. } => out.push_str(text),
            Run::Tab => out.push('\t'),
            Run::Break => out.push_str("\r\n"),
            Run::Picture { .. } => {}
        }
    }
    out
}
