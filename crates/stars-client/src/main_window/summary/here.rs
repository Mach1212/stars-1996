//! What else is at the place of what is selected, and going from one to the next.

use crate::game::Game;
use crate::view::{Command, Object, View};

/// Everything at one place: the planet, the fleets by their numbers, and the things in space.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Here {
    pub planet: Option<i16>,
    pub fleets: Vec<u16>,
    pub things: Vec<u16>,
}

impl Here {
    #[must_use]
    pub fn of(game: &Game, selected: Object) -> Self {
        let Some(at) = game.position_of(selected) else {
            return Self::default();
        };
        let fleets = game.state.fleets.iter().filter(|f| f.position == at);
        let mut fleets: Vec<u16> = fleets.map(stars_core::Fleet::word).collect();
        fleets.sort_unstable();
        let things = game.things().filter(|(_, place)| *place == at);
        Self {
            planet: game.planet_at(at),
            fleets,
            things: things.map(|(word, _)| word).collect(),
        }
    }

    #[must_use]
    pub fn has_others(&self) -> bool {
        usize::from(self.planet.is_some()) + self.fleets.len() + self.things.len() > 1
    }

    /// What comes after what is selected: the planet, then its fleets, then the things, and around.
    #[must_use]
    pub fn next(&self, selected: Object) -> Object {
        let planet = self.planet.map(Object::Planet);
        let fleet = self.fleets.first().copied().map(Object::Fleet);
        let thing = self.things.first().copied().map(Object::Thing);
        let after = |all: &[u16], word: u16| {
            let at = all.iter().position(|other| *other == word);
            at.and_then(|at| all.get(at + 1)).copied()
        };
        let found = match selected {
            Object::Thing(word) => {
                let next = after(&self.things, word).map(Object::Thing);
                next.or(planet).or(fleet).or(thing)
            }
            Object::Fleet(word) => {
                let next = after(&self.fleets, word).map(Object::Fleet);
                next.or(thing).or(planet).or(fleet)
            }
            Object::Planet(_) | Object::Space(_) => fleet.or(thing).or(planet),
        };
        found.unwrap_or(selected)
    }

    /// The lines of the menu of what is here, nothing standing for a line between them: the planet,
    /// the fleets and the things.
    #[must_use]
    pub fn choices(&self) -> Vec<Option<Object>> {
        let mut choices: Vec<Option<Object>> = self
            .planet
            .map(Object::Planet)
            .map(Some)
            .into_iter()
            .collect();
        if !self.fleets.is_empty() && !choices.is_empty() {
            choices.push(None);
        }
        choices.extend(self.fleets.iter().map(|word| Some(Object::Fleet(*word))));
        if !self.things.is_empty() && !choices.is_empty() {
            choices.push(None);
        }
        choices.extend(self.things.iter().map(|word| Some(Object::Thing(*word))));
        choices
    }
}

/// Selects something, and takes command of it when it is the player's own planet or fleet.
pub fn select(view: &mut View, game: &Game, object: Object) {
    view.selected = object;
    match object {
        Object::Planet(id) if game.planet(id).is_some_and(|planet| game.is_mine(planet)) => {
            view.take_command(Command::Planet(id));
        }
        Object::Fleet(word) if game.fleet(word).is_some_and(|f| f.owner == game.owner()) => {
            view.take_command(Command::Fleet(word));
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_goes_around_planet_fleets_and_things() {
        let here = Here {
            planet: Some(7),
            fleets: vec![3, 5],
            things: vec![0x2001],
        };
        let order = [
            Object::Planet(7),
            Object::Fleet(3),
            Object::Fleet(5),
            Object::Thing(0x2001),
            Object::Planet(7),
        ];
        for pair in order.windows(2) {
            assert_eq!(here.next(pair[0]), pair[1]);
        }
        assert!(here.has_others());
        let alone = Here {
            fleets: vec![3],
            ..Here::default()
        };
        assert_eq!(alone.next(Object::Fleet(3)), Object::Fleet(3));
        assert!(!alone.has_others());
    }

    #[test]
    fn its_menu_has_lines_between_the_kinds() {
        let here = Here {
            planet: Some(7),
            fleets: Vec::new(),
            things: vec![0x2001],
        };
        let menu = [Some(Object::Planet(7)), None, Some(Object::Thing(0x2001))];
        assert_eq!(here.choices(), menu);
    }
}
