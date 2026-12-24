//! The engine, as the server's games need it.

use stars_core::ai::{AiPersonality, Control};
use stars_core::host::{self, GameFiles, HostError, Standing};
use stars_core::newgame::{Density, NewGame, Size, StartDistance};
use stars_core::opponents;
use stars_protocol::Computer;

use crate::hall::{Game, Made, Refusal, Sitter};

const NOBODY: &str = "There is no such computer player.";

fn broken(error: &HostError) -> Refusal {
    Refusal(match error {
        HostError::File(_) => "This file is damaged, or not one of Stars!.".to_string(),
        error => error.to_string(),
    })
}

/// Whether a race may be played with.
pub fn check_race(race: &[u8]) -> Result<(), Refusal> {
    host::read_race(race)
        .map(drop)
        .map_err(|error| broken(&error))
}

/// Whether orders are those of a player's turn.
pub fn check_orders(turn: &[u8], orders: &[u8]) -> Result<(), Refusal> {
    host::check_orders(turn, orders)
        .map(drop)
        .map_err(|error| broken(&error))
}

pub fn create(game: &Game, resources: &host::Resources) -> Result<(GameFiles, Made), Refusal> {
    let mut rng = stars_core::Rng::randomize(rand::random());
    let (mut players, mut emblems) = (Vec::new(), Vec::new());
    for seat in &game.seats {
        let (player, emblem) = match &seat.sitter {
            Sitter::Person { race, .. } => {
                let (player, emblem) = host::read_race(&race.0).map_err(|error| broken(&error))?;
                (player, Some(emblem))
            }
            Sitter::Computer(computer) => {
                let opponent = opponents::choose(
                    computer.kind.map(usize::from),
                    Some(usize::from(computer.strength)),
                    &mut rng,
                );
                let opponent = opponent.ok_or_else(|| Refusal(NOBODY.into()))?;
                (opponent.as_player(), None)
            }
            Sitter::Free => continue,
        };
        players.push(player);
        emblems.push(emblem);
    }
    let of = &game.setup.universe;
    let new = NewGame {
        name: game.setup.name.clone(),
        id: rand::random(),
        size: Size::ALL[usize::from(of.size).min(4)],
        density: Density::ALL[usize::from(of.density).min(3)],
        start_distance: StartDistance::ALL[usize::from(of.distance).min(3)],
        clumping: of.clumping,
        random_events: !of.no_random_events,
        slow_tech: of.slow_tech,
        unlimited_minerals: of.max_minerals,
        public_scores: of.public_scores,
        computer_alliances: of.computers_allied,
        accelerated: of.accelerated,
        players,
        victory: of
            .victory
            .as_ref()
            .and_then(|bytes| bytes.as_slice().try_into().ok()),
        ..NewGame::default()
    };
    let files = host::new_game_with_rng(&new, &emblems, &mut rng, resources)
        .map_err(|error| broken(&error))?;
    Ok((files, Made::default()))
}

/// Generates the next year out of the files of this one.
pub fn generate(
    game: &Game,
    before: &GameFiles,
    orders: &[Option<Vec<u8>>],
    resources: &host::Resources,
) -> Result<(GameFiles, Made), Refusal> {
    let controls: Vec<_> = game
        .seats
        .iter()
        .map(|seat| match seat.sitter {
            Sitter::Computer(computer) if seat.taken_over => Some(control(computer)),
            _ => None,
        })
        .collect();
    let next = host::next_year(before, orders, &controls, rand::random(), resources, false);
    let (files, standing) = next.map_err(|error| broken(&error))?;
    let Standing {
        turn,
        dead,
        winners,
    } = standing;
    let year = turn;
    Ok((
        files,
        Made {
            year,
            dead,
            winners,
        },
    ))
}

/// The kinds of computer players in the order of the original's list.
fn control(computer: Computer) -> Control {
    const KINDS: [AiPersonality; 6] = [
        AiPersonality::Robotoid,
        AiPersonality::TurinDrone,
        AiPersonality::Automitron,
        AiPersonality::Rototill,
        AiPersonality::Cyber,
        AiPersonality::Macinti,
    ];
    let kind = computer.kind.map(usize::from);
    Control::Computer {
        personality: kind.and_then(|kind| KINDS.get(kind)).copied(),
        skill_bits: computer.strength.min(3),
    }
}
