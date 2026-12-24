//! Playing a turn that came from the server.

use stars_core::history;
use stars_protocol::{Answer as Told, Ask, Bytes, Turn};

use super::waiting::Waiting;
use crate::game::{Game, TurnFiles};
use crate::win::message::{Buttons, MessageBox};
use crate::win::{Answer, Reply};
use crate::world::{Origin, World};

/// Opens a turn in place of whatever is open, and has the server keep what the player knows by now.
pub fn open(world: &mut World, turn: &Turn) -> Result<(), String> {
    let game = Game::open(&TurnFiles {
        universe: &turn.universe.0,
        turn: &turn.turn.0,
        history: turn.history.as_ref().map(|bytes| bytes.0.as_slice()),
        orders: turn.orders.as_ref().map(|bytes| bytes.0.as_slice()),
    })
    .map_err(|error| error.to_string())?;
    let name = game.info.name.clone();
    world.start(name, game);
    if let Some(session) = &mut world.session {
        session.origin = Origin::Server {
            game: turn.game.clone(),
            year: turn.year,
        };
    }
    let old = turn.history.as_ref().map(|bytes| bytes.0.as_slice());
    let write = |old| history::write(&turn.universe.0, &turn.turn.0, old, None);
    // One that does not fit this turn is of no use any more.
    let history = write(old).or_else(|_| write(None));
    let history = history.map_err(|error| error.to_string())?;
    if old != Some(history.as_slice()) {
        world.online.tell(Ask::KeepHistory {
            game: turn.game.clone(),
            history: Bytes(history),
        });
    }
    Ok(())
}

/// The player's orders as the server takes them, when the open turn is the server's; the turn
/// counts as saved from here on. `done` says that they need no more time.
///
/// # Errors
/// When the orders cannot be written.
pub fn orders_to_send(world: &mut World, done: bool) -> Result<Option<Ask>, String> {
    let Some(session) = &mut world.session else {
        return Ok(None);
    };
    let Origin::Server { game, year } = &session.origin else {
        return Ok(None);
    };
    let orders = session
        .game
        .orders_file(done)
        .map_err(|error| error.to_string())?;
    let ask = Ask::SaveOrders {
        game: game.clone(),
        year: *year,
        orders: Bytes(orders),
        done,
    };
    (session.game.changed, session.game.submitted) = (false, done);
    Ok(Some(ask))
}

/// What the main window has to do with the server while a turn of a game there is open.
#[derive(Default)]
pub struct Play {
    saving: Waiting,
    fetching: Waiting,
    /// The game of which the player is asked whether to go on to the next year.
    next: Option<String>,
}

impl Play {
    /// Sends the player's orders. `done` says that they need no more time.
    pub fn save(&mut self, world: &mut World, done: bool) -> Result<(), String> {
        if let Some(ask) = orders_to_send(world, done)? {
            self.saving.ask(world, ask);
        }
        Ok(())
    }

    /// Hears what the server said, from time to time.
    pub fn tick(&mut self, world: &mut World) -> Answer {
        if let Some(Err(why)) = self.saving.check(world) {
            if let Some(session) = &mut world.session {
                (session.game.changed, session.game.submitted) = (true, false);
            }
            let text = format!("Your orders were not saved. {why}");
            return MessageBox::answer(text, Buttons::Ok);
        }
        match self.fetching.check(world) {
            Some(Ok(Told::Turn(turn))) => {
                if let Err(why) = open(world, &turn) {
                    return MessageBox::answer(why, Buttons::Ok);
                }
            }
            Some(Err(why)) => return MessageBox::answer(why, Buttons::Ok),
            _ => {}
        }
        self.look_for_next(world)
    }

    /// Goes on to a year that was generated, after asking if there are orders that would be lost.
    fn look_for_next(&mut self, world: &mut World) -> Answer {
        let Some(session) = &world.session else {
            return Answer::Nothing;
        };
        let Origin::Server { game, year } = &session.origin else {
            return Answer::Nothing;
        };
        let news = std::mem::take(&mut world.online.new_years);
        let next = news
            .iter()
            .filter(|(id, _)| id == game)
            .map(|(_, year)| *year)
            .max();
        let Some(next) = next.filter(|next| next > year) else {
            return Answer::Nothing;
        };
        let game = game.clone();
        if !session.game.changed {
            self.fetching.ask(world, Ask::OpenTurn { game });
            return Answer::Nothing;
        }
        self.next = Some(game);
        let text = format!(
            "The year {} has begun, and what you have not saved is lost. Open the new turn?",
            2400 + u32::from(next)
        );
        MessageBox::answer(text, Buttons::YesNo)
    }

    pub fn reply(&mut self, reply: &Reply, world: &mut World) {
        if let (Some(game), Reply::Yes) = (self.next.take(), reply) {
            self.fetching.ask(world, Ask::OpenTurn { game });
        }
    }
}
