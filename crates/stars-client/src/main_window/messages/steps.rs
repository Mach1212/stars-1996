//! Which message is shown next, with the kinds the player filters stepped over.

use crate::game::Game;
use crate::world::Session;

/// How many of the year's messages come before the letters of other players, and how many there
/// are with them.
pub fn counts(game: &Game) -> (usize, usize) {
    let ours = game.state.messages.len();
    (ours, ours + game.state.player_messages.len())
}

/// Whether a message is of a kind the player filters. A letter never is.
pub fn is_filtered(game: &Game, at: usize) -> bool {
    let message = game.state.messages.get(at);
    message.is_some_and(|message| game.player().message_filter.hidden(message.id))
}

pub fn any_filtered(game: &Game) -> bool {
    (0..game.state.messages.len()).any(|at| is_filtered(game, at))
}

/// The message after `from`: any when `all` are shown, and otherwise the next of a kind that is
/// filtered or is not, as `filtered` says, or the first letter.
pub fn after(game: &Game, all: bool, from: Option<usize>, filtered: bool) -> Option<usize> {
    let (ours, count) = counts(game);
    let next = from.map_or(0, |at| at + 1);
    if all && !filtered {
        return (next < count).then_some(next);
    }
    (next..count).find(|at| *at >= ours || is_filtered(game, *at) == filtered)
}

/// The message before `from`, as [`after`] finds the one behind it.
pub fn before(game: &Game, all: bool, from: Option<usize>, filtered: bool) -> Option<usize> {
    let (ours, _) = counts(game);
    let from = from?;
    if (all && !filtered) || from > ours {
        return from.checked_sub(1);
    }
    (0..from.min(ours))
        .rev()
        .find(|at| is_filtered(game, *at) == filtered)
}

/// The message to go on with when the one before it was the last seen.
#[must_use]
pub fn unfiltered_after(game: &Game, before: usize) -> Option<usize> {
    after(game, false, Some(before), false)
}

/// The message a turn opens with.
#[must_use]
pub fn first(game: &Game) -> Option<usize> {
    after(game, false, None, false)
}

/// Shows the filtered messages too, or stops showing them, and moves on from a message that is not
/// among those now stepped through.
pub fn toggle_filtered(session: &mut Session) {
    let (game, view) = (&session.game, &mut session.view);
    view.filtered_messages = !view.filtered_messages;
    let all = view.filtered_messages;
    if view.message.is_none_or(|at| is_filtered(game, at) != all) {
        let next = after(game, all, view.message, all);
        view.message = next.or_else(|| before(game, all, view.message, all));
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    pub fn game(kinds: &[u16], filtered: &[u16], letters: usize) -> Option<Game> {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/incoming/turn1");
        let read = |name: &str| std::fs::read(format!("{folder}/{name}")).ok();
        let (universe, turn) = (read("Game.xy")?, read("Game.m1")?);
        let files = crate::game::TurnFiles {
            universe: &universe,
            turn: &turn,
            history: None,
            orders: None,
        };
        let mut game = Game::open(&files).ok()?;
        let me = game.me;
        let message = |id: &u16| stars_core::message::Message {
            player: me,
            id: *id,
            object: -1,
            params: Vec::new(),
        };
        game.state.messages = kinds.iter().map(message).collect();
        game.state.player_messages = vec![
            stars_formats::PlayerMessage {
                from: 1,
                to: 0,
                in_re: 0,
                text: String::new(),
            };
            letters
        ];
        for kind in filtered {
            game.toggle_filter(*kind);
        }
        Some(game)
    }

    #[test]
    fn filtered_kinds_are_stepped_over_and_letters_never() {
        let Some(game) = game(&[0x35, 0x4e, 0x36, 0x4e], &[0x35], 2) else {
            return;
        };
        assert_eq!(first(&game), Some(1));
        assert_eq!(after(&game, false, Some(1), false), Some(3));
        assert_eq!(after(&game, false, Some(3), false), Some(4));
        assert_eq!(after(&game, false, Some(5), false), None);
        assert_eq!(before(&game, false, Some(5), false), Some(4));
        assert_eq!(before(&game, false, Some(4), false), Some(3));
        assert_eq!(before(&game, false, Some(3), false), Some(1));
        assert_eq!(before(&game, false, Some(1), false), None);
        assert_eq!(after(&game, true, Some(1), false), Some(2));
        assert_eq!(after(&game, true, None, true), Some(0));
        assert_eq!(before(&game, true, Some(4), true), Some(2));
    }

    #[test]
    fn the_glass_moves_to_a_message_of_the_kind_now_shown() {
        let Some(game) = game(&[0x35, 0x4e, 0x36], &[0x35], 0) else {
            return;
        };
        let view = crate::view::View::new(&game);
        let mut session = Session {
            name: String::new(),
            game,
            view,
            origin: crate::world::Origin::default(),
        };
        session.view.message = Some(1);
        toggle_filtered(&mut session);
        assert_eq!(session.view.message, Some(2));
        toggle_filtered(&mut session);
        assert_eq!(session.view.message, Some(1));
    }
}
