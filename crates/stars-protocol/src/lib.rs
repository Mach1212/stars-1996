//! What the game and a multiplayer server say to each other, as JSON.
//!
//! A client opens a WebSocket at `/online` and sends [`Letter`]s, the first with [`Ask::SignIn`]. The
//! server answers each by its number, and sends [`News`] when something changes. A program, such as a
//! computer player of one's own, can also send one [`Ask`] at a time to `POST /api/ask` with a key made
//! by [`Ask::MakeKey`].

mod bytes;
pub mod play;

use serde::{Deserialize, Serialize};

pub use bytes::Bytes;

/// The server's id of a person or a game.
pub type Id = String;

/// Milliseconds since 1970.
pub type Time = u64;

/// Something a client wants, with a number for the answer to name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Letter {
    pub id: u32,
    pub ask: Ask,
}

/// What comes from the server.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FromServer {
    Answer {
        id: u32,
        answer: Answer,
    },
    /// Why something asked for was not done, in words for the player.
    Refused {
        id: u32,
        why: String,
    },
    News(News),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ask {
    /// With a session token of Clerk, or the key of a program.
    SignIn {
        token: String,
    },
    /// The name others see. No two people have the same.
    SetName {
        name: String,
    },
    SetMail(MailChoices),
    /// People whose name begins with this.
    FindPeople {
        name: String,
    },
    /// Asks someone to be a friend, or says yes to being asked.
    AddFriend {
        person: Id,
    },
    /// Ends it, says no to being asked, or takes the question back.
    RemoveFriend {
        person: Id,
    },

    CreateGame(Setup),
    /// Before it starts, by whoever made it, as are the next six.
    ChangeGame {
        game: Id,
        setup: Setup,
    },
    DeleteGame {
        game: Id,
    },
    Invite {
        game: Id,
        guest: Guest,
    },
    TakeBackInvitation {
        game: Id,
        guest: Guest,
    },
    /// Puts a computer player in a seat, or makes it free for a person. Once the game runs, only the
    /// first, for someone who is gone.
    SetSeat {
        game: Id,
        seat: usize,
        computer: Option<Computer>,
    },
    StartGame {
        game: Id,
    },

    /// What a game is that someone sent the code of.
    LookUp {
        code: String,
    },
    /// Takes a free seat with a race, as the bytes of a race file. Again with another race changes it.
    Join {
        game: Id,
        race: Bytes,
    },
    DeclineInvitation {
        game: Id,
    },
    /// Before the start this frees the seat. Afterwards a computer player takes it over.
    Leave {
        game: Id,
    },

    /// The files of the player's turn.
    OpenTurn {
        game: Id,
    },
    /// Keeps the player's orders. `done` says that the year may be generated.
    SaveOrders {
        game: Id,
        year: u16,
        orders: Bytes,
        done: bool,
    },
    /// Keeps what the player knows from all years so far, as the client writes it.
    KeepHistory {
        game: Id,
        history: Bytes,
    },
    /// By whoever made the game, as is the next one: does not wait for the others.
    GenerateNow {
        game: Id,
    },
    SetPace {
        game: Id,
        pace: Pace,
    },
    /// Ends a game that runs, or goes on with one that somebody won.
    EndGame {
        game: Id,
    },
    PlayOn {
        game: Id,
    },

    /// Makes a key for programs, in place of the one before.
    MakeKey,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Answer {
    Done,
    People(Vec<Person>),
    Game(Box<Game>),
    Turn(Box<Turn>),
    Key(String),
}

/// What the server says by itself.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum News {
    /// Everything the Multiplayer window shows, whenever some of it changed.
    Lobby(Box<Lobby>),
    /// A year of a game was generated.
    Turn { game: Id, year: u16 },
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Lobby {
    pub me: Me,
    pub friends: Vec<Friend>,
    /// The games the player is in or made, those that wait for them first.
    pub games: Vec<Game>,
    pub invitations: Vec<Invitation>,
    /// Games anyone may join or look at.
    pub public: Vec<Game>,
    /// Other games that friends are in or made. Those that are public too are in both lists.
    pub of_friends: Vec<Game>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Me {
    pub id: Id,
    /// Empty until it was chosen.
    pub name: String,
    pub email: Option<String>,
    pub mail: MailChoices,
}

/// What to send email about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailChoices {
    pub invitations: bool,
    pub turns: bool,
    /// Games that start and end.
    pub games: bool,
}

impl Default for MailChoices {
    fn default() -> Self {
        Self {
            invitations: true,
            turns: true,
            games: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Person {
    pub id: Id,
    pub name: String,
    pub online: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Friend {
    pub person: Person,
    pub bond: Bond,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Bond {
    /// They asked the player and wait for an answer.
    Asks,
    /// The player asked them.
    Asked,
    Friends,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Invitation {
    pub from: String,
    pub game: Game,
}

/// Who is invited to a game.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Guest {
    Person(Id),
    Email(String),
}

/// A game as people see it who may see it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Game {
    pub id: Id,
    pub setup: Setup,
    pub maker: Person,
    pub seats: Vec<Seat>,
    pub stage: Stage,
    /// For links that let anyone in who has them. Only people in the game know it.
    pub code: Option<String>,
    /// Who was invited and did not answer yet, for whoever made the game.
    pub invited: Vec<(Guest, String)>,
    pub made: Time,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    /// People can still join.
    Forming,
    Playing {
        year: u16,
        /// When the year is generated without those who are not done.
        due: Option<Time>,
        /// Whether it is being generated now.
        busy: bool,
    },
    Over {
        year: u16,
        /// Seats, or nobody if it was ended early.
        winners: Vec<usize>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seat {
    pub sitter: Sitter,
    /// Whether the orders for this year are in.
    pub done: bool,
    /// Whether nothing is left of the race.
    pub dead: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sitter {
    Free,
    Person(Person),
    Computer(Computer),
}

/// A computer player, as the original's setup of a new game offers them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Computer {
    /// 0 to 5 in the order of the original's list, or nothing for one picked at random.
    pub kind: Option<u8>,
    /// 0 for the easiest to 3.
    pub strength: u8,
}

/// What whoever makes a game decides.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Setup {
    pub name: String,
    /// A few words for the list of games.
    pub note: String,
    pub access: Access,
    pub pace: Pace,
    /// How many seats there are.
    pub seats: usize,
    pub universe: Universe,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Access {
    /// Everyone sees it and may join.
    Public,
    /// The maker's friends do.
    Friends,
    /// Only those who were invited or have the link.
    Invited,
}

/// When a year is generated: once all are done, or this many minutes after it began if that is sooner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Pace {
    pub minutes: Option<u32>,
}

/// The original's settings of a new game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Universe {
    /// 0 for tiny to 4 for huge.
    pub size: u8,
    /// 0 for sparse to 3 for packed.
    pub density: u8,
    /// 0 for close to 3 for distant, as the original's list has them.
    pub distance: u8,
    pub max_minerals: bool,
    pub slow_tech: bool,
    pub accelerated: bool,
    pub no_random_events: bool,
    pub computers_allied: bool,
    pub public_scores: bool,
    pub clumping: bool,
    /// The bytes the original keeps its victory conditions in, or nothing for what it suggests.
    pub victory: Option<Vec<u8>>,
}

impl Default for Universe {
    fn default() -> Self {
        Self {
            size: 1,
            density: 1,
            distance: 1,
            max_minerals: false,
            slow_tech: false,
            accelerated: false,
            no_random_events: false,
            computers_allied: false,
            public_scores: false,
            clumping: false,
            victory: None,
        }
    }
}

/// A player's turn, as the original's files.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Turn {
    pub game: Id,
    /// From 0 for the first.
    pub seat: usize,
    pub year: u16,
    /// `.xy`
    pub universe: Bytes,
    /// `.m`
    pub turn: Bytes,
    /// `.h`: what the player knows from the years before.
    pub history: Option<Bytes>,
    /// `.x`: the orders kept so far.
    pub orders: Option<Bytes>,
}
