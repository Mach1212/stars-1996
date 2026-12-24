//! Computer starbase construction. Recipes and class names stay in the
//! player's copy of 2.60i (18:4c0d and 18:4ccb).

use super::{parts, turindrone::Report, AiPersonality};
use crate::{components::slot, design::ShipDesign, parts::Builder, rng::Rng, GameState};

#[derive(Debug)]
pub struct Catalogue {
    names: Vec<String>,
    recipes: Vec<u8>,
    macinti: [u8; 6],
}

impl Catalogue {
    /// Read the data once, then share it across players and years.
    #[must_use]
    pub fn read(exe: &[u8]) -> Option<Self> {
        use stars_formats::resources::{segment_offset, text::STRINGS};
        let (base, len) = segment_offset(exe, 0x1088)?;
        let segment = exe.get(base..base + len)?;
        let names = STRINGS.read(exe)?.get(0x421..0x42e)?.to_vec();
        Self::from_tables(names, segment.get(0x30b..0x366)?)
    }

    pub(crate) fn from_pack(
        pack: &stars_formats::resources::pack::Pack,
    ) -> stars_formats::Result<Self> {
        let names = (0x421..0x42e)
            .map(|id| pack.string(id).to_owned())
            .collect();
        Self::from_tables(names, pack.starbase_tables()?).ok_or_else(|| {
            stars_formats::FormatError::Malformed("invalid starbase catalogue".into())
        })
    }

    fn from_tables(names: Vec<String>, tables: &[u8]) -> Option<Self> {
        if tables.len() != 0x366 - 0x30b || names.iter().any(String::is_empty) {
            return None;
        }
        let (macinti, recipes) = tables.split_at(6);
        let recipes = recipes.to_vec();
        let macinti = macinti.try_into().ok()?;
        Some(Self {
            names,
            recipes,
            macinti,
        })
    }

    pub(super) fn refresh(
        &self,
        state: &mut GameState,
        player: usize,
        rng: &mut Rng,
        report: &mut Report,
    ) {
        let mut yard = Yard {
            state,
            player,
            data: self,
            rng,
            report,
        };
        match yard.state.players[player].control {
            super::Control::Computer {
                personality: Some(AiPersonality::Macinti),
                ..
            } => yard.macinti(),
            super::Control::Computer { .. } => yard.standard(),
            super::Control::Human => {}
        }
    }
}

struct Yard<'a> {
    state: &'a mut GameState,
    player: usize,
    data: &'a Catalogue,
    rng: &'a mut Rng,
    report: &'a mut Report,
}

impl Yard<'_> {
    fn live(&self, slot: u8) -> Option<&ShipDesign> {
        self.state
            .designs
            .get(self.player)?
            .get(16 + usize::from(slot))
            .filter(|d| d.is_starbase() && !d.obsolete)
    }

    fn unused(&self, slot: u8) -> bool {
        self.live(slot).is_none() || self.state.ships_of(self.player, 16 + usize::from(slot)) == 0
    }

    fn standard(&mut self) {
        if self.live(2).is_none() {
            self.build(2, 2, 2, 0);
            self.build(4, 3, 2, 0);
        }
        for (slot, level) in [(1, 1), (3, 3)] {
            if self.live(slot).is_none() {
                self.build(slot, level, 0, 12);
            }
        }
        if self.state.turn < 50 {
            return;
        }
        // Two banks of five slots. Stations and forts age independently.
        for (bank, hull, recipe) in [(&[0, 2, 4][..], 2, 0), (&[1, 3][..], 0, 12)] {
            let latest = [0, 5]
                .into_iter()
                .flat_map(|start| bank.iter().map(move |i| start + i))
                .filter_map(|i| self.live(i).map(|d| (d.designed, i)))
                .max();
            let Some((year, slot)) = latest else { continue };
            let start = if slot < 5 { 5 } else { 0 };
            if self.state.turn - year >= 40 && bank.iter().all(|i| self.unused(start + i)) {
                for &i in bank {
                    let level = if i == 3 { 3 } else { i / 2 + 1 };
                    self.build(start + i, level, hull, recipe);
                }
            }
        }
    }

    fn macinti(&mut self) {
        for i in 1..=3 {
            if self.unused(i) {
                self.build(
                    i,
                    1 + u8::from(i == 3),
                    i,
                    self.data.macinti[usize::from(i - 1)],
                );
            }
        }
        for start in [4, 7] {
            if (start..start + 3).all(|i| self.unused(i)) {
                for level in 1..=3 {
                    for hull in (2..=4).rev() {
                        if self.build(
                            start + level - 1,
                            level,
                            hull,
                            self.data.macinti[usize::from(hull + 1)],
                        ) {
                            break;
                        }
                    }
                }
            }
        }
    }

    fn build(&mut self, slot: u8, level: u8, hull: u8, recipe: u8) -> bool {
        let Some(fitting) = self.data.recipes.get(usize::from(recipe)..) else {
            return false;
        };
        let player = &self.state.players[self.player];
        let Some(mut base) =
            parts::create_design(32 + i16::from(hull), fitting, &Builder::player(player))
        else {
            return false;
        };
        let cyber = matches!(
            player.control,
            super::Control::Computer {
                personality: Some(AiPersonality::Cyber),
                ..
            }
        );
        for s in &mut base.slots {
            if s.count >= 4 {
                s.count >>= 3 - level;
            } else if level == 1 && !cyber && (s.category == slot::SPECIAL_SB || s.count > 1) {
                s.count -= 1;
            }
        }
        let same_hull = self.state.designs[self.player]
            .iter()
            .filter(|d| d.hull_id == base.hull_id && !d.obsolete);
        let Some(first) = base.hull().and_then(|h| u8::try_from(h.picture).ok()) else {
            return false;
        };
        let used: Vec<_> = same_hull.clone().map(|d| d.picture).collect();
        base.picture = (first..first + 4)
            .find(|p| !used.contains(p))
            .unwrap_or_else(|| first + u8::try_from(self.rng.random(4)).unwrap_or(0));
        let names: Vec<_> = same_hull.map(|d| d.name.as_str()).collect();
        for _ in 0..20 {
            let index = usize::try_from(self.rng.random(13)).unwrap_or(0);
            let name = &self.data.names[index];
            if !names.contains(&name.as_str()) {
                base.name.clone_from(name);
                break;
            }
        }
        if base.name.is_empty() {
            let suffix = self.rng.random(100);
            let index = usize::try_from(self.rng.random(13)).unwrap_or(0);
            base.name = format!("{} {suffix}", self.data.names[index]);
        }
        super::turindrone::store_design(self.state, self.player, slot + 16, base, self.report);
        true
    }
}
