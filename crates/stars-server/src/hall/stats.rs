//! How many people and games there are, for whoever runs the server.

use serde::Serialize;
use stars_protocol::Time;

use super::{Game, Hall, Stage};

const DAY: Time = 24 * 60 * 60 * 1000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Stats {
    pub people: People,
    pub games: Games,
    /// Years generated within a day, as far back as this server runs.
    pub years_today: usize,
    /// The games that are played, those with the newest year first.
    pub playing: Vec<Played>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct People {
    pub all: usize,
    pub online: usize,
    /// Who did something within a day, a week and thirty days.
    pub active_day: usize,
    pub active_week: usize,
    pub active_month: usize,
    /// Who came for the first time within a week.
    pub new_week: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Games {
    pub forming: usize,
    pub playing: usize,
    pub over: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Played {
    pub name: String,
    /// Such as 2437.
    pub year: u32,
    /// When it began, in milliseconds since 1970.
    pub since: Time,
    pub people: usize,
    pub computers: usize,
    /// How many people's orders are missing.
    pub waits_for: usize,
}

impl Hall {
    pub fn stats(&self, now: Time) -> Stats {
        let seen = |days| {
            self.people
                .values()
                .filter(move |p| p.seen + days * DAY > now)
        };
        let count = |fits: fn(&Stage) -> bool| {
            let games = self.games.values();
            games.filter(|game| fits(&game.stage)).count()
        };
        let mut playing: Vec<Played> = self.games.values().filter_map(played).collect();
        playing.sort_by_key(|game| std::cmp::Reverse(game.since));
        Stats {
            people: People {
                all: self.people.len(),
                online: self.online.len(),
                active_day: seen(1).count(),
                active_week: seen(7).count(),
                active_month: seen(30).count(),
                new_week: self
                    .people
                    .values()
                    .filter(|p| p.made + 7 * DAY > now)
                    .count(),
            },
            games: Games {
                forming: count(|stage| *stage == Stage::Forming),
                playing: count(|stage| matches!(stage, Stage::Playing { .. })),
                over: count(|stage| matches!(stage, Stage::Over { .. })),
            },
            years_today: self.years.iter().filter(|at| **at + DAY > now).count(),
            playing,
        }
    }

    /// Remembers that a year was generated.
    pub(super) fn count_year(&mut self, now: Time) {
        self.years.retain(|at| at + DAY > now);
        self.years.push(now);
    }
}

fn played(game: &Game) -> Option<Played> {
    let Stage::Playing { year, since } = game.stage else {
        return None;
    };
    let people = game.people().count();
    Some(Played {
        name: game.setup.name.clone(),
        year: 2400 + u32::from(year),
        since,
        people,
        computers: game.seats.len() - people,
        waits_for: game.waits_for().count(),
    })
}
