//! Games: who may do what with them, and how their years go on.

use std::collections::BTreeSet;

use stars_protocol::{Access, Answer, Bytes, Computer, Guest, Id, Pace, Setup, Time};

use super::{
    random_word, refuse, Game, Hall, Made, Mail, Outcome, Refusal, Seat, Sitter, Stage, Work,
};

const MOST_SEATS: usize = 16;
const MOST_GAMES: usize = 20;
/// How many kinds of computer players there are.
const KINDS: u8 = 6;
const STRANGERS_A_DAY: u32 = 20;
const MINUTE: Time = 60_000;
const DAY: Time = 24 * 60 * MINUTE;
/// The shortest and the longest time a year may be given, in minutes.
const PACES: std::ops::RangeInclusive<u32> = 1..=60 * 24 * 14;

impl Hall {
    fn game(&mut self, id: &str) -> Result<&mut Game, Refusal> {
        let game = self.games.get_mut(id);
        game.ok_or_else(|| Refusal("There is no such game.".to_string()))
    }

    /// A game of someone who made it.
    fn made_by(&mut self, who: &str, id: &str) -> Result<&mut Game, Refusal> {
        let game = self.game(id)?;
        if game.maker != who {
            return refuse("Only whoever made the game can do that.");
        }
        Ok(game)
    }

    /// The same, while people still join it.
    fn forming(&mut self, who: &str, id: &str) -> Result<&mut Game, Refusal> {
        let busy = self.is_busy(id);
        let game = self.made_by(who, id)?;
        if game.stage != Stage::Forming || busy {
            return refuse("The game has started already.");
        }
        Ok(game)
    }

    pub(super) fn create_game(
        &mut self,
        who: &str,
        setup: Setup,
        now: Time,
    ) -> Result<Outcome, Refusal> {
        let setup = checked(setup)?;
        let going = |g: &&Game| g.maker == who && !matches!(g.stage, Stage::Over { .. });
        if self.games.values().filter(going).count() >= MOST_GAMES {
            return refuse("You have made too many games that are not over yet.");
        }
        let id = random_word(10);
        let game = Game {
            id: id.clone(),
            seats: vec![Seat::default(); setup.seats],
            setup,
            maker: who.to_string(),
            stage: Stage::Forming,
            code: random_word(12),
            invited: BTreeSet::new(),
            made: now,
            years: Vec::new(),
        };
        self.games.insert(id.clone(), game);
        self.answer_with_game(who, &id, vec![Work::KeepGame(id.clone())])
    }

    fn answer_with_game(&self, who: &str, id: &str, work: Vec<Work>) -> Result<Outcome, Refusal> {
        let game = self
            .games
            .get(id)
            .ok_or_else(|| Refusal("There is no such game.".to_string()))?;
        Ok(Outcome {
            answer: Answer::Game(Box::new(self.game_for(who, game))),
            work,
        })
    }

    pub(super) fn change_game(
        &mut self,
        who: &str,
        id: &str,
        setup: Setup,
    ) -> Result<Outcome, Refusal> {
        let setup = checked(setup)?;
        let game = self.forming(who, id)?;
        while game.seats.len() > setup.seats {
            let Some(free) = game.seats.iter().rposition(|s| s.sitter == Sitter::Free) else {
                return refuse("More seats are taken than that.");
            };
            game.seats.remove(free);
        }
        game.seats.resize(setup.seats, Seat::default());
        game.setup = setup;
        Outcome::done([Work::KeepGame(id.to_string())])
    }

    pub(super) fn delete_game(&mut self, who: &str, id: &str) -> Result<Outcome, Refusal> {
        let game = self.made_by(who, id)?;
        if matches!(game.stage, Stage::Playing { .. }) {
            return refuse("End the game before you delete it.");
        }
        self.games.remove(id);
        Outcome::done([Work::Forget(id.to_string())])
    }

    pub(super) fn invite(
        &mut self,
        who: &str,
        id: &str,
        guest: Guest,
        now: Time,
    ) -> Result<Outcome, Refusal> {
        self.forming(who, id)?;
        let guest = match guest {
            Guest::Person(person) if self.people.contains_key(&person) => {
                if !self.are_friends(who, &person) {
                    return refuse("You can invite friends, or anyone by email.");
                }
                Guest::Person(person)
            }
            Guest::Person(_) => return refuse("There is no such person."),
            Guest::Email(address) => {
                let address = address.trim().to_lowercase();
                if !is_address(&address) {
                    return refuse("That is not an email address.");
                }
                Guest::Email(address)
            }
        };
        let game = self.game(id)?;
        if game.invited.contains(&guest) {
            return refuse("They are invited already.");
        }
        if matches!(&guest, Guest::Email(_)) && !self.may_write_to_strangers(who, now) {
            return refuse(
                "You have invited many people by email today. Send them the link instead.",
            );
        }
        self.game(id)?.invited.insert(guest.clone());
        let mail = Mail::Invited {
            game: id.to_string(),
            by: who.to_string(),
            guest,
        };
        Outcome::done([Work::KeepGame(id.to_string()), Work::Mail(mail)])
    }

    fn may_write_to_strangers(&mut self, who: &str, now: Time) -> bool {
        if self.strangers.0 != now / DAY {
            self.strangers = (now / DAY, Default::default());
        }
        let sent = self.strangers.1.entry(who.to_string()).or_default();
        *sent += 1;
        *sent <= STRANGERS_A_DAY
    }

    pub(super) fn take_back(
        &mut self,
        who: &str,
        id: &str,
        guest: &Guest,
    ) -> Result<Outcome, Refusal> {
        self.forming(who, id)?.invited.remove(guest);
        Outcome::done([Work::KeepGame(id.to_string())])
    }

    pub(super) fn set_seat(
        &mut self,
        who: &str,
        id: &str,
        seat: usize,
        computer: Option<Computer>,
    ) -> Result<Outcome, Refusal> {
        if computer.is_some_and(|c| c.kind.is_some_and(|k| k >= KINDS) || c.strength > 3) {
            return refuse("There is no such computer player.");
        }
        let forming = self.forming(who, id).is_ok();
        let game = self.made_by(who, id)?;
        let Some(at) = game.seats.get_mut(seat) else {
            return refuse("There is no such seat.");
        };
        match (computer, forming) {
            (None, true) => at.sitter = Sitter::Free,
            (Some(computer), true) => at.sitter = Sitter::Computer(computer),
            (Some(computer), false) if matches!(at.sitter, Sitter::Person { .. }) => {
                at.take_over(computer);
            }
            _ => return refuse("The game has started already."),
        }
        let mut work = vec![Work::KeepGame(id.to_string())];
        work.extend(self.next_year_if_done(id));
        Outcome::done(work)
    }

    pub(super) fn start_game(&mut self, who: &str, id: &str) -> Result<Outcome, Refusal> {
        let game = self.forming(who, id)?;
        let taken = game.seats.iter().filter(|s| s.sitter != Sitter::Free);
        if taken.count() < 2 {
            return refuse("A game needs at least two players.");
        }
        if !game.people().any(|_| true) {
            return refuse("Somebody has to play.");
        }
        game.seats.retain(|s| s.sitter != Sitter::Free);
        for seat in &mut game.seats {
            if let Sitter::Computer(computer) = &mut seat.sitter {
                *computer = settled(*computer);
            }
        }
        if !self.busy.insert(id.to_string()) {
            return refuse("The game is starting already.");
        }
        Outcome::done([Work::Create(id.to_string())])
    }

    pub(super) fn look_up(&mut self, who: &str, code: &str) -> Result<Outcome, Refusal> {
        let code = code.trim().to_lowercase();
        let Some(game) = self.games.values_mut().find(|g| g.code == code) else {
            return refuse("No game has that code.");
        };
        let id = game.id.clone();
        let mut work = Vec::new();
        if game.stage == Stage::Forming && game.seat_of(who).is_none() && game.maker != who {
            game.invited.insert(Guest::Person(who.to_string()));
            work.push(Work::KeepGame(id.clone()));
        }
        self.answer_with_game(who, &id, work)
    }

    pub(super) fn join(&mut self, who: &str, id: &str, race: Bytes) -> Result<Outcome, Refusal> {
        let may = self
            .games
            .get(id)
            .is_some_and(|game| self.may_join(who, game));
        if !may {
            return refuse("There is no such game.");
        }
        let email = self.people.get(who).and_then(|p| p.email.clone());
        let busy = self.is_busy(id);
        let game = self.game(id)?;
        if game.stage != Stage::Forming || busy {
            return refuse("The game has started already.");
        }
        let mine = game.seat_of(who);
        let free = || game.seats.iter().position(|s| s.sitter == Sitter::Free);
        let Some(seat) = mine.or_else(free) else {
            return refuse("All seats are taken.");
        };
        game.seats[seat].sitter = Sitter::Person {
            id: who.to_string(),
            race,
        };
        game.uninvite(who, email.as_deref());
        Outcome::done([Work::KeepGame(id.to_string())])
    }

    pub(super) fn decline(&mut self, who: &str, id: &str) -> Result<Outcome, Refusal> {
        let email = self.people.get(who).and_then(|p| p.email.clone());
        self.game(id)?.uninvite(who, email.as_deref());
        Outcome::done([Work::KeepGame(id.to_string())])
    }

    pub(super) fn leave(&mut self, who: &str, id: &str) -> Result<Outcome, Refusal> {
        let busy = self.is_busy(id);
        let game = self.game(id)?;
        let Some(seat) = game.seat_of(who) else {
            return refuse("You are not in that game.");
        };
        match game.stage {
            Stage::Forming if busy => {
                return refuse("The game is starting. Try again in a moment.")
            }
            Stage::Forming => game.seats[seat].sitter = Sitter::Free,
            Stage::Playing { .. } => game.seats[seat].take_over(Computer {
                kind: None,
                strength: 1,
            }),
            Stage::Over { .. } => game.seats[seat].put_away = true,
        }
        if game.stage != Stage::Forming && game.maker == who {
            let next = game.people().find(|other| game.is_played_by(other));
            if let Some(next) = next.map(str::to_string) {
                game.maker = next;
            }
        }
        let mut work = vec![Work::KeepGame(id.to_string())];
        work.extend(self.next_year_if_done(id));
        Outcome::done(work)
    }

    pub(super) fn generate_now(&mut self, who: &str, id: &str) -> Result<Outcome, Refusal> {
        let game = self.made_by(who, id)?;
        if !matches!(game.stage, Stage::Playing { .. }) {
            return refuse("The game is not running.");
        }
        if !self.busy.insert(id.to_string()) {
            return refuse("The year is being generated already.");
        }
        Outcome::done([Work::Generate(id.to_string())])
    }

    pub(super) fn set_pace(&mut self, who: &str, id: &str, pace: Pace) -> Result<Outcome, Refusal> {
        check_pace(pace)?;
        self.made_by(who, id)?.setup.pace = pace;
        Outcome::done([Work::KeepGame(id.to_string())])
    }

    pub(super) fn end_game(&mut self, who: &str, id: &str) -> Result<Outcome, Refusal> {
        let game = self.made_by(who, id)?;
        let Stage::Playing { year, .. } = game.stage else {
            return refuse("The game is not running.");
        };
        game.stage = Stage::Over {
            year,
            winners: Vec::new(),
        };
        let mail = Mail::Ended {
            game: id.to_string(),
        };
        Outcome::done([Work::KeepGame(id.to_string()), Work::Mail(mail)])
    }

    pub(super) fn play_on(&mut self, who: &str, id: &str, now: Time) -> Result<Outcome, Refusal> {
        let game = self.made_by(who, id)?;
        let Stage::Over { year, .. } = game.stage else {
            return refuse("The game is not over.");
        };
        if !game.anyone_plays() {
            return refuse("Nobody is left to play it.");
        }
        for seat in game.seats.iter_mut().filter(|seat| seat.put_away) {
            seat.put_away = false;
            seat.take_over(Computer {
                kind: None,
                strength: 1,
            });
        }
        game.stage = Stage::Playing { year, since: now };
        Outcome::done([Work::KeepGame(id.to_string())])
    }

    /// Whether someone may take a seat in a game that is forming.
    fn may_join(&self, who: &str, game: &Game) -> bool {
        self.may_see(who, game) || self.is_invited(who, game)
    }

    pub(super) fn is_invited(&self, who: &str, game: &Game) -> bool {
        let email = self.people.get(who).and_then(|p| p.email.clone());
        game.invited.contains(&Guest::Person(who.to_string()))
            || email.is_some_and(|email| game.invited.contains(&Guest::Email(email)))
    }

    /// Whether someone sees a game without being invited.
    pub(super) fn may_see(&self, who: &str, game: &Game) -> bool {
        game.maker == who
            || game.seat_of(who).is_some()
            || match game.setup.access {
                Access::Public => true,
                Access::Friends => self.is_of_friends(who, game),
                Access::Invited => false,
            }
    }

    /// Whether a friend plays in a game or made it.
    pub(super) fn is_of_friends(&self, who: &str, game: &Game) -> bool {
        let mut inside = game.people().chain([game.maker.as_str()]);
        inside.any(|other| self.are_friends(who, other))
    }

    /// The seat of someone who plays a year of a game now, for their files.
    pub fn seat(&self, who: &str, id: &str) -> Result<(usize, u16), Refusal> {
        let game = self.games.get(id);
        let seat = game.and_then(|game| Some((game.seat_of(who)?, &game.stage)));
        match seat {
            None => refuse("You are not in that game."),
            Some((_, Stage::Forming)) => refuse("The game has not started yet."),
            Some((seat, Stage::Playing { year, .. } | Stage::Over { year, .. })) => {
                Ok((seat, *year))
            }
        }
    }

    /// Whether orders for a year can still come in.
    pub fn takes_orders(&self, id: &str, year: u16) -> Result<(), Refusal> {
        let stage = self.games.get(id).map(|game| &game.stage);
        match stage {
            Some(Stage::Playing { year: now, .. }) if *now != year => {
                refuse("That year is over. Open the new turn.")
            }
            Some(Stage::Playing { .. }) if self.busy.contains(id) => {
                refuse("The year is being generated already.")
            }
            Some(Stage::Playing { .. }) => Ok(()),
            _ => refuse("The game is not running."),
        }
    }

    /// Someone's orders for the year are kept.
    pub fn orders_kept(&mut self, id: &str, seat: usize, done: bool) -> Vec<Work> {
        let Some(at) = self
            .games
            .get_mut(id)
            .and_then(|game| game.seats.get_mut(seat))
        else {
            return Vec::new();
        };
        if at.done == done {
            return Vec::new();
        }
        at.done = done;
        let mut work = vec![Work::KeepGame(id.to_string())];
        work.extend(self.next_year_if_done(id));
        work
    }

    fn next_year_if_done(&mut self, id: &str) -> Option<Work> {
        let ready = self.games.get(id)?.is_ready();
        (ready && self.busy.insert(id.to_string())).then(|| Work::Generate(id.to_string()))
    }

    /// The games whose time for the year is up, and those whose year could not be made before.
    pub fn due(&mut self, now: Time) -> Vec<Work> {
        self.resting.retain(|_, until| *until > now);
        let rests = |id: &str| self.busy.contains(id) || self.resting.contains_key(id);
        let ready = |g: &Game| g.due().is_some_and(|due| due <= now) || g.is_ready();
        let due = self.games.values().filter(|g| ready(g) && !rests(&g.id));
        let ids: Vec<_> = due.map(|g| g.id.clone()).collect();
        self.busy.extend(ids.iter().cloned());
        ids.into_iter().map(Work::Generate).collect()
    }

    pub(super) fn is_busy(&self, id: &str) -> bool {
        self.busy.contains(id)
    }

    /// The universe or a year is made and stored.
    pub fn year_made(&mut self, id: &str, made: &Made, now: Time) -> Vec<Work> {
        self.busy.remove(id);
        let Some(game) = self.games.get_mut(id) else {
            return Vec::new();
        };
        let first = game.stage == Stage::Forming;
        if !first {
            game.years.retain(|at| at + DAY > now);
            game.years.push(now);
        }
        game.invited.clear();
        for (i, seat) in game.seats.iter_mut().enumerate() {
            seat.done = false;
            seat.dead = made.dead.contains(&i);
        }
        let over = !made.winners.is_empty() || !game.anyone_plays();
        game.stage = if over {
            Stage::Over {
                year: made.year,
                winners: made.winners.clone(),
            }
        } else {
            Stage::Playing {
                year: made.year,
                since: now,
            }
        };
        let game = id.to_string();
        let mail = match (over, first) {
            (true, _) => Mail::Ended { game },
            (false, true) => Mail::Started { game },
            (false, false) => Mail::NewYear { game },
        };
        vec![Work::KeepGame(id.to_string()), Work::Mail(mail)]
    }

    /// The engine could not make the universe or the year. It is left alone for a while.
    pub fn year_failed(&mut self, id: &str, until: Time) {
        self.busy.remove(id);
        self.resting.insert(id.to_string(), until);
    }

    /// Someone looks at their turn.
    pub fn opened(&mut self, id: &str, seat: usize) {
        let seat = self
            .games
            .get_mut(id)
            .and_then(|game| game.seats.get_mut(seat));
        if let Some(seat) = seat {
            seat.told = None;
        }
    }

    /// The people in a game who are not at it now, and who were not told of a new year since `remind`
    /// ago without opening it.
    pub fn away_from(&mut self, id: &str, now: Time, here: Time, remind: Time) -> Vec<Id> {
        let (people, online) = (&self.people, &self.online);
        let is_here = |id: &str| {
            let seen = people.get(id).map_or(0, |person| person.seen);
            online.contains_key(id) && seen + here > now
        };
        let mut away = Vec::new();
        for seat in self
            .games
            .get_mut(id)
            .map_or(&mut [][..], |game| &mut game.seats)
        {
            let Sitter::Person { id, .. } = &seat.sitter else {
                continue;
            };
            let told = seat.told.is_some_and(|told| told + remind > now);
            if !seat.dead && !told && !is_here(id) {
                seat.told = Some(now);
                away.push(id.clone());
            }
        }
        away
    }

    /// Who sits in a seat, by the name of the person or as a computer player.
    pub fn sitter_name(&self, game: &Game, seat: usize) -> String {
        match game.seats.get(seat).map(|seat| &seat.sitter) {
            Some(Sitter::Person { id, .. }) => self.seen_as(id).name,
            _ => format!("Computer player {}", seat + 1),
        }
    }
}

impl Game {
    pub fn seat_of(&self, who: &str) -> Option<usize> {
        let theirs = |s: &Seat| matches!(&s.sitter, Sitter::Person { id, .. } if id == who);
        self.seats.iter().position(theirs)
    }

    /// Whether it is one of a person's games: one they sit in and did not put away.
    pub fn is_played_by(&self, who: &str) -> bool {
        let seat = self.seat_of(who).map(|seat| &self.seats[seat]);
        seat.is_some_and(|seat| !seat.put_away)
    }

    /// The ids of the people in it.
    pub fn people(&self) -> impl Iterator<Item = &str> {
        self.seats.iter().filter_map(|seat| match &seat.sitter {
            Sitter::Person { id, .. } => Some(id.as_str()),
            _ => None,
        })
    }

    /// The people whose orders for the year are still missing.
    pub fn waits_for(&self) -> impl Iterator<Item = &str> {
        self.seats.iter().filter_map(|seat| match &seat.sitter {
            Sitter::Person { id, .. } if !seat.done && !seat.dead => Some(id.as_str()),
            _ => None,
        })
    }

    /// Whether everyone is done for the year.
    fn is_ready(&self) -> bool {
        matches!(self.stage, Stage::Playing { .. }) && self.waits_for().next().is_none()
    }

    fn anyone_plays(&self) -> bool {
        let plays = |s: &Seat| matches!(s.sitter, Sitter::Person { .. }) && !s.dead && !s.put_away;
        self.seats.iter().any(plays)
    }

    pub fn due(&self) -> Option<Time> {
        let Stage::Playing { since, .. } = self.stage else {
            return None;
        };
        let minutes = Time::from(self.setup.pace.minutes?);
        Some(since + minutes * MINUTE)
    }

    fn uninvite(&mut self, who: &str, email: Option<&str>) {
        self.invited.retain(|guest| match guest {
            Guest::Person(id) => id != who,
            Guest::Email(address) => Some(address.as_str()) != email,
        });
    }
}

impl Seat {
    /// A computer player goes on for the person who sat here.
    fn take_over(&mut self, computer: Computer) {
        self.sitter = Sitter::Computer(settled(computer));
        self.taken_over = true;
    }
}

/// A computer player of a certain kind.
fn settled(computer: Computer) -> Computer {
    let kind = computer
        .kind
        .unwrap_or_else(|| rand::random_range(0..KINDS));
    Computer {
        kind: Some(kind),
        ..computer
    }
}

fn check_pace(pace: Pace) -> Result<(), Refusal> {
    if pace
        .minutes
        .is_some_and(|minutes| !PACES.contains(&minutes))
    {
        return refuse("A year takes from one minute to two weeks.");
    }
    Ok(())
}

fn checked(mut setup: Setup) -> Result<Setup, Refusal> {
    setup.name = setup.name.trim().to_string();
    setup.note = setup.note.trim().to_string();
    // The original keeps the name of a game in 32 bytes.
    if setup.name.is_empty() || setup.name.len() > 31 || !setup.name.is_ascii() {
        return refuse("A game needs a name of up to 31 plain letters.");
    }
    if setup.note.chars().count() > 200 {
        return refuse("The description is too long.");
    }
    if !(2..=MOST_SEATS).contains(&setup.seats) {
        return refuse("A game has 2 to 16 players.");
    }
    let universe = &setup.universe;
    if universe.size > 4 || universe.density > 3 || universe.distance > 3 {
        return refuse("There is no such universe.");
    }
    check_pace(setup.pace)?;
    Ok(setup)
}

fn is_address(text: &str) -> bool {
    let plain = |c: char| c.is_ascii_graphic() && !"<>(),;:\\\"[]".contains(c);
    text.len() <= 254
        && text.chars().all(plain)
        && text.split_once('@').is_some_and(|(name, host)| {
            !name.is_empty() && host.contains('.') && !host.contains('@') && !host.ends_with('.')
        })
}
