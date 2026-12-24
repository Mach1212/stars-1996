//! The window the game is played in.

mod circle;
mod command;
mod layout;
mod map;
mod messages;
pub mod pane;
mod summary;
mod toolbar;

use stars_formats::resources::window::MenuItem;

use self::circle::Circle;
use self::command::CommandPane;
use self::layout::{Panes, Part};
use self::map::MapPane;
use self::messages::MessagesPane;
use self::pane::Pane;
use self::summary::SummaryPane;
use self::toolbar::Toolbar;
use crate::dialogs::relations::RelationsDialog;
use crate::gfx::{Canvas, Point, Rect, Size, SCREEN};
use crate::guide;
use crate::input::{Button, Event, Input, Key};
use crate::multiplayer::play::Play;
use crate::tutorial;
use crate::win::desk::main_title;
use crate::win::look::FACE;
use crate::win::menu::{Item, MenuBar, Outcome};
use crate::win::{Answer, Frame, Reply, Window};
use crate::world::World;

/// Where the menu bar is, and where the panes begin below it.
const MENU_TOP: i32 = 19;
const TOP: i32 = MENU_TOP + MenuBar::HEIGHT;

/// The lines of the Help menu.
const INTRODUCTION: u16 = 0x9c2;
const PLAYERS_GUIDE: u16 = 0x101;
const TUTORIAL: u16 = 0x9c5;
/// The topic of the guide the Introduction opens.
const WELCOME: u32 = 0x1195;

pub struct MainWindow {
    menu: MenuBar,
    panes: Panes,
    toolbar: Toolbar,
    command: CommandPane,
    messages: MessagesPane,
    map: MapPane,
    summary: SummaryPane,
    /// Where a button of the mouse was pressed and is still held.
    held: Option<(Part, Button)>,
    /// What opened the window above this one.
    asked: Option<Part>,
    play: Play,
    circle: Circle,
}

impl MainWindow {
    #[must_use]
    pub fn new(world: &World) -> Self {
        let menus = world.art.pack().menu().unwrap_or_default();
        let menus = menus.iter().filter_map(|menu| match item(menu) {
            Item::Menu { text, items } => Some((text, items)),
            _ => None,
        });
        Self {
            menu: MenuBar::new(menus.collect()),
            panes: Panes::default(),
            toolbar: Toolbar,
            command: CommandPane::new(world),
            messages: MessagesPane,
            map: MapPane,
            summary: SummaryPane,
            held: None,
            asked: None,
            play: Play::default(),
            circle: Circle::default(),
        }
    }

    fn pane(&mut self, part: Part) -> &mut dyn Pane {
        match part {
            Part::Toolbar => &mut self.toolbar,
            Part::Command => &mut self.command,
            Part::Messages => &mut self.messages,
            Part::Map => &mut self.map,
            Part::Summary => &mut self.summary,
        }
    }

    /// Hands something the player did to a pane.
    fn tell(&mut self, part: Part, input: &Input, world: &mut World) -> Answer {
        let Some(session) = &world.session else {
            return Answer::Nothing;
        };
        let Some(area) = self.panes.places(&session.view).of(part) else {
            return Answer::Nothing;
        };
        let input = input.relative_to(Point::new(area.left, TOP + area.top));
        let size = Size::new(area.width(), area.height());
        let answer = self.pane(part).handle(&input, size, world);
        if matches!(answer, Answer::Open(_)) {
            self.asked = Some(part);
            self.held = None;
        }
        answer
    }

    fn mouse(&mut self, input: &Input, world: &mut World) -> Answer {
        let part = match (self.held, &world.session) {
            (Some((part, _)), _) => Some(part),
            (None, Some(session)) => {
                let place = Point::new(input.at.x, input.at.y - TOP);
                self.panes.places(&session.view).at(place)
            }
            (None, None) => None,
        };
        match input.event {
            Event::Press(button) | Event::Double(button) if self.held.is_none() => {
                self.held = part.map(|part| (part, button));
                for other in Part::ALL.into_iter().filter(|other| Some(*other) != part) {
                    self.pane(other).blur();
                }
            }
            Event::Release(button) if self.held.is_some_and(|(_, held)| held == button) => {
                self.held = None;
            }
            _ => {}
        }
        part.map_or(Answer::Nothing, |part| self.tell(part, input, world))
    }

    /// Hands a key or the time to one pane after the other, until one answers.
    fn everyone(&mut self, input: &Input, world: &mut World) -> Answer {
        let typing = matches!(input.event, Event::Key(_) | Event::Text(_));
        let writer = Part::ALL
            .into_iter()
            .find(|part| self.pane(*part).has_keyboard());
        if let (true, Some(part)) = (typing, writer) {
            return self.tell(part, input, world);
        }
        for part in Part::ALL {
            let answer = self.tell(part, input, world);
            if !matches!(answer, Answer::Nothing) {
                return answer;
            }
        }
        Answer::Nothing
    }

    /// Does what a line of the menu says, by its number in the original.
    fn choose(&mut self, command: u16, world: &mut World) -> Answer {
        if Circle::takes(command) {
            return self.circle.choose(command, world, &mut self.play);
        }
        let window: Option<Box<dyn Window>> = match command {
            0x7de | 0x7df => RelationsDialog::new(world).map(|w| Box::new(w) as _),
            INTRODUCTION => return guide::open(world, Some(WELCOME)),
            PLAYERS_GUIDE => return guide::open(world, None),
            TUTORIAL => return tutorial::open(world),
            _ => None,
        };
        window.map_or(Answer::Nothing, Answer::Open)
    }

    /// The Turn menu's Generate is for the player who hosts the game alone.
    fn enable_generate(&mut self, world: &World) {
        let single = crate::files::is_single_player(world);
        for (_, items) in &mut self.menu.menus {
            for item in items {
                if let Item::Command { id, enabled, .. } = item {
                    if *id == circle::GENERATE {
                        *enabled = single;
                    }
                }
            }
        }
    }
}

fn item(item: &MenuItem) -> Item {
    match item {
        MenuItem::Command { id, text, grayed } => Item::Command {
            id: *id,
            text: text.clone(),
            enabled: !grayed,
            checked: false,
        },
        MenuItem::Separator => Item::Separator,
        MenuItem::Popup { text, items } => Item::Menu {
            text: text.clone(),
            items: items.iter().map(self::item).collect(),
        },
    }
}

impl Window for MainWindow {
    fn frame(&self) -> Frame {
        Frame::Bare
    }

    fn title(&self, world: &World) -> String {
        let Some(session) = &world.session else {
            return "Stars!".to_string();
        };
        let game = &session.game;
        let race = game.race_name(game.me, true);
        let (title, file) = (&game.info.name, &session.name);
        format!("Stars! \u{2013} {title} \u{2013} {race} \u{2013} {file}")
    }

    fn size(&self) -> Size {
        SCREEN
    }

    fn is_modal(&self) -> bool {
        false
    }

    fn draw(&mut self, canvas: &mut Canvas, world: &World) {
        self.enable_generate(world);
        canvas.fill(Rect::at(0, 0, SCREEN.width, SCREEN.height), FACE);
        main_title(canvas, &self.title(world), true);
        self.menu.draw(canvas, MENU_TOP);
        if let Some(session) = &world.session {
            let places = self.panes.places(&session.view);
            canvas.within(Rect::new(0, TOP, SCREEN.width, SCREEN.height), |canvas| {
                self.panes.draw_borders(canvas, &session.view);
                for part in Part::ALL {
                    let Some(area) = places.of(part) else {
                        continue;
                    };
                    let size = Size::new(area.width(), area.height());
                    canvas.within(area, |canvas| self.pane(part).draw(canvas, size, world));
                }
            });
        }
        self.menu.draw_open(canvas);
    }

    fn handle(&mut self, input: &Input, world: &mut World) -> Answer {
        match self.menu.handle(input, MENU_TOP) {
            Some(Outcome::Chosen(command)) => return self.choose(command, world),
            Some(_) => return Answer::Nothing,
            None => {}
        }
        if let Some(command) = Circle::shortcut(input) {
            return self.choose(command, world);
        }
        match input.event {
            Event::Key(Key::F(1)) => self.choose(PLAYERS_GUIDE, world),
            Event::Key(Key::F(7)) => self.choose(0x7de, world),
            Event::Tick => {
                for answer in [self.play.tick(world), tutorial::tick(world)] {
                    if !matches!(answer, Answer::Nothing) {
                        return answer;
                    }
                }
                self.everyone(input, world)
            }
            Event::Key(_) | Event::Text(_) => self.everyone(input, world),
            _ => self.mouse(input, world),
        }
    }

    fn reply(&mut self, reply: Reply, world: &mut World) -> Answer {
        if let Some(answer) = self.circle.reply(&reply, world, &mut self.play) {
            return answer;
        }
        let Some(part) = self.asked.take() else {
            self.play.reply(&reply, world);
            return Answer::Nothing;
        };
        let answer = self.pane(part).reply(reply, world);
        if matches!(answer, Answer::Open(_)) {
            self.asked = Some(part);
        }
        answer
    }

    fn pointer(&self, at: Point, world: &World) -> Option<&'static str> {
        let places = self.panes.places(&world.session.as_ref()?.view);
        let place = Point::new(at.x, at.y - TOP);
        let part = places.at(place)?;
        let area = places.of(part)?;
        let pane: &dyn Pane = match part {
            Part::Toolbar => &self.toolbar,
            Part::Command => &self.command,
            Part::Messages => &self.messages,
            Part::Map => &self.map,
            Part::Summary => &self.summary,
        };
        pane.pointer(
            area.relative(place),
            Size::new(area.width(), area.height()),
            world,
        )
    }
}
