//! The connection to the multiplayer server: what the player asks of it, and what it says.

use std::collections::{BTreeMap, BTreeSet};

use stars_protocol::{Answer, Ask, FromServer, Letter, Lobby, News};

/// How things stand with the server.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Line {
    /// This copy of the game has no server, or one without accounts.
    #[default]
    None,
    SignedOut,
    /// Signed in, and waiting for the server.
    Connecting,
    Open,
}

/// Where a link leads that opened the game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Link {
    /// To a game with this code, to join it.
    Join(String),
    /// To the player's turn in a game.
    Play(String),
}

#[derive(Default)]
pub struct Online {
    pub line: Line,
    /// Everything the Multiplayer window shows.
    pub lobby: Option<Lobby>,
    /// Where the Discord server is, once there is one.
    pub discord: Option<String>,
    /// The link the player came by, until they are where it leads.
    pub link: Option<Link>,
    /// A game of the player's whose room was closed, for the Multiplayer window to show.
    pub left_room: Option<String>,
    /// Games that have a new year since the player last looked.
    pub new_years: Vec<(String, u16)>,
    last: u32,
    outbox: Vec<Letter>,
    /// What was asked and not answered yet.
    waiting: BTreeSet<u32>,
    answers: BTreeMap<u32, Result<Answer, String>>,
}

impl Online {
    /// Asks something of the server. The answer comes to whoever has the number.
    pub fn ask(&mut self, ask: Ask) -> u32 {
        self.tell(ask);
        self.waiting.insert(self.last);
        self.last
    }

    /// Asks something whose answer nobody waits for.
    pub fn tell(&mut self, ask: Ask) {
        self.last += 1;
        let id = self.last;
        self.outbox.push(Letter { id, ask });
    }

    /// The answer to something asked, once it is there.
    pub fn answer(&mut self, id: u32) -> Option<Result<Answer, String>> {
        self.answers.remove(&id)
    }

    /// What has to be sent now.
    pub fn letters(&mut self) -> Vec<Letter> {
        std::mem::take(&mut self.outbox)
    }

    pub fn hear(&mut self, message: FromServer) {
        let (id, answer) = match message {
            FromServer::Answer { id, answer } => (id, Ok(answer)),
            FromServer::Refused { id, why } => (id, Err(why)),
            FromServer::News(news) => return self.take(news),
        };
        if self.waiting.remove(&id) {
            self.answers.insert(id, answer);
        }
    }

    fn take(&mut self, news: News) {
        match news {
            News::Lobby(lobby) => self.lobby = Some(*lobby),
            News::Turn { game, year } => self.new_years.push((game, year)),
        }
    }

    /// The connection is there, or gone. What was asked over the old one is not answered any more.
    pub fn set_line(&mut self, line: Line) {
        if line != Line::Open {
            self.outbox.clear();
            for id in std::mem::take(&mut self.waiting) {
                let why = "There is no connection to the server.".to_string();
                self.answers.insert(id, Err(why));
            }
        }
        if line == Line::SignedOut {
            self.lobby = None;
        }
        self.line = line;
    }
}
