//! A battle replayed from its recording, one phase at a time.

use stars_formats::{BattleAction, BattleRecord, BattleToken, Kill};

/// The board is ten squares each way.
pub const SQUARES: u8 = 10;
/// The square of a token that has left the battle.
pub const GONE: u8 = 0xff;

/// A stack of ships as it stands at some phase of the battle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub owner: u8,
    /// The owner's design slot; 16 and up are starbases.
    pub design: u8,
    /// `y << 4 | x`, or [`GONE`] once it has left the battle.
    pub square: u8,
    pub ships: i32,
    /// The packed damage: the share of ships hit in the low seven bits, their damage in 500ths
    /// of the armor above.
    pub damage: u16,
    /// Shield points of each ship.
    pub shields: i32,
    pub initiative: u8,
    pub jamming: u8,
    pub speed: u8,
    pub tactic: u8,
    pub primary_target: u8,
    pub secondary_target: u8,
    /// Moves left before it leaves, while it disengages.
    pub disengage: u8,
    pub regenerates: bool,
    pub starbase: bool,
    /// Armor points of each ship, and shield points of each when whole.
    pub armor_each: i32,
    pub shields_full: i32,
    /// The mass of one ship, in kT.
    pub mass: i32,
}

/// What a kill record says of the damage left on a stack: how many ships are hit, out of a
/// hundred, and how badly, in 500ths of their armor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Damage {
    pub ships_pct: i32,
    pub armor_pct: i32,
}

impl Damage {
    #[must_use]
    pub fn unpack(packed: u16) -> Self {
        Self {
            ships_pct: i32::from(packed & 0x7f),
            armor_pct: i32::from(packed >> 7),
        }
    }

    #[must_use]
    pub fn is_none(self) -> bool {
        self.ships_pct == 0 && self.armor_pct == 0
    }
}

/// Shield damage is stored with a two-bit scale in its top bits.
fn unpack_shield_damage(packed: u16) -> i32 {
    i32::from(packed & 0x1fff) << ((packed >> 13) << 1)
}

/// What one token is at a phase, with the hits of the phase shown taken off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stats {
    pub ships: i32,
    pub armor: i32,
    pub damage: Damage,
    /// Shield points the phase's hits take off the stack.
    pub shields_hit: i32,
}

/// The battle at some phase.
#[derive(Debug, Clone)]
pub struct Board {
    record: BattleRecord,
    start: Vec<Token>,
    pub tokens: Vec<Token>,
    /// The armor points each stack has left.
    pub armor: Vec<i32>,
    /// The phase shown: -1 before the first action, then the action of that number, whose move is
    /// made and whose hits are still to come.
    pub step: i32,
    pub last: i32,
    pub round: i32,
    pub rounds: i32,
    /// The square and token the player looks at.
    pub focus_square: Option<u8>,
    pub focus: Option<usize>,
}

impl Board {
    /// The battle at its start. `tokens` are its tokens with what their designs are known to be.
    #[must_use]
    pub fn new(record: BattleRecord, tokens: Vec<Token>) -> Self {
        let mut board = Self {
            record,
            armor: Vec::new(),
            start: tokens.clone(),
            tokens,
            step: -1,
            last: 0,
            round: 0,
            rounds: 0,
            focus_square: None,
            focus: None,
        };
        board.reset();
        board.go(i32::MAX);
        board.last = board.step - 1;
        board.rounds = board.round;
        board.reset();
        board
    }

    /// The action of the phase shown, if any.
    #[must_use]
    pub fn action(&self) -> Option<&BattleAction> {
        self.record.actions.get(usize::try_from(self.step).ok()?)
    }

    fn reset(&mut self) {
        self.tokens.clone_from(&self.start);
        self.armor = (0..self.tokens.len())
            .map(|i| {
                self.armor_of(
                    i,
                    Damage::unpack(self.tokens[i].damage),
                    self.tokens[i].ships,
                )
            })
            .collect();
        self.step = -1;
        self.round = 0;
        self.focus = Some(0);
        self.focus_square = self.tokens.first().map(|t| t.square);
    }

    /// The armor points of a stack of `ships` with `damage` on it.
    fn armor_of(&self, token: usize, damage: Damage, ships: i32) -> i32 {
        let each = self.tokens[token].armor_each;
        let mut armor = each * ships;
        if !damage.is_none() {
            let hit = (ships * damage.ships_pct / 100).max(1);
            armor -= each * damage.armor_pct / 10 * hit / 50;
        }
        armor
    }

    /// Makes the move of an action: its token goes where it says and becomes the focus.
    fn begin(&mut self, index: usize) {
        let Some(action) = self.record.actions.get(index) else {
            return;
        };
        let token = usize::from(action.token);
        if let Some(moving) = self.tokens.get_mut(token) {
            moving.square = action.destination.map_or(GONE, |s| s.to_brc());
            moving.disengage = action.disengage;
            if moving.disengage == 4 {
                moving.tactic = 0;
            }
            self.focus_square = Some(moving.square);
            self.focus = Some(token);
        }
    }

    /// Takes the hits of the action shown; a new round mends regenerating shields a tenth.
    fn finish(&mut self) {
        let Some(action) = self.action().cloned() else {
            return;
        };
        for kill in &action.kills {
            self.take(kill);
        }
        let next = usize::try_from(self.step + 1).unwrap_or(0);
        let Some(coming) = self.record.actions.get(next) else {
            return;
        };
        if i32::from(coming.round) > self.round {
            self.round = i32::from(coming.round);
            for token in &mut self.tokens {
                if token.regenerates && token.shields != 0 {
                    let mended = token.shields + token.shields_full / 10;
                    token.shields = mended.min(token.shields_full);
                }
            }
        }
    }

    fn take(&mut self, kill: &Kill) {
        let index = usize::from(kill.token);
        let damage = Damage::unpack(kill.damage);
        let Some(token) = self.tokens.get_mut(index) else {
            return;
        };
        token.ships -= i32::from(kill.ships_killed);
        token.damage = kill.damage;
        let shield_damage = unpack_shield_damage(kill.shield_damage);
        if token.shields != 0 && shield_damage != 0 {
            if token.shields * token.ships > shield_damage {
                token.shields -= shield_damage / token.ships;
            } else {
                token.shields = 0;
            }
        }
        self.armor[index] = self.armor_of(index, damage, self.tokens[index].ships);
    }

    /// Shows a phase: forward from the one shown, or from the start when it lies behind.
    pub fn go(&mut self, step: i32) {
        let count = i32::try_from(self.record.actions.len()).unwrap_or(0);
        let step = step.min(count);
        if step < self.step {
            self.reset();
        }
        while self.step < step && self.step < count {
            if self.step >= 0 {
                self.finish();
            }
            self.step += 1;
            self.begin(usize::try_from(self.step).unwrap_or(0));
        }
    }

    /// What a token is at the phase shown, its coming hits taken off.
    #[must_use]
    pub fn stats(&self, index: usize) -> Stats {
        let token = &self.tokens[index];
        let hits = self
            .action()
            .map(|a| a.kills.iter().filter(|k| usize::from(k.token) == index));
        let mut killed = 0;
        let mut shields_hit = 0;
        let mut damage = None;
        for kill in hits.into_iter().flatten() {
            killed += i32::from(kill.ships_killed);
            shields_hit += unpack_shield_damage(kill.shield_damage);
            damage = Some(Damage::unpack(kill.damage));
        }
        let ships = token.ships - killed;
        let (armor, damage) = match damage {
            Some(damage) => (self.armor_of(index, damage, ships), damage),
            None => {
                let mut damage = Damage::unpack(token.damage);
                damage.armor_pct = damage.armor_pct.min(499);
                (self.armor[index], damage)
            }
        };
        if ships < 1 {
            return Stats {
                ships: 0,
                armor: 0,
                damage,
                shields_hit: token.shields * token.ships,
            };
        }
        Stats {
            ships,
            armor,
            damage,
            shields_hit,
        }
    }

    /// The tokens standing on a square, with ships left.
    pub fn on(&self, square: u8) -> impl Iterator<Item = (usize, &Token)> + '_ {
        self.tokens
            .iter()
            .enumerate()
            .filter(move |(_, t)| t.square == square && t.ships > 0)
    }

    /// Looks at a square: the next token on it after the one looked at, round and round.
    pub fn look(&mut self, square: u8) {
        if self.focus_square != Some(square) || self.focus.is_none() {
            self.focus_square = Some(square);
            self.focus = Some(self.tokens.len().saturating_sub(1));
        }
        let count = self.tokens.len();
        let from = self.focus.unwrap_or(0);
        let next = (1..=count)
            .map(|i| (from + i) % count)
            .find(|i| self.tokens[*i].square == square && self.tokens[*i].ships > 0);
        self.focus = next;
    }

    /// The tokens of a recording, with what the player knows of their designs.
    #[must_use]
    pub fn token(record: &BattleToken, armor_each: i32, shields_full: i32) -> Token {
        Token {
            owner: record.player,
            design: record.design,
            square: record.square.to_brc(),
            ships: i32::from(record.ships),
            damage: record.damage,
            shields: i32::from(record.shields),
            initiative: record.initiative_min,
            jamming: record.pct_jam,
            speed: record.speed(),
            tactic: record.tactic(),
            primary_target: record.primary_target(),
            secondary_target: record.secondary_target(),
            disengage: record.disengage(),
            regenerates: record.flags & 0x8 != 0,
            starbase: record.is_starbase(),
            armor_each,
            shields_full,
            mass: i32::from(record.mass),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use stars_formats::battle::Square;

    fn token(square: u8, ships: u16) -> BattleToken {
        BattleToken {
            id: 0,
            player: 0,
            object_class: 2,
            design: 0,
            square: Square::from_brc(square),
            initiative_base: 0,
            initiative_min: 0,
            initiative_max: 0,
            target: 0,
            pct_cloak: 0,
            pct_jam: 0,
            pct_computer: 0,
            pct_capacitor: 0,
            pct_beam_defence: 0,
            mass: 10,
            shields: 0,
            ships,
            damage: 0,
            tactics: 0,
            movement: 0,
            flags: 0,
        }
    }

    fn record() -> BattleRecord {
        let kill = Kill {
            token: 1,
            weapon: 1,
            ships_killed: 1,
            shield_damage: 0,
            damage: 0,
        };
        BattleRecord {
            id: 1,
            players: 2,
            player_mask: 3,
            planet: u16::MAX,
            position: (100, 100),
            tokens: vec![token(0x11, 1), token(0x55, 3)],
            actions: vec![
                BattleAction {
                    token: 0,
                    destination: Some(Square::from_brc(0x22)),
                    round: 0,
                    disengage: 0,
                    target: 1,
                    kills: vec![kill],
                },
                BattleAction {
                    token: 1,
                    destination: Some(Square::from_brc(0x44)),
                    round: 1,
                    disengage: 0,
                    target: 0,
                    kills: Vec::new(),
                },
            ],
            declared_len: 0,
        }
    }

    #[test]
    fn phases_move_first_and_hit_when_they_pass() {
        let record = record();
        let tokens = record
            .tokens
            .iter()
            .map(|t| Board::token(t, 100, 0))
            .collect();
        let mut board = Board::new(record, tokens);
        assert_eq!((board.step, board.last, board.rounds), (-1, 1, 1));
        assert_eq!(board.tokens[0].square, 0x11);
        board.go(0);
        assert_eq!(board.tokens[0].square, 0x22);
        assert_eq!(board.tokens[1].ships, 3);
        assert_eq!(board.stats(1).ships, 2);
        assert_eq!(board.stats(1).armor, 200);
        board.go(1);
        assert_eq!(board.tokens[1].ships, 2);
        assert_eq!(board.round, 1);
        assert_eq!(board.focus, Some(1));
        board.go(0);
        assert_eq!(board.tokens[1].ships, 3);
    }

    #[test]
    fn looking_at_a_square_goes_round_its_tokens() {
        let mut record = record();
        record.tokens[1].square = Square::from_brc(0x11);
        let tokens = record
            .tokens
            .iter()
            .map(|t| Board::token(t, 100, 0))
            .collect();
        let mut board = Board::new(record, tokens);
        board.look(0x11);
        assert_eq!(board.focus, Some(1));
        board.look(0x11);
        assert_eq!(board.focus, Some(0));
        board.look(0x99);
        assert_eq!(board.focus, None);
    }
}
