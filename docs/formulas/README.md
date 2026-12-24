# Formula specs

For constructed turns compared with the original 2.60i program, see the
[rule audit](rule-audit.md). It distinguishes those checks from the older
fixture and manual comparisons below.

One spec per simulation subsystem, created from
`../templates/formula-spec-template.md`.

Every spec cites the Ghidra address of the routine in `stars.2.7j.exe` it was
recovered from **and** the `MANUAL.PDF` page that documents the same rule. The
manual is a cross-check, not the authority: where the two disagree the binary
wins, because the shipped code is what produced the save files the tests
compare with. On the rules below they agree, which is why the manual's worked
examples make good golden vectors.

## The planetary economy

| Spec | Subsystem |
|------|-----------|
| `habitability.md` | Planet value and maximum population |
| `population.md` | Growth, death, overcrowding, the `iDeltaPop` accumulator |
| `mining.md` | Mineral extraction and concentration decay |
| `resources.md` | Resource output, operable mines and factories |
| `scanning.md` | Scanner ranges and the fourth-power combination rule |
| `movement.md` | Fleet movement geometry, fuel use, running dry, the mishaps of the first pass, ramscoop gain |

The PRNG that mining and the turn pipeline draw from is specified separately in
`../rng/prng.md`; it is the same generator as the file cipher's.

## Turn generation

| Spec | Subsystem |
|------|-----------|
| `turn-order.md` | The order a year happens in |
| `research.md` | Tech costs, the annual advance, Generalized Research |
| `production.md` | Resource/research split; the build queue |
| `components.md` | The component data tables (engines, weapons, scanners, …) |
| `combat.md` | Board, movement with its jitter, targeting, weapon accuracy, firing |
| `bombing.md` | Bombing a planet from orbit |
| `ground.md` | Landing colonists: settling and invasion |
| `design.md` | Hulls, slots, and the values derived from them |
| `fleet.md` | Ship stacks, cargo, damage repair, and what derives from them |

## New games, orders and events

| Spec | Subsystem |
|------|-----------|
| `new-game.md` | Universe generation, homeworlds, starting fleets, advantage points |
| `waypoint-tasks.md` | What a fleet does at its waypoint: the four passes, Transport whole, colonise, merge, scrap, route |
| `minefields.md` | Laying minefields, how they grow, and what they do to a fleet that flies through one |
| `packets.md` | Mineral packets: flight, decay and what happens when one lands |
| `wanderers.md` | Wormholes and the Mystery Trader: how they move, how a fleet goes through one and trades with the other |
| `random-events.md` | Meteor strikes, climate changes, mineral discoveries and the Mystery Trader setting out |
| `ai.md` | The computer players: their designs, queues, fleets and research |
| `rule-audit.md` | Constructed turns compared with 2.60i, rule by rule |
| `scores.md` | The player scoreboard and the victory conditions |
| `stargates.md` | Jumping a leg through a pair of stargates: the limits, the damage, the losses |

`new-game.md` is checked against `fixtures/incoming/turn0/`, a real turn-0 game
as `GenerateWorld` left it, which pins down almost every stage of the algorithm.

## Verification

In `crates/stars-core/tests/`:

- `golden_vectors.rs` checks the implementation against
  `../vectors/planetary-economy.json`, every case of which is a rule stated in
  the manual — so a failure means drift from the documented game, not merely
  from the engine's own earlier output.
- `differential_growth.rs` replays real save files (the 40-turn Exodus game and
  the three-player sample game) and compares against what the original engine
  actually wrote a year later, down to the fractional-population accumulator.
- `new_game.rs` checks generation against `../vectors/new-game.json` and against
  the turn-0 fixture directly, including a distribution comparison between 600
  real planets and 11,440 generated ones.
