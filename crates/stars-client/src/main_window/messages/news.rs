//! The messages the original makes for the player itself as it reads a turn, around the host's.

use stars_core::ai::colonise::pct_planet_opt_value;
use stars_core::ai::Control;
use stars_core::hab::pct_planet_desirability;
use stars_core::message::{id, set_filtered, Message, THING_OBJECT};
use stars_core::parts::Builder;
use stars_core::planet::{Detail, Planet};
use stars_core::population::pct_true_max_growth;
use stars_core::production::{eta, mass_driver, starbase_hull};
use stars_core::race::Prt;
use stars_core::terraform::optimal_env;
use std::collections::BTreeMap;

use stars_formats::{game_flag, planet_records_in, PlanetRecord, StarsFile};

use crate::game::Game;

/// A packet comes faster than the planet it is thrown at can catch: the packet, the planet.
const PACKET_COMING: u16 = 0x151;
/// A starbase builds the last of its queue this year: the planet.
const QUEUE_FINISHING: u16 = 0x152;
/// The year brought one recording of a battle, and with the next number several: how many.
const RECORDING: u16 = 0x153;
/// What sends Goto to the Battles report.
const BATTLES: i16 = -7;
/// The hull of a starbase that builds no ships.
const ORBITAL_FORT: i16 = 32;
/// Packets are things of this kind, which is part of their number.
const PACKET: u16 = 1 << 13;
/// The kind of record that tells all of a planet, as only its owner's file does.
const FULL: u8 = 13;

impl Game {
    /// Adds the messages that are not the host's to the year's: what is new on the map after the
    /// host's, and what the player should look at after those. A computer player gets the first.
    /// `history` is what the player knew before this turn.
    pub(crate) fn add_own_messages(&mut self, turn: &StarsFile, history: Option<&StarsFile>) {
        let mut own = self.found_planets(turn, history);
        let person = matches!(self.player().control, Control::Human);
        if person {
            own.extend(self.packets_coming());
            if self.info.flags & game_flag::TUTORIAL == 0 {
                own.extend(self.queues_finishing());
            }
        }
        self.state.messages.extend(own);
        let recordings = i16::try_from(self.battles.len()).unwrap_or(i16::MAX);
        if person && recordings > 0 && self.info.flags & game_flag::TUTORIAL == 0 {
            let kind = RECORDING + u16::from(recordings > 1);
            let first = self.message(kind, BATTLES, &[recordings, 0]);
            self.state.messages.insert(0, first);
        }
    }

    /// Filters a kind of message and those that go with it, or shows them again. The original
    /// keeps this with what the player knows of the galaxy, not with the orders.
    pub(crate) fn toggle_filter(&mut self, kind: u16) {
        self.filter(kind, !self.player().message_filter.hidden(kind));
    }

    pub(crate) fn filter(&mut self, kind: u16, hide: bool) {
        let me = self.me;
        if let Some(player) = self.state.players.get_mut(me) {
            set_filtered(&mut player.message_filter, kind, hide);
            self.changed = true;
        }
    }

    fn message(&self, id: u16, object: i16, params: &[i16]) -> Message {
        Message {
            player: self.me,
            id,
            object,
            params: params.to_vec(),
        }
    }

    /// A message for each planet of somebody else or nobody that the turn tells of and the history
    /// does not, in the turn's order. A history written this same year has them, marked as new.
    fn found_planets(&self, turn: &StarsFile, history: Option<&StarsFile>) -> Vec<Message> {
        let records =
            |file: &StarsFile| planet_records_in(file.segment_blocks(file.latest_segment()));
        let now = self.state.turn.unsigned_abs();
        let known: BTreeMap<u16, bool> = history.map_or_else(BTreeMap::new, |history| {
            let new = |r: &PlanetRecord| {
                let seen = r
                    .trailing
                    .first_chunk::<2>()
                    .map(|b| u16::from_le_bytes(*b));
                r.first_year && seen == Some(now)
            };
            records(history).iter().map(|r| (r.id, new(r))).collect()
        });
        let told = records(turn);
        let new = told.iter().filter(|r| r.block_type != FULL);
        let new = new.filter(|r| known.get(&r.id).copied().unwrap_or(true));
        let planets = new.filter_map(|r| self.planet(i16::try_from(r.id).ok()?));
        planets.map(|planet| self.found(planet)).collect()
    }

    fn found(&self, planet: &Planet) -> Message {
        let player = self.player();
        let (race, planet_id) = (&player.race, planet.id);
        if let Some(owner) = planet.owner {
            return self.message(id::FOUND_OCCUPIED, planet_id, &[planet_id, owner | 0x30]);
        }
        if planet.detail == Detail::Minimal {
            return self.message(id::FOUND_UNKNOWN, planet_id, &[planet_id, 0]);
        }
        let best = optimal_env(planet, race, player.research.levels);
        let best = pct_planet_opt_value(planet, race, best);
        if race.prt() == Some(Prt::Ca) {
            return self.message(id::FOUND_CLAIM_ADJUSTER, planet_id, &[planet_id, best]);
        }
        let value = pct_planet_desirability(planet, race);
        let growth = pct_true_max_growth(race);
        let (kind, share) = if value > 0 {
            (id::FOUND_HABITABLE, growth * value)
        } else if best > 0 {
            (id::FOUND_TERRAFORMABLE, growth * best)
        } else {
            (id::FOUND_HOSTILE, 10 * value)
        };
        self.message(kind, planet_id, &[share.abs(), planet_id])
    }

    /// A warning for each packet that flies at a planet of the player's faster than its starbase
    /// catches.
    fn packets_coming(&self) -> Vec<Message> {
        let coming = self.state.packets.iter().filter(|p| p.warp != 0);
        let warnings = coming.filter_map(|packet| {
            let target = i16::try_from(packet.target).ok()?;
            let planet = self.planet(target).filter(|p| self.is_mine(p))?;
            let driver = mass_driver(planet, self.designs());
            if driver.warp + i32::from(driver.paired) >= packet.speed() {
                return None;
            }
            let owner = u16::try_from(packet.owner).unwrap_or(0) & 0xf;
            let word = (PACKET | owner << 9 | packet.id & 0x1ff).cast_signed();
            Some(self.message(PACKET_COMING, THING_OBJECT, &[word, target]))
        });
        warnings.collect()
    }

    /// A note for each of the player's starbases with a dock that builds this year all that is left
    /// in its queue, when that is more than what a planet builds by itself.
    fn queues_finishing(&self) -> Vec<Message> {
        let player = self.player();
        let who = Builder::player(player);
        let docks = self.own_planets().filter(|planet| {
            starbase_hull(planet, self.designs()).is_some_and(|hull| hull != ORBITAL_FORT)
        });
        let finishing = docks.filter(|planet| {
            let mut working = false;
            for (index, item) in planet.queue.iter().enumerate() {
                let last = eta(planet, &who, player.research_pct, self.designs(), index).last;
                if last > 1 {
                    return false;
                }
                working |= last == 1 && !item.is_auto();
            }
            working
        });
        finishing
            .map(|planet| self.message(QUEUE_FINISHING, planet.id, &[planet.id, 0]))
            .collect()
    }
}
