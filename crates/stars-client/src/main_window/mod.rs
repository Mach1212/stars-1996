//! The window the game is played in.

mod layout;
mod toolbar;

use stars_formats::resources::window::MenuItem;

use self::layout::Panes;
use crate::dialogs::relations::RelationsDialog;
use crate::gfx::{Canvas, Rect, Size, SCREEN};
use crate::input::{Event, Input, Key};
use crate::win::desk::main_title;
use crate::win::look::FACE;
use crate::win::menu::{Item, MenuBar, Outcome};
use crate::win::{Answer, Frame, Window};
use crate::world::World;

/// Where the menu bar is, and where the panes begin below it.
const MENU_TOP: i32 = 19;
const TOP: i32 = MENU_TOP + MenuBar::HEIGHT;

pub struct MainWindow {
    menu: MenuBar,
    panes: Panes,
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
        }
    }

    /// Does what a line of the menu says, by its number in the original.
    fn choose(&mut self, command: u16, world: &mut World) -> Answer {
        let window: Option<Box<dyn Window>> = match command {
            0x7de | 0x7df => RelationsDialog::new(world).map(|w| Box::new(w) as _),
            _ => None,
        };
        window.map_or(Answer::Nothing, Answer::Open)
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
        canvas.fill(Rect::at(0, 0, SCREEN.width, SCREEN.height), FACE);
        main_title(canvas, &self.title(world), true);
        self.menu.draw(canvas, MENU_TOP);
        if let Some(session) = &world.session {
            let panes = self.panes.places(&session.view);
            canvas.within(Rect::new(0, TOP, SCREEN.width, SCREEN.height), |canvas| {
                self.panes.draw_borders(canvas, &session.view);
                if let Some(area) = panes.toolbar {
                    canvas.within(area, |canvas| {
                        toolbar::draw(canvas, &world.art, &session.view)
                    });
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
        match input.event {
            Event::Key(Key::F(7)) => self.choose(0x7de, world),
            _ => Answer::Nothing,
        }
    }
}
