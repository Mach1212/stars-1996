//! The people and games of the server, and what each person may do with them. Nothing here waits for
//! anything: what has to be stored, sent or generated comes out as [`Work`].

mod games;
mod lobby;
mod people;
mod stats;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use stars_protocol::{Answer, Ask, Bytes, Computer, Guest, Id, MailChoices, Setup, Time};

/// Why something is not done, in words for the player.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct Refusal(pub String);

pub fn refuse<T>(why: &str) -> Result<T, Refusal> {
    Err(Refusal(why.to_string()))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Person {
    /// Clerk's id.
    pub id: Id,
    /// Empty until they chose one.
    pub name: String,
    pub email: Option<String>,
    pub mail: MailChoices,
    /// What the link that ends all email to them has in it.
    pub mail_token: String,
    /// The hash of their key for programs.
    pub key: Option<String>,
    pub made: Time,
    pub seen: Time,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Game {
    pub id: Id,
    pub setup: Setup,
    pub maker: Id,
    pub seats: Vec<Seat>,
    pub stage: Stage,
    pub code: String,
    pub invited: BTreeSet<Guest>,
    pub made: Time,
    /// When its years of the last day were generated.
    #[serde(default)]
    pub years: Vec<Time>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Seat {
    pub sitter: Sitter,
    pub done: bool,
    pub dead: bool,
    /// Whether a computer player goes on here for a person who left.
    pub taken_over: bool,
    /// When an email last said that there is a new year, unless it was opened since.
    pub told: Option<Time>,
    /// Whether the person no longer wants to see the game, which is over.
    pub put_away: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sitter {
    #[default]
    Free,
    Person {
        id: Id,
        race: Bytes,
    },
    Computer(Computer),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Forming,
    Playing {
        year: u16,
        /// When the year began.
        since: Time,
    },
    Over {
        year: u16,
        winners: Vec<usize>,
    },
}

/// What has to be done because of something a person asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Work {
    KeepPerson(Id),
    KeepGame(Id),
    KeepBond(Id, Id),
    /// Everything of a game goes.
    Forget(Id),
    /// Makes the universe of a game that starts.
    Create(Id),
    /// Generates the next year of a game.
    Generate(Id),
    Mail(Mail),
}

/// An email to write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mail {
    Invited {
        game: Id,
        by: Id,
        guest: Guest,
    },
    Started {
        game: Id,
    },
    /// To everyone in the game who does not have it open.
    NewYear {
        game: Id,
    },
    Ended {
        game: Id,
    },
}

/// What the answer to an ask is, and what comes of it.
#[derive(Debug, PartialEq)]
pub struct Outcome {
    pub answer: Answer,
    pub work: Vec<Work>,
}

impl Outcome {
    fn done(work: impl IntoIterator<Item = Work>) -> Result<Self, Refusal> {
        Ok(Self {
            answer: Answer::Done,
            work: work.into_iter().collect(),
        })
    }
}

/// What the engine says of a year it made.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Made {
    pub year: u16,
    /// Seats whose race is gone.
    pub dead: Vec<usize>,
    /// Seats the engine declared winners.
    pub winners: Vec<usize>,
}

#[derive(Default)]
pub struct Hall {
    pub people: BTreeMap<Id, Person>,
    pub games: BTreeMap<Id, Game>,
    /// Who asked whom to be friends, and whether they are.
    pub bonds: BTreeMap<(Id, Id), bool>,
    /// How many connections each person has open.
    online: BTreeMap<Id, usize>,
    /// Games that the engine is working on.
    busy: BTreeSet<Id>,
    /// Games whose year could not be made, and until when they are left alone.
    resting: BTreeMap<Id, Time>,
    /// The day, and how many strangers each person had emails sent to on it.
    strangers: (Time, BTreeMap<Id, u32>),
}

impl Hall {
    /// Carries out whatever does not need files.
    pub fn ask(&mut self, who: &str, ask: Ask, now: Time) -> Result<Outcome, Refusal> {
        let person = self.people.get_mut(who);
        let person = person.ok_or_else(|| Refusal("Sign in first.".to_string()))?;
        person.seen = now;
        if person.name.is_empty() && !matches!(ask, Ask::SetName { .. } | Ask::SetMail(_)) {
            return refuse("Choose a name first.");
        }
        match ask {
            Ask::SetName { name } => self.set_name(who, &name),
            Ask::SetMail(choices) => self.set_mail(who, choices),
            Ask::FindPeople { name } => Ok(self.find_people(who, &name)),
            Ask::AddFriend { person } => self.add_friend(who, &person),
            Ask::RemoveFriend { person } => self.remove_friend(who, &person),
            Ask::CreateGame(setup) => self.create_game(who, setup, now),
            Ask::ChangeGame { game, setup } => self.change_game(who, &game, setup),
            Ask::DeleteGame { game } => self.delete_game(who, &game),
            Ask::Invite { game, guest } => self.invite(who, &game, guest, now),
            Ask::TakeBackInvitation { game, guest } => self.take_back(who, &game, &guest),
            Ask::SetSeat {
                game,
                seat,
                computer,
            } => self.set_seat(who, &game, seat, computer),
            Ask::StartGame { game } => self.start_game(who, &game),
            Ask::LookUp { code } => self.look_up(who, &code),
            Ask::Join { game, race } => self.join(who, &game, race),
            Ask::DeclineInvitation { game } => self.decline(who, &game),
            Ask::Leave { game } => self.leave(who, &game),
            Ask::GenerateNow { game } => self.generate_now(who, &game),
            Ask::SetPace { game, pace } => self.set_pace(who, &game, pace),
            Ask::EndGame { game } => self.end_game(who, &game),
            Ask::PlayOn { game } => self.play_on(who, &game, now),
            Ask::SignIn { .. }
            | Ask::OpenTurn { .. }
            | Ask::SaveOrders { .. }
            | Ask::KeepHistory { .. }
            | Ask::MakeKey => refuse("That is not for here."),
        }
    }
}

/// A word nobody can guess, for ids, links and keys.
pub fn random_word(length: usize) -> String {
    const LETTERS: &[u8; 32] = b"abcdefghijkmnpqrstuvwxyz23456789";
    let mut word = String::with_capacity(length);
    for _ in 0..length {
        word.push(char::from(LETTERS[rand::random_range(0..LETTERS.len())]));
    }
    word
}
