//! What the Multiplayer windows say of a game.

use stars_core::newgame::{Density, Size, StartDistance};
use stars_protocol::{Access, Computer, Game, Pace, Sitter, Stage, Universe};

/// The computer players by their kinds and strengths, as the original names them.
pub const KINDS: [&str; 6] = [
    "Robotoids",
    "Turindrones",
    "Automitrons",
    "Rototills",
    "Cybertrons",
    "Macinti",
];
pub const STRENGTHS: [&str; 4] = ["Easy", "Standard", "Tough", "Expert"];

/// How long a year takes at most, in minutes.
pub const PACES: [(Option<u32>, &str); 9] = [
    (None, "when everyone is done"),
    (Some(5), "every 5 minutes"),
    (Some(15), "every 15 minutes"),
    (Some(60), "every hour"),
    (Some(12 * 60), "twice a day"),
    (Some(24 * 60), "every day"),
    (Some(2 * 24 * 60), "every 2 days"),
    (Some(3 * 24 * 60), "every 3 days"),
    (Some(7 * 24 * 60), "every week"),
];

pub fn year(game: &Game) -> String {
    match game.stage {
        Stage::Forming => "forming".into(),
        Stage::Playing { year, .. } | Stage::Over { year, .. } => {
            (2400 + u32::from(year)).to_string()
        }
    }
}

pub fn seats(game: &Game) -> String {
    let taken = game.seats.iter().filter(|seat| seat.sitter != Sitter::Free);
    format!("{}/{}", taken.count(), game.seats.len())
}

/// What a game waits for. `mine` says that the player is in it.
pub fn state(game: &Game, mine: bool) -> String {
    let waits = |seat: &&stars_protocol::Seat| {
        matches!(seat.sitter, Sitter::Person(_)) && !seat.done && !seat.dead
    };
    match &game.stage {
        Stage::Forming if game.seats.iter().any(|s| s.sitter == Sitter::Free) => {
            "seats free".into()
        }
        Stage::Forming => "full".into(),
        Stage::Playing { busy: true, .. } => "generating...".into(),
        Stage::Playing { .. } => {
            let missing = game.seats.iter().filter(waits).count();
            match (mine, missing) {
                (true, 1) => "waits for 1".into(),
                (true, n) => format!("waits for {n}"),
                (false, _) => "playing".into(),
            }
        }
        Stage::Over { .. } => "over".into(),
    }
}

pub fn pace(pace: Pace) -> String {
    let known = PACES.iter().find(|(minutes, _)| *minutes == pace.minutes);
    match (known, pace.minutes) {
        (Some((None, text)), _) => format!("A new year {text}."),
        (Some((_, text)), _) => format!("A new year {text}, or sooner when everyone is done."),
        (None, minutes) => format!("A new year every {} minutes.", minutes.unwrap_or(0)),
    }
}

pub fn universe(universe: &Universe) -> String {
    let at = |n: u8| usize::from(n);
    let size = Size::ALL.get(at(universe.size)).map_or("", |s| s.name());
    let density = Density::ALL
        .get(at(universe.density))
        .map_or("", |d| d.name());
    let distance = StartDistance::ALL
        .get(at(universe.distance))
        .map_or("", |d| d.name());
    let marks = [
        (universe.max_minerals, "unlimited minerals"),
        (universe.slow_tech, "slower tech advances"),
        (universe.accelerated, "accelerated play"),
        (universe.no_random_events, "no random events"),
        (universe.computers_allied, "computer players form alliances"),
        (universe.public_scores, "public scores"),
        (universe.clumping, "galaxy clumping"),
    ];
    let mut text = format!(
        "{size} universe, {} density, {} positions",
        density.to_lowercase(),
        distance.to_lowercase()
    );
    for (_, mark) in marks.iter().filter(|(on, _)| *on) {
        text += &format!(", {mark}");
    }
    text + "."
}

pub fn details(game: &Game) -> Vec<String> {
    let access = match game.setup.access {
        Access::Public => "Anyone may join.",
        Access::Friends => "Friends may join.",
        Access::Invited => "Only those who are invited may join.",
    };
    let mut lines = Vec::new();
    if !game.setup.note.is_empty() {
        lines.push(game.setup.note.clone());
    }
    lines.push(universe(&game.setup.universe));
    lines.push(pace(game.setup.pace));
    match &game.stage {
        Stage::Forming => lines.push(access.into()),
        Stage::Over { winners, .. } if winners.is_empty() => lines.push("Nobody won.".into()),
        Stage::Over { winners, .. } => {
            let names: Vec<_> = winners.iter().map(|seat| sitter(game, *seat)).collect();
            lines.push(format!("{} won.", names.join(" and ")));
        }
        Stage::Playing { .. } => {}
    }
    lines
}

/// Who sits in a seat.
pub fn sitter(game: &Game, seat: usize) -> String {
    match game.seats.get(seat).map(|seat| &seat.sitter) {
        Some(Sitter::Person(person)) => person.name.clone(),
        Some(Sitter::Computer(c)) => computer(*c),
        Some(Sitter::Free) | None => "free".into(),
    }
}

pub fn computer(Computer { kind, strength }: Computer) -> String {
    let kind = kind.and_then(|kind| KINDS.get(usize::from(kind)));
    let strength = STRENGTHS.get(usize::from(strength)).unwrap_or(&"");
    format!("{} ({strength})", kind.unwrap_or(&"Computer player"))
}

/// The same with how far they are.
pub fn seat(game: &Game, seat: usize) -> String {
    let name = sitter(game, seat);
    let Some(at) = game.seats.get(seat) else {
        return name;
    };
    let playing = matches!(game.stage, Stage::Playing { .. });
    match (&at.sitter, at.dead, at.done && playing) {
        (_, true, _) => format!("{name}, dead"),
        (Sitter::Person(_), _, true) => format!("{name}, done"),
        _ => name,
    }
}

/// What an empty list of games says.
pub fn nothing(shelf: Option<usize>) -> &'static str {
    const TEXTS: [&str; 4] = [
        "You are in no game. Join a public one, or make a new game.",
        "Nobody has invited you.",
        "There are no public games right now. Make one!",
        "Your friends are in no other games.",
    ];
    shelf.and_then(|shelf| TEXTS.get(shelf)).unwrap_or(&"")
}
