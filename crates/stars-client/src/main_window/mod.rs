//! The window the game is played in.

mod circle;
mod command;
mod layout;
mod map;
mod messages;
pub mod pane;
mod summary;
mod toolbar;

use stars_core::browser::Place;
use stars_core::research::NextField;
use stars_formats::resources::window::MenuItem;

use self::circle::Circle;
use self::command::CommandPane;
pub use self::command::{
    industry_note, next_planet, open_starbase_note, resources, resources_note,
};
use self::layout::{Panes, Part};
pub use self::map::object_at;
use self::map::MapPane;
use self::messages::MessagesPane;
pub use self::messages::{all_read, pointed_at, read_all};
use self::pane::{Pane, Request};
use self::summary::SummaryPane;
pub use self::summary::{people_note, report_mineral_note, ships_note};
use self::toolbar::Toolbar;
use crate::battle::BattleWindow;
use crate::dialogs::about::AboutDialog;
use crate::dialogs::battle_plans::BattlePlansDialog;
use crate::dialogs::browser;
use crate::dialogs::designer::Designer;
use crate::dialogs::find::FindDialog;
use crate::dialogs::relations::RelationsDialog;
use crate::dialogs::research::ResearchDialog;
use crate::dialogs::score::ScoreWindow;
use crate::dump;
use crate::files::{is_single_player, recent_files};
use crate::gfx::{Canvas, Point, Rect, Size, SCREEN};
use crate::guide;
use crate::input::{Button, Event, Input, Key, Mods};
use crate::multiplayer::play::Play;
use crate::print::PrintMapDialog;
use crate::reports;
use crate::tutorial;
use crate::view::{arrangement, Layout, Wanted};
use crate::win::look::FACE;
use crate::win::menu::{Item, MenuBar, Outcome};
use crate::win::{Answer, Frame, Reply, Window};
use crate::world::World;

pub(crate) use self::messages::{first as first_message, unfiltered_after as message_after};

/// Where the menu bar is, and where the panes begin below it.
const MENU_TOP: i32 = 19;
pub const TOP: i32 = MENU_TOP + MenuBar::HEIGHT;
/// The lines of the View menu, by the numbers the original gives them: the toolbar, the first of the
/// zooms and of the layouts, and the players' colors.
const SHOW_TOOLBAR: u16 = 179;
const FIRST_ZOOM: u16 = 3901;
const FIRST_LAYOUT: u16 = 130;
const PLAYER_COLORS: u16 = 2445;

/// File > Print Map, and the lines of Report > Dump to Text File.
const PRINT_MAP: u16 = 213;
/// Research has one number in the menu and another for its key.
const RESEARCH: u16 = 126;
const RESEARCH_KEY: u16 = 135;
const SHIP_DESIGN: u16 = 0x7d;
const BATTLE_PLANS: u16 = 0x7dc;
const RELATIONS: u16 = 0x7de;
const DUMP_UNIVERSE: u16 = 85;
const DUMP_PLANETS: u16 = 84;
const DUMP_FLEETS: u16 = 83;

/// View > Find, which Ctrl+F chooses too.
const FIND: u16 = 4200;
/// Report > Score.
const SCORE: u16 = 0x5f;

/// The lines of the Help menu.
const INTRODUCTION: u16 = 0x9c2;
const PLAYERS_GUIDE: u16 = 0x101;
const TECHNOLOGY_BROWSER: u16 = 0x100;
const ABOUT: u16 = 0x63;
/// The topic of the guide the Introduction opens.
const WELCOME: u32 = 0x1195;

/// A list of the main window that a press put away.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Lost {
    Percent,
    Tile(command::Drop),
}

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
    /// The list of percentages, or one of the tiles, went away for a press that takes the keyboard
    /// from nobody. In the original it stays, so it drops again when the button goes up.
    list_stays: Option<Lost>,
    /// What opened the window above this one.
    asked: Option<Part>,
    /// The same for a dialog that one a report asked for lies on. It answers after that one.
    below: Option<Part>,
    /// The line of the menu that opened it, when no pane did, and what the player researched then.
    chosen: Option<(u16, Option<Researching>)>,
    play: Play,
    circle: Circle,
}

/// What the research dialog can change: the share of the resources, the field and the one after.
type Researching = (u8, usize, NextField);

fn researching(world: &World) -> Option<Researching> {
    let player = world.session.as_ref()?.game.player();
    let research = &player.research;
    Some((
        player.research_pct,
        research.current_field,
        research.next_field,
    ))
}

fn open_recording(battle: usize, world: &World) -> Answer {
    let window = BattleWindow::new(world, battle);
    window.map_or(Answer::Nothing, |window| Answer::Open(Box::new(window)))
}

impl MainWindow {
    #[must_use]
    pub fn new(world: &World) -> Self {
        let menus = world.art.pack().menu().unwrap_or_default();
        let menus = menus.iter().filter_map(|menu| match item(menu) {
            Item::Menu { text, items, .. } => Some((text, items)),
            _ => None,
        });
        let mut panes = Panes::default();
        panes.recall(&world.settings);
        Self {
            menu: MenuBar::new(menus.collect()),
            panes,
            toolbar: Toolbar::default(),
            command: CommandPane::new(world),
            messages: MessagesPane::default(),
            map: MapPane::default(),
            summary: SummaryPane::default(),
            held: None,
            list_stays: None,
            asked: None,
            below: None,
            chosen: None,
            play: Play::default(),
            circle: Circle::default(),
        }
    }

    /// An empty window that opens the first turn of a new game.
    #[must_use]
    pub fn opening(world: &World, file: String) -> Self {
        Self {
            circle: Circle::opening(file),
            ..Self::new(world)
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
        // A key is for the toolbar even while that is hidden.
        let hidden = matches!(input.event, Event::Key(_)).then(Rect::default);
        let Some(area) = self.panes.places(&session.view).of(part).or(hidden) else {
            return Answer::Nothing;
        };
        let relative = input.relative_to(Point::new(area.left, TOP + area.top));
        let size = Size::new(area.width(), area.height());
        let answer = self.pane(part).handle(&relative, size, world);
        let answer = match (answer, self.pane(part).request()) {
            (Answer::Nothing, Some(request)) => self.grant(request, input, world),
            (answer, _) => answer,
        };
        if let Answer::Open(window) = &answer {
            // What stays open beside the main window answers no question of a pane.
            if window.is_modal() {
                self.asked = Some(part);
            }
            self.held = None;
        }
        answer
    }

    /// Does what a pane asked for.
    fn grant(&mut self, request: Request, input: &Input, world: &mut World) -> Answer {
        match request {
            // Goto leaves the report it asks for open, where the menu would close it.
            Request::Command(command) => match reports::Kind::of_command(command) {
                Some(kind) if world.report == Some(kind) => Answer::Nothing,
                _ => self.choose(command, world),
            },
            Request::Key(key) => {
                let event = Event::Key(key);
                self.everyone(&Input { event, ..*input }, world)
            }
            Request::Recording(battle) => open_recording(battle, world),
            Request::Part(category, item) => browser::show(world, Place::at(category, item)),
            Request::PointOut => self.point_out(world),
        }
    }

    /// Opens what a report left word of, for a pane that opens it too: the dialog is its then, and the main
    /// window's as in the original, where the report can still be used beside it. It may lie on
    /// another dialog, which the original opens it over all the same.
    fn wanted(&mut self, world: &mut World) -> Option<Answer> {
        let wanted = world.session.as_mut()?.view.wanted.take()?;
        let (part, answer) = match wanted {
            Wanted::Recording(battle) => (Part::Messages, open_recording(battle, world)),
            _ => (Part::Command, self.command.open_wanted(wanted, world)),
        };
        if matches!(answer, Answer::Open(_)) {
            self.below = self.asked.replace(part);
            self.held = None;
        }
        Some(answer)
    }

    /// Has the map show its cross where the selection is: the original sends it the letter for that.
    fn point_out(&mut self, world: &mut World) -> Answer {
        let letter = Input {
            event: Event::Text('v'),
            at: Point::default(),
            screen: Point::default(),
            mods: Mods::default(),
            now: world.now,
        };
        self.tell(Part::Map, &letter, world)
    }

    fn mouse(&mut self, input: &Input, world: &mut World) -> Answer {
        // The bars between the panes have the mouse before the panes do.
        if let (None, Some(session)) = (self.held, &world.session) {
            let below = input.relative_to(Point::new(0, TOP));
            if self
                .panes
                .handle(&below, &session.view, &mut world.settings)
            {
                return Answer::Nothing;
            }
        }
        let part = match (self.held, &world.session) {
            (Some((part, _)), _) => Some(part),
            (None, Some(session)) => {
                let place = Point::new(input.at.x, input.at.y - TOP);
                self.panes.places(&session.view).at(place)
            }
            (None, None) => None,
        };
        if input.is_middle() && part != Some(Part::Map) {
            return Answer::Nothing;
        }
        match input.event {
            Event::Press(button) | Event::Double(button) if self.held.is_none() => {
                self.held = part.map(|part| (part, button));
            }
            Event::Release(button) if self.held.is_some_and(|(_, held)| held == button) => {
                self.held = None;
            }
            _ => {}
        }
        let Some(part) = part else {
            return Answer::Nothing;
        };
        let on_bar = input.relative_to(Point::new(0, TOP));
        let percent = self.toolbar.lost_list(on_bar.at).then_some(Lost::Percent);
        let answer = self.tell(part, input, world);
        let pressed = matches!(input.event, Event::Press(_) | Event::Double(_));
        let tile = self.command.takes_lost_list().map(Lost::Tile);
        if pressed {
            self.list_stays = None;
        }
        if pressed && self.pane(part).took_keyboard() {
            for other in Part::ALL.into_iter().filter(|other| *other != part) {
                self.pane(other).blur();
            }
        } else if pressed && matches!(answer, Answer::Nothing) {
            self.list_stays = percent.or(tile);
        }
        let released = matches!(input.event, Event::Release(_));
        let stays = self.list_stays.filter(|_| released);
        match (answer, stays) {
            (Answer::Nothing, Some(lost)) => {
                self.list_stays = None;
                let (part, answer) = match lost {
                    Lost::Percent => (Part::Toolbar, self.toolbar.drop_again(&on_bar, world)),
                    Lost::Tile(drop) => (Part::Command, self.command.drop_again(drop, world)),
                };
                self.asked = Some(part);
                answer
            }
            (answer, _) => answer,
        }
    }

    /// Hands a key or the time to one pane after the other, until one answers.
    fn everyone(&mut self, input: &Input, world: &mut World) -> Answer {
        let typing = matches!(input.event, Event::Key(_) | Event::Text(_));
        let writer = Part::ALL
            .into_iter()
            .find(|part| self.pane(*part).has_keyboard());
        if let (true, Some(part)) = (typing, writer) {
            let answer = self.tell(part, input, world);
            // The map reads its letters from the lists of the tiles too, but not from a field.
            let for_map = matches!(input.event, Event::Text('+' | '-' | 'v' | 'V'));
            if for_map && part == Part::Command && !self.command.is_writing() {
                return self.tell(Part::Map, input, world);
            }
            return answer;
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
        // The key of a gray line does nothing either.
        if !self.menu.is_enabled(command) {
            return Answer::Nothing;
        }
        if Circle::takes(command) {
            return self.circle.choose(command, world, &mut self.play);
        }
        let window: Option<Box<dyn Window>> = match command {
            RESEARCH | RESEARCH_KEY => ResearchDialog::new(world).map(|w| Box::new(w) as _),
            SHIP_DESIGN => Designer::new(world).map(|w| Box::new(w) as _),
            BATTLE_PLANS => BattlePlansDialog::new(world).map(|w| Box::new(w) as _),
            RELATIONS => RelationsDialog::new(world).map(|w| Box::new(w) as _),
            FIND => FindDialog::new(world).map(|w| Box::new(w) as _),
            SCORE => ScoreWindow::new(world).map(|w| Box::new(w) as _),
            ABOUT => AboutDialog::new(world).map(|w| Box::new(w) as _),
            PRINT_MAP => PrintMapDialog::new(world).map(|w| Box::new(w) as _),
            DUMP_UNIVERSE => return dump::universe(world),
            DUMP_PLANETS => return dump::planets(world),
            DUMP_FLEETS => return dump::fleets(world),
            INTRODUCTION => return guide::open(world, Some(WELCOME)),
            PLAYERS_GUIDE => return guide::open(world, None),
            TECHNOLOGY_BROWSER => return browser::toggle(world),
            command => match reports::Kind::of_command(command) {
                // The report that is open closes; the window hears that at its next tick.
                Some(kind) if world.report == Some(kind) => {
                    world.report = None;
                    None
                }
                Some(kind) => reports::ReportWindow::new(world, kind).map(|w| Box::new(w) as _),
                None => {
                    self.show(command, world);
                    None
                }
            },
        };
        self.chosen = window.is_some().then(|| (command, researching(world)));
        window.map_or(Answer::Nothing, Answer::Open)
    }

    /// The lines of the View menu that change what the main window shows.
    fn show(&mut self, command: u16, world: &mut World) {
        let Some(session) = &mut world.session else {
            return;
        };
        let view = &mut session.view;
        let layouts = [Layout::Large, Layout::Medium, Layout::Small];
        match command {
            SHOW_TOOLBAR => view.toolbar = !view.toolbar,
            PLAYER_COLORS => view.player_colors = !view.player_colors,
            zoom @ FIRST_ZOOM..=3909 => view.zoom = usize::from(zoom - FIRST_ZOOM),
            layout @ FIRST_LAYOUT..=132 => {
                view.layout = layouts[usize::from(layout - FIRST_LAYOUT)]
            }
            _ => return,
        }
        view.remember(&mut world.settings);
    }

    /// Puts the check marks of the View menu where the view has them.
    fn mark_menu(&mut self, world: &World) {
        let Some(view) = world.session.as_ref().map(|session| &session.view) else {
            return;
        };
        let zoom = FIRST_ZOOM + u16::try_from(view.zoom).unwrap_or(0);
        let layout = FIRST_LAYOUT + view.layout as u16;
        let on = |id: u16| match id {
            SHOW_TOOLBAR => view.toolbar,
            PLAYER_COLORS => view.player_colors,
            TECHNOLOGY_BROWSER => view.browser.is_some(),
            FIRST_ZOOM..=3909 => id == zoom,
            FIRST_LAYOUT..=132 => id == layout,
            _ => reports::Kind::of_command(id).is_some_and(|kind| world.report == Some(kind)),
        };
        fn mark(items: &mut [Item], on: &dyn Fn(u16) -> bool) {
            for item in items {
                match item {
                    Item::Command { id, checked, .. } => *checked = on(*id),
                    Item::Menu { items, .. } => mark(items, on),
                    Item::Separator => {}
                }
            }
        }
        for (_, items) in &mut self.menu.menus {
            mark(items, &on);
        }
    }

    /// Lists the files of the last turns above the last line of the File menu.
    fn list_recent(&mut self, world: &World) {
        let Some((_, items)) = self.menu.menus.first_mut() else {
            return;
        };
        items.retain(
            |item| !matches!(item, Item::Command { id, .. } if circle::RECENT.contains(id)),
        );
        let last = items.iter().rposition(|item| *item == Item::Separator);
        let last = last.unwrap_or(items.len());
        let lines = circle::RECENT.zip(recent_files(world));
        let lines = (1..).zip(lines).map(|(i, (id, path))| Item::Command {
            id,
            text: format!("&{i} {path}"),
            enabled: true,
            checked: false,
        });
        items.splice(last..last, lines);
    }

    /// Grays the lines that mean nothing in the open game. Most of them are for games with others
    /// in them; one played alone has a password when its race had one.
    fn gray_menu(&mut self, world: &World) {
        let alone = is_single_player(world);
        let salt = world.session.as_ref().map(|s| s.game.player().password);
        // The original takes the salt for a number with a sign.
        let locked = salt.is_some_and(|salt| salt.cast_signed() > 0);
        for item in self.menu.menus.iter_mut().flat_map(|(_, items)| items) {
            let Item::Command { id, enabled, .. } = item else {
                continue;
            };
            *enabled = match *id {
                circle::GENERATE => world.session.is_some(),
                circle::SAVE_AND_SUBMIT | circle::WAIT_FOR_NEW | RELATIONS => !alone,
                circle::CHANGE_PASSWORD => !alone || locked,
                _ => continue,
            };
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
            checked: false,
        },
    }
}

impl Window for MainWindow {
    fn frame(&self) -> Frame {
        Frame::Main
    }

    /// Close of the system menu is File > Exit.
    fn shut(&mut self, _input: &Input, world: &mut World) -> Answer {
        self.choose(circle::EXIT, world)
    }

    fn title(&self, world: &World) -> String {
        let Some(session) = &world.session else {
            return "Stars!".to_string();
        };
        let game = &session.game;
        let race = game.race_name(game.me, true);
        let (title, file) = (&game.info.name, &session.name);
        format!("Stars! -- {title} -- {race} -- {file}")
    }

    fn size(&self) -> Size {
        SCREEN
    }

    fn is_modal(&self) -> bool {
        false
    }

    fn draw(&mut self, canvas: &mut Canvas, world: &World) {
        canvas.fill(Rect::new(0, MENU_TOP, SCREEN.width, SCREEN.height), FACE);
        self.menu.draw(canvas, MENU_TOP);
        let below = Rect::new(0, TOP, SCREEN.width, SCREEN.height);
        let left = arrangement(&world.settings);
        let view = world.session.as_ref().map(|session| &session.view);
        let (layout, toolbar) = view.map_or(left, |view| (view.layout, view.toolbar));
        canvas.within(below, |canvas| {
            self.panes.draw_borders(canvas, layout, toolbar);
        });
        if let Some(session) = &world.session {
            let places = self.panes.places(&session.view);
            canvas.within(below, |canvas| {
                for part in Part::ALL {
                    let Some(area) = places.of(part) else {
                        continue;
                    };
                    let size = Size::new(area.width(), area.height());
                    canvas.within(area, |canvas| self.pane(part).draw(canvas, size, world));
                }
                self.panes.draw_drag(canvas, &session.view);
            });
            self.toolbar.draw_tip(canvas, world);
        }
    }

    fn menu_bar(&mut self) -> Option<(&mut MenuBar, i32)> {
        Some((&mut self.menu, MENU_TOP))
    }

    fn captures(&self) -> bool {
        self.menu.is_open()
    }

    fn draw_above(&self, canvas: &mut Canvas) {
        self.menu.draw_open(canvas);
    }

    fn handle(&mut self, input: &Input, world: &mut World) -> Answer {
        if let Some(answer) = self.wanted(world) {
            return answer;
        }
        if !self.menu.is_open() {
            self.mark_menu(world);
            self.list_recent(world);
            self.gray_menu(world);
        }
        match self.menu.handle(input, MENU_TOP) {
            Some(Outcome::Chosen(command)) => return self.choose(command, world),
            Some(_) => return Answer::Nothing,
            None => {}
        }
        if let Some(command) = Circle::shortcut(input) {
            return self.choose(command, world);
        }
        match input.event {
            // The original closes an open report before anything else hears the key, and only the
            // toolbar's field still leaves the keyboard for it.
            Event::Key(Key::Escape) if world.report.is_some() => {
                world.report = None;
                self.tell(Part::Toolbar, input, world)
            }
            Event::Key(Key::F(1)) => self.choose(PLAYERS_GUIDE, world),
            Event::Key(Key::F(2)) => self.choose(TECHNOLOGY_BROWSER, world),
            Event::Key(Key::F(3)) => {
                let kind = world
                    .report
                    .map_or(reports::Kind::Planets, reports::Kind::next);
                self.choose(kind.command(), world)
            }
            Event::Key(Key::F(5)) => self.choose(RESEARCH_KEY, world),
            Event::Key(Key::F(4)) => self.choose(SHIP_DESIGN, world),
            Event::Key(Key::F(6)) => self.choose(BATTLE_PLANS, world),
            Event::Key(Key::F(7)) => self.choose(RELATIONS, world),
            Event::Key(Key::F(10)) => self.choose(SCORE, world),
            Event::Key(Key::Char('f')) if input.mods.ctrl => self.choose(FIND, world),
            Event::Tick => {
                if let Some(answer) = self.circle.tick(world) {
                    return answer;
                }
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

    /// What had the keyboard does not get it back: the keys are for the window itself then.
    fn left(&mut self) {
        self.menu.close();
        for part in Part::ALL {
            self.pane(part).blur();
        }
    }

    fn reply(&mut self, reply: Reply, world: &mut World) -> Answer {
        if let Some(answer) = self.circle.reply(&reply, world, &mut self.play) {
            return answer;
        }
        let Some(part) = self.asked.take() else {
            // The original fills the queue's list anew when the designer closes, and after
            // research only when that was changed.
            match self.chosen.take() {
                Some((FIND, _)) if reply == Reply::Ok => return self.point_out(world),
                Some((SHIP_DESIGN, _)) => self.command.queue_refilled(world, false),
                Some((RESEARCH | RESEARCH_KEY, before)) if before != researching(world) => {
                    self.command.queue_refilled(world, false);
                }
                _ => {}
            }
            self.play.reply(&reply, world);
            return Answer::Nothing;
        };
        self.asked = self.below.take();
        let answer = self.pane(part).reply(reply, world);
        if matches!(answer, Answer::Open(_)) {
            self.below = self.asked.replace(part);
        }
        answer
    }

    fn pointer(&self, at: Point, world: &World) -> Option<&'static str> {
        let view = &world.session.as_ref()?.view;
        let places = self.panes.places(view);
        let place = Point::new(at.x, at.y - TOP);
        if let Some(bar) = self.panes.pointer(place, view) {
            return Some(bar);
        }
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
