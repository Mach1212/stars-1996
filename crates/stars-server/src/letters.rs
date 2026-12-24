//! What the emails say, and who gets them.

use stars_protocol::{Guest, Pace, Time};

use crate::hall::{Game, Hall, Mail, Person, Stage};
use crate::mail::Letter;

const MINUTE: Time = 60_000;
/// Someone who did something this recently is at the game and needs no email about it.
const HERE: Time = 10 * MINUTE;
/// The least time between two emails about new years of a game that was not opened in between.
const REMIND: Time = 12 * 60 * MINUTE;

const PLAYS: &str = "You get this because you play in this game.";

/// The letters about something that happened, one to each person who wants it.
pub fn write(hall: &mut Hall, mail: &Mail, site: &str, now: Time) -> Vec<Letter> {
    match mail {
        Mail::Invited { game, by, guest } => {
            invited(hall, game, by, guest, site).into_iter().collect()
        }
        Mail::Started { game } => {
            let text = |game: &Game| {
                vec![
                    format!("The game \"{}\" has started.", game.setup.name),
                    format!("Your people wait for orders. {}", pace(game)),
                ]
            };
            to_players(
                hall,
                game,
                site,
                "has started",
                "Play",
                |p| p.mail.games,
                text,
            )
        }
        Mail::NewYear { game } => {
            let away = hall.away_from(game, now, HERE, REMIND);
            let year = |game: &Game| match game.stage {
                Stage::Playing { year, .. } => 2400 + u32::from(year),
                _ => 2400,
            };
            let text = |game: &Game| {
                let year = year(game);
                vec![
                    format!("It is the year {year} in \"{}\".", game.setup.name),
                    pace(game),
                ]
            };
            let wants = |p: &Person| p.mail.turns && away.contains(&p.id);
            to_players(
                hall,
                game,
                site,
                "has a new turn",
                "Play the turn",
                wants,
                text,
            )
        }
        Mail::Ended { game } => {
            let winners = |game: &Game| {
                let Stage::Over { winners, .. } = &game.stage else {
                    return String::new();
                };
                let names: Vec<_> = winners
                    .iter()
                    .map(|seat| hall.sitter_name(game, *seat))
                    .collect();
                match names.as_slice() {
                    [] => "Nobody won it.".to_string(),
                    [name] => format!("{name} won it."),
                    names => format!("{} won it.", names.join(" and ")),
                }
            };
            let text = |game: &Game| {
                vec![
                    format!("The game \"{}\" is over.", game.setup.name),
                    winners(game),
                ]
            };
            to_players(
                hall,
                game,
                site,
                "is over",
                "Look at it",
                |p| p.mail.games,
                text,
            )
        }
    }
}

fn invited(hall: &Hall, game: &str, by: &str, guest: &Guest, site: &str) -> Option<Letter> {
    let game = hall.games.get(game)?;
    let by = &hall.people.get(by)?.name;
    let person = match guest {
        Guest::Person(id) => hall.people.get(id),
        Guest::Email(address) => {
            let with_it = |p: &&Person| p.email.as_ref() == Some(address);
            hall.people.values().find(with_it)
        }
    };
    if person.is_some_and(|p| !p.mail.invitations) {
        return None;
    }
    let to = match guest {
        Guest::Person(_) => person?.email.clone()?,
        Guest::Email(address) => address.clone(),
    };
    let mut text = vec![format!(
        "{by} invites you to \"{}\", a game of Stars!",
        game.setup.name
    )];
    if !game.setup.note.is_empty() {
        text.push(game.setup.note.clone());
    }
    text.push(format!("It has {} seats. {}", game.seats.len(), pace(game)));
    if person.is_none() {
        text.push("Stars! is a space strategy game of 1996, played in the browser.".into());
    }
    Some(Letter {
        to,
        subject: format!("{by} invites you to a game of Stars!"),
        text,
        button: ("Join the game", format!("{site}/join/{}", game.code)),
        because: "You get this because someone entered your address to invite you.",
        stop: person.map(|p| stop(site, p)),
    })
}

fn to_players(
    hall: &Hall,
    id: &str,
    site: &str,
    what: &str,
    button: &'static str,
    wants: impl Fn(&Person) -> bool,
    text: impl Fn(&Game) -> Vec<String>,
) -> Vec<Letter> {
    let Some(game) = hall.games.get(id) else {
        return Vec::new();
    };
    let people = game.people().filter_map(|id| hall.people.get(id));
    let letter = |person: &Person| {
        Some(Letter {
            to: person.email.clone()?,
            subject: format!("Stars!: \"{}\" {what}", game.setup.name),
            text: text(game),
            button: (button, format!("{site}/play/{id}")),
            because: PLAYS,
            stop: Some(stop(site, person)),
        })
    };
    people.filter(|p| wants(p)).filter_map(letter).collect()
}

fn stop(site: &str, person: &Person) -> String {
    format!("{site}/mail/stop/{}", person.mail_token)
}

fn pace(game: &Game) -> String {
    let Pace { minutes } = game.setup.pace;
    let Some(minutes) = minutes else {
        return "The next year comes when everyone is done.".into();
    };
    let time = match (minutes / (24 * 60), minutes / 60) {
        (0, 0) => plural(minutes, "minute"),
        (0, hours) => plural(hours, "hour"),
        (days, _) => plural(days, "day"),
    };
    format!("The next year comes when everyone is done, or after {time}.")
}

fn plural(count: u32, what: &str) -> String {
    let s = if count == 1 { "" } else { "s" };
    format!("{count} {what}{s}")
}
