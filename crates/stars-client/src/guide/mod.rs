//! The Player's Guide: `STARS!.HLP`, shown as Windows 3.1's WinHelp shows it.

mod about;
mod annotate;
mod bookmark;
pub mod check;
mod copy;
mod find;
mod history;
mod index;
mod layout;
mod popup;
pub(crate) mod search;
mod window;

use std::rc::Rc;

use stars_formats::help::{self, HelpFile, Picture};
use stars_formats::resources::window::Place;

use self::find::Find;
use self::layout::{Look, Source};
use self::window::GuideWindow;
use crate::art::{convert, Art};
use crate::gfx::{Image, Point, Size};
use crate::win::form::from_units;
use crate::win::message::MessageBox;
use crate::win::{Answer, Frame};
use crate::world::World;

/// What WinHelp says of a number the file does not know.
const NO_SUCH_TOPIC: &str = "Help topic does not exist.";
/// What WinHelp calls its boxes.
const BOX_TITLE: &str = "Windows Help";
/// How many topics the History window goes back.
const HISTORY: usize = 41;
const NO_FILE: &str = "Cannot find the STARS!.HLP file.";

/// The help file, read, with its fonts and pictures ready to draw.
pub struct Loaded {
    pub file: HelpFile,
    looks: Vec<Look>,
    pictures: Vec<Option<(Picture, Rc<Image>)>>,
}

impl Loaded {
    pub(crate) fn new(file: HelpFile) -> Self {
        let looks = file.fonts().iter().map(Look::of).collect();
        let pictures = (0..file.picture_count())
            .map(|n| u16::try_from(n).ok())
            .map(|n| file.picture(n?).ok())
            .map(|p| {
                p.map(|p| {
                    let image = Rc::new(convert(&p.image));
                    (p, image)
                })
            })
            .collect();
        Self {
            file,
            looks,
            pictures,
        }
    }

    #[must_use]
    pub fn image(&self, number: u16) -> Option<Rc<Image>> {
        let (_, image) = self.pictures.get(usize::from(number))?.as_ref()?;
        Some(Rc::clone(image))
    }

    /// A topic's title, from its header or the title table.
    #[must_use]
    pub fn title(&self, topic: i32) -> String {
        match self.file.title_of(topic) {
            Some(title) => title.to_string(),
            None => self
                .file
                .topic(topic)
                .map_or_else(|_| String::new(), |t| t.title),
        }
    }
}

impl Source for Loaded {
    fn look(&self, font: u16) -> Look {
        let plain = Look::of(&help::Font {
            bold: false,
            italic: false,
            underline: false,
            strike_out: false,
            half_points: 20,
            face: String::new(),
            colour: [1, 1, 0],
        });
        self.looks.get(usize::from(font)).copied().unwrap_or(plain)
    }

    fn face(&self, font: u16) -> &str {
        self.file.font(font).map_or("", |f| f.face.as_str())
    }

    fn picture(&self, number: u16) -> Option<&Picture> {
        let (picture, _) = self.pictures.get(usize::from(number))?.as_ref()?;
        Some(picture)
    }
}

/// A topic as it was looked at, to come back to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Visit {
    pub topic: i32,
    /// How far down it was scrolled.
    pub scrolled: i32,
}

/// What the guide's window shows. It lives in the world so that a Help button finds the window that is
/// open instead of opening another.
#[derive(Default)]
pub struct Guide {
    loaded: Option<Rc<Loaded>>,
    /// The topic on show, or nothing before the first.
    topic: Option<i32>,
    scrolled: i32,
    /// The topics shown before this one, the last to go back to on top.
    back: Vec<Visit>,
    /// The topics shown, the latest first.
    history: Vec<i32>,
    /// Whether a window shows it.
    shown: bool,
    /// The topic asked for is not there, which the window has yet to say.
    missing: bool,
    /// The last Find+ search, while its matches are marked.
    find: Option<Find>,
}

impl Guide {
    /// The file, read on the first call.
    fn load(&mut self, art: &Art) -> Option<Rc<Loaded>> {
        if self.loaded.is_none() {
            let file = HelpFile::read(art.pack().help().to_vec()).ok()?;
            self.loaded = Some(Rc::new(Loaded::new(file)));
        }
        self.loaded.clone()
    }

    #[must_use]
    pub fn topic(&self) -> Option<i32> {
        self.topic
    }

    #[must_use]
    pub fn scrolled(&self) -> i32 {
        self.scrolled
    }

    pub fn scroll(&mut self, to: i32) {
        self.scrolled = to;
    }

    #[must_use]
    pub fn history(&self) -> &[i32] {
        &self.history
    }

    #[must_use]
    pub fn can_go_back(&self) -> bool {
        !self.back.is_empty()
    }

    /// Shows a topic, remembering the one before.
    pub fn show(&mut self, topic: i32) {
        if let Some(before) = self.topic {
            self.back.push(Visit {
                topic: before,
                scrolled: self.scrolled,
            });
        }
        self.topic = Some(topic);
        self.scrolled = 0;
        self.visit(topic);
    }

    pub fn go_back(&mut self) {
        if let Some(visit) = self.back.pop() {
            self.topic = Some(visit.topic);
            self.scrolled = visit.scrolled;
            self.visit(visit.topic);
        }
    }

    fn visit(&mut self, topic: i32) {
        self.history.insert(0, topic);
        self.history.truncate(HISTORY);
    }

    fn closed(&mut self) {
        self.shown = false;
    }

    #[must_use]
    pub fn find(&self) -> Option<&Find> {
        self.find.as_ref()
    }
}

/// Where WinHelp opens its Search dialog: this far from the corner of its window.
pub(crate) fn dialog_corner(world: &World) -> Point {
    let window = kept_corner(world, window::SETTING).unwrap_or_default();
    Point::new(window.x + 36, window.y + 46)
}

/// Where a dialog of WinHelp's opens: Windows puts the inner corner of its title bar as far from the
/// corner of the help window's inside as its template says; a title bar lies as far from the top of
/// its frame as from the side.
pub(crate) fn opens_at(world: &World, place: Place, frame: Frame) -> Point {
    let window = kept_corner(world, window::SETTING).unwrap_or_default();
    let (own_side, own_top, _) = Frame::Sizable.margins();
    let at = from_units(place);
    let (side, _, _) = frame.margins();
    Point::new(
        window.x + own_side + at.left - side,
        window.y + own_top + at.top - side,
    )
}

/// A window's corner as the settings keep it: `x,y`, with more after for those that keep more.
fn kept_corner(world: &World, name: &str) -> Option<Point> {
    let kept = world.settings.get::<String>(name)?;
    let mut parts = kept.split(',').filter_map(|n| n.trim().parse::<i32>().ok());
    Some(Point::new(parts.next()?, parts.next()?))
}

/// The frame's size a window was left with, after its corner.
fn kept_size(world: &World, name: &str) -> Option<Size> {
    let kept = world.settings.get::<String>(name)?;
    let mut parts = kept.split(',').filter_map(|n| n.trim().parse::<i32>().ok());
    Some(Size::new(parts.nth(2)?, parts.next()?))
}

/// Keeps a window's corner and its frame's size as WinHelp does in `WIN.INI`.
fn keep_window(world: &mut World, name: &str, corner: Point, frame: Size) {
    let kept = format!("{},{},{},{}", corner.x, corner.y, frame.width, frame.height);
    world.settings.set(name, kept);
}

/// Opens the guide at the topic of a dialog or a part of the main window, by the number the original's
/// Help button gives, or at its contents.
#[must_use]
pub fn open(world: &mut World, context: Option<u32>) -> Answer {
    let Some(loaded) = world.guide.load(&world.art) else {
        return MessageBox::stop(NO_FILE);
    };
    let contents = loaded.file.contents();
    let topic = context.map_or(Some(contents), |number| {
        loaded.file.topic_for_context(number)
    });
    let topic = topic.filter(|topic| loaded.file.topic(*topic).is_ok());
    // WinHelp shows the contents then, with a box over them.
    world.guide.missing = topic.is_none();
    world.guide.show(topic.unwrap_or(contents));
    if world.guide.shown {
        return Answer::Front(window::NAME);
    }
    world.guide.shown = true;
    Answer::Open(Box::new(GuideWindow::new(world, loaded)))
}
