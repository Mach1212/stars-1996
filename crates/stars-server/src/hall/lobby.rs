//! What each person sees of it all.

use stars_protocol::{self as protocol, Access, Guest, Invitation, Lobby, Me};

use super::{Game, Hall, Sitter, Stage};

/// How many public games are listed.
const LISTED: usize = 100;

impl Hall {
    pub fn lobby(&self, who: &str) -> Option<Lobby> {
        let me = self.people.get(who)?;
        let (mut games, mut invitations) = (Vec::new(), Vec::new());
        let (mut public, mut of_friends) = (Vec::new(), Vec::new());
        for game in self.games.values() {
            if game.maker == who || game.seat_of(who).is_some() {
                games.push(game);
            } else if game.stage == Stage::Forming && self.is_invited(who, game) {
                invitations.push(game);
            } else if self.may_see(who, game) {
                let over = matches!(game.stage, Stage::Over { .. });
                if game.setup.access == Access::Public && !over {
                    public.push(game);
                }
                if self.is_of_friends(who, game) {
                    of_friends.push(game);
                }
            }
        }
        let waits = |game: &&Game| !game.waits_for().any(|id| id == who);
        games.sort_by_key(|game| {
            (
                order(&game.stage),
                waits(game),
                std::cmp::Reverse(game.made),
            )
        });
        for list in [&mut public, &mut of_friends] {
            list.sort_by_key(|game| (order(&game.stage), std::cmp::Reverse(game.made)));
            list.truncate(LISTED);
        }
        let shown = |list: Vec<&Game>| list.into_iter().map(|g| self.game_for(who, g)).collect();
        Some(Lobby {
            me: Me {
                id: me.id.clone(),
                name: me.name.clone(),
                email: me.email.clone(),
                mail: me.mail,
            },
            friends: self.friends(who),
            games: shown(games),
            invitations: invitations
                .into_iter()
                .map(|game| Invitation {
                    from: self.seen_as(&game.maker).name,
                    game: self.game_for(who, game),
                })
                .collect(),
            public: shown(public),
            of_friends: shown(of_friends),
        })
    }

    /// A game as `who` sees it.
    pub fn game_for(&self, who: &str, game: &Game) -> protocol::Game {
        let inside = game.maker == who || game.seat_of(who).is_some();
        let name = |guest: &Guest| match guest {
            Guest::Person(id) => self.seen_as(id).name,
            Guest::Email(address) => address.clone(),
        };
        let invited = game
            .invited
            .iter()
            .map(|guest| (guest.clone(), name(guest)));
        protocol::Game {
            id: game.id.clone(),
            setup: game.setup.clone(),
            maker: self.seen_as(&game.maker),
            seats: game.seats.iter().map(|seat| self.seat_as(seat)).collect(),
            stage: match &game.stage {
                Stage::Forming => protocol::Stage::Forming,
                Stage::Playing { year, .. } => protocol::Stage::Playing {
                    year: *year,
                    due: game.due(),
                    busy: self.is_busy(&game.id),
                },
                Stage::Over { year, winners } => protocol::Stage::Over {
                    year: *year,
                    winners: winners.clone(),
                },
            },
            code: inside.then(|| game.code.clone()),
            invited: if game.maker == who {
                invited.collect()
            } else {
                Vec::new()
            },
            made: game.made,
        }
    }

    fn seat_as(&self, seat: &super::Seat) -> protocol::Seat {
        protocol::Seat {
            sitter: match &seat.sitter {
                Sitter::Free => protocol::Sitter::Free,
                Sitter::Person { id, .. } => protocol::Sitter::Person(self.seen_as(id)),
                Sitter::Computer(computer) => protocol::Sitter::Computer(*computer),
            },
            done: seat.done,
            dead: seat.dead,
        }
    }
}

fn order(stage: &Stage) -> u8 {
    match stage {
        Stage::Playing { .. } => 0,
        Stage::Forming => 1,
        Stage::Over { .. } => 2,
    }
}
