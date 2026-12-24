//! The bar with the buttons that say what the map shows.

use stars_formats::resources::Name;

use super::pane::Pane;
use crate::art::Art;
use crate::gfx::{Canvas, Font, Rect, Size, SCREEN};
use crate::input::Input;
use crate::view::{MapMode, View};
use crate::win::look::{arrow_button, Arrow, FACE, HILITE, SHADOW, TEXT};
use crate::win::Answer;
use crate::world::World;

/// What is on the bar, from left to right.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tool {
    Mode(MapMode),
    AddWaypoints,
    Coverage,
    /// The list with how well scanners are taken to work.
    CoveragePercent,
    Minefields,
    FleetPaths,
    PlanetNames,
    ShipCounts,
    IdleFleets,
    Designs,
    DesignsMenu,
    Classes,
    ClassesMenu,
    Zoom,
    Gap(i32),
}

const TOOLS: [Tool; 29] = [
    Tool::Mode(MapMode::Normal),
    Tool::Mode(MapMode::SurfaceMinerals),
    Tool::Mode(MapMode::Concentrations),
    Tool::Mode(MapMode::Value),
    Tool::Mode(MapMode::Population),
    Tool::Mode(MapMode::NoPlayers),
    Tool::Gap(6),
    Tool::AddWaypoints,
    Tool::Gap(6),
    Tool::Coverage,
    Tool::Gap(2),
    Tool::CoveragePercent,
    Tool::Gap(6),
    Tool::Minefields,
    Tool::Gap(6),
    Tool::FleetPaths,
    Tool::Gap(6),
    Tool::PlanetNames,
    Tool::ShipCounts,
    Tool::Gap(6),
    Tool::IdleFleets,
    Tool::Gap(6),
    Tool::Designs,
    Tool::DesignsMenu,
    Tool::Gap(6),
    Tool::Classes,
    Tool::ClassesMenu,
    Tool::Gap(6),
    Tool::Zoom,
];

/// The picture with the images of the buttons, 24 pixels wide each.
const IMAGES: u16 = 178;
const HEIGHT: i32 = 28;

impl Tool {
    const fn width(self) -> i32 {
        match self {
            Self::Gap(width) => width,
            Self::CoveragePercent => 60,
            Self::DesignsMenu | Self::ClassesMenu => 11,
            _ => 29,
        }
    }

    fn image(self) -> Option<i32> {
        let mode = |mode| MapMode::ALL.iter().position(|m| *m == mode);
        Some(match self {
            Self::Mode(m) => i32::try_from(mode(m)?).ok()?,
            Self::AddWaypoints => 6,
            Self::Coverage => 7,
            Self::Minefields => 8,
            Self::FleetPaths => 9,
            Self::PlanetNames => 11,
            Self::ShipCounts => 17,
            Self::IdleFleets => 10,
            Self::Designs => 12,
            Self::DesignsMenu => 13,
            Self::Classes => 14,
            Self::ClassesMenu => 15,
            Self::Zoom => 16,
            Self::CoveragePercent | Self::Gap(_) => return None,
        })
    }

    const fn is_down(self, view: &View) -> bool {
        match self {
            Self::Mode(mode) => view.mode as u8 == mode as u8,
            Self::AddWaypoints => view.add_waypoints,
            Self::Coverage => view.coverage,
            Self::Minefields => view.minefields == 0xf,
            Self::FleetPaths => view.fleet_paths,
            Self::PlanetNames => view.planet_names,
            Self::ShipCounts => view.ship_counts,
            Self::IdleFleets => view.idle_fleets,
            Self::Designs => view.filter_designs,
            Self::Classes => view.filter_classes,
            _ => false,
        }
    }
}

/// Where everything on the bar is.
fn places() -> impl Iterator<Item = (Tool, Rect)> {
    let mut left = 4;
    TOOLS.into_iter().map(move |tool| {
        let place = Rect::at(left, 4, tool.width(), HEIGHT);
        left = place.right;
        (tool, place)
    })
}

#[derive(Default)]
pub struct Toolbar;

impl Pane for Toolbar {
    fn draw(&mut self, canvas: &mut Canvas, _size: Size, world: &World) {
        if let Some(session) = &world.session {
            draw(canvas, &world.art, &session.view);
        }
    }

    fn handle(&mut self, _input: &Input, _size: Size, _world: &mut World) -> Answer {
        Answer::Nothing
    }
}

fn draw(canvas: &mut Canvas, art: &Art, view: &View) {
    canvas.fill(Rect::at(0, 0, SCREEN.width, 1), TEXT);
    canvas.fill(Rect::at(0, 35, SCREEN.width, 1), TEXT);
    for (tool, place) in places() {
        if tool == Tool::CoveragePercent {
            draw_percent(canvas, place, view);
        } else if let Some(image) = tool.image() {
            button(canvas, art, place, image, tool.is_down(view));
        }
    }
}

fn draw_percent(canvas: &mut Canvas, place: Rect, view: &View) {
    let font = Font::Arial8Bold;
    let field = Rect::at(
        place.left,
        place.top + 3,
        place.width() - 24,
        font.height() + 8,
    );
    canvas.fill(field, HILITE);
    canvas.frame(field, TEXT);
    let text = format!("{}%", view.coverage_percent);
    canvas.text(field.left + 3, field.top + 4, &text, font, TEXT);
    let arrow = Rect::at(place.right - 17, field.top, 17, field.height());
    arrow_button(canvas, arrow, Arrow::Drop, false, false);
}

fn button(canvas: &mut Canvas, art: &Art, place: Rect, image: i32, down: bool) {
    let Rect {
        left,
        top,
        right,
        bottom,
    } = place;
    let (light, dark) = if down {
        (SHADOW, HILITE)
    } else {
        (HILITE, SHADOW)
    };
    canvas.fill(place.grow(-1, -1), FACE);
    canvas.fill(Rect::new(left + 2, top, right - 2, top + 1), light);
    canvas.fill(Rect::new(left, top + 2, left + 1, bottom - 2), light);
    canvas.fill(Rect::at(left + 1, top + 1, 1, 1), light);
    canvas.fill(Rect::at(left + 1, bottom - 2, 1, 1), light);
    canvas.fill(Rect::new(left + 2, bottom - 1, right - 2, bottom), dark);
    canvas.fill(Rect::new(right - 1, top + 2, right, bottom - 2), dark);
    canvas.fill(Rect::at(right - 2, top + 1, 1, 1), dark);
    canvas.fill(Rect::at(right - 2, bottom - 2, 1, 1), dark);
    let width = if place.width() >= 24 { 24 } else { 7 };
    let shift = i32::from(down);
    let sheet = art.image(&Name::Id(IMAGES));
    let to = Rect::at(left + 2 + shift, top + 2 + shift, width, 23);
    canvas.image(&sheet, Rect::at(24 * image, 0, width, 23), to);
}
