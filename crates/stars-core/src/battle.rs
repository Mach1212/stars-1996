//! Combat: the battle board, movement, targeting and weapon accuracy.
//!
//! Source: `battle.c` routines in `stars.2.7j.exe` — `DxyFromSpdRound`
//! (`10e8:...`), `DzFromBrcBrc`, `CTorpHit`,
//! `ScoreFromGiveAndTakeAndTactic` and the `rgbrcStart` table — cross-checked
//! against `MANUAL.PDF` pp. 23-2..23-10. Full derivation in
//! `docs/formulas/combat.md`.
//!
//! Battles play out on a 10x10 board over up to 16 rounds. Each round every
//! token may move a fraction of a square (accumulated so that, say, a
//! 1½-square ship alternates two squares and one), then weapons fire in
//! initiative order.
//!
//! What is implemented here is the deterministic skeleton: geometry, starting
//! positions, the movement schedule, target scoring and weapon accuracy. The
//! full fire-resolution loop needs the ship-design layer, because a token's
//! weapon slots come from its design.

use crate::rng::Rng;

/// Width and height of the usable battle board.
pub const BOARD_SIZE: u8 = 10;

/// The maximum number of rounds a battle runs for.
pub const MAX_ROUNDS: u8 = 16;

/// A square on the battle board.
///
/// Stored in one byte as `y << 4 | x`, which is what the recordings and the
/// original both use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Square {
    /// Column.
    pub x: u8,
    /// Row.
    pub y: u8,
}

impl Square {
    /// Construct a square.
    #[must_use]
    pub fn new(x: u8, y: u8) -> Self {
        Self { x, y }
    }

    /// Decode the packed byte the game stores.
    #[must_use]
    pub fn from_brc(brc: u8) -> Self {
        Self {
            x: brc & 0x0f,
            y: brc >> 4,
        }
    }

    /// Re-pack to the stored byte.
    #[must_use]
    pub fn to_brc(self) -> u8 {
        ((self.y & 0x0f) << 4) | (self.x & 0x0f)
    }

    /// Whether this square is on the usable board.
    #[must_use]
    pub fn on_board(self) -> bool {
        self.x < BOARD_SIZE && self.y < BOARD_SIZE
    }
}

/// Distance between two squares, in squares.
///
/// Movement and weapon range are both **Chebyshev** distance — the larger of
/// the two axis differences — so diagonals cost the same as orthogonals
/// (`DzFromBrcBrc`).
#[must_use]
pub fn distance(a: Square, b: Square) -> u8 {
    let dx = a.x.abs_diff(b.x);
    let dy = a.y.abs_diff(b.y);
    dx.max(dy)
}

/// Starting squares, laid out by how many players are in the battle.
///
/// The table is a flat concatenation of the layouts for 1..=16 players; the
/// layout for `n` players begins at `n * (n - 1) / 2`. Two players start at
/// (1,4) and (8,5) — opposite sides of the board.
///
/// These are the bytes of `rgbrcStart` in 2.60i (`30:0306`). The three-player
/// battles in `fixtures/games/all-computer-players`, which 2.66 saved, start
/// elsewhere — see `docs/formats/battle.md`.
const START_SQUARES: [u8; 136] = [
    // 1 player
    0x44, // (4,4)
    // 2 players
    0x41, 0x58, // (1,4) (8,5)
    // 3 players
    0x14, 0x88, 0x81, // (4,1) (8,8) (1,8)
    // 4 players
    0x11, 0x88, 0x81, 0x18, // (1,1) (8,8) (1,8) (8,1)
    // 5 players
    0x14, 0x86, 0x41, 0x48, 0x82, // (4,1) (6,8) (1,4) (8,4) (2,8)
    // 6 players
    0x41, 0x58, 0x82, 0x17, 0x86, 0x13, // (1,4) (8,5) (2,8) (7,1) (6,8) (3,1)
    // 7 players
    0x11, 0x51, 0x82, 0x86, 0x68, 0x28, 0x15, // (1,1) (1,5) (2,8) (6,8) (8,6) (8,2) (5,1)
    // 8 players
    0x31, 0x61, 0x83, 0x86, 0x68, 0x38, 0x16, 0x13, // 9 players
    0x31, 0x68, 0x83, 0x16, 0x61, 0x38, 0x86, 0x13, 0x44, // 10 players
    0x12, 0x15, 0x18, 0x41, 0x48, 0x54, 0x71, 0x78, 0x83, 0x86, // 11 players
    0x31, 0x68, 0x83, 0x16, 0x61, 0x38, 0x86, 0x13, 0x43, 0x36, 0x66, // 12 players
    0x41, 0x58, 0x82, 0x17, 0x86, 0x13, 0x61, 0x38, 0x21, 0x84, 0x15, 0x78, // 13 players
    0x11, 0x31, 0x51, 0x71, 0x13, 0x15, 0x17, 0x38, 0x58, 0x83, 0x85, 0x87, 0x44,
    // 14 players
    0x11, 0x31, 0x51, 0x71, 0x82, 0x84, 0x86, 0x88, 0x68, 0x48, 0x28, 0x17, 0x15, 0x13,
    // 15 players
    0x11, 0x31, 0x51, 0x71, 0x82, 0x84, 0x86, 0x88, 0x68, 0x48, 0x28, 0x17, 0x15, 0x13, 0x44,
    // 16 players
    0x11, 0x31, 0x51, 0x71, 0x82, 0x84, 0x86, 0x88, 0x68, 0x48, 0x28, 0x17, 0x15, 0x13, 0x33, 0x66,
];

/// The square the `side`-th player on the board starts on, in a battle where
/// `players` fight.
///
/// A starbase that fights nobody makes one side more than there are players,
/// and the original goes on into the next layout for it.
#[must_use]
pub fn start_square(players: u8, side: u8) -> Option<Square> {
    let base = usize::from(players) * usize::from(players.checked_sub(1)?) / 2;
    let index = base + usize::from(side);
    START_SQUARES.get(index).map(|brc| Square::from_brc(*brc))
}

/// How far a token moves in a given round.
///
/// `speed` is the game's quarter-square index: `0` is half a square per round
/// and each step adds a quarter, so a speed of `2` is exactly one square and
/// `6` is two. Fractional speeds are realised by moving different distances in
/// different rounds — a 1½-square ship alternates 2 and 1 — which is why this
/// depends on the round number.
///
/// Reproduces the manual's "Movement in Squares per Round" table
/// (`MANUAL.PDF` p. 23-9) for every listed speed.
#[must_use]
pub fn movement_this_round(speed: u8, round: u8) -> u8 {
    let mut dxy = (u16::from(speed) + 2) / 4;
    match speed & 3 {
        0 => dxy += u16::from(round & 1 == 0),
        1 => dxy += u16::from(round & 3 != 2),
        3 => dxy += u16::from(round & 3 == 0),
        // A speed of exactly n squares moves n every round.
        _ => {}
    }
    u8::try_from(dxy).unwrap_or(u8::MAX)
}

/// Total squares a token covers over `rounds` rounds at a constant speed.
#[must_use]
pub fn movement_over(speed: u8, rounds: u8) -> u32 {
    (0..rounds)
        .map(|r| u32::from(movement_this_round(speed, r)))
        .sum()
}

/// A battle plan's tactic, which decides how a token picks its target.
///
/// The six the Battle Plans dialog offers, **in the order it offers them** —
/// which is the order they are stored in, since the dialog uses the combo's
/// index as the value (`BattlePlansDlg` fills the tactic combo from strings
/// `0x198`..`0x19d` and sets the selection to the stored nibble).
///
/// Three sources agree on the order: the `BattleTactic` enum in the NB09
/// symbols, that combo, and `MANUAL.PDF` p. 15-14, which lists the six in the
/// same sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Tactic {
    /// Run for the edge of the board.
    Disengage = 0,
    /// Run once damaged. Until then it behaves like *maximise damage*, which
    /// is what the manual says and what the scoring below does.
    DisengageIfChallenged = 1,
    /// Take as little damage as possible.
    MinimiseDamageToSelf = 2,
    /// Maximise damage dealt while always dealing some.
    MaximiseNetDamage = 3,
    /// Maximise the ratio of damage dealt to damage taken.
    MaximiseDamageRatio = 4,
    /// Maximise damage dealt, ignoring damage taken.
    MaximiseDamage = 5,
}

impl Tactic {
    /// Every tactic, in the dialog's order — which is stored-value order.
    pub const ALL: [Tactic; 6] = [
        Tactic::Disengage,
        Tactic::DisengageIfChallenged,
        Tactic::MinimiseDamageToSelf,
        Tactic::MaximiseNetDamage,
        Tactic::MaximiseDamageRatio,
        Tactic::MaximiseDamage,
    ];

    /// Decode the stored tactic nibble.
    #[must_use]
    pub fn from_raw(v: u8) -> Option<Self> {
        Some(match v {
            0 => Self::Disengage,
            1 => Self::DisengageIfChallenged,
            2 => Self::MinimiseDamageToSelf,
            3 => Self::MaximiseNetDamage,
            4 => Self::MaximiseDamageRatio,
            5 => Self::MaximiseDamage,
            _ => return None,
        })
    }

    /// What the dialog calls it (strings `0x198`..`0x19d`).
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Disengage => "Disengage",
            Self::DisengageIfChallenged => "Disengage if challenged",
            Self::MinimiseDamageToSelf => "Minimize damage to self",
            Self::MaximiseNetDamage => "Maximize net damage",
            Self::MaximiseDamageRatio => "Maximize damage ratio",
            Self::MaximiseDamage => "Maximize damage",
        }
    }
}

/// Score a candidate target, given the damage a token would deal and take.
///
/// Lower is better: the original picks the minimum score. The tactic decides
/// what is being minimised — damage taken, damage dealt (negated), or the
/// ratio between them.
#[must_use]
pub fn target_score(damage_given: i32, damage_taken: i32, tactic: Tactic) -> i32 {
    match tactic {
        // Only damage taken matters.
        Tactic::Disengage | Tactic::MinimiseDamageToSelf => damage_taken,
        // Only damage dealt matters; negate so more is better.
        Tactic::DisengageIfChallenged | Tactic::MaximiseDamage => -damage_given,
        // Ratio of dealt to taken, scaled by 100 and capped just below zero so
        // that any damage dealt still beats dealing none.
        Tactic::MaximiseNetDamage | Tactic::MaximiseDamageRatio => {
            if damage_given == 0 {
                damage_taken
            } else {
                let score = i64::from(-damage_given) * 100 / (i64::from(damage_taken) + 1);
                i32::try_from(score.min(-1)).unwrap_or(i32::MIN)
            }
        }
    }
}

/// Torpedo accuracy against a target, as a percentage.
///
/// Jammers reduce accuracy; battle computers reduce **inaccuracy**, which is
/// not the same thing and matters more the more accurate the torpedo already
/// is. When both are present they cancel one for one first
/// (`MANUAL.PDF` p. 23-6).
///
/// A 75% torpedo fired through a 50% battle computer is
/// `100 - (100 - 75) * 50 / 100 = 88%`, exactly the manual's worked example.
#[must_use]
pub fn torpedo_accuracy(base_pct: i32, jam_pct: i32, computer_pct: i32) -> i32 {
    let mut jam = jam_pct;
    let mut computer = computer_pct;

    // Jammers and battle computers cancel on a one-for-one basis.
    if jam != 0 && computer != 0 {
        let net = jam - computer;
        if net < 0 {
            computer = -net;
            jam = 0;
        } else {
            jam = net;
            computer = 0;
        }
    }

    let accuracy = if computer == 0 {
        if jam == 0 {
            base_pct
        } else {
            base_pct * (100 - jam) / 100
        }
    } else {
        100 - (100 - base_pct) * (100 - computer) / 100
    };

    accuracy.max(1)
}

/// How many of `count` torpedoes hit.
///
/// Each torpedo is rolled separately up to 200 of them; beyond that the
/// original takes the average instead, which keeps a big salvo cheap and
/// removes the variance.
pub fn torpedoes_hitting(count: i32, accuracy_pct: i32, rng: &mut Rng) -> i32 {
    if count == 0 || accuracy_pct == 0 {
        return 0;
    }
    let accuracy = accuracy_pct.max(1);
    if accuracy >= 100 {
        return count;
    }
    if count < 201 {
        (0..count)
            .filter(|_| i32::from(rng.random(100)) < accuracy)
            .count()
            .try_into()
            .unwrap_or(i32::MAX)
    } else {
        count * accuracy / 100
    }
}

/// How a volley of torpedoes is split between shots taken and shots held back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TorpedoSplit {
    /// Torpedoes that hit.
    pub hits: i32,
    /// Torpedoes that missed. These still splash the shields.
    pub misses: i32,
    /// Damage per torpedo, after the missile bonus.
    pub dp: i32,
}

impl TorpedoSplit {
    /// Torpedoes actually spent on this target — the rest stay in the tubes.
    #[must_use]
    pub fn fired(self) -> i32 {
        self.hits + self.misses
    }

    /// Shield damage from the misses: an eighth each.
    #[must_use]
    pub fn splash(self) -> i32 {
        self.misses * self.dp / 8
    }

    /// Damage from the hits, applied to shields **and** armour alike — each
    /// hit does `dp/2` to the pool and `dp/2` to the hull.
    #[must_use]
    pub fn strike(self) -> i32 {
        self.hits * self.dp / 2
    }
}

/// How many of a volley's torpedoes are spent on one target.
///
/// Source: the `hstTorp` arm of the firing loop in `battle.c`. A token does
/// **not** always empty its tubes: if the target would die to fewer torpedoes
/// than the token is carrying, it fires only as many as it needs and keeps the
/// rest for its next target. The loop walks the number of torpedoes committed
/// upward from the target's ship count until the armour they would strip
/// reaches what the target has left:
///
/// ```c
/// i = ptokTarget->csh;
/// if (i >= cTorpBase || cTorpHit * dp <= dpArmorLeft) {
///     cTorpFire = cTorpHit;  cTorpMiss = cTorpBase - cTorpHit;    // fire them all
/// } else {
///     for (; i <= cTorpBase; i++) {
///         cTorpFire = (i * cTorpHit + cTorpBase - 1) / cTorpBase;
///         cTorpMiss = i - cTorpFire;
///         dpShieldCur = max(dpShieldLeft - cTorpMiss * dp / 8, 0) - cTorpFire * dp / 2;
///         dpHitArmor  = cTorpFire * dp / 2;
///         if (dpShieldCur < 0) dpHitArmor -= dpShieldCur;
///         if (dpHitArmor >= dpArmorLeft) break;
///     }
/// }
/// ```
///
/// The hits are scaled with the committed count, rounding up, so the ratio of
/// hits to misses is preserved as the volley is trimmed — the roll has already
/// happened over the whole volley and is not re-run.
///
/// `hits` is the outcome of [`torpedoes_hitting`], and `shield_pool` and
/// `armour_left` are what the target has left across the whole stack.
#[must_use]
pub fn torpedo_split(
    available: i32,
    hits: i32,
    target_ships: i32,
    weapon: Weapon,
    shield_pool: i32,
    armour_left: i32,
) -> TorpedoSplit {
    // A missile hits twice as hard once the shields are gone.
    let dp = if weapon.missile && shield_pool <= 0 {
        weapon.dp * 2
    } else {
        weapon.dp
    };
    let split = |fired: i32, hits: i32| TorpedoSplit {
        hits,
        misses: fired - hits,
        dp,
    };

    if target_ships >= available || hits * dp <= armour_left {
        return split(available, hits);
    }

    let mut committed = target_ships;
    let mut chosen = split(committed, (committed * hits + available - 1) / available);
    while committed <= available {
        let fire = (committed * hits + available - 1) / available;
        chosen = split(committed, fire);
        let after_splash = (shield_pool - chosen.splash()).max(0);
        let shields_now = after_splash - chosen.strike();
        let mut into_armour = chosen.strike();
        if shields_now < 0 {
            into_armour -= shields_now;
        }
        if into_armour >= armour_left {
            break;
        }
        committed += 1;
    }
    chosen
}

/// Integer division rounding up, which the original spells as `(a + b - 1) / b`.
fn ceil_div(a: i32, b: i32) -> i32 {
    if b == 0 {
        return 0;
    }
    (a + b - 1) / b
}

/// Index of the Jihad Missile in [`crate::components::TORPEDOES`], the first of
/// the four missiles (`itorpJihadMissile`).
///
/// A missile does **double damage** against a target whose shields are already
/// down. The four run to the end of the table, so `item >= FIRST_MISSILE` is
/// the whole test the firing loop makes.
pub const FIRST_MISSILE: usize = 8;

/// A weapon fitted to a design, flattened out of its slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Weapon {
    /// Whether this is a beam or a torpedo launcher.
    pub torpedo: bool,
    /// Damage points per shot (per launcher, before any modifier).
    pub dp: i32,
    /// How many are fitted.
    pub count: i32,
    /// Maximum range in squares, including the extra square a starbase gets.
    pub range: i32,
    /// The weapon's own maximum range, which is what the falloff is measured
    /// against.
    pub nominal_range: i32,
    /// Firing initiative: the weapon's own, before the hull's base is added.
    pub initiative: i32,
    /// Base accuracy, for torpedoes.
    pub accuracy: i32,
    /// Ability flags; bit 0 marks a sapper (shields only).
    pub abilities: i32,
    /// Whether this torpedo is one of the four **missiles**, which do double
    /// damage to a target whose shields are already down (`part.hs.iItem >=
    /// itorpJihadMissile && <= itorpArmageddonMissile`).
    pub missile: bool,
}

impl Weapon {
    /// What this many ships put out with it in one volley, or how many
    /// torpedoes they launch.
    #[must_use]
    pub fn volley(self, ships: i32) -> i32 {
        if self.torpedo {
            self.count * ships
        } else {
            (self.dp * self.count).wrapping_mul(ships)
        }
    }

    /// How its hits show in the recording.
    #[must_use]
    pub fn flags(self) -> u8 {
        if self.torpedo {
            hit_flag::TORPEDO
        } else if self.dp >= 200 {
            hit_flag::HEAVY_BEAM
        } else {
            hit_flag::BEAM
        }
    }

    /// Whether this weapon only damages shields.
    #[must_use]
    pub fn is_sapper(self) -> bool {
        !self.torpedo && self.abilities & 1 != 0
    }

    /// Whether this is a **gattling**, which fires at every enemy in range at
    /// once rather than choosing one (`grfAbilities & 2`).
    ///
    /// Four beams carry it: the Mini Gun, the Gatling Gun, the Gatling Neutrino
    /// Cannon and the Big Mutha Cannon.
    #[must_use]
    pub fn is_gattling(self) -> bool {
        !self.torpedo && self.abilities & 2 != 0
    }
}

/// Damage a **gattling** does to one of its targets, before shields.
///
/// Source: the `grfAbilities & 2` branch of `FAttack`, which is a separate arm
/// taken before the ordinary beam path:
///
/// ```c
/// dp = part.pbeam->dp * cItem * ptok->csh;
/// if (ptok->pctCap) dp = dp * ptok->pctCap / 100;
/// dpT = dp;                                   /* the full volley, remembered */
/// for each enemy in range and of a targeted class:
///     if (ptokE->pctBeamDef < 100) dp = dp * ptokE->pctBeamDef / 100;
///     FDamageTok(ptokE, itok, &dp, 0, grfWeapon, sapper, NULL);
///     dp = dpT;                               /* reset for the next target */
/// ```
///
/// Two differences from an ordinary beam matter. There is **no range falloff**
/// — a gattling does the same damage at the edge of its reach as at point
/// blank — and `dp` is restored to the full volley for each target, so every
/// enemy in range takes the whole thing rather than sharing it out.
#[must_use]
pub fn gattling_damage(weapon: Weapon, ships: i32, capacitor_pct: i32, deflection_pct: i32) -> i32 {
    let mut dp = weapon.volley(ships);
    if capacitor_pct != 0 {
        dp = percent(dp, capacitor_pct);
    }
    if deflection_pct < 100 {
        dp = percent(dp, deflection_pct);
    }
    dp
}

/// A percentage of a number, in the 32 bits the original has for it: a volley
/// too large for them wraps round there too.
fn percent(value: i32, pct: i32) -> i32 {
    value.wrapping_mul(pct) / 100
}

/// Beam damage a volley ([`Weapon::volley`]) does to a target, before shields.
///
/// The order matters, because each step truncates. `FAttack` takes the whole
/// volley and then applies:
///
/// 1. the attacker's **capacitor**, scaling up;
/// 2. the target's **beam deflection**, scaling down;
/// 3. **range falloff**: `dp * (100 - 10 * range / max_range) / 100`, so a
///    tenth of the damage is lost at maximum range.
///
/// Note that the nominal range used for the falloff is the weapon's own, not
/// the extra square a starbase reaches with it.
#[must_use]
pub fn beam_damage(
    weapon: Weapon,
    volley: i32,
    range: i32,
    capacitor_pct: i32,
    beam_deflection_pct: i32,
) -> i32 {
    let mut dp = volley;
    if capacitor_pct != 0 {
        dp = percent(dp, capacitor_pct);
    }
    if beam_deflection_pct < 100 {
        dp = percent(dp, beam_deflection_pct);
    }
    if range > 0 && weapon.nominal_range > 0 {
        dp = percent(dp, 100 - 10 * range / weapon.nominal_range);
    }
    dp
}

/// A token's damage state: how many of its ships are hurt and how badly.
///
/// Stored packed as `pctSh:7, pctDp:9` — the percentage of the stack that is
/// damaged, and the damage each of those carries as a fraction of 500.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Damage {
    /// Percentage of the stack that is damaged, `0..=100`.
    pub pct_ships: i32,
    /// Damage on each of those ships, in 500ths of the design's armour.
    pub pct_damage: i32,
}

impl Damage {
    /// Unpack the stored word.
    #[must_use]
    pub fn from_raw(dv: u16) -> Self {
        Self {
            pct_ships: i32::from(dv & 0x7f),
            pct_damage: i32::from(dv >> 7),
        }
    }

    /// Pack back to the stored word.
    #[must_use]
    pub fn to_raw(self) -> u16 {
        let ships = u16::try_from(self.pct_ships.clamp(0, 127)).unwrap_or(0);
        let damage = u16::try_from(self.pct_damage.clamp(0, 511)).unwrap_or(0);
        ships | (damage << 7)
    }
}

/// The state of one token as far as taking damage is concerned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TokenState {
    /// Ships remaining in the stack.
    pub ships: i32,
    /// Shield points **per ship**; the stack's pool is this times `ships`.
    pub shields: i32,
    /// The design's armour, per ship.
    pub armor: i32,
    /// Accumulated damage.
    pub damage: Damage,
}

/// What strikes a token.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Strike {
    /// Damage that has to get through the shields first.
    pub damage: i32,
    /// Damage that goes to the armour whatever the shields hold: the other
    /// half of what torpedoes do.
    pub to_armour: i32,
    /// Whether it takes down shields and nothing else.
    pub shields_only: bool,
    /// The most ships it can destroy: a torpedo destroys no more than one.
    pub most_kills: i32,
}

impl Strike {
    /// A beam's.
    #[must_use]
    pub fn beam(damage: i32) -> Self {
        Self {
            damage,
            to_armour: 0,
            shields_only: false,
            most_kills: i32::MAX,
        }
    }

    /// One that stops at the shields: a sapper's, or torpedoes that missed.
    #[must_use]
    pub fn on_shields(damage: i32) -> Self {
        Self {
            shields_only: true,
            ..Self::beam(damage)
        }
    }
}

/// What one attack did to a token.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AttackResult {
    /// Shield points stripped.
    pub shield_damage: i32,
    /// Ships destroyed.
    pub ships_killed: i32,
    /// The token afterwards.
    pub after: TokenState,
    /// Damage left over, which the attacker turns on its next target.
    pub overflow: i32,
    /// Whether it got through to the armour.
    pub reached_armour: bool,
}

/// Apply damage to a token (`FDamageTok`, `30:5234` in 2.60i).
///
/// Shields pool across the whole stack and are stripped first. What gets
/// through kills ships one at a time, and **already-damaged ships die first**
/// because they cost less to finish off. Whatever is left after that is spread
/// over the survivors as fresh damage.
///
/// A starbase is one hull whose damage only adds up, by at least a five
/// hundredth of its armour a hit.
///
/// `None` is a strike on shields that are already down, which does nothing.
#[must_use]
pub fn apply_damage(state: TokenState, strike: Strike, starbase: bool) -> Option<AttackResult> {
    let mut after = state;
    let mut dp = strike.damage;
    let mut shield_damage = 0;
    if state.shields != 0 {
        let pool = state.shields.wrapping_mul(state.ships);
        shield_damage = dp.min(pool);
        after.shields = (pool - shield_damage) / state.ships;
        dp -= shield_damage;
    } else if strike.shields_only {
        return None;
    }
    if (dp == 0 || strike.shields_only) && strike.to_armour == 0 {
        return Some(AttackResult {
            shield_damage,
            ships_killed: 0,
            after,
            overflow: dp,
            reached_armour: false,
        });
    }
    dp += strike.to_armour;

    let armor = state.armor;
    let already = state.damage.pct_damage;
    if starbase {
        dp += armor.wrapping_mul(already) / 500;
        let dies = dp >= armor;
        let pct_damage = match dp.wrapping_mul(500) / armor {
            _ if dies => 500,
            same if same == already => same + 1,
            more => more,
        };
        after.ships = i32::from(!dies);
        after.damage = Damage {
            pct_ships: 100,
            pct_damage,
        };
        return Some(AttackResult {
            shield_damage,
            ships_killed: i32::from(dies),
            after,
            overflow: 0,
            reached_armour: true,
        });
    }

    // How many ships are damaged already, and by how much each.
    let (damaged, carried) = if already == 0 {
        (0, 0)
    } else {
        (
            (state.ships * state.damage.pct_ships / 100).max(1),
            (armor.wrapping_mul(already) / 500).max(1),
        )
    };
    let mut kills_left = strike.most_kills;
    let mut destroy = |ships: &mut i32, armor: i32| {
        while dp >= armor && *ships != 0 && kills_left != 0 {
            dp -= armor;
            *ships -= 1;
            kills_left -= 1;
        }
    };
    let mut still_damaged = damaged;
    destroy(&mut still_damaged, armor - carried);
    let mut ships = still_damaged + state.ships - damaged;
    destroy(&mut ships, armor);
    if kills_left <= 0 {
        dp = 0;
    }

    if ships != 0 {
        let damage = if dp != 0 {
            if still_damaged != 0 {
                dp += carried * still_damaged + ships - 1;
            }
            let each = (dp / ships).max(1);
            Damage {
                pct_ships: 100,
                pct_damage: ceil_div(each.wrapping_mul(500), armor).max(1),
            }
        } else if still_damaged != 0 {
            Damage {
                pct_ships: ceil_div(still_damaged * 100, ships),
                pct_damage: already,
            }
        } else {
            Damage::default()
        };
        after.damage = Damage {
            pct_damage: damage.pct_damage.min(499),
            ..damage
        };
        dp = 0;
    }
    after.ships = ships;
    Some(AttackResult {
        shield_damage,
        ships_killed: state.ships - ships,
        after,
        overflow: (dp - strike.to_armour).max(0),
        reached_armour: true,
    })
}

/// The highest firing initiative the game tracks.
pub const MAX_INITIATIVE: i32 = 63;

/// A token as the firing loop sees it: where it is, what it has, what it can
/// still take.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CombatToken {
    /// Owning player.
    pub player: u8,
    /// Whether the token is still in the battle.
    pub active: bool,
    /// Current square.
    pub square: Square,
    /// The hull's base initiative, added to each weapon's own.
    pub initiative_base: i32,
    /// Capacitor bonus, as a percentage; `0` for none.
    pub capacitor_pct: i32,
    /// Beam deflection, as a percentage; `100` for none.
    pub beam_deflection_pct: i32,
    /// Weapons fitted, from the design.
    pub weapons: Vec<Weapon>,
    /// Resource-plus-boranium cost of one ship, which sets how valuable this
    /// token is as a target.
    pub value: i32,
    /// Damage state.
    pub state: TokenState,
    /// The battle plan's tactic, which drives both targeting and movement.
    pub tactic: Tactic,
    /// Battle speed as the stored quarter-square index; see
    /// [`movement_this_round`].
    pub speed_index: u8,
    /// Squares of movement still available this round, which decides whether
    /// an enemy can close before the next exchange.
    pub moves_left: u8,
    /// Moves it still makes before it leaves the battle (`dzDis`), which it
    /// counts down as long as it disengages.
    pub disengage: u8,
    /// The class this token belongs to, for other tokens' target filters.
    pub class: TargetClass,
    /// What this token shoots at by preference.
    pub primary_target: TargetClass,
    /// What it falls back to.
    pub secondary_target: TargetClass,
    /// Whether it is a starbase.
    pub is_starbase: bool,
    /// Torpedo jamming, as a percentage.
    pub pct_jam: i32,
    /// Battle-computer accuracy bonus, as a percentage.
    pub pct_computer: i32,
    /// The stack's mass, which sets its place in the movement order —
    /// heaviest moves first. See [`jittered_mass`].
    pub mass: i32,
    /// The movement order's jitter (`TOK.dwt`): `Random(15)`, drawn when
    /// the token is built (`SpdOfShip`) and again for every active token
    /// after each round's movement. See [`jittered_mass`].
    pub jitter: u8,
    /// The players this token fights, as a bitmask (`rggrfAttack[iplr]`):
    /// a token only targets, scores and closes on tokens of those players.
    pub enemies: u16,
}

impl CombatToken {
    /// Whether this token can still shoot or be shot at.
    #[must_use]
    pub fn alive(&self) -> bool {
        self.active && self.state.ships > 0
    }

    /// Whether `other` belongs to a player this token fights.
    #[must_use]
    pub fn hostile(&self, other: &CombatToken) -> bool {
        other.player != self.player && self.enemies & (1u16 << (other.player & 15)) != 0
    }

    /// Take a strike, as the token of this number. What it did, and the damage
    /// left over.
    ///
    /// A ship whose plan is to disengage if challenged does so from the first
    /// damage to its armour on.
    fn take(&mut self, number: usize, strike: Strike, mut flags: u8) -> Option<(Hit, i32)> {
        let result = apply_damage(self.state, strike, self.is_starbase)?;
        self.state = result.after;
        self.active &= self.state.ships > 0;
        if result.reached_armour {
            if !self.is_starbase && self.tactic == Tactic::DisengageIfChallenged {
                self.tactic = Tactic::Disengage;
                self.disengage = DISENGAGE_MOVES;
            }
        } else if flags & hit_flag::TORPEDO != 0 {
            flags |= hit_flag::NO_HIT | hit_flag::DEFLECTED;
        }
        let hit = Hit {
            target: number,
            flags,
            shield_damage: result.shield_damage,
            ships_killed: result.ships_killed,
            damage_after: self.state.damage,
            reached_armour: result.reached_armour,
        };
        Some((hit, result.overflow))
    }

    /// The range of its longest weapon, in squares (`dxyLim`). An unarmed
    /// token has minus one in a field of four bits, which reads as fifteen.
    #[must_use]
    pub fn reach(&self) -> i32 {
        let ranges = self.weapons.iter().map(|w| w.range);
        ranges.max().unwrap_or(15)
    }

    /// The range of its shortest weapon (`dxyMax`), which an unarmed token has
    /// as in [`CombatToken::reach`].
    #[must_use]
    pub fn shortest_reach(&self) -> i32 {
        let ranges = self.weapons.iter().map(|w| w.range);
        ranges.min().unwrap_or(15)
    }

    /// The initiative one of its weapons fires at.
    #[must_use]
    pub fn fires_at(&self, weapon: &Weapon) -> i32 {
        (weapon.initiative + self.initiative_base).min(MAX_INITIATIVE)
    }

    /// The initiative each of this token's weapons fires at.
    #[must_use]
    pub fn firing_initiatives(&self) -> Vec<i32> {
        let mut out: Vec<i32> = self.weapons.iter().map(|w| self.fires_at(w)).collect();
        out.sort_unstable();
        out.dedup();
        out
    }
}

/// How a hit shows in the recording (`KILL.grfWeapon`), which decides what the
/// battle viewer draws.
pub mod hit_flag {
    /// A beam of less than 200 damage points.
    pub const BEAM: u8 = 0x01;
    /// A stronger beam.
    pub const HEAVY_BEAM: u8 = 0x02;
    /// A torpedo, or one of the four missiles.
    pub const TORPEDO: u8 = 0x04;
    /// Torpedoes the shields took whole.
    pub const NO_HIT: u8 = 0x40;
    /// Torpedoes that missed, or did not get through.
    pub const DEFLECTED: u8 = 0x80;
}

/// One token taking damage from another's fire.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hit {
    /// The token that was hit.
    pub target: usize,
    /// What hit it, from [`hit_flag`].
    pub flags: u8,
    /// Shield points stripped.
    pub shield_damage: i32,
    /// Ships destroyed.
    pub ships_killed: i32,
    /// The target's damage afterwards.
    pub damage_after: Damage,
    /// Whether it got to the armour.
    pub reached_armour: bool,
}

/// What one token's fire did at one initiative.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Volley {
    /// The token that fired.
    pub attacker: usize,
    /// The moves it had left to make its escape as it fired
    /// ([`CombatToken::disengage`]).
    pub disengage: u8,
    /// Everything it hit, in order.
    pub hits: Vec<Hit>,
}

/// How much a target is worth to a weapon: its price against the work of
/// destroying it, so that an expensive token that is nearly dead comes first.
/// A target worth nothing is not shot at.
#[must_use]
pub fn target_worth(attacker: &CombatToken, weapon: Weapon, target: &CombatToken) -> i32 {
    let ships = target.state.ships;
    // The price of the whole stack is cut to sixteen bits (`30:46c5` in 2.60i).
    let price = (target.value.wrapping_mul(ships) & 0xffff) * 100;
    let shields = target.state.shields * ships;
    let armour = armour_remaining(target.state).max(1);

    if weapon.torpedo {
        let mut accuracy = weapon.accuracy;
        if attacker.pct_computer >= target.pct_jam {
            accuracy += (100 - accuracy) * (attacker.pct_computer - target.pct_jam) / 100;
        } else {
            accuracy -= accuracy * (target.pct_jam - attacker.pct_computer) / 100;
        }
        if accuracy <= 0 {
            return 0;
        }
        // The torpedoes it takes for the armour alone, and for the shields
        // first and then for what is left of the armour, in hundredths.
        let through = if armour < 100_000 {
            armour * 200 / accuracy
        } else {
            armour / accuracy * 200
        };
        let on_shields = accuracy / 2 + (100 - accuracy) / 8;
        let shields_first = if shields < 100_000 {
            shields * 100 / on_shields
        } else {
            shields / on_shields * 100
        };
        let then_armour = armour
            .wrapping_sub(shields_first.wrapping_mul(accuracy) / 200)
            .wrapping_mul(100)
            / (accuracy * (1 + i32::from(weapon.missile)));
        let torpedoes = through.min(shields_first.wrapping_add(then_armour));
        return if torpedoes > 0 {
            (price / torpedoes).max(1)
        } else {
            0
        };
    }

    let value = if target.beam_deflection_pct < 100 {
        percent(price, target.beam_deflection_pct)
    } else {
        price
    };
    if weapon.is_sapper() {
        if shields <= 0 {
            0
        } else {
            ceil_div(value * 100, shields)
        }
    } else {
        (value * 100 / (armour + shields + 1)).max(1)
    }
}

/// Everything one token fires at one initiative (`FAttack`, `30:4310` in
/// 2.60i), slot by slot.
fn attack(tokens: &mut [CombatToken], attacker: usize, initiative: i32, rng: &mut Rng) -> Vec<Hit> {
    let us = tokens[attacker].clone();
    let mut hits = Vec::new();
    for &weapon in us.weapons.iter().filter(|w| us.fires_at(w) == initiative) {
        if weapon.is_gattling() {
            fire_gattling(tokens, &us, weapon, &mut hits);
        } else if weapon.torpedo {
            fire_torpedoes(tokens, attacker, weapon, rng, &mut hits);
        } else {
            fire_beam(tokens, attacker, weapon, &mut hits);
        }
    }
    hits
}

/// A gattling does not choose a target: every enemy in range takes the whole
/// volley, with no falloff and no spilling between them. It takes the union of
/// the two target classes, where the other weapons fall back from one to the
/// other.
fn fire_gattling(
    tokens: &mut [CombatToken],
    us: &CombatToken,
    weapon: Weapon,
    hits: &mut Vec<Hit>,
) {
    for (target, them) in tokens.iter_mut().enumerate() {
        if !them.alive()
            || !us.hostile(them)
            || i32::from(distance(us.square, them.square)) > weapon.range
            || !(is_target_of(them, us.primary_target) || is_target_of(them, us.secondary_target))
        {
            continue;
        }
        let dp = gattling_damage(
            weapon,
            us.state.ships,
            us.capacitor_pct,
            them.beam_deflection_pct,
        );
        let strike = Strike {
            shields_only: weapon.is_sapper(),
            ..Strike::beam(dp)
        };
        hits.extend(
            them.take(target, strike, weapon.flags())
                .map(|(hit, _)| hit),
        );
    }
}

/// A beam goes for one target at a time. What is left when that one is
/// destroyed, in proportion to what got through to it, goes on to the next.
fn fire_beam(tokens: &mut [CombatToken], attacker: usize, weapon: Weapon, hits: &mut Vec<Hit>) {
    let mut left = weapon.volley(tokens[attacker].state.ships);
    while left > 0 {
        let Some(target) = select_target(tokens, attacker, weapon) else {
            break;
        };
        let us = &tokens[attacker];
        let them = &tokens[target];
        let dp = beam_damage(
            weapon,
            left,
            i32::from(distance(us.square, them.square)),
            us.capacitor_pct,
            them.beam_deflection_pct,
        );
        let strike = Strike {
            shields_only: weapon.is_sapper(),
            ..Strike::beam(dp)
        };
        let Some((hit, overflow)) = tokens[target].take(target, strike, weapon.flags()) else {
            break;
        };
        hits.push(hit);
        if overflow <= 0 || dp <= 0 {
            break;
        }
        // Whole numbers while both fit in sixteen bits, and a long double's
        // precision beyond them.
        let remaining = if left < 0x1_0000 && overflow < 0x1_0000 {
            left.wrapping_mul(overflow) / dp
        } else {
            i32::try_from(i64::from(left) * i64::from(overflow) / i64::from(dp)).unwrap_or(i32::MAX)
        };
        left = remaining.min(left - 1);
    }
}

/// Torpedoes go for one target at a time too, no more at each than
/// [`torpedo_split`] says it takes. The ones that miss hit its shields, and
/// then the ones that hit do half their damage to what is left of the shields
/// and half to the armour.
fn fire_torpedoes(
    tokens: &mut [CombatToken],
    attacker: usize,
    weapon: Weapon,
    rng: &mut Rng,
    hits: &mut Vec<Hit>,
) {
    let mut left = weapon.volley(tokens[attacker].state.ships);
    while left > 0 {
        let Some(target) = select_target(tokens, attacker, weapon) else {
            break;
        };
        let computer = tokens[attacker].pct_computer;
        let them = &mut tokens[target];
        let accuracy = torpedo_accuracy(weapon.accuracy, them.pct_jam, computer);
        let split = torpedo_split(
            left,
            torpedoes_hitting(left, accuracy, rng),
            them.state.ships,
            weapon,
            them.state.shields * them.state.ships,
            armour_remaining(them.state),
        );
        if split.splash() > 0 {
            let flags = weapon.flags() | hit_flag::DEFLECTED;
            let missed = them.take(target, Strike::on_shields(split.splash()), flags);
            hits.extend(missed.map(|(hit, _)| hit));
        }
        let strike = Strike {
            to_armour: split.strike(),
            most_kills: split.fired(),
            ..Strike::beam(split.strike())
        };
        let landed = them.take(target, strike, weapon.flags());
        hits.extend(landed.map(|(hit, _)| hit));
        left -= split.fired();
    }
}

/// Armour points a stack has left, across every ship in it.
///
/// `dpArmorLeft = dpSingle * csh`, less what the already-damaged ships are
/// carrying: `dpSingle * pctDp / 10 * pctSh / 10 * csh / 500`.
#[must_use]
pub fn armour_remaining(state: TokenState) -> i32 {
    let whole = state.armor.wrapping_mul(state.ships);
    let Damage {
        pct_ships,
        pct_damage,
    } = state.damage;
    let damaged = state.armor.wrapping_mul(pct_damage) / 10 * pct_ships / 10;
    whole - damaged.wrapping_mul(state.ships) / 500
}

/// The players who still have a token on the board, as a bitmask.
#[must_use]
pub fn players_left(tokens: &[CombatToken]) -> u16 {
    tokens
        .iter()
        .filter(|t| t.alive())
        .fold(0, |players, t| players | 1 << (t.player & 15))
}

/// Resolve one round of firing at the tokens' current positions.
///
/// Weapons fire in **initiative order**, highest first, where a weapon's
/// initiative is its own plus its hull's base. Everything at the same
/// initiative fires before anything below it, so a fast ship can destroy a
/// slower one before it ever shoots.
///
/// Within one initiative the original scans the token array **backwards**, so
/// the later token fires first. The array itself was shuffled at the start of
/// the battle (`RandomizeTokOrder`), and a recording stores it post-shuffle.
/// Nobody fires once a single player is left.
pub fn fire_round(tokens: &mut [CombatToken], rng: &mut Rng) -> Vec<Volley> {
    fire_round_with_stop(tokens, rng).0
}

/// The token where the firing scan found only one side left. Even a
/// destroyed token can stop it: the side check precedes the alive check.
pub(crate) fn fire_round_with_stop(
    tokens: &mut [CombatToken],
    rng: &mut Rng,
) -> (Vec<Volley>, Option<usize>) {
    let mut volleys = Vec::new();
    for initiative in (0..=MAX_INITIATIVE).rev() {
        for attacker in (0..tokens.len()).rev() {
            let us = &tokens[attacker];
            if !us.weapons.iter().any(|w| us.fires_at(w) == initiative) {
                continue;
            }
            if players_left(tokens).count_ones() < 2 {
                return (volleys, Some(attacker));
            }
            if !us.alive() {
                continue;
            }
            let disengage = us.disengage;
            let hits = attack(tokens, attacker, initiative, rng);
            if !hits.is_empty() {
                volleys.push(Volley {
                    attacker,
                    disengage,
                    hits,
                });
            }
        }
    }
    (volleys, None)
}

/// The moves a disengaging token makes before it leaves (`dzDis = 7`,
/// `CheckTarget`).
pub const DISENGAGE_MOVES: u8 = 7;

/// How many movement phases a round has.
///
/// The battle loop runs `for (j = 3; j > 0; j--)` inside each round, and a
/// token moves in phase `j` only when `j <= dMovesLeft`. A token with one move
/// therefore moves in the **last** phase and one with three moves in every
/// phase, which is what staggers slow ships behind fast ones.
pub const MOVEMENT_PHASES: u8 = 3;

/// A token's mass as the movement sweep ranks it (`FDoCoolBattle`,
/// `10f0:91f0`): `wt + wt × (2 × (dwt − 7)) / 100`, the product and quotient
/// signed and the quotient truncated toward zero — `dwt` of 0 makes it
/// fourteen percent lighter, 15 sixteen percent heavier, 7 leaves it alone.
/// (`__aFlshl` of `dwt − 7` by one is the doubling; the reconstruction that
/// read it as `1 << (dwt − 7)` had the operands crossed.)
#[must_use]
pub fn jittered_mass(token: &CombatToken) -> i32 {
    let wt = i64::from(token.mass);
    let jitter = wt * (2 * (i64::from(token.jitter) - 7)) / 100;
    i32::try_from(wt + jitter).unwrap_or(i32::MAX)
}

/// The draw every active token takes after a round's movement
/// (`FDoCoolBattle`, `10f0:92d0`): a new `dwt` of `Random(15)`, in token
/// order.
pub fn reroll_jitter(tokens: &mut [CombatToken], rng: &mut Rng) {
    for token in tokens.iter_mut().filter(|t| t.active) {
        token.jitter = u8::try_from(rng.random(15)).unwrap_or(0);
    }
}

/// Where a token would like to be, and how it gets there.
///
/// Source: `DxyMoveTokTo` (`10f0:5f18`; `30:3c7a` in 2.60i), with the scores
/// of [`score_square`].
///
/// Every stage of the choice breaks ties with `Random`, so a token's movement
/// cannot be reproduced without the generator in the same state.
///
/// A token that scores its current square best simply stays. One with nothing
/// to engage in reach heads for the nearest enemy it could hurt
/// ([`MoveSearch::beeline`]), but it scores the squares around it all the same
/// (`30:3eb6` in 2.60i), and draws for the ties among them.
pub fn choose_move(
    tokens: &[CombatToken],
    mover: usize,
    search: MoveSearch,
    rng: &mut Rng,
) -> Square {
    let token = &tokens[mover];
    let here = token.square;
    let radius = search.radius.max(1);

    let x0 = i32::from(here.x);
    let y0 = i32::from(here.y);
    let board = i32::from(BOARD_SIZE) - 1;

    // The eight neighbours plus the current square, kept because the
    // step-toward logic below chooses among them by score.
    let mut near = [[i32::MAX; 3]; 3];

    let mut best_score = i32::MAX;
    let mut best_distance = i32::MAX;
    let mut ties = 0;
    let mut best = here;

    for x in (x0 - radius).max(0)..=(x0 + radius).min(board) {
        for y in (y0 - radius).max(0)..=(y0 + radius).min(board) {
            let square = Square::new(x as u8, y as u8);
            let mut score = score_square(tokens, mover, square, rng);

            // Disengaging tokens avoid piling onto friends and prefer to move.
            if token.tactic == Tactic::Disengage {
                // The original counts every token of ours on the square,
                // whether or not it still has ships.
                let crowd = tokens
                    .iter()
                    .filter(|t| t.player == token.player && t.square == square)
                    .count();
                score += 2 * i32::try_from(crowd).unwrap_or(0);
                if square == here {
                    score -= 1;
                }
            }

            let away = i32::from(distance(here, square));
            if away <= 1 {
                near[(x - x0 + 1) as usize][(y - y0 + 1) as usize] = score;
            }

            // Better score wins; equal score prefers the nearer square; an
            // exact tie is broken by reservoir sampling, as the original does.
            if score < best_score || (score == best_score && away <= best_distance) {
                if score == best_score && away == best_distance {
                    ties += 1;
                    if rng.random(i16::try_from(ties).unwrap_or(i16::MAX)) == 0 {
                        best = square;
                    }
                } else {
                    ties = 1;
                    best_score = score;
                    best_distance = away;
                    best = square;
                }
            }
        }
    }

    let best = search.beeline.unwrap_or(best);
    if distance(here, best) <= 1 {
        return best;
    }
    step_toward(near, here, best, rng)
}

/// Take one step from `here` toward `target`, choosing among the neighbours by
/// their scores.
///
/// A diagonal target is approached diagonally. When the target is straight
/// along one axis the token still picks which of the three squares on that
/// side to use, by score, breaking ties randomly — which is why two identical
/// ships closing on each other do not always take the same path.
fn step_toward(near: [[i32; 3]; 3], here: Square, target: Square, rng: &mut Rng) -> Square {
    let dx = i32::from(target.x) - i32::from(here.x);
    let dy = i32::from(target.y) - i32::from(here.y);
    let mut x = i32::from(here.x);
    let mut y = i32::from(here.y);

    if dx.abs() == dy.abs() {
        x += dx.signum();
        y += dy.signum();
    } else if dx == 0 {
        let col = usize::from(dy > 0) * 2;
        y += if dy > 0 { 1 } else { -1 };
        x += pick_lowest(&[near[0][col], near[1][col], near[2][col]], rng) - 1;
    } else if dy == 0 {
        let row = usize::from(dx > 0) * 2;
        x += if dx > 0 { 1 } else { -1 };
        y += pick_lowest(&[near[row][0], near[row][1], near[row][2]], rng) - 1;
    } else {
        // Neither straight nor diagonal: try the corner, and the square that
        // keeps moving along the longer axis.
        let cx = usize::from(dx > 0) * 2;
        let cy = usize::from(dy > 0) * 2;
        let second = if dx.abs() > dy.abs() {
            (cx, 1)
        } else {
            (1, cy)
        };
        let take_first = near[cx][cy] < near[second.0][second.1]
            || (near[cx][cy] == near[second.0][second.1] && rng.random(2) == 0);
        let (px, py) = if take_first { (cx, cy) } else { second };
        x += i32::try_from(px).unwrap_or(1) - 1;
        y += i32::try_from(py).unwrap_or(1) - 1;
    }

    Square::new(
        x.clamp(0, i32::from(BOARD_SIZE) - 1) as u8,
        y.clamp(0, i32::from(BOARD_SIZE) - 1) as u8,
    )
}

/// Index of the lowest of three scores, ties broken randomly.
fn pick_lowest(scores: &[i32; 3], rng: &mut Rng) -> i32 {
    let lowest = *scores.iter().min().unwrap_or(&0);
    let count = scores.iter().filter(|s| **s == lowest).count();
    let mut nth = rng.random(i16::try_from(count).unwrap_or(1));
    for (i, s) in scores.iter().enumerate() {
        if *s == lowest {
            if nth == 0 {
                return i32::try_from(i).unwrap_or(1);
            }
            nth -= 1;
        }
    }
    1
}

/// Damage one token would do to another at a given range.
///
/// Source: `DpFromPtokBrcToBrc` (`10f0:4d2e`; `30:315a` in 2.60i). This is the
/// *estimate* that drives target scoring and movement, not the resolution of
/// an actual shot — the two differ, and it is worth knowing which is which.
///
/// Torpedoes are counted two hundred times over, so that misses can contribute
/// a fraction of a torpedo's damage to shields. That is enough of them for the
/// average ([`torpedoes_hitting`]) unless a single one is fired, for which the
/// original rolls two hundred times each time it looks at a square.
///
/// `proximity` drops both the range checks, so a token can weigh threats that
/// cannot quite reach it yet. A disengaging token uses it.
#[must_use]
pub fn damage_estimate(
    attacker: &CombatToken,
    target: &CombatToken,
    range: i32,
    proximity: bool,
    rng: &mut Rng,
) -> i32 {
    // Past its longest weapon nothing it carries is worth evaluating.
    if !proximity && range > attacker.reach() {
        return 0;
    }

    let mut total = 0;
    for w in &attacker.weapons {
        let out_of_range = range > w.range;
        if out_of_range && !proximity {
            continue;
        }

        let mut dp = if w.torpedo {
            let salvo = w.volley(attacker.state.ships) * 200;
            let accuracy = torpedo_accuracy(w.accuracy, target.pct_jam, attacker.pct_computer);
            let hits = torpedoes_hitting(salvo, accuracy, rng);
            let mut dp = hits.wrapping_mul(w.dp) / 200;
            if target.state.shields > 0 {
                // The ones that miss still splash the shields, for an eighth
                // of their damage each.
                dp += (salvo - hits).wrapping_mul(w.dp) / 1600;
            }
            dp
        } else {
            // The estimate applies the range falloff *before* beam
            // deflection, and over a starbase's extra square of range, where
            // [`beam_damage`] does neither.
            let mut dp = w.volley(1);
            if attacker.capacitor_pct != 0 {
                dp = percent(dp, attacker.capacitor_pct);
            }
            if range > 0 && w.range > 0 {
                dp -= dp.wrapping_mul(range) / 10 / w.range;
            }
            if target.beam_deflection_pct < 100 {
                dp = percent(dp, target.beam_deflection_pct);
            }
            if w.is_sapper() {
                // A sapper cannot do more than the shields it is there to
                // strip.
                dp = dp.min(target.state.shields * attacker.state.ships);
            }
            dp
        };

        if out_of_range {
            // Beyond reach the threat is discounted the further away it is,
            // but never below one point per launcher.
            dp = (dp / (range + 10 - w.range)).max(w.count);
        }

        // Beam damage is per ship; the torpedoes are every ship's already.
        total += if w.torpedo {
            dp
        } else {
            dp.wrapping_mul(attacker.state.ships)
        };
    }

    // Never more than the target could still absorb: shields plus armour,
    // less whatever damage it is already carrying.
    if !proximity {
        let state = target.state;
        let mut capacity = (state.shields + state.armor).wrapping_mul(state.ships);
        if state.damage != Damage::default() && capacity > 0 {
            let whole = state.armor.wrapping_mul(state.ships);
            capacity = (capacity - (whole - armour_remaining(state))).max(1);
        }
        total = total.min(capacity);
    }
    total
}

/// How good a square would be for a token, lower being better.
///
/// Source: `ScoreGuessBattleDamage` (`10f0:598c`), transcribed from the
/// disassembly because the decompiler loses which token is which across the
/// nested damage-estimate calls.
///
/// For every enemy it could engage, the token asks: *if that enemy moves to
/// whichever range suits them best, what does the exchange look like there?*
/// It then keeps the **best damage it could deal** to any one of them and the
/// **total damage it would take** from all of them, and combines the two by
/// its own tactic.
///
/// The range band an enemy can reach is the crux, and it is what makes the
/// scoring discriminate between squares that otherwise tie: an enemy with at
/// least as many moves left as the mover can close by one square, so the band
/// runs from one nearer to the furthest corner of their reachable box.
#[must_use]
pub fn score_square(tokens: &[CombatToken], mover: usize, square: Square, rng: &mut Rng) -> i32 {
    let us = &tokens[mover];
    let mut given_best = 0;
    let mut taken_total = 0;
    let board = i32::from(BOARD_SIZE) - 1;

    // The plan hunts its primary class if anything of that class is present,
    // and falls back to the secondary otherwise — decided once, for the whole
    // scoring pass, exactly as `DxyMoveTokTo` does.
    let hunting = if primary_target_exists(tokens, mover) {
        us.primary_target
    } else {
        us.secondary_target
    };

    for (i, them) in tokens.iter().enumerate() {
        if i == mover || !them.alive() || !us.hostile(them) {
            continue;
        }
        // A token of the wrong class still threatens us; we just cannot shoot
        // back at it. So it contributes to what we take but not to what we
        // deal.
        let we_attack = is_target_of(them, hunting);

        let straight = i32::from(distance(square, them.square));

        // Can this enemy close on us? Only if they have at least as much
        // movement left as we do.
        let closes = i32::from(them.moves_left >= us.moves_left);
        let (near, far) = if closes == 0 {
            (straight, straight)
        } else {
            let ex = i32::from(them.square.x);
            let ey = i32::from(them.square.y);
            let mut far = straight;
            for x in [ex - closes, ex + closes] {
                for y in [ey - closes, ey + closes] {
                    let corner = Square::new(x.clamp(0, board) as u8, y.clamp(0, board) as u8);
                    far = far.max(i32::from(distance(square, corner)));
                }
            }
            ((straight - closes).max(0), far)
        };

        // The enemy will pick whichever range in that band suits their tactic.
        let proximity = us.tactic == Tactic::Disengage;
        let mut their_best = 30_000_000;
        let mut taken_at_best = 0;
        let mut given_at_best = 0;

        for range in near..=far {
            let given = if we_attack {
                damage_estimate(us, them, range, false, rng)
            } else {
                0
            };
            let taken = damage_estimate(them, us, range, proximity, rng);
            // Scored from the enemy's point of view, with the enemy's tactic:
            // what they deal is `taken`, what they suffer is `given`.
            let theirs = target_score(taken, given, them.tactic);
            if theirs <= their_best {
                their_best = theirs;
                taken_at_best = taken;
                given_at_best = given;
            }
        }

        given_best = given_best.max(given_at_best);
        taken_total += taken_at_best;
    }

    target_score(given_best, taken_total, us.tactic)
}

/// What class of ship a battle plan will shoot at.
///
/// The eight the Battle Plans dialog's two target combos offer, in the order
/// they are offered — which is the stored order, as with [`Tactic`]. The
/// captions are strings `0x190`..`0x197`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum TargetClass {
    /// Nothing; the token is disengaging.
    None = 0,
    /// Anything.
    Any = 1,
    /// Starbases only.
    Starbase = 2,
    /// Armed ships.
    ArmedShips = 3,
    /// Bombers and freighters.
    BombersFreighters = 4,
    /// Unarmed ships.
    UnarmedShips = 5,
    /// Fuel transports.
    FuelTransports = 6,
    /// Freighters.
    Freighters = 7,
}

impl TargetClass {
    /// Every class, in the dialog's order — which is stored-value order.
    pub const ALL: [TargetClass; 8] = [
        TargetClass::None,
        TargetClass::Any,
        TargetClass::Starbase,
        TargetClass::ArmedShips,
        TargetClass::BombersFreighters,
        TargetClass::UnarmedShips,
        TargetClass::FuelTransports,
        TargetClass::Freighters,
    ];

    /// What the dialog calls it (strings `0x190`..`0x197`).
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::None => "None/Disengage",
            Self::Any => "Any",
            Self::Starbase => "Starbase",
            Self::ArmedShips => "Armed Ships",
            Self::BombersFreighters => "Bombers/Freighters",
            Self::UnarmedShips => "Unarmed Ships",
            Self::FuelTransports => "Fuel Transports",
            Self::Freighters => "Freighters",
        }
    }

    /// Decode a stored target nibble.
    #[must_use]
    pub fn from_raw(v: u8) -> Self {
        match v {
            1 => Self::Any,
            2 => Self::Starbase,
            3 => Self::ArmedShips,
            4 => Self::BombersFreighters,
            5 => Self::UnarmedShips,
            6 => Self::FuelTransports,
            7 => Self::Freighters,
            _ => Self::None,
        }
    }
}

/// Whether a token belongs to the class a battle plan is hunting.
///
/// Source: `FIsTargetOfMdTarget` (`battle.c`). Two classes are broader than
/// their name: "bombers and freighters" also matches plain freighters, and
/// "unarmed ships" matches freighters and fuel transports too.
#[must_use]
pub fn is_target_of(token: &CombatToken, class: TargetClass) -> bool {
    match class {
        TargetClass::None => false,
        TargetClass::Any => true,
        TargetClass::Starbase => token.is_starbase,
        TargetClass::ArmedShips | TargetClass::FuelTransports | TargetClass::Freighters => {
            token.class == class
        }
        TargetClass::BombersFreighters => {
            token.class == TargetClass::BombersFreighters || token.class == TargetClass::Freighters
        }
        TargetClass::UnarmedShips => {
            token.class == TargetClass::UnarmedShips
                || token.class == TargetClass::Freighters
                || token.class == TargetClass::FuelTransports
        }
    }
}

/// Pick a token's target, honouring its primary and secondary target classes.
///
/// Source: the target loop in `FAttack`, which runs **twice**:
///
/// ```c
/// fPrimary = fTrue;
/// while (fPrimary >= 0) {
///     scoreBest = 0; ptokTarget = NULL;
///     for each enemy in range:
///         if (!FIsTargetOfMdTarget(ptokE, fPrimary ? ptok->mdTarget1 : ptok->mdTarget2))
///             continue;
///         ... score it ...
///     if (ptokTarget) break;
///     fPrimary--;
/// }
/// ```
///
/// So the secondary class is a **fallback, not an alternative**: a token with a
/// primary target in range never shoots at its secondary, however much more
/// attractive that one would be on value alone. This is what makes "Armed
/// Ships / Any" behave differently from "Any / Armed Ships".
///
/// The gattling arm is the exception and does not use this — it takes the
/// *union* of the two classes, because it fires at everything at once.
#[must_use]
pub fn select_target(tokens: &[CombatToken], attacker: usize, weapon: Weapon) -> Option<usize> {
    let us = &tokens[attacker];
    for class in [us.primary_target, us.secondary_target] {
        let mut best: Option<(usize, i32)> = None;
        for (i, them) in tokens.iter().enumerate() {
            if i == attacker || !them.alive() || !us.hostile(them) {
                continue;
            }
            if i32::from(distance(us.square, them.square)) > weapon.range {
                continue;
            }
            if !is_target_of(them, class) {
                continue;
            }
            let score = target_worth(us, weapon, them);
            if score > 0 && best.is_none_or(|(_, b)| score > b) {
                best = Some((i, score));
            }
        }
        if let Some((target, _)) = best {
            return Some(target);
        }
    }
    None
}

/// Whether any enemy of the token's primary target class is present.
///
/// Source: `FDoesPrimaryTargetTypeExist`. Decided once per movement decision,
/// not per candidate square.
#[must_use]
pub fn primary_target_exists(tokens: &[CombatToken], mover: usize) -> bool {
    let us = &tokens[mover];
    tokens.iter().enumerate().any(|(i, them)| {
        i != mover && them.alive() && us.hostile(them) && is_target_of(them, us.primary_target)
    })
}

/// How far a token looks when deciding where to move, and where to head if
/// nothing is worth engaging.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MoveSearch {
    /// Radius of squares to score around the current position.
    pub radius: i32,
    /// When no valid target is within reach, the square to head toward
    /// instead — the nearest enemy the token could actually hurt.
    pub beeline: Option<Square>,
}

/// Decide the search radius for a token's move.
///
/// Source: `DzMoveRangeToConsider` (`10f0:5312`; `30:356e` in 2.60i).
///
/// If any target of the right class is close enough that the token could
/// engage it — its distance, plus one if that enemy can close as fast, within
/// the token's weapon reach plus its remaining movement — the token searches
/// out to its full remaining movement and picks a square normally. A token out
/// for damage wants every weapon in reach, not only the longest, and a sapper
/// is no reach at all against shields that are down.
///
/// If nothing is in reach it looks no further than the squares around it and
/// heads for the nearest enemy it could hurt, which is why fleets close across
/// an empty board in a straight line rather than dithering.
#[must_use]
pub fn move_search(
    tokens: &[CombatToken],
    mover: usize,
    primary: bool,
    rng: &mut Rng,
) -> MoveSearch {
    let us = &tokens[mover];
    let moves = i32::from(us.moves_left);
    let class = if primary {
        us.primary_target
    } else {
        us.secondary_target
    };
    let reach = us.reach();
    let wanted = if matches!(
        us.tactic,
        Tactic::MaximiseDamage | Tactic::MaximiseNetDamage
    ) {
        us.shortest_reach()
    } else {
        reach
    };
    // Only a sapper of range three can be what gives a token its reach.
    let on_armour = if reach == 3 {
        let beams = us.weapons.iter().filter(|w| !w.torpedo && !w.is_sapper());
        beams.map(|w| w.nominal_range).max().unwrap_or(-1)
    } else {
        reach
    };

    let mut nearest = i32::from(BOARD_SIZE);
    let mut beeline = None;
    for them in tokens {
        if !them.alive() || !us.hostile(them) || !is_target_of(them, class) {
            continue;
        }
        let mut dz = i32::from(distance(us.square, them.square));
        if them.moves_left >= us.moves_left {
            dz += 1;
        }
        let does_harm = them.state.shields > 0 || on_armour == reach || dz <= on_armour + moves;
        if dz <= wanted + moves && does_harm {
            return MoveSearch {
                radius: moves,
                beeline: None,
            };
        }
        if dz < nearest && damage_estimate(us, them, 0, false, rng) > 0 {
            nearest = dz;
            beeline = Some(them.square);
        }
    }

    MoveSearch { radius: 1, beeline }
}

#[cfg(test)]
mod tactic_tests {
    use super::*;

    /// The stored order, which the dialog's combo and the manual both give.
    #[test]
    fn the_six_tactics_are_stored_in_the_order_the_dialog_lists_them() {
        let names: Vec<&str> = Tactic::ALL.iter().map(|t| t.name()).collect();
        assert_eq!(
            names,
            [
                "Disengage",
                "Disengage if challenged",
                "Minimize damage to self",
                "Maximize net damage",
                "Maximize damage ratio",
                "Maximize damage",
            ]
        );
        for (value, tactic) in Tactic::ALL.iter().enumerate() {
            let raw = u8::try_from(value).expect("six of them");
            assert_eq!(Tactic::from_raw(raw), Some(*tactic));
            assert_eq!(*tactic as u8, raw);
        }
        assert_eq!(Tactic::from_raw(6), None, "the seventh is out of range");
    }

    /// `ScoreFromGiveAndTakeAndTactic` groups the six into three by **value**:
    /// `{0, 2}` score by damage taken, `{1, 5}` by damage given, and `{3, 4}`
    /// by the ratio. The manual agrees on the middle pair — "Disengage if
    /// challenged behaves like Maximize damage until the token takes damage"
    /// (p. 15-14).
    #[test]
    fn the_scoring_groups_the_tactics_by_their_stored_value() {
        let score = |value: u8| target_score(40, 10, Tactic::from_raw(value).expect("a tactic"));
        assert_eq!(score(0), 10, "Disengage scores by damage taken");
        assert_eq!(score(2), 10, "Minimize damage to self does too");
        assert_eq!(
            score(1),
            -40,
            "Disengage if challenged scores by damage given"
        );
        assert_eq!(score(5), -40, "and so does Maximize damage");
        // -40 * 100 / (10 + 1)
        assert_eq!(score(3), -363, "Maximize net damage takes the ratio");
        assert_eq!(score(4), -363, "and so does Maximize damage ratio");
    }

    /// The eight target classes, likewise.
    #[test]
    fn the_eight_target_classes_are_stored_in_the_order_the_dialog_lists_them() {
        let names: Vec<&str> = TargetClass::ALL.iter().map(|c| c.name()).collect();
        assert_eq!(
            names,
            [
                "None/Disengage",
                "Any",
                "Starbase",
                "Armed Ships",
                "Bombers/Freighters",
                "Unarmed Ships",
                "Fuel Transports",
                "Freighters",
            ]
        );
        for (value, class) in TargetClass::ALL.iter().enumerate() {
            let raw = u8::try_from(value).expect("eight of them");
            assert_eq!(TargetClass::from_raw(raw), *class);
            assert_eq!(*class as u8, raw);
        }
    }

    /// The five stock plans, read through the enumerations.
    #[test]
    fn the_stock_plans_make_sense_read_this_way() {
        let plans = crate::default_battle_plans(0);
        let tactic = |slot: usize| Tactic::from_raw(plans[slot].tactic_nibble()).expect("a tactic");
        let primary = |slot: usize| TargetClass::from_raw(plans[slot].primary_target);

        // Sniper picks on what cannot shoot back and leaves the moment it is
        // hit; Chicken does not fight at all. Both only read that way with the
        // tactics in their stored order.
        assert_eq!(plans[3].name, "Sniper");
        assert_eq!(tactic(3), Tactic::DisengageIfChallenged);
        assert_eq!(primary(3), TargetClass::UnarmedShips);
        assert_eq!(plans[4].name, "Chicken");
        assert_eq!(tactic(4), Tactic::Disengage);
        assert_eq!(plans[4].plan_id, 4);
        assert_eq!(primary(4), TargetClass::Any);
        // Kill Starbase does what it says.
        assert_eq!(primary(1), TargetClass::Starbase);
    }
}

#[cfg(test)]
mod gattling_tests {
    use super::*;

    fn beam(dp: i32, count: i32, abilities: i32, range: i32) -> Weapon {
        Weapon {
            torpedo: false,
            dp,
            count,
            range,
            nominal_range: range,
            initiative: 0,
            accuracy: 100,
            abilities,
            missile: false,
        }
    }

    /// Only four beams are gattlings, and a sapper is not one of them.
    #[test]
    fn the_ability_bit_picks_out_the_gattlings() {
        use crate::components::BEAMS;
        let names: Vec<&str> = BEAMS
            .iter()
            .filter(|b| b.abilities & 2 != 0)
            .map(|b| b.name)
            .collect();
        assert_eq!(
            names,
            [
                "Mini Gun",
                "Gatling Gun",
                "Gatling Neutrino Cannon",
                "Big Mutha Cannon"
            ]
        );
        assert!(beam(10, 1, 2, 2).is_gattling());
        assert!(
            !beam(10, 1, 1, 2).is_gattling(),
            "a sapper is not a gattling"
        );
        assert!(!beam(10, 1, 0, 2).is_gattling());
    }

    /// A gattling does not lose damage with range, where an ordinary beam of
    /// the same reach does.
    #[test]
    fn a_gattling_does_not_fall_off_with_range() {
        let w = beam(20, 2, 2, 3);
        let point_blank = gattling_damage(w, 5, 0, 100);
        assert_eq!(point_blank, 20 * 2 * 5);
        // At the edge of its reach it does exactly the same.
        assert_eq!(gattling_damage(w, 5, 0, 100), point_blank);
        // The ordinary beam path does lose damage out there.
        assert!(beam_damage(w, w.volley(5), 3, 0, 100) < point_blank);
        // Capacitor scales up, deflection scales down.
        assert_eq!(gattling_damage(w, 5, 120, 100), 200 * 120 / 100);
        assert_eq!(gattling_damage(w, 5, 0, 90), 200 * 90 / 100);
    }

    /// Every enemy in range takes the whole volley, and one out of range takes
    /// nothing.
    #[test]
    fn a_gattling_hits_everything_in_range_at_full_strength() {
        let w = beam(50, 1, 2, 1);
        let mut tokens = Vec::new();
        for (i, (player, x)) in [(0u8, 0u8), (1, 0), (1, 1), (1, 5)].into_iter().enumerate() {
            tokens.push(CombatToken {
                tactic: Tactic::MaximiseDamage,
                speed_index: 0,
                moves_left: 0,
                class: TargetClass::ArmedShips,
                primary_target: TargetClass::Any,
                secondary_target: TargetClass::Any,
                is_starbase: false,
                pct_jam: 0,
                pct_computer: 0,
                mass: 0,
                jitter: 7,
                disengage: 0,
                enemies: 0xffff,
                player,
                active: true,
                square: Square::new(x, 0),
                initiative_base: 0,
                capacitor_pct: 0,
                beam_deflection_pct: 100,
                weapons: if i == 0 { vec![w] } else { Vec::new() },
                value: 0,
                state: TokenState {
                    ships: 1,
                    shields: 0,
                    armor: 30,
                    damage: Damage::default(),
                },
            });
            let _ = i;
        }
        let volleys = fire_round(&mut tokens, &mut Rng::randomize(1));

        // Both enemies within one square die; the one five squares away is
        // untouched.
        assert_eq!(tokens[1].state.ships, 0, "adjacent enemy");
        assert_eq!(tokens[2].state.ships, 0, "enemy one square away");
        assert_eq!(tokens[3].state.ships, 1, "enemy out of range");
        assert_eq!(volleys.len(), 1);
        assert_eq!(volleys[0].hits.len(), 2);
    }
}

#[cfg(test)]
mod movement_phase_tests {
    use super::*;

    fn mover(speed: u8, mass: i32, starbase: bool) -> CombatToken {
        CombatToken {
            tactic: Tactic::MaximiseDamage,
            speed_index: speed,
            moves_left: 0,
            class: TargetClass::ArmedShips,
            primary_target: TargetClass::Any,
            secondary_target: TargetClass::Any,
            is_starbase: starbase,
            pct_jam: 0,
            pct_computer: 0,
            enemies: 0xffff,
            mass,
            jitter: 7,
            disengage: 0,
            player: 0,
            active: true,
            square: Square::new(0, 0),
            initiative_base: 0,
            capacitor_pct: 0,
            beam_deflection_pct: 100,
            weapons: Vec::new(),
            value: 0,
            state: TokenState {
                ships: 1,
                shields: 0,
                armor: 30,
                damage: Damage::default(),
            },
        }
    }

    #[test]
    fn the_firing_scan_stops_on_the_destroyed_ships_turn() {
        let mut ship = mover(2, 80, false);
        ship.player = 1;
        let mut base = mover(0, 0, true);
        base.initiative_base = 8;
        let gun = Weapon {
            torpedo: false,
            dp: 50,
            count: 1,
            range: 1,
            nominal_range: 1,
            initiative: 1,
            accuracy: 100,
            abilities: 2,
            missile: false,
        };
        ship.weapons.push(gun);
        base.weapons.push(gun);
        for dead in 0..2 {
            let mut tokens = [ship.clone(), base.clone()];
            tokens.swap(0, dead);
            let (shots, stop) = fire_round_with_stop(&mut tokens, &mut Rng::randomize(77));
            assert_eq!(shots.len(), 1);
            assert!(!tokens[dead].alive());
            assert_eq!(stop, Some(dead));
        }
    }

    /// The movement jitter: `wt + wt × 2(dwt − 7) / 100`, truncated toward
    /// zero — fourteen percent under at 0, sixteen over at 15, none at 7.
    #[test]
    fn the_jitter_shifts_the_mass_by_two_percent_a_step() {
        let mut t = mover(12, 1000, false);
        t.jitter = 7;
        assert_eq!(jittered_mass(&t), 1000);
        t.jitter = 0;
        assert_eq!(jittered_mass(&t), 860);
        t.jitter = 15;
        assert_eq!(jittered_mass(&t), 1160);
        t.jitter = 6;
        t.mass = 55;
        // 55 × −2 / 100 = −1.1, truncated to −1.
        assert_eq!(jittered_mass(&t), 54);
    }
}

#[cfg(test)]
mod target_class_tests {
    use super::*;

    const GUN: Weapon = Weapon {
        torpedo: false,
        dp: 10,
        count: 1,
        range: 1,
        nominal_range: 1,
        initiative: 0,
        accuracy: 100,
        abilities: 0,
        missile: false,
    };

    fn token(player: u8, x: u8, class: TargetClass) -> CombatToken {
        CombatToken {
            tactic: Tactic::MaximiseDamage,
            speed_index: 0,
            moves_left: 0,
            class,
            primary_target: TargetClass::Any,
            secondary_target: TargetClass::Any,
            is_starbase: false,
            pct_jam: 0,
            pct_computer: 0,
            mass: 0,
            jitter: 7,
            disengage: 0,
            enemies: 0xffff,
            player,
            active: true,
            square: Square::new(x, 0),
            initiative_base: 0,
            capacitor_pct: 0,
            beam_deflection_pct: 100,
            weapons: Vec::new(),
            value: 100,
            state: TokenState {
                ships: 1,
                shields: 0,
                armor: 30,
                damage: Damage::default(),
            },
        }
    }

    /// The predicate itself, against `FIsTargetOfMdTarget`'s three grouping
    /// rules: freighters answer to three different classes, unarmed ships to
    /// two, and everything answers to `Any`.
    #[test]
    fn the_classes_group_the_way_the_original_does() {
        let freighter = token(1, 0, TargetClass::Freighters);
        assert!(is_target_of(&freighter, TargetClass::Any));
        assert!(is_target_of(&freighter, TargetClass::Freighters));
        assert!(is_target_of(&freighter, TargetClass::BombersFreighters));
        assert!(is_target_of(&freighter, TargetClass::UnarmedShips));
        assert!(!is_target_of(&freighter, TargetClass::ArmedShips));

        let fuel = token(1, 0, TargetClass::FuelTransports);
        assert!(is_target_of(&fuel, TargetClass::UnarmedShips));
        assert!(!is_target_of(&fuel, TargetClass::BombersFreighters));

        let armed = token(1, 0, TargetClass::ArmedShips);
        assert!(is_target_of(&armed, TargetClass::ArmedShips));
        assert!(!is_target_of(&armed, TargetClass::UnarmedShips));

        // Nothing is a target of None, and a starbase answers only to its own
        // class and Any.
        assert!(!is_target_of(&armed, TargetClass::None));
        let mut base = token(1, 0, TargetClass::ArmedShips);
        base.is_starbase = true;
        assert!(is_target_of(&base, TargetClass::Starbase));
        assert!(!is_target_of(&armed, TargetClass::Starbase));
    }

    /// The secondary class is a fallback, not an alternative: while anything of
    /// the primary class is in range the secondary is never shot at, however
    /// much more valuable it is.
    #[test]
    fn the_secondary_class_is_only_a_fallback() {
        let mut tokens = vec![
            token(0, 0, TargetClass::ArmedShips), // the attacker
            token(1, 1, TargetClass::Freighters), // cheap, but primary class
            token(1, 1, TargetClass::ArmedShips), // valuable, secondary class
        ];
        tokens[0].primary_target = TargetClass::Freighters;
        tokens[0].secondary_target = TargetClass::ArmedShips;
        tokens[2].value = 100_000; // far more attractive on value alone

        assert_eq!(
            select_target(&tokens, 0, GUN),
            Some(1),
            "the primary class wins while it is in range"
        );

        // Once the freighter is gone the secondary class is taken up.
        tokens[1].state.ships = 0;
        assert_eq!(select_target(&tokens, 0, GUN), Some(2));

        // A token whose primary class is out of range falls back too.
        tokens[1].state.ships = 1;
        tokens[1].square = Square::new(9, 9);
        assert_eq!(select_target(&tokens, 0, GUN), Some(2));
    }

    /// Nothing is shot at when neither class matches anything present.
    #[test]
    fn no_target_when_neither_class_matches() {
        let mut tokens = vec![
            token(0, 0, TargetClass::ArmedShips),
            token(1, 1, TargetClass::ArmedShips),
        ];
        tokens[0].primary_target = TargetClass::Freighters;
        tokens[0].secondary_target = TargetClass::FuelTransports;
        assert_eq!(select_target(&tokens, 0, GUN), None);
    }
}

#[cfg(test)]
mod torpedo_tests {
    use super::*;

    fn torp(dp: i32, count: i32, missile: bool) -> Weapon {
        Weapon {
            torpedo: true,
            dp,
            count,
            range: 4,
            nominal_range: 4,
            initiative: 0,
            accuracy: 75,
            abilities: 0,
            missile,
        }
    }

    /// With more ships in the target than torpedoes in the tubes, everything
    /// is fired and the misses are whatever did not hit.
    #[test]
    fn a_big_target_takes_the_whole_volley() {
        let w = torp(12, 1, false);
        let split = torpedo_split(10, 7, 20, w, 100, 1000);
        assert_eq!(split.hits, 7);
        assert_eq!(split.misses, 3);
        assert_eq!(split.fired(), 10);
        // Hits do dp/2 to shields and the same to armour; misses dp/8 each.
        assert_eq!(split.strike(), 7 * 12 / 2);
        assert_eq!(split.splash(), 3 * 12 / 8);
    }

    /// A token does not empty its tubes into a target that dies to fewer.
    /// Two ships with 10 armour each fall to a handful of torpedoes, so most
    /// of a large volley is kept back.
    #[test]
    fn torpedoes_are_held_back_from_an_overkilled_target() {
        let w = torp(20, 1, false);
        let all = torpedo_split(40, 30, 2, w, 0, 20);
        assert!(
            all.fired() < 40,
            "should keep torpedoes back, fired {}",
            all.fired()
        );
        // What it does fire must still be enough to strip the armour.
        assert!(all.strike() >= 20, "fired too few: {}", all.strike());
    }

    /// A missile hits twice as hard once the shields are down, and normally
    /// while they hold.
    #[test]
    fn a_missile_doubles_against_a_bare_hull() {
        let w = torp(30, 1, true);
        assert_eq!(torpedo_split(4, 4, 99, w, 0, 9999).dp, 60);
        assert_eq!(torpedo_split(4, 4, 99, w, 500, 9999).dp, 30);
        // An ordinary torpedo never doubles.
        assert_eq!(torpedo_split(4, 4, 99, torp(30, 1, false), 0, 9999).dp, 30);
    }

    /// Armour left accounts for the damage the stack is already carrying.
    #[test]
    fn armour_left_subtracts_existing_damage() {
        let fresh = TokenState {
            ships: 10,
            shields: 0,
            armor: 100,
            damage: Damage::default(),
        };
        assert_eq!(armour_remaining(fresh), 1000);

        let hurt = TokenState {
            damage: Damage {
                pct_ships: 100,
                pct_damage: 250,
            },
            ..fresh
        };
        // Half the armour gone across the whole stack.
        assert_eq!(armour_remaining(hurt), 1000 - 100 * 25 * 10 * 10 / 500);
    }
}
