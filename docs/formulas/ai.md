# The computer players

## Comparing orders

Run `compare_orders` with the `trace` feature and `STARS_EXE` set to the
2.60i executable. Pass the original folder, a copy processed by the
oracle's `orders` step, the base name, the seed and the oracle trace.
The comparison checks each player's records in order and every draw limit.
It reports and skips only the unused ten-byte task field of a no-task
waypoint, including its shortened form with trailing zeros omitted.
The insert or update kind and all twelve header bytes must still agree.

For a march, compare both engines on the same starting files each year.
Count matching player logs separately from years with every draw aligned.
For initial files, see [Comparing a seeded game](new-game.md#comparing-a-seeded-game).

## Writing orders

The host remembers each player's control word. It visits computer players in
slot order and skips slots with an order file (`4:39f8`). Each plays from
its own `.mN` and `.hN`, with positions from `.xy`. It shuffles its planets
once before choosing orders (`17:00fb`). Cyber keeps a word per planet in
history block 41. Robotoid keeps starbases and their haulers there.

Replacing a live design writes a deletion before the new design (`18:070e`).
Scouts and colony ships start with the engine's raw ideal warp. The engine
slot counts from zero. An orbiting scout looking for an unknown planet rolls
for a wormhole even if none is visible (`18:0ee7`). The speed pass may write
another order for the same leg. It checks fuel and slows the fleet if this
costs no time (`11:5650`).

Scrapping an obsolete ship changes the current task, not the remaining
route (`17:15ac`). A stationary colony order does not reserve a future
destination. Two adjacent updates of the same fleet and waypoint leave
only the last update (`9:5ca1`). An insert is never replaced this way.

An existing ship order blocks more ship orders. An upgrade in a starbase
slot does not (`17:0832`). The AI reserves the full price of each queued
item, including ships already under construction (`18:3600`).
An empty design slot keeps its hull word (`14:113c`). Cyber tests that
word for a Frigate even when the design is unavailable (`21:0e7d`).
Reopening production replaces an unavailable ship with a zero-count
alchemy entry (`26:0734`). The replacement appears when the queue is saved.

The order and history headers each draw `Random(2000)` at `14:5478`.
The next player continues the same random stream.
When computers form an alliance, a short player record still tells
the target searches which seats are human (`17:2279`, `18:3cd1`).
This year's record takes precedence over the one in history.
Emergency defences are submitted after station upgrades (`18:41de`).
Only consecutive edits to the same queue replace each other.

Cyber creates designs before merging, then retires obsolete groups.
Splitting off old designs copies the fleet’s route and logs the split
followed by a negative ship transfer from the source (`18:5ca3`).
TurinDrone splits after checking old slots, before fitting new ships
(`17:2551`). At 501 fleets it stops splitting. A mixed fleet with
a scout still takes the scout branch (`17:325f`).
When retargeting to the current position, the computer deletes the
old leg before replacing waypoint zero (`18:26ea`).

A full enemy design seen in a previous year stays known until a
replacement is seen. Cyber checks the remembered driver before firing.
Freighters ignore zero-score salvage, including when their hold is full.
Picking up salvage can replace the selected fleet without changing its
cached ID (`18:24cc`). The speed pass reuses that selection (`9:2aa4`).

TurinDrone marks an invasion target in the armada score (`17:36da`).
Scouts that run out of unexplored worlds use that score, including the
one-in-four roll for each claimed world (`17:2237`). An inbound drop
is submitted at warp zero (`17:313e`) before the speed pass.

Macinti searches the shuffled home planets for hauler destinations.
The first equal score wins. A failed warship strength test leaves its
output untouched (`20:2d54`). The next launch decision can use the
last pickup score or the saved fleet offset instead.

Cyber reads the last armada thresholds set by another personality
(`21:33d0`). Opening its turn file does not reset them. Two repeat
scanner launches share a cooldown even before the first new target.
After a failed search the target is −1. The next repeat reads the
cooldown bits from the memory length word (`21:18f5`).
If that repeat sends a packet, it sets the cooldown bits in the length
word itself (`21:192c`). The longer history includes the first yearly flags.
Before a search, the same index can point into the previous player's
temporary flags. The fleet pass indexes from the last recorded planet
(`21:050a`), not the last position on the map.
Cyber clears the yearly words just past the map's lasting words.
A longer history block saves the part of that table it overlaps.

For a ship design, the first unused picture of its hull wins. If all
four are in use, roll for a picture before rolling for the name (`18:04d6`).

New designs are priced for armor before they have full detail. Regenerating
Shields does not halve their fitted armor in the order (`7:2dca`).
Merging fleets writes a ship transfer for each donor. Removing the donor
retargets pursuers without a separate waypoint order. It also
shifts the next fleet into its place, but the scan advances past it (`18:3846`).
Macinti counts each orbiting mining fleet's output separately when budgeting
destroyers. A batch of destroyers is one counted queue entry (`20:113d`).

A current owner replaces the remembered owner even when the new sighting
has no environment data. An empty ship slot keeps the previous design
year. Macinti checks this year when choosing cruisers (`20:1fcd`).

Robotoid handles colony fleets before haulers. The latter take battle
plan 4. Their first leg starts at warp 4. When checking fuel the speed
pass compares the full trip with the sum of separately rounded yearly
burns and takes the larger estimate. Cyber freighters look for planets
up to 400 light years away (`21:27a7`).

Haulers compare the lowest mineral stock with the previous low, not
the second lowest. If ironium is lowest, even in a tie, they treat it
as very scarce and collect only ironium (`18:1a49`).

TurinDrone turns off research on habitable colonies below 20,000 people.
For colony-ship production it counts favourable unowned planets even if
a fleet has claimed them. Favourable foreign planets count once the
planet pass reaches them (`17:2584`, `17:26b1`, `17:2899`).
Robotoid, Rototill and Macinti can send a colony ship through a wormhole
from an owned planet before turn 120. Macinti measures how full a colony
is against the hull of its starbase. Its haulers unload all three minerals
and colonists, not fuel.

For speed decisions the computer rounds the radius of a minefield and
adds ten light years. The boundary itself is outside (`18:5e0e`, `18:12a6`).

The starbase builder takes its fittings and names from the executable.
It uses the first unused picture for the hull. When all four are taken it
draws one. It then draws from thirteen names, avoiding names already on
the same hull (`18:041e`). Macinti replaces unused designs in two groups of
three. It spends spare resources on terraforming, rounding up at 70
resources per step (`21:2139`).

The design header keeps three bits of the previous stack word (`9:5815`).
Cyber's factory calculations can leave a player pointer there for
Macinti's next starbase order (`9:48ed`) or Automitron's next ship
creation (`9:4c10`). A deletion and a creation can use different words.

Each production pass submits its own queue. Only consecutive queue
records for the same planet combine (`9:5f42`). A scanner packet goes at
the front. Cyber uses the one-based destination as a cooldown index.
Waypoint orders omit trailing zero bytes (`9:5c7b`, `9:5d12`).

The seeded comparison checks the submitted orders of all six selectable
personalities at all four strengths. It includes queue counts, design
headers and intermediate changes. The Maid is a separate dispatch case.

Stars! ships seven computer opponents. This document records which player a
save file hands to which opponent, maps the roughly 95 functions that make up
their decision-making, and records how far each recovered piece has been
checked against a real game.

The corpus is two games, each 101 turns (2400-2500) with sixteen computer
players: `fixtures/games/all-computer-players`, covering six of the seven
personalities and all four difficulty settings, and
`fixtures/games/no-random-events`, created with random events off. The second
contains **no Mystery Traders at all** — 85 appear in the first, none in the
second — which is what that option removes, and which also means
`ITechLearnATech`'s Mystery Trader half never fires there.

Figures below are for the first game unless they say both.

## Identifying a computer player

The player record's flags byte (offset 7 of a type-6 block, see
`../formats/player.md`) is the high half of the player's 16-bit mode word.
`DoAiTurn` switches on `mode >> 13`, which is that byte's top three bits.

| Bits of the flags byte | Meaning                                    | Confidence |
|------------------------|--------------------------------------------|------------|
| 1                      | set for a computer player                  | confirmed  |
| 2–4                    | the difficulty setting                     | confirmed |
| 5–7                    | which of the seven opponents               | confirmed  |

`fixtures/games/all-computer-players` settles this. Its sixteen players cover
six of the seven personalities and all four settings:

| Flags | Personality | Bits 2–4 | Players |
|-------|-------------|----------|---------|
| `0x03` | Robotoid   | 0 | 1 |
| `0x0f` | Robotoid   | 3 | 1 |
| `0x27` | Turindrone | 1 | 3 |
| `0x2b` | Turindrone | 2 | 1 |
| `0x47` | Automitron | 1 | 1 |
| `0x4f` | Automitron | 3 | 2 |
| `0x67` | Rototill   | 1 | 2 |
| `0x6b` | Rototill   | 2 | 1 |
| `0x87` | Cyber      | 1 | 2 |
| `0xa3` | Macinti    | 0 | 1 |
| `0xaf` | Macinti    | 3 | 1 |

`skill_bits` is `(mode >> 10) & 7`. The four settings are 0 Easy,
1 Standard, 2 Tough and 3 Expert (`opponents::LEVEL_NAMES`).

The personality numbering is confirmed independently by behaviour, not just by
the dispatch table — see the terraform signature below.

### The dispatch table

`DoAiTurn` (`1088:0000`):

| `mode >> 13` | Routine                 | Address     |
|--------------|-------------------------|-------------|
| 0            | `DoRobotoidAiTurn`      | `1088:0312` |
| 1            | `DoTurinDroneAiTurn`    | `1088:3670` |
| 2            | `DoAutomitronAiTurn`    | `1098:01e0` |
| 3            | `DoRototillAiTurn`      | `1098:1e22` |
| 4            | `DoCyberAiTurn`         | `10a8:002a` |
| 5            | `DoMacintiAiTurn`       | `10a0:0008` |
| 6            | *(no case; runs no AI)* | —           |
| 7            | `DoMaidAiTurn`          | `1098:0000` |

## The shape of an AI turn

`DoAiTurn` runs for one player at a time. It sets the global `fAi`, reloads the
game from disk *as that player* — so the AI sees exactly the same partial
information a human player would — prepares shared working state, dispatches to
the personality, then writes the player's log and history files.

The preparation is the same for all seven:

1. `ComputeShdefPowers` — rate every ship design the AI can see.
2. `MarkPlanetsUnderAttack` — flag the AI's planets with enemies in orbit.
3. `IncreaseAIMinefieldSizes` — the AI's minefields grow for free. This is one
   of the concrete advantages a computer opponent is given.
4. `InitRandomPlanetList` — collect every planet the player owns and shuffle
   it, so the AI does not always consider planets in id order. This is the list
   every per-planet routine walks; see below.

A player marked dead is skipped entirely.

## What a personality does

Taking `DoTurinDroneAiTurn` as the worked example — four of the sixteen players
in the corpus use it — its 42 named callees group into six jobs:

| Job | Functions |
|-----|-----------|
| Ship design | `EnsureTurinDroneShdefs`, `CheckAiShdefStatus`, `MergeAllShdefs`, `SplitOutShdefs` |
| Production | `FillProductionQueue`, `InitProduction`, `AddItemToQueue`, `FinishProduction`, `GetResourcesAvailable`, `GetProdQCost`, `GetTrueHullCost` |
| Colonisation | `IdNearestColonizablePlanet`, `FColonizeAiFleet`, `PctPlanetDesirability`, `PctPlanetOptValue`, `PctTrueMaxGrowth`, `LpplFindBestEnum`, `LpplFindClosestEnum` |
| War | `FIsAiAttack`, `FIsTurinDroneAiAttack`, `FPotentRobWarFleet`, `IdTargetScout`, `IdTargetFreighter` |
| Movement | `FMoveAiFleet`, `FMoveToNearestStarbase`, `FGotoWormholeAiFleet` |
| Housekeeping | `HandleBasicAiTasks`, `ClearAiCurrentTask`, `IroEnsureAi`, `XferAiSupply` |

Only `EnsureTurinDroneShdefs` and `FIsTurinDroneAiAttack` are specific to this
personality; the rest are shared, which suggests the seven opponents differ
mainly in which ships they build and when they decide to attack.

### The seven personalities — what is each one's own

Every turn is transcribed: the Maid's in `turindrone::basic_turn`; the
TurinDrone's in `turindrone.rs`; the Robotoid's in `robotoid.rs` (*The
Robotoid's turn*, below); the Automitron's in `automitron.rs` (*The
Automitron's turn*); the Cybertron's in `cyber.rs` (*The Cybertron's
turn*); the Rototill's in `rototill.rs` (*The Rototill's turn*); the
Macinti's in `macinti.rs` (*The Macinti's turn*).

Every `Do…AiTurn` opens with `IroEnsureAi(plan, count, &ishdefSBLatest,
pct)` and closes with `HandleBasicAiTasks` then `FillProductionQueue`.
The plan is a byte table in the personality's own code segment — a field
in the top three bits, a level in the low five — and the share is a
constant, most of them zero for the first years:

| Personality | Routine | Plan | Share |
|-------------|---------|------|-------|
| Robotoid | `1088:0312` | 36 bytes at `1088:02ee` | 15 % from turn 10 |
| TurinDrone | `1088:3670` | 31 bytes at `1088:3650` | 15 % |
| Automitron | `1098:01e0` | 18 bytes at `1098:01ce` | 20 % from turn 10 |
| Rototill | `1098:1e22` | none — the lowest field | 15 % from turn 20 |
| Cyber | `10a8:002a` | 42 bytes at `10a8:0000` | 17 % |
| Macinti | `10a0:0008` | 8 bytes at `10a0:0000` | 15 % |
| Maid | `1098:0000` | none | 15 % from turn 20 |

`crates/stars-core/src/ai/personality.rs` holds the tables (`Profile::of`)
and `tests/personalities.rs` runs each in the Berserkers' seat.

**The Maid** (mode 7, `19:0000`) fits bases but no ships. It sends idle
scouts to unknown planets at warp 4 and idle colony ships to the nearest
unclaimed habitable world. Hulls 4–6 scout and hulls 14–15 colonise.
The shared speed pass can change their warp. The Maid uses its working
research share to cost production even when the field does not change.

At level 24 or higher in all fields the computer first logs zero spending
with the current fields (`18:2958`). Selecting another field or following
the plan can then write a second research order.

**The other five** have a middle of their own of the TurinDrone's size —
a design table (`EnsureRobotoidShdefs` `1088:20ae`, `EnsureISShdefs`
`1098:1af2` for the Automitron, `EnsureMacintiShdefs` `10a0:2e9c`, and
the Rototill's and Cyber's), a pass over the planets' queues and a pass
over the fleets, with their own war tests (`FPotentRobWarFleet`
`1088:31bc`, `FPotentISWarFleet` `1098:012e`, `FPotentMacWarFleet`
`10a0:42ec`) and targets (`IdTargetArmada` `1088:288e`,
`TargetMacArmada` `10a0:4146`, `IdTargetMacFreighter` `10a0:39d9`). The
shape is the TurinDrone's — merges by slot mask, `vrgAiArmadaPotency`
from the year, `CheckAiShdefStatus` over the slot ranges,
`SplitOutShdefs`, then the queues and the fleets — with the ranges, the
thresholds and the designs differing. All five are transcribed, below.

### Production

`FillProductionQueue` (`10a8:2ce2`) is short and fully legible: for each planet
in the AI's shuffled list it selects the planet, calls `InitProduction`, calls
`FFillProdMinesAndFactories` (`10a8:2d72`), and calls `FinishProduction` with
that function's return value as the "did anything change" flag.

`FFillProdMinesAndFactories` itself computes, in outline:

1. `GetResourcesAvailable` and `GetProdQCost`, and subtracts one from the other
   to get what is left after the existing queue is paid for. It returns
   immediately if no resources remain.
2. Sums the mines and factories the queue already holds.
3. Walks the queue backwards, costing each `mdIdleMine`, `mdIdleFactory` and
   `mdIdleAlchemy` entry, and capping mines and factories at
   `CMaxOperableMines - CMinesOperating` and
   `CMaxOperableFactories - CFactoriesOperating` less what is already queued.
4. Special-cases `mdIdleTerraform` for the Macinti personality (`mode >> 13 == 5`).
5. Chooses between mines and factories: if minerals or resources are short it
   prefers mines, otherwise factories first and then mines with what is left.
6. Queues `mdIdleAlchemy` only once every tech level has reached 26 *and* the
   turn is past 100.

The decompiler loses the arguments to the bitfield helper at `1118:0e32` at
every call site, which made these item tests unreadable until the queue-entry
layout was pinned down from `AddItemToQueue` (see `../formats/production.md`).
With that layout the two shifts are unambiguous: `>> 0x11 & 7` is the entry's
`GrobjClass` and `>> 0xa & 0x7f` is its item id. How this transcription scores
is below.

## What the corpus confirms

`fixtures/games/all-computer-players` is 101 turns (2400–2500) of a sixteen-AI
game. Every turn's `.hst` records each AI planet's queue, which makes the
production decisions checkable. Across the corpus the AI queued, by item:

| Item | What | Planet-turns |
|------|------|--------------|
| 12 `mdIdleTerraform` | auto terraforming | 5785 |
| 11 `mdIdleAlchemy` + 3 `iobjAlchemy` | mineral alchemy | ~700 |
| 7 / 8 `mdIdleFactory` / `mdIdleMine` | factories and mines | 85 |

Terraforming dominates; mines and factories are rare.

### Terraforming — verified

`FQueueAiTerraforming` (`1090:8d28`) is reached from all seven personalities
through `HandleBasicAiTasks` (`1090:95a4`). It declines unless the player is
not Cyber, the planet's population is above 199 (units of 100 colonists), the
queue holds no auto-terraform entry already, and some environment variable
differs from the race's ideal. It then queues `min(steps available, 4)`.

Three of those read straight off the corpus:

- **The cap of 4 holds exactly.** Of 5785 entries, none exceeds 4.
- **Cyber is excluded, and the data shows it.** Counts by personality:

  | Personality | Counts queued |
  |-------------|---------------|
  | Turindrone  | `{1: 139, 2: 145, 3: 165, 4: 114}` |
  | Automitron  | `{1: 74, 2: 74, 3: 83, 4: 71}` |
  | Macinti     | `{1: 2970, 2: 251, 3: 286, 4: 723}` |
  | **Cyber**   | `{1: 690}` |
  | Robotoid    | none |
  | Rototill    | none |

  Cyber queues terraforming in its own planet pass (`21:0d2b`). Below
  10% desirability it requests `resources_left / 70 + 1`. Otherwise it
  requests one step if the planet can improve and more than 70 resources
  remain. The table counts entries left after production.

- **The population gate holds where the routine is the only source**: 14 of 563
  Turindrone entries and 7 of 302 Automitron entries sit below it (2%), which
  is consistent with population falling after the queue was set. Macinti is far
  over (2565 of 4230) because it has a second source: the branch inside
  `FFillProdMinesAndFactories` that only Macinti takes.

Implemented as `ai::production::queue_ai_terraforming` and asserted in
`crates/stars-core/tests/ai_production.rs`. The count of steps available is
supplied by the caller and comes from `terraform::terraform_steps`, which is
`IpctCanTerraformLppl` (`1048:7f56`) by way of the production catalogue — see
`terraforming.md`. Scored against the corpus, `min(steps, 4)` matches **196 of
196 fresh orders (100%)**, once the order is reconstructed as
`recorded count + clicks built that turn`: production runs later in the same
turn the AI queues the item, so the saved file always shows the order already
drawn down.

**Robotoid and Rototill queue no terraforming at all** — and neither needs a
special case, because both fail the same gate for different reasons. The order
count comes from the production catalogue, and `InitProduction` only puts a
terraform item in it when `IpctCanTerraformLppl` is above zero. Measured over
the corpus, `terraform_steps` is **0 on every one of the 3809 Robotoid and 718
Rototill planet-turns past the population gate**:

- **Robotoid is the all-immune Hyper Expansion race.** In both games its
  environment centres are all `0xFF`, so every axis is immune, nothing is ever
  terraformable, and `off-ideal on a non-immune axis` is exactly 0 across 6336
  and 5404 planet-turns. (This is the same race whose planets carry terraforming
  done by *previous* owners — see `terraforming.md`.)
- **Rototill is the Claim Adjuster**, and gets its terraforming free.
  `AutoTerraform` (`10b8:48f6`) runs after `Produce` for every planet owned by a
  PRT 3 player and sets the environment straight to the edge of its reachable
  band. By the time the production catalogue is built there is nothing left to
  queue. Rototill has 633 off-ideal planet-turns and 0 available steps, which is
  exactly that signature: off the ideal, but already as close as its technology
  can bring it.

Personality to race, as the corpus binds them:

| Personality | PRT | Immunity |
|-------------|-----|----------|
| Robotoid    | HE  | all three |
| TurinDrone  | SS  | none |
| Automitron  | IS  | temperature (in one of the two games) |
| Rototill    | CA  | none |
| Cyber       | PP  | none |
| Macinti     | AR  | none |

### Which planets an AI considers — recovered

`InitRandomPlanetList` (`1090:a0d7`) builds `vrglpplAi`, the list every
per-planet AI routine walks, and sets `vclpplAi` to its length. It is one of
`DoAiTurn`'s four preparation steps, and it is simple:

```c
vclpplAi = 0;
for (p in every planet)
    if (p->iPlayer == idPlayer)
        vrglpplAi[vclpplAi++] = p;
if (!(gameFlags >> 11 & 1))
    for (i = 0; i < vclpplAi - 1; i++)
        swap(vrglpplAi[i], vrglpplAi[i + Random(vclpplAi - i)]);
```

It collects **every planet the player owns** and shuffles it with a forward
`ai::planet_order` uses a forward Fisher-Yates shuffle with the game's
own `Random`. The tutorial skips the shuffle.

### Mines and factories — submitted orders and completed buildings

Because there is no selection gate, `FFillProdMinesAndFactories` runs on every
AI planet every turn, and the transcription in
`ai::production::fill_prod_mines_and_factories` was scored against that.

The `.xN` file records the counts ordered. Production can finish a job
and remove it before the next `.hst` is written. The following figures
compare a standalone estimate to completed buildings, not to orders.

Scored against the change in a planet's mine and factory counts, over 21,508
planet-year pairs:

| measure | result |
|---------|--------|
| said it would build, and it did (recall) | 7715 of 7764 (99%) |
| said build, and it did (precision) | 7715 of 10134 (76%) |
| exact counts, where it built | 4360 of 7764 (56%) |
| exact counts, nothing else queued | 4180 of 6458 (64%) |

*When* the AI builds is reproduced almost exactly. *How much* reads lower here
than it should, because this observable is contaminated — see below, where
isolating the decision from production raises it to 85%.

Two controls, because the headline number is misleading on its own. Overall
agreement is 72%, and simply predicting "nothing is ever built" scores 63% —
most planet-years build nothing, so that comparison says nothing either way.
Scoring each prediction against a different planet's outcome from the same year
gives 35%. The split above is the measure that carries information.

The standalone `queue_cost` helper lacks the player's designs. The full
turn uses `committed` to charge for ships and starbases as well as
installations. The host then works the queue in order.

Removing both competitors at once isolates the decision. On the 7,997
planet-year pairs with **no starbase and an empty queue**, where the AI's
decision and the year's building are the same quantity:

| measure | result |
|---------|--------|
| both counts exact | 6,826 (**85%**) |
| exact where it built | 3,164 of 4,015 (78%) |
| mines exact | 7,388 (92%) |
| factories exact | 6,930 (87%) |
| *chance control* — same predictions, another clean planet's outcome | 2,312 (28%) |
| *predict-nothing control* | 3,982 (49%) |

That is 85% against a 49% floor and a 28% chance rate.

### The population the cap is measured against

`CMaxOperableMines(lppl, iplr, fNextYear)` takes a flag saying whether to
advance the planet's population by this year's growth first. Both call sites in `FFillProdMinesAndFactories` push a literal
zero:

```asm
10a8:2fbd  MOV AX,0x0
10a8:2fc0  PUSH AX                  ; fNextYear = 0
10a8:2fc1  PUSH word ptr [0x18c]    ; idPlayer
10a8:2fc5  PUSH [BP+0x8] / [BP+0x6] ; planet, far
10a8:2fcb  CALLF 0x1048:7304        ; CMaxOperableMines
```

and the same shape at `10a8:308b` before `CMaxOperableFactories` at
`10a8:3099`. The decompiler mangles this argument list — the far planet pointer
takes two slots, so it reports `fNextYear` where `iplr` belongs.

**The AI sizes its order against the population the planet has now, not the one
it will have after growing.**

`cargo run --release -p stars-core --example ai_production --
fixtures/games/all-computer-players` reproduces every figure here.

### Shipbuilding — the starbase decision

Ship orders behave differently from installations in one useful way: a ship
takes several turns to pay for, so its queue entry survives to be recorded.
There are 5873 of them in the corpus, against 80 for mines and factories, so
these decisions can be scored against the queue directly.

A ship is queued as `class = grobjFleet` with the design slot as the item.
`QueueAiStarbases` (`1090:8524`) settles the slot layout: it emits
`AddItemToQueue(ishdefSBLatest + 0x10, 1, grobjFleet, 1)`, so slots 0-15 are
the 16 ship designs and 16-25 the 10 starbase designs. Every ship entry in the
fixtures falls in that range.

The routine equips a planet that has **no** starbase. It declines when the
player has no starbase design yet, when the player is Macinti, when the planet
already holds a real starbase design (0-9), when population is not above 79,
when the AI's own scratch state has the planet busy or untracked, and when the
queue already holds a starbase order. Implemented as
`ai::ships::queue_ai_starbase`.

Across 2440 planet-turns with a starbase queued:

| claim | violations |
|-------|------------|
| never more than one starbase order at a time | 0 |
| the order's count is always 1 | 0 |
| population is above 79 | 1 |
| never re-queues the design the planet already has | 0 of 1237 |

The single population violation is a planet at 14, which lost people after the
order was placed.

### Replacing a starbase

`FUpgradeAiStarbase` (`1090:882a`) handles a planet that already has one. Of
the 2440 starbase orders, 1203 go to planets with none — `QueueAiStarbases` —
while 934 upgrade to a newer design and 303 queue an *older* one. Not one
queues the design already in place. Implemented as
`ai::ships::upgrade_ai_starbase`.

The seeded comparison checks upgrade rolls and resulting orders. Cyber
chooses the newest fort for a new base if any mineral concentration is
at most 15. Otherwise it chooses the newest station.

The ten starbase slots are two banks of five: slot `n` and slot `n + 5` are the
same hull, which is why the routine works in `isb % 5` throughout and why the
four slots it singles out — 1, 3, 6 and 8 — are hull types 1 and 3 in both
banks. Those take the orbital-fort branch and measure themselves against
`IshdefAiSBLatestOF` rather than the newest design overall.

For everyone but Macinti, a design counted as outdated is replaced with
`latest + (isb % 5)`, one lower for the orbital-fort family. How eagerly
depends on the age of the first design in the newest bank (`18:54ef`).
There is no eagerness for its first ten turns, then half
the turns elapsed, plus a flat five percent. Failing that, the AI may still
move sideways to `isb + 2`, but only six times in a hundred and only on a
planet holding at least 200 of every surface mineral. Cyber does none of this
before turn 40.

Macinti is different, and is why it has 1060 of the starbase orders — the most
of any personality. Both Macinti players here are Alternate Reality races,
which live on their starbases. Its arm consults `vAiMacRecycleSB`, a per-turn
table indexed by design. A 3 forces recycling. A 2 forces it on rolls
0 through 9. Otherwise slots 4, 5, 7 and 8 have an 8% chance of moving
to `isb + 1`, and slots below 4 use a capacity check. When forced, the AI
jumps three hulls — `isb + 3`, wrapping down to `isb - 3` where that would pass
9. Designs below 4 instead walk the table upward for the first unclaimed slot.

The corpus bears the arithmetic out exactly. Every Macinti pairing of current
design to queued design with a current design of 4 or more:

| from | to | orders | move |
|------|----|--------|------|
| 4 | 5 | 61 | nudge |
| 5 | 6 | 21 | nudge |
| 7 | 8 | 144 | nudge |
| 8 | 9 | 17 | nudge |
| 4 | 7 | 23 | jump |
| 5 | 8 | 21 | jump |
| 6 | 9 | 4 | jump |
| 7 | 4 | 59 | wrapped jump |
| 8 | 5 | 111 | wrapped jump |
| 9 | 6 | 55 | wrapped jump |

516 replacements, and not one is a move the routine cannot make. The nudges
appear from 4, 5, 7 and 8 and never from 6 or 9, exactly as the code excludes
them.

Macinti builds `vAiMacRecycleSB` after refreshing the designs. The
sideways move requires a live design in slot `isb + 2`. The basic task
pass derives `PlanetTask` from habitability and starbase history. Cyber
uses population and habitability instead of the history list.

### Colonisation

`IdNearestColonizablePlanet` (`1090:0e3e`) chooses the target; `FColonizeAiFleet`
(`1090:0c78`) sets the waypoint at the warp `IFindIdealWarp` picks. Implemented
as `ai::colonise`.

The routine writes a one-byte mark for every planet into its scratch array and
then returns the **nearest** planet still marked colonisable, by squared
distance from the colony fleet. Nothing but distance is weighed — an adequate
planet nearby beats an ideal one further out.

| Mark | Meaning |
|------|---------|
| `0x00` | unowned and worth settling — the only value the search accepts |
| `0x01` | already ours |
| `0x02` | held by somebody else |
| `0x04` | unowned, but another of our colony fleets is already going there |
| `0x08` | unowned and not worth settling |
| `0x10` | a planet this player knows nothing about |

Robotoid and Macinti differ twice over: they skip the habitability test
entirely, and they default an *unknown* planet to colonisable rather than
`0x10`, so they will strike out into unexplored space where the others will
not. For Macinti that follows from what it is — the Macinti players here are
Alternate Reality races, which live on their starbases.

#### `PctPlanetOptValue` — habitability *after* terraforming

The habitability test is not the plain desirability. `PctPlanetOptValue`
(`1048:6b88`) asks `FCanTerraformLppl` how far each environment variable could
be moved, temporarily writes those values into the planet, takes
`PctPlanetDesirability`, and then puts the original values back.

This distinction is load-bearing: a world that would kill colonists today but
can be terraformed into something habitable is a legitimate target. It is why
the corpus shows computer players settling planets whose *current* value is
negative — 368 of 513 settled planets are habitable as they stand, and the
shortfall is concentrated in exactly the personalities that apply the test.

`ai::colonise::pct_planet_opt_value` takes the reachable environment from
the caller, which computes it with `terraform::optimal_env` from the
player's technology (`terraforming.md`).

#### What the corpus does and does not settle

513 planets pass from unowned to owned across the game. Habitability as it
stands, by personality:

| Personality | habitable / settled |
|-------------|---------------------|
| Robotoid | 168 / 168 |
| Rototill | 6 / 6 |
| Automitron | 18 / 24 |
| Turindrone | 48 / 72 |
| Cyber | 41 / 75 |
| Macinti | 87 / 168 |

Consistent with the post-terraforming gate, but not proof of it: Robotoid
skips the test altogether and still settled nothing hostile, which says more
about the planets near it than about the rule.

`PlayerFiles` combines current sightings in `.mN` with remembered
planets in `.hN` and positions in `.xy`. The search uses the fleet's
position before movement. Compare the target in `.xN`, not the landing
site in a later host file. Macinti and Robotoid reserve a planet only
for an onward colonization leg (`18:0aa2`, `18:0ade`). Settling at
waypoint zero leaves the planet available to another fleet.

### War and fleet dispatch

The order comparison checks targets and speeds before the host moves fleets.

#### Recognising a warship

Two predicates decide whether a fleet is an attack fleet, and both work purely
from the **hull** of the designs aboard — not from weapons, not from strength.

`FIsTurinDroneAiAttack` (`1090:4b9a`) is the simple one: any design present
whose hull index is 4 to 10. `FIsAiAttack` (`1090:4a72`), used by the other
personalities, is stricter: hulls 6 to 10 count outright, hull 5 counts only if
the design is actually armed, and hulls 29 and 31 count only when armed *and*
`WtMaxShdefStat` is under 500. Implemented as `ai::dispatch`.

#### How fast a fleet is sent

`IFindIdealWarp` walks down from warp 10 to the first speed the engine sustains
— fuel use below 121 — then applies two adjustments:

- **Fuel economy.** If the fleet still burns fuel there, and it is not a
  ramscoop (engines 14 and 15), it steps down by up to three to reach a speed
  the engine runs free at.
- **The warp 10 rule.** Only engines 7, 8, 9, 14 and 15 are sent at warp 10;
  everything else is held to 9.

A design with no engine is a starbase and gives warp 0.

The third step-down test reads, in the decompilation, off the end of the ore
cost array and into the fuel table that follows it. With the two tests above it
stepping down one and two to reach a free speed, three is the only reading that
fits, and that is what is implemented.

Scouts and colony ships skip the fuel back-off (`18:4086`, `18:08c0`).
The speed pass can then update the same leg.

### The TurinDrone turn

`ai::turindrone` implements `DoTurinDroneAiTurn` (`1088:3670`).
The tutorial's Berserkers use this personality (`0x27`, Standard).

#### The design slots

The personality keeps a fixed meaning for each of the sixteen design
slots, and `EnsureTurinDroneShdefs` (`1088:58ba`) fills a slot with
`FCreateAiShdef(slot, hull, parts)` when it is empty or obsolete (`det`
bit 9) and the tech allows:

The tech bytes it compares are `rgplr + 0x1b` to `0x1f`; `rgTech` starts
at `0x1a`, so they are Weapons, Propulsion, Construction, Electronics and
Biotechnology (an earlier reading of this table had Energy and Weapons
where Weapons and Propulsion belong).

| slot | role | hull | needs |
|-----:|------|------|-------|
| 0 | scout | Frigate (5) | — (the starting Scout design is scrapped once Construction > 5) |
| 1 | colony ship | Colony Ship (15) | A Privateer skips the initial retirement, not the fitting. It stays only if fitting fails (`17:39a4`). |
| 2–3 | remote miners | Miner (22) | Con > 6, Elec > 3 |
| 4–5 | battleships | Battleship (9), one of four fittings at random | Weap > 4, Elec > 5, Con > 12, Prop > 6 |
| 6–7 | freighters (counted in the queue pass as `cPlanMax/12 + 8`) | | |
| 8 | cruisers | Rogue (12) | Prop > 4, Con > 7 |
| 9 | cruisers | Galleon (13) | Prop > 6, Con > 10 |
| 10–11 | destroyers | Destroyer (6), one of two fittings | Weap > 4, Elec > 4, Con > 3, Prop > 4 |
| 12 | mine layer | Privateer (11) | Con > 3, Bio > 3 |
| 13 | bomber | Stealth Bomber (18) | Weap > 7, Elec > 6, Con > 5 |
| 14 | bomber | Stealth Bomber (18) | Weap > 10, Elec > 11, Con > 14, Prop > 8 |
| 15 | | Rogue (12) | Weap > 4, Elec > 5, Con > 12, Prop > 6 |

The fittings are byte strings of **AI part classes**, one per hull slot,
in the personality's own segment (`1088:35c2`, reached through a table of
offsets at `1088:35b0`); `FGetAIPart` (`1090:043e`) turns a class into a
component. A class is a short list of candidates — slot type, item, and
how many items below it to try — in `vrgcAiParts` (`1120:1450`, 45
classes) and 139 words at `1090:0000`, and the first candidate the player
can build (`FLookupPart`, the same gate the designer uses) wins; the slot
is filled to its capacity. A fitting with a class nothing fills fails as a
whole. The engine class (8) is the Trans-Star 10, the five scoops from the
Galaxy Scoop down, and the Fuel Mizer — never the Quick Jump 5 or the Long
Hump 6 — so a young TurinDrone designs nothing until it has Propulsion 8
with Energy 2, or Propulsion 2 with Improved Fuel Efficiency, which the
tutorial's Berserkers have. `ai::parts` holds the tables, `pick_part` and
`create_design`; the fittings it names are the TurinDrone's:

| offset | hull | classes |
|-------:|------|---------|
| 0 | Colony Ship | engine, colony module |
| 2 | Frigate scout | engine, scanner, torpedo, shield |
| 6 | Destroyer | engine, torpedo ×3, armour, mechanical, electrical |
| 48–81 | Battleship, four fittings | |
| 92 | Rogue | |
| 101 | Stealth Bomber | engine, bombs ×2, mechanical, electrical |
| 106 | Privateer mine layer | engine, shield, mechanical, mines ×2 |
| 111 | Galleon | |
| 123 | Miner | engine, mechanical, mining ×4 |

`PickANameAndBmp` names the design from one of nine lists of the game's
(strings `0x03c3`–`0x0420`: Easter Bunny, Lying Bastard, Pidgeon, Ground
Hog, Egg, Glovebox, Prickly Pear, Zombie, Scrapper), choosing a name no
live design carries and, after twenty misses, a name with a number.
The hull ID selects the list (`18:0104`). Destroyers use Scrapper,
hulls 7–10 use Lying Bastard, and hulls 11–13 use Prickly Pear.
Hulls 25–31 use Zombie regardless of fitting. The first unused picture
wins; when all four are taken the computer rolls for one.

A design slot is **free** when its retired bit (`det` bit 9) is set,
which is also how an empty slot reads; `ShipDesign::obsolete` is that bit,
byte 1 bit 1 of the design block. `EnsureTurinDroneShdefs` retires the
scout, colony and miner slots' old design *before* trying to make the new
one, and asks for the colony ship, scout, miner and mine layer again
whenever no ship of the design exists — so a freshly made design is made
afresh each year until one is built.
`CheckAiShdefStatus(from, to, recycle, &latest, old)` counts the ships of
a slot range, notes the newest design, and after `recycle` years — 50
before turn 120, 70 before 200, 100 after — obsoletes an unused design or
marks a used one for `SplitOutShdefs` (`1090:98d8`), which from turn 61
and while the player has fewer than 501 fleets takes the first live fleet
carrying both a marked design and an unmarked one, moves the marked
designs' ships to a new fleet (`LpflNewSplit`: same place, orders copied)
with their share of the cargo (`FleetTransferCargoBalance`), and starts
the search again until no such fleet is left.

#### Before the planets

* `IroEnsureAi(lpbRes, cRes, &ishdefSBLatest, pct)` (`1090:425a`), called
  at `1088:36a4` with the thirty-one bytes at `1088:3650` and `pct = 15`:
  the research share becomes `pct`, or 0 when every field is at 24 or
  more; the field becomes that of the first entry (`field = b >> 5`,
  `level = b & 0x1f`) whose level is not yet reached, and when the level
  is one away the *next* field is set from the entry after it; past the
  end of the list the lowest field (first on a tie) is studied and the
  routine answers `0x39e`. What the AI sets reaches the host as a
  logged order (`WriteMemRt 0x22`, share and field together), and the
  order is only logged with a field — always when the plan names one,
  and with no plan only when the lowest field is not the one under
  study — so a personality without a plan keeps its old share until its
  field changes: the corpus shows the Rototill and the Maid at their
  starting 15 % from year 0, where the code would set 0 until turn 20.
  `ai::turindrone::ensure_research` does the same. The TurinDrone's
  plan: Prop 2, Con 4, Bio 4,
  En 4, Weap 5, Prop 6, Con 6, Weap 8, En 6, Elec 6, Prop 9, Bio 7,
  Con 8, Elec 8, Bio 5 (a no-op by then), Con 9, En 7, Elec 10, Weap 10,
  Prop 12, Con 11, En 10, Weap 12, Elec 13, Prop 16, Weap 14, Con 15,
  Elec 14, Bio 10, Weap 16, En 14. The tutorial's Berserkers start with
  `[0, 0, 0, 0, 5, 0]`.
* `MergeAllShdefs` merges fleets of the same slot at the same place for
  the bombers (13), the mine layers (12), the destroyers (10, 11) and the
  miners (2, 3).
* Armada potency: `vrgAiArmadaPotency[0] = 3 + (turn − 120)/20` after
  turn 130, at most 50; `[1]` half of it; `[2] = 6 + (turn − 100)/22`
  after turn 115, at most 12; `[3] = [2]/2 − 1`, at most 3.
* Two counts over every planet: unowned planets the player has scanned
  (`det & 0xff > 2`) with `PctPlanetOptValue > 0`, and other players'
  planets with a positive value — either being non-zero is what makes the
  queue pass build colony ships.

#### The planet pass

For every planet in `lpPlanets`: a scratch byte per planet
(`vlpbAiPlanet[id*16 + k]`) is filled — `[1]` the mineral worth of an
unowned scanned planet (each concentration halved, capped at 75, summed,
capped at 127), `[2]` set on an own planet with negative desirability,
`[3]` the opt value of somebody else's planet, `[9]` always 1, `[10]`
whether a foreign planet has a starbase.

An own planet with a **starbase** (`det` bit 9) and at least 200 kT of
colonists gets its queue looked at. If the queue already holds a ship
(`AddItemToQueue` type 2, item < 16) nothing is added. Otherwise, in
this order:

1. **turn 0**: one scout per thirty planets in the universe (per hundred
   past 190);
2. otherwise, while slot 0 is a Frigate and not obsolete: a scout when
   fewer than `min(cPlanMax/4, 32)` exist and the built count divided
   by ten is under the existing count (`17:2806`);
3. a **cruiser** (slots 8–9) when Propulsion > 4 and the count is under
   `max(planets/10, 2 × the starbase history's entries)` (see *The
   starbase history* below), or under ten sevenths of that with a
   one-in-four roll;
4. **four colony ships** when there is anywhere to settle and fewer than
   two exist;
5. **three mine layers** with a one-in-three roll, when the fleet of them
   at the planet is under ten (under seventeen with one in eight) and a
   roll of `2 × count + 1` comes up zero;
6. **four bombers** and nothing further when the first potent fleet here
   holds at least `potency[2]` bombers. Slots 2–5 count once and 6–7 twice
   toward `potency[0]` (`17:20f4`, `17:2db9`);
7. then, each paid for against the resources left after the queue
   (`GetResourcesAvailable − GetProdQCost`, then `GetTrueHullCost` per
   ship, stopping at the first that cannot be paid): up to five
   **battleships** while fewer than `cPlanMax/24 + 4` exist, five
   **freighters** under `cPlanMax/12 + 8`, five **destroyers** under
   `cPlanMax/4 + 12`, and five of slot 15 under `cPlanMax/12 + 8`.

`FinishProduction` writes the queue back. Then `HandleBasicAiTasks`:
`KeepFleetsMoving` (every fleet with orders re-speeded by
`SetAiFleetIdealSpeed`, transports at 30 and everything else at the ideal
warp, 16 for the first five turns), `QueueAiStarbases`, and for every
planet with 60 kT of colonists or more: `FUpgradeAiStarbase`, `FAIFling`,
`FQueueAiScanner`, `FQueueAiDefenses`, then `FQueueAiTerraforming` when
none of those queued; `FixPlanetsUnderAttack` from turn `20 + 10 ×
size`; `AddMinesToBlockedQueues`; and last `FillProductionQueue`, the
mines-and-factories fill of *Mines and factories* above.

#### The fleet pass

First a walk over every fleet (`1088:4932`–`1088:4a70`): the player's
attack fleets (`FIsTurinDroneAiAttack`: any hull 4 to 10 aboard) are
chained together, other players' fleets likewise, `det` bit 15 cleared,
and stale orders dealt with. A fleet's *destination* is the planet it
orbits when it has no orders, else its next waypoint's planet. For a
fleet with no miners aboard, or whose last order has no task:

* a **colony ship** (slot 1) with no freighters: a destination that is
  somebody else's planet with a positive opt value (`vlpbAiPlanet[+3]`)
  goes to the drop check below; one another player has taken otherwise
  has the orders blown away (`LBlowAwayOrders`: cut to the current
  waypoint, `ClearAiCurrentTask` clearing its task);
* a **freighter** (slots 8, 9): with no destination, a next waypoint on
  a bare point (`grobj` 4) has the orders blown away; with one that is
  gone or another player's, the drop check (`LCheckForColDrop`): a valued
  planet of theirs, colonists aboard, the player not Alternate Reality
  and no starbase there, and the colonists are dropped — at the planet,
  the current waypoint gets a Transport task with the colonists' item at
  `0x2000` (unload all; the order word `0x1101`) and the fleet is then
  sent to the nearest own starbase (`FMoveToNearestStarbase`, `1090:6f7e`:
  `IdplFindClosestStarbase` from the current waypoint, a leg at `0x1140`,
  warp 4, through `FMoveAiFleet` with `fAppend` 0, which replaces the
  orders after the current waypoint); away from the planet the drop order
  is written into the next waypoint and that same move then overwrites
  it, so the fleet only heads for the starbase. Anything else has the
  orders blown away.

A fleet **with miners** whose last order has a task: in deep space with a
next waypoint, that waypoint's task becomes Remote Mining and its planet
is claimed (`vlpbAiPlanet[+1] |= 0x80`); at an unowned planet, the planet
is claimed; at an owned one, the orders are blown away.

Then the orders, by what the fleet carries, for fleets with **no
orders** (`cord < 2`) and no miners aboard:

* a **colony ship** (slot 1): `IdNearestColonizablePlanet`, loading 25
  kT of colonists first at an own planet (`XferAiSupply`), then
  `FColonizeAiFleet` — a waypoint on the planet with the Colonize task at
  `IFindIdealWarp`, `det` bit 15 set; with nowhere to go it heads for the
  nearest own planet, or one in ten takes a wormhole;
* **cruisers** (8–9): `IdTargetFreighter` — they are the haulers;
* **bombers** (13–14): `LpplFindBestEnum` for a target and a move at
  `0x1140`;
* **scouts and destroyers** (0, 10, 11): a Scout-hull scout is scrapped
  once Construction > 5; otherwise `IdTargetScout`: a fleet with teeth
  looks for the nearest enemy fleet nobody else is chasing and follows
  it, or the nearest planet no other of our fleets is bound for; one
  without goes to `IdNearestUnknownPlanet` — the nearest planet marked
  unknown (`0x10`) — or, when everything is known, the best of
  `LpplFindBestEnum` from home, or a random planet; the leg is laid at
  `IFindIdealWarp` with `FMoveAiFleet`;
* a **mine layer** (12) alone: the Lay Mines task, five years.

At **turn 0** a fleet that has orders, or that carries the starting
freighter or colony ship (slots 2–3 as the turn-0 designs stand), is
given the **Scrap** task instead: the Berserkers recycle their opening
Santa Maria and Teamster.

#### Design, queue and fleet passes

`EnsureTurinDroneShdefs` with every slot's tech and fittings;
`CheckAiShdefStatus` over each range (`ai::turindrone::check_status`:
the count, the newest by `ShipDesign::designed`, and a design past the
recycling period retired when no ship of it is left); the whole queue
pass in the order above, with the armada potencies, the cruiser and
mine-layer rolls, and the four paid-for classes costed against
`resources_available − queue_cost` and each ship's `true_cost`; scouting
to unknown planets, and colony ships to the nearest colonisable planet,
with the marks table above, from the personality's own slots; the scrap
at year 0 (the miners, and any idle cruiser); the miners' moves — at a
planet worth under four, to the best-worth planet by `FEnumCalcMinerDest`
(a claimed one passed over three times in four), with the Remote Mining
task at warp 6; a lone mine layer's Lay Mines for ever; and the haulers
(slots 8 and 9) by `IdTargetFreighter(lpfl, lpplHome)` (`1090:286c`),
`lpplHome` being the planet of the hauler's starbase-history entry (see
*The starbase history* below), else the first own planet with a starbase
in shuffled order, or the last own planet if none has a base
(`17:2e37`). Home's **scarcity** is
read first: its least-stocked mineral is the *scarce* one, and the
scarcity is 2 when that stock is under a quarter of the next-least, 1
under a half, else 0; what a planet "has" of use is its stock of the
scarce mineral alone at scarcity 2, or the sum of the three with the
other two halved at scarcity 1. Every planet but the one we are at and
those another hauler of the same design is bound for is scored, the best
winning, distance entering as `(d + 24) / 25` (at least 1): an unowned
planet a miner of ours claims at its worth × 500 over the distance.
The product is a signed word (`18:1ca2`), so a worth of 66 through
127 gives a negative score. The hauler considers home
when the hold is over a third full (25,000 when full, else the fill × 20
over the distance); an own planet without a starbase and without a
starbase at the head of its queue at 25,000 when it is hostile and we are
at home, else what it has, over nine, as a share of the hold capped by
the room left, × 100 over the distance; and, for the TurinDrone, another
player's planet worth settling (`vlpbAiPlanet[+3]`) while we are at
home, scored like an own planet. Then salvage
(`FSalvageTargetFreighter2`, `1090:395a`): every stationary packet
(`ith` 1, warp 0) within 200 light years scored like a planet on what it
has; one at our own position is emptied into the hold on the spot — the
scarce mineral, then all three unless the scarcity is 2 — and a hold
that is then full sends us home. The orders (`0x1041`, Transport at
warp 4): to home, Unload All of the three minerals; anywhere else, Load
All — or, when home is short, only the scarce one, unless the planet is
owned and holds less of it than the hold has room for, when all three
are loaded to 66 % (the scarce) and 33 % — and no task at all to salvage
(the order's `grobj` 8). At home with 12,000 people or more, a thousand
kT of colonists come aboard for an owned planet with fewer people than
home; and to an owned planet other than home the colonists are unloaded
— which is how the TurinDrone's haulers drop settlers on a neighbour's
planet. `MergeAllShdefs`
(`1090:5a6c`) four times over — the armada classes (slots 4–7, 13–15),
the mine layers, the destroyers, the miners — each fleet of ours joining
the first of its kind at the same place, cargo following the ships; and
the **armadas**, fleets with bombers aboard: at an own starbase they wait
until they hold `potency[2]` bombers and `potency[1]` battleships, at
somebody else's planet they stay unless one of their warships is there
too, and otherwise go for the best planet by `FEnumCalcArmadaDest`
(`1088:3286`) — a foreign planet's 1, or 2 with a starbase, plus 7, 5, 4,
3, 2 or 1 for lying within 50, 100, 150, 200, 300 or 500 light years of
the base, a planet another armada claims counting one time in four, the
nearer of equals winning and a score of one no target; with the "computer
players form alliances" option (`GameState::ais_band`, flag bit 4) the
human players' planets are tried first (`FEnumCalcArmadaHumanDest`,
`1088:3406`). The catalogue refreshes base designs before research.
`HandleBasicAiTasks` includes `KeepFleetsMoving`, which adjusts fleets with orders to
`IFindIdealWarp`'s warp, `QueueAiStarbases` by `ai::ships::
queue_ai_starbase`, then for every own planet with 60 kT of people (or
one that is hostile) whose queue's minerals are covered, a starbase
upgrade by `ai::ships::upgrade_ai_starbase`, else `FAIFling`, else
`FQueueAiScanner`, else `FQueueAiDefenses`, and when none of them wrote,
terraforming by `ai::production::queue_ai_terraforming`; then
`AddMinesToBlockedQueues`; and `FillProductionQueue`, the
mines-and-factories fill at every own planet, mines at the front of the
queue and factories at the back. Of those:

* `FQueueAiScanner` (`1090:90d6`) never queues anything: it searches the
  queue and the inventory for a planetary item numbered 18 to 26 — the
  individual scanners — but `InitProduction` (`10d0:015e`) offers a
  scanner only as the generic item 27, so it always answers 0.
* `FQueueAiDefenses` (`1090:939a`): a planet of 160,000 people or more
  wants one defence per 8,000; short of that and with none queued, up
  to four go on the back of the queue, limited by `CMaxDefenses` less
  those built. Resources are not checked.
* `FAIFling` (`1090:7dd6`): for a player of skill 2 or more (bits 10–12
  of the player's `det`), not the Cybertron, with no packet already
  queued: a planet with a starbase whose mass driver reaches warp 10
  (`IWarpMAFromLppl`), more than 3,000 kT of minerals available and a
  one-in-four roll picks, one-in-*n*, another player's planet seen
  within two years within 84 light years (225 with a pair of drivers;
  the squares 7056 and 50625 at `1090:7dce`, tripled when a surface
  mineral tops 12,500 kT) whose defence guess is under 14 or population
  guess under 750 (a quarter of the population — under 300,000 people),
  not Alternate Reality, and not Packet Physics if it has a starbase. The
  driver is aimed at it at warp 13 and the packets queued: eighty
  germanium with over 20,000 kT of germanium available and a two-in-three
  roll (`18:4f8b`); then thirty mixed
  at 3,001 / 4,001 / 3,001 kT of ironium / boranium / germanium, fifteen
  at 1,501 / 2,251 / 1,501, else per mineral over 1,250 kT (boranium
  2,500) one packet of it per 200 kT over, one to twenty-five.
  The sighting turn comes from the planet's history record. A current
  sighting refreshes it. At `18:4e6e` the last eligible turn is the
  sighting turn plus two. At `18:4e7d` a defence estimate of 14 or more
  rules out the target only if the population estimate is at least
  750 units of 400 colonists. Rejected targets consume no draw.
* `AddMinesToBlockedQueues` (`18:0f1a`): at every own planet whose
  queue's head is not a mine, alchemy or terraforming and is not due
  next year (`PszProductionETA`; "as needed" is taken as 600 years),
  when the planet's resources after the research share over the years
  until it is due would cover its resource cost — so it is waiting on
  minerals — mines go in front of it: the resources divided by the
  race's mine cost, at most the number of additional mines next year's
  population can operate. If none fit, it adds one auto alchemy instead.
  The order is written before the computer compares the two estimates.
  Completing a part-paid alchemy job supplies one kT of each mineral
  before the next item is estimated (`23:0cf9`). If alchemy wins both
  comparisons (`18:11ad`), Cyber can save the edited queue when it writes
  the same selected planet back for packet routing (`21:146a`).

#### The starbase history

The original reuses one buffer for computer histories. Unused hauler
slots in a new entry can still hold earlier players' fleet numbers.
Only the active slots count.

`vlpbAiData` is the personality's own table, kept in the player's
history file (`FWriteHistFile`, `1048:d637`): a size word, an entry
count, and up to 64 entries of twenty bytes — a planet, a hauler count,
and room for eight hauler ids. `ValidateStarbaseHistory` (`1090:4cf0`),
run from `IroEnsureAi` for every personality but the Cybertron and the
Macinti, from turn 20, keeps it: entries whose planet is no longer ours
are dropped; every own planet with a starbase not yet listed is added;
so is every own planet without one that has 8,000 people or more, mines
and factories both past nineteen, and minerals worth 7,000 kT — each
surface stock plus four times its squared concentration
(`18:312d`) — unless (the Robotoid only) it lies within fifty light
years of a listed planet; every own transport (`FIsAiTransport`,
`1090:4c08`: a hull from the Small Freighter to the Super Freighter, or
the Privateer, Rogue or Galleon) listed nowhere is assigned to the
nearest listed planet with room; and an entry with fewer than four
haulers takes the last hauler of the first entry with at least two more
than it. The TurinDrone reads it twice: the cruiser limit is
`max(planets/10, 2 × entries)`, and a hauler's home is its entry's
planet. `PlayerFiles` reads the entries from block 41 of `.hN` into
`Player::starbase_history` and returns the updated memory for the
history writer. Compaction moves all twenty bytes of each retained row.

The claim bits in the scratch bytes, which last the turn: `[+1] |= 0x80`
a miner's planet, `[+3] |= 0x80` a colonist drop's planet (no hauler
goes for it), `[+10] |= 0x80` an armada's target, and `[+15] = 4` a
colony ship's planet (`Claimed`, so the next colony ship of the turn
goes elsewhere). `[+2] & 0x80`, which `IdTargetFreighter` tests on a
hostile own planet, is set by nothing in the TurinDrone's turn.

`FixPlanetsUnderAttack` (`1090:69e6`), last in `HandleBasicAiTasks`
before `AddMinesToBlockedQueues` and only from turn `20 + 10 × size`
and never in a tutorial game (game flag bit 3, `1090:9776`): every own
planet marked under attack gets `QuickBuildDefenses` (`1090:6a7e`). The
mark is `MarkPlanetsUnderAttack` (`1090:6982`), which `DoAiTurn` runs
first — scratch byte `[8]` of an own planet with another player's fleet in
orbit carrying a **bomber**, any stack whose hull is 16 to 19. The rush:
nothing for a planet with defences (item 9) already queued, under fifty
resources available, or no room (`CMaxDefenses` less those built);
otherwise `min(mineral / 5)` defences by minerals (from 100 down) and
`resources / 25` by resources, less a sixth when over five, capped at the
room; a tenth of the resources set aside; and when the minerals are the
shorter, `(resources − alchemy cost × mineral count) / 150` more, with
five units of mineral alchemy each. The alchemy goes in front of the
defences and both in front of the queue (`AddItemToQueue`, mode 0).
`turindrone::fix_planets_under_attack` and `planets_under_attack`, with
`tests/turindrone.rs::a_planet_under_bombers_rushes_its_defences`. The
differential runs over the two corpus games cover it.

The first pass clears `det` bit 15. Colonization and armada targeting
set it. Rust does not store this bit separately because the TurinDrone
does not read it. A fleet of battleships or Rogues with no bombers
aboard is given nothing by the TurinDrone — its ladder of `rgcsh` tests
(`1088:4932`–`1088:4eb0`: miners, orders pending, colony ships, freighters,
bombers, scouts and destroyers, mine layers) has no rung for one, and it
waits at its starbase to be merged with bombers; `IdTargetArmada`
(`1088:288e`) is called only from `DoRobotoidAiTurn`.

### The Robotoid's turn

`DoRobotoidAiTurn` (`1088:0312`) is `ai::robotoid::turn`, run for a
Robotoid player in place of the TurinDrone's. Its skill is bits 10–12
of the mode word (`Control::skill_bits`). In order:

1. `IroEnsureAi(vrgbRobotoidRes, 36, &ishdefSBLatest, turn < 10 ? 0 :
   15)`, then `ValidateStarbaseHistory`.
2. From turn 51, `MergeAllShdefs` with `0x6fc` (slots 2–7, 9, 10), `1`
   (slot 0) and `0xc000` (14, 15).
3. The potencies (`1088:0399`): `[0]` = 4, from turn 131 `4 + (turn −
   120) / 20`, at most 50; `[1]` = half that; `[2]` = 6, from turn 116
   `6 + (turn − 100) / 22`, at most 12; `[3]` = `min([2]/2 − 1, 3)`.
   `robotoid::potency`.
4. `CheckAiShdefStatus` with the recycling period 50 (70 from turn 120,
   100 from 200): slots 14–15, after which an old Nubian (hull 29) in
   14 or 15 is unmarked; 11–13; 9–10; 2–5; and 6–7 at one and a half
   times the period. From turn 81, `SplitOutShdefs` for the old designs,
   then slot 0, then slot 1, then slots 11–13.
5. `EnsureRobotoidShdefs` (`1088:20ae`), below.
6. `FShouldWeBuildColonizers` (`1090:476a`): skill 0 builds none in odd
   years; before turn 30 always; then with no live colony-ship design
   (hull 14 or 15) none; with more colony fleets than `20 × size + 10`
   (`mdSize`, `GameState::galaxy_size`) none; with colony fleets plus
   every player's planets past four fifths of the galaxy none; else yes
   when the colony ships built so far exceed that sum by under 26, or
   with under five colony fleets one roll in two.
7. Other players' planets are marked worth `min(pop/250 + 1, 6)`, plus
   one for a starbase (`vlpbAiPlanet[+10]`), with `[+9] = 1`.
8. **The planet pass**, over own planets with a starbase and at least
   20,000 people that have no ship queued (`robotoid.rs`, *The planet
   pass*):
   - cruisers (newest of 11–13): while under eight tenths of
     `max(4 × history entries, owned/8)`, or under all of it one roll
     in three, one;
   - colony ships (slot 1), when `FShouldWeBuildColonizers` said yes or
     under 26 colony fleets exist and `Random(8 × history entries)` is
     zero, from turn 5: two before turn 21, one after, plus one where
     `pop × pct_true_max_growth > 2300` and the planet makes over 35
     resources at skill 1 or more, plus another past 3,600 and 50 at
     skill 2 or more;
   - mine layers (a Frigate in slot 0), one roll in four: four, when the
     fleet of them here is under ten (under seventeen one roll in ten)
     and `Random(2 × count + 1)` is zero;
   - bombers (newest of 9–10): where an own fleet here passes
     `FPotentRobWarFleet` (ships in 2–5 plus twice those in 6–7 at least
     `potency[0]`) and holds under `potency[2]` bombers, four — six on
     a rich planet (ironium and boranium at least 5,000 kT each,
     germanium below 5,000 kT, `17:0a8b`) — and
     the planet is done;
   - warships (newest of 2–5, or one roll in two the newest of 6–7):
     skipped one roll in two once `planets/7 + 6` of the newest exist;
     the queue's cost is taken from the planet's resources and a
     shortfall ends the planet; three fifths of the design's cost is
     taken next and a shortfall skips to the armada; else five on a rich
     planet, one otherwise;
   - armada ships (newest of 14–15), while under `planets/12 + 8`
     exist: up to five paid for in full out of what is left.
9. **The first fleet pass**: a leg to a space object (`grobj` 8) over
   200 light years off is cut. A fleet of slot-0 ships from turn 41 with
   no leg is a mine layer: one with over six, one roll in five, wanders
   to `IdRandomPlanetNearby(pt, 105, avoid starbases)` (`1090:5f54`, a
   reservoir draw, redrawn up to twice when it lands on a starbase) at
   warp 4; the rest set Lay Mines on their current waypoint. Otherwise
   an attack fleet (`18:2db2`: hull 6–10, an armed Frigate, or an armed Meta
   Morph or Nubian with under 500 kT of cargo) loses a Lay Mines task
   and, with ships in 2–7, claims the planet it is bound for or sits at
   (`[+10] |= 0x80`); a transport (`FIsAiTransport`) with nothing aboard
   bound for a planet not ours has its orders blown away. Then: before
   turn 21 a fleet with slot-0 ships is scrapped (the starting scouts);
   a colony ship (slot 1) with no leg, from turn 5 (at once when
   `mdStartDist` is 0), at somebody else's non-AR planet with colonists
   aboard and skill over 1 unloads them as an invasion (a Transport task
   on its current waypoint) and heads for the nearest own starbase;
   otherwise it takes a thousand colonists from the own planet it sits
   at (`XferAiSupply(…, 10)`) and goes to colonise the nearest
   colonisable planet, or is scrapped where it sits when there is none.
10. **The haulers**, once an own starbase exists: every transport with
    no leg is put on battle plan 4 and sent by `IdTargetFreighter` from
    its starbase-history planet. Both passes count armed Meta Morphs
    with at least 500 kT capacity as transports (`18:2e90`, `18:32ac`).
11. **The last pass**: a fleet whose ships are all old is scrapped at an
    own planet (one roll in five at one without a starbase), or sent to
    the nearest starbase. In deep space it keeps an existing planet leg.
    A fleet with ships in 2–10 goes to `IdTargetArmada` (`17:1b70`).
    It keeps a planet leg if the target was not seen this year. When
    retargeted in deep space, it heads for the nearest enemy planet within
    150 light years, or the nearest planet if none is in range (`17:1c98`).
    Slots 2–5 count once, 6–7 twice. Bombers are in 9–10.
    At a base the fleet needs the first and third potencies to launch.
    Away it needs the second and fourth to stay out. Skilled players
    may attack short of bombers (`17:1d64`, `17:1f94`).
    Claims affect the attack score, not the mineral score. A claimed
    target keeps the high bit when it passes the one-in-four roll.
    An attack fleet not chasing a fleet, with over
    seventy armada fleets about (fifty from turn 121), or over sixty
    (forty) one roll in three, joins a buddy by `FFindBuddyAndJoinUp(14,
    15, 36, 72)` (`1090:9d18`: the nearest other own fleet with 14/15
    ships, within 36 ly, or 72 one roll in two, at warp 6) — unless it
    already holds twenty of the newest armada ship and rolls nineteen in
    twenty; else `IdTargetAttack` (`1090:1ffe`): the nearest of the
    other players' fleets (a computer player's passed over when the
    computer players band together, `ais_band`) not too many of ours
    are after (one already chased is passed over one roll in three, one
    chased by five times our ships one in fifteen), the target when
    within 180 ly; further off, a fleet under half fuel goes home to a
    starbase, else the nearest planet to that fleet none of ours is
    bound for; with no enemy fleet in view, the nearest planet of
    somebody else's, then the nearest not marked foreign (even our
    own world), then one at random. Both searches stop short of
    1,000 ly (`18:17d2`, `18:188c`). The leg
    is laid at warp 4 (`FMoveAiFleet`).
12. `HandleBasicAiTasks`, `FillProductionQueue`.

#### The Robotoid's design slots

`EnsureRobotoidShdefs` draws into a slot that is free — empty or retired
— when the tech allows (`rgTech` 0–5 = Energy, Weapons, Propulsion,
Construction, Electronics, Biotechnology), some slots only so many years
after the one before was designed. Each is five tries of
`FCreateAiShdef` at a fitting drawn by `Random`; the fittings are the
part-class bytes at `1088:1f80` by the offsets at `1088:1f34`
(`robotoid::fitting`). `FChangeAiShdef` (`1090:08a2`) stamps the new
design with the year (`turindrone::install_design`).

| slot | role | hull | needs |
|-----:|------|------|-------|
| 0 | mine layer | Frigate (5), `[24,26,25,10]` | skill > 1, no ship of the slot left, the slot's design not a Frigate, Bio > 3, Elec > 4, Con > 5, Prop > 5, Energy > 5 — the old design retired first |
| 1 | colony ship | never redrawn | |
| 2–5 | warships | Meta Morph (31), fittings 0–3 for the even slots and 4–7 for the odd | Weap > 9, Con > 9, Prop > 8, Energy > 5; slots 3–5 twelve years after the one before |
| 6–7 | battleships | Battleship (9), fittings 27–30 for 6 and 31–34 for 7 | Bio > 3, Elec > 9, Con > 11, Prop > 11, Energy > 5, Weap > 14; slot 7 twenty years after 6 |
| 9–10 | bombers | Battleship, `[8,13,10,33,33,33,33,33,17,20,19]` (`1088:2095`), else B-52 (19) fitting 24 or 25 | Weap > 13; slot 10 fifteen years after 9 |
| 11–13 | cruisers (haulers) | Privateer (11) fitting 14 (slot 11) or 15 while Con < 10, else Meta Morph fittings 8–13 | Prop > 1, Con ≥ 4, 7, 10 in turn; 12 and 13 fifteen years after the one before |
| 14 | armada | Nubian (29) `[8,10,10,7,5,20,20,4,4,19,4,2,3]` (`1088:20a0`), else Destroyer (6) fittings 16–19 | Weap > 4, Elec > 5, Con > 5, Prop > 5, Energy > 1 |
| 15 | armada | Nubian, else Destroyer fittings 20–23 | Elec > 9, Con > 7, Prop > 8, Weap > 13 |

`tests/robotoid.rs` runs it in the Berserkers' seat on the tutorial's
world: the starting scouts scrapped, colony ships queued two at a time
and sent out, nothing scouting, the designs drawn on the hulls the table
names. `compare_orders` checks the submitted Robotoid records against
2.60i on the player's own files.

### The Automitron's turn

`DoAutomitronAiTurn` (`1098:01e0`) is `ai::automitron::turn`. In order:

1. `IroEnsureAi(vrgbAutomitronRes, 18, &ishdefSBLatest, turn < 10 ? 0 :
   20)`, then `ValidateStarbaseHistory`.
2. `MergeAllShdefs(0x4000)` (slot 14) from turn 31; from turn 51 `0x1e0c`
   (slots 2, 3, 9–12), `0x40` (slot 6) and `0x4000`.
3. The potencies (`1098:0280`): `[0]` = 3, from turn 131 `3 + (turn −
   120) / 20`, at most 50; `[1]` = half that; `[2]` = 6, from turn 116
   `6 + (turn − 100) / 22`, at most 12; `[3]` = `min([2]/2 − 1, 3)`.
4. `CheckAiShdefStatus` with the recycling period 50 (70 from turn 120,
   100 from 200) over slots 11–12, 4–5, 2–3 and 9–10; from turn 61,
   `SplitOutShdefs` for the old designs.
5. `EnsureISShdefs` (`1098:1938`), below.
6. The planets that could be settled are counted: unowned, scanned
   (`det & 0xff > 2`), `PctPlanetOptValue > 0`.
7. **The planet pass**, in planet order: every planet gets `[+9] = 1`;
   an own planet hostile as it stands (`PctPlanetDesirability < 0`) is
   marked `[+2] = 1` and passed over; somebody else's planet is marked
   `[+10]` = 1 or 2 with a starbase and `[+3] = 1` when its opt value is
   positive. An own planet with a starbase and over 150,000 people
   (`rgwtMin[3] > 0x5db`) that has no ship queued:
   - haulers (newest of 4–5) from Propulsion 5: while under
     `max(2 × history entries, owned/10)`, or under ten sevenths of it
     one roll in four, one;
   - a colony freighter (slot 1), from turn 11, while there is somewhere
     to settle and no ship of the design exists, one;
   - mine layers (slot 6 live), one roll in three: three, when the fleet
     of them here is under ten (under seventeen one roll in eight) and
     `Random(2 × count + 1)` is zero;
   - bombers (newest of 2–3): where an own fleet here passes
     `FPotentISWarFleet` (ships in 11–12 plus twice those in 9–10 at
     least `potency[0]`) and already holds `potency[2]` bombers, four,
     and the planet is done;
   - then, paid for out of what is left after the queue, up to five of
     each while under the limit, stopping at the first that cannot be
     paid: the newest of 11–12 to `planets/12 + 8`, the newest
     Battleship (9–10) to `planets/24 + 4`.
8. **The first fleet pass**: attack fleets (`FIsAiAttack`) are listed;
   a transport (`FIsAiTransport`), or a colony freighter whose
   destination is a planet marked `[+3]`, bound for — sitting at with no
   leg, else its next waypoint's planet — a planet that is gone or
   somebody else's: with colonists aboard, the planet marked `[+3]` and
   its owner not Alternate Reality, a Transport order unloading all
   colonists is written for that planet (`0x1101`, item `0x2000`) and the
   planet claimed (`[+3] |= 0x80`); otherwise the orders are blown away.
   A colony freighter bound for somebody else's planet not so marked has
   its orders blown away too. No move to a starbase follows, unlike the
   TurinDrone's.
9. **The second fleet pass**, own fleets only. Under way: a fleet with
   under 2 mg of fuel, when the scout design's engine is no scoop (item
   under 10), is scrapped. With no leg:
   - mine layers (slot 6) with no task: Lay Mines, 5 years;
   - colony freighters (slot 1): scrapped unless the slot's design is a
     Medium Freighter (`1098:12b4`); empty and not at an own planet of
     20,000 people or more: at an own starbase they wait, else they go
     to the nearest own starbase (`FMoveToNearestStarbase`, only when
     the design's engine item is over 1) or are scrapped; otherwise
     `IdNearestColonizablePlanet`, 15,000 colonists from the own planet
     they sit at (`XferAiSupply(…, 3, 0x96)`), `FColonizeAiFleet` and
     the planet claimed (`[+15] = 4`);
   - transports: `IdTargetFreighter` from the starbase-history planet,
     else the first own starbase — with none, the rest of the fleets are
     left alone;
   - bombers aboard (2, 3): the armada, at warp 4 (`0x1140`): in deep
     space from the first own starbase planet; at an own starbase it
     waits while it holds under two of either bomber and under three of
     either Battleship (`1098:16f8`); at somebody else's planet it stays
     unless one of their warships is there; the target by
     `FEnumCalcArmadaDest` (`FEnumCalcArmadaHumanDest` first with the
     alliance option), claimed with `[+10] |= 0x80`;
   - scouts (slot 0): out of fuel as above, scrapped; else
     `IdTargetScout`.
10. `HandleBasicAiTasks`, `FillProductionQueue`.

Nothing in the routine queues a scout: the slot-0 design is redrawn
every year no ship of it exists, but only the ships the player began
with ever scout, and once the starting scouts (fuel engines) are out of
fuel the Automitron sees no further than its planets. On the tutorial's
world that leaves it with two planets after eighty years; whether the
original does the same is for a corpus game to say.

#### `IdTargetScout` (`1090:61de`)

An armed fleet (`FFleetMightHaveTeeth`) looks for the nearest of the
other players' fleets — a computer player's passed over when the
computer players band together (`fOnlyHumans`, game flag bit 4), and
one another attack fleet of ours is already chasing one roll in three.
Within 180 light years (squared distance under `0x7e90`) it is the
target, a leg of class fleet. Further off, a fleet with half its fuel
capacity or less goes home (`FMoveToNearestStarbase`); else the nearest
planet to that fleet that no attack fleet of ours is bound for is the
target, unless it is the one we orbit. With no enemy in view and the
alliance option on, the search is repeated without it.

Failing all that, and for an unarmed fleet: `IdNearestUnknownPlanet`
(`1090:15a4`) — the nearest planet marked unknown (`[+15] == 0x10`); with
none, `LpplFindBestEnum(home planet, FEnumCalcArmadaDest)` from
`rgplr[].idPlanetHome`, else a planet at random. A planet target is
claimed (`[+15] = 4`) and the leg laid at `IFindIdealWarp`. An orbiting
scout rolls one time in twenty for a wormhole search. If the diversion
succeeds, the waypoint targets the object (`0x4000 | id`) instead.

#### The Automitron's design slots

`EnsureISShdefs` draws into a retired slot (the scout and colony slots
also whenever no ship of the design is left, the live design retired
first) when the tech allows (`rgTech` 1–5 = Weapons, Propulsion,
Construction, Electronics, Biotechnology). The fittings are the
part-class bytes at `1098:0078` by the offsets at `1098:0064`
(`automitron::fitting`).

| slot | role | hull | fitting | needs |
|-----:|------|------|---------|-------|
| 0 | scout | Scout (4) | 1: `[30,26,4]` | — |
| 1 | colony freighter | Medium Freighter (1) | 0: `[30,31,10]` | — |
| 2 | bomber | B-17 (17) | 15: `[8,21,23,12]` | Weap > 7, Elec > 6, Con > 5, Prop > 6 |
| 3 | bomber | B-52 (19) | 16: `[8,21,23,23,23,12,10]` | Weap > 10, Elec > 11, Con > 14, Prop > 8 |
| 4 | hauler | Medium Freighter (1) | 14: `[8,16,10]` | Prop > 4 |
| 5 | hauler | Super Freighter (3) | 18: `[8,16,10,19]` | Prop > 6 |
| 6 | mine layer | Privateer (11) | 17: `[30,10,12,25,32]` | Con > 3, Prop > 4, Bio > 5 |
| 9 | battleship | Battleship (9) | 10–13, one at random, five tries | Weap > 4, Elec > 5, Con > 12, Prop > 6 |
| 14 | destroyer | Destroyer (6) | 4: `[30,0,0,13,9,18,11]`, four tries | Weap > 4, Elec > 5, Con > 3, Prop > 4 |

Slots 10, 11 and 12 are never drawn; the pass counts and builds whatever
the player began with there.

`tests/automitron.rs` runs it in the Berserkers' seat on the tutorial's
world: the starting colony ship scrapped, the scouts sent out, the
Medium Freighter colony design drawn and sent to settle.

### The Cybertron's turn

`DoCyberAiTurn` (`10a8:002a`) is `ai::cyber::turn`. The Cybertron is the
Packet Physics opponent and plays unlike the others: it spreads its
people by freighter, throws mineral packets at its own short planets
and at its enemies, and fires packets at the galaxy's edge to scan with
them. Its per-planet scratch is `vlpbAiData` read as **words**: a lasting
half (`Player::cyber_words`: bits 0–2 the scanner-packet direction, 3 a
colony ship queued last year, 4 a scanner packet just sent, 5–6 a
three-year cooldown on a planet packets were thrown at, 7 more packets
owed) and a half zeroed each year (bit 0 a colony ship here found
nowhere to go, 1–2 freighters that unloaded here, 3–4 freighters bound
here, 5 defenders here short, 6 defenders here, 8–10 short of each
mineral). Of the yearly half only the mineral bits are ever read where
they were written: the planet pass keeps a pointer to each planet's
yearly word (`10a8:0599`) and never resets it, so both fleet passes and
`DoCyberFreighter` — which is handed the same pointer (`10a8:1019`,
`10a8:1173`) — index from the *last* planet's word, and every bit they
set lands `last id` words past its planet, beyond every read but the last
planet's. `ai::cyber::turn` keeps the skew (`skew`); the corpus shows
its effect — a colony ship queued in the very year one found nowhere to
go. In order:

1. `IroEnsureAi(vrgbCyberRes, 42, &ishdefSBLatest, 17)` — no starbase
   history; `EnsureCyberAiShdefs` (`10a8:4826`), below; then, every
   year, `MergeAllShdefs` with `1`, `0x30`, `0xc000`, `0x3c0` and
   `0x3c00` (the mine layers, the Destroyers, the starbase defenders,
   and each warship group).
2. The attack strength (`10a8:0090`): 1, `(turn − 50)/10 + 1` past
   turn 50, plus `(turn − 100)/10 × turn/100` past 100. Its own
   potencies (`vrgAiCyberArmadaPotency`, from 3 and 6 like the
   Automitron's) are set and never read: `TargetCyberArmada` reads the
   shared `vrgAiArmadaPotency` (`1120:515c`), which only the TurinDrone,
   Robotoid and Automitron turns write — `GameState::ai_armada_potency`
   keeps that quirk, so a Cybertron alone fights at zero potency.
3. The recycling period: 50, 70 from turn 120, 100 from 200, 300 from
   400. `CheckAiShdefStatus` over 4–5, 14–15 and 2–3, the newest of each
   never counted old. Each warship group (6–9, 10–13) whose base design
   is live but past the period has its unused designs retired from the
   top down (the base only when a higher slot was kept) and the rest
   marked old; the group with the newest live base is the one to build.
   From turn 81, `SplitOutShdefs` for the old designs, then slots 2 and
   3 each and together.
4. **The planet marks**: every planet's cooldown counts down; an own
   starbase planet is marked short of each mineral under 1,000 kT (10 at
   a starbase in design slot 1, 3, 6 or 8); the other players' planets
   are worth `min(popguess/250 + 1, 6)` plus one for a starbase.
5. **The first fleet pass** (`IdNearestColonizablePlanet` marks first):
   fleets with slot 14/15 ships are counted as defenders; those with
   slot-0 ships as mine-layer fleets (and their Frigates); a fleet with
   ships in 4–13 is an attack fleet — roaming when in deep space with no
   planet leg, else its destination's mark is claimed (`0x80`) and it
   counts as bound; a colonist freighter (2, 3) under way to a planet
   with colonists aboard adds to that planet's bound count.
6. **The second fleet pass**: a fleet of old ships is scrapped at an own
   planet (one in five at one without a starbase) or sent to the nearest
   starbase. Defenders at a planet mark it defended, and short when the
   fresh ones (designed within the period less ten) are under twice the
   attack strength. A fleet with ships in 4–13: without Destroyers (slot
   4) it is an armada, `TargetCyberArmada`, then one time in four
   `FFindBuddyAndJoinUp` with its own group (6–9 or 10–13) within 100 or
   200 light years; with Destroyers, `IdTargetAttack` once twice their
   number reaches the attack strength (or under way already), then the
   same join with slots 4–5. With no leg: the starting scouts (slot 0)
   are scrapped before turn 6; a colony ship loads 25,000 colonists at
   an own planet and goes to the nearest colonisable planet, or marks
   its planet as having nowhere to send one; a colonist freighter goes
   on battle plan 4 to `DoCyberFreighter`; mine layers from turn 41 join
   a buddy (`FFindBuddyAndJoinUp(0, 0, 72, 108)`) when over 55 layer
   fleets fly (over 40, two rolls in three), a fleet of over six wanders
   one time in five to `IdRandomPlanetNearby(105)` with a Lay Mines leg
   at warp 4, and the rest lay mines where they are. Before moving, the
   layer clears its current task without clearing its data (`21:0b1b`).
   The new leg has no five-year duration field (`21:0b44`).
7. **The planet pass**, over own planets in AI order: a planet that
   cannot pay for its queue is left; desirability under 10 queues
   terraforming, `resources left / 70 + 1` of it; else under the opt
   value with over 70 resources left, one. Then at a starbase planet not
   in the small design slots: a colony ship unless one was queued last
   year and the planet grows under 5,500 a year, not where a colony ship
   found nowhere, while under forty exist, when
   `FShouldPlanetBuildColonizer` (`1090:9f30`: always before turn 60,
   then by the nearest colonisable planet — within 350 ly always,
   within 300 one in two, else within 250 one in two of that) — a
   second one over 15,000 growth before turn 100; a colonist freighter
   (newest of 2–3) over 200,000 people, under fifty existing, none
   unloaded here this year, where `FEnumDropOffStage2` finds a planet;
   Frigate mine layers four at a time, one in four, under ten thousand
   flying, the fleet here under ten (under seventeen one in ten), and
   `Random(2 × here + 1)` zero; a starbase defender where the defenders
   are short, else with none here and under forty defender fleets one in
   two within 300 ly of an enemy planet, one in ten otherwise; then
   `iAddAttackFleet` (below), the Destroyer withheld past 120 roaming
   fleets and the group past 250 bound.
8. `HandleBasicAiTasks`, `DoCyberPackets` (below), `FillProductionQueue`.

#### `iAddAttackFleet` (`10a8:4eba`)

Nothing, ninety times in a hundred when the planet could still operate a
hundred more mines or factories, sixty otherwise. Else with a warship
group and a roll (made first) of 51 or more: two of the group's first
two slots, one of the third three times in four, one of its bomber one
time in two (answers 1, a bound fleet). Else with a starbase defender
and a roll of 26 or more: one (2). Else a Destroyer: one (3).

#### `TargetCyberArmada` (`10a8:51a4`)

Under way, the fleet keeps going when chasing a fleet within 250 light
years, or bound for a planet somebody else holds, an own planet with a
starbase, or a planet not seen this year. Its weight of war is the ships
in slots 6, 7, 10 and 11 plus twice those in 8 and 12; its bombers those
in 9 and 13. In deep space, `MoveToNearestPlanetOrEnemy(450)`
(`18:4597`): the nearest enemy planet within 450 ly of its current
waypoint, else the nearest planet to the fleet, at warp 4. At an own planet it waits
under the first and third potencies unless, at skill 2 or more, its
weight is over 60 and over twice the first potency and a run of rolls
(five in ten; then over three times the potency or three in ten; then
over 120 or three in ten) sends it. At another player's planet, too weak
for the second and fourth, it clears its task and goes home to the
nearest own starbase (`FEnumOurStarbase`) unless at skill 2 or more the
same rolls keep it in the war; strong enough there, it stays. Otherwise
the target is `FEnumCalcArmadaDest` from where it is (the human-only
enumerator first with the alliance option), claimed; with none, the
nearest fleet not ours (`FEnumCalcEnemyFleets`, `1088:325c`). The leg is
laid at warp 4 (`0x1040`).

#### `DoCyberFreighter` (`10a8:37b0`)

In deep space the freighter picks the nearest planet on the map.
If the player has no record of that planet, the freighter gets no leg
(`21:23ff`, `21:240e`). At an own
planet under 200,100 people it unloads 1,000 kT of colonists, else it
loads 1,000 (`XferAiSupply(…, 3, ±1000)`); at an unowned planet, an
Alternate Reality player's or one with a starbase it keeps what it has;
at anyone else's it drops everything (a Transport order) and heads for
the nearest own starbase. Empty, it goes to the nearest own starbase
planet over 220,000 people (`FEnumPickUp`, `10a8:3f00`); loaded, to the
nearest own planet under 20,000 people no freighter is bound for within
170 ly (`FEnumDropOffStage1`, `10a8:3d00`), else one that with the
freighters bound for it counted at 21,000 each is under 100,000, fewer
than three bound (`FEnumDropOffStage2`, `10a8:3dfe`); with none it
unloads where it stands if that is ours and counts the unloading. The
leg is at the ideal warp. When the freighter drops colonists on another
player's planet, the first return leg retains the fleet lookup's pointer
and register words in its unused task bytes (`18:4510`).

#### `DoCyberPackets` (`10a8:1a78`)

At every own starbase planet — here only one whose starbase carries a
mass driver; the original queues packets regardless and production
never builds them:

1. **Supplies**, unless more packets are owed (bit 7): a planet in
   the small starbase slots with over 700 kT of some mineral and `res/2
   /5 ≥ 7` finds the nearest own starbase planet, cooldown over, short
   of a mineral it has over 700 kT of, within `3.5 × min(warp)²` where
   the warps are the two drivers' (`IWarpMAFromLppl` `1090:5d5e`, plus
   one for a pair) — `FEnumNeedMinerals` (`10a8:3f5e`); for each such
   mineral up to seven packets (of the `res/2/5`) are queued and the
   driver aimed at the lesser of the two drivers' warps. Each batch
   goes to the front, so germanium precedes boranium and ironium.
2. **Attack**, otherwise, at skill 2 or more or at skill 1 one in three:
   the throwable — each mineral less 70 kT summed, capped at `70 × ((res
   /2 − 5)/5)` — over 150 kT finds the nearest other player's planet
   (not Alternate Reality, cooldown over, any defending base fully
   identified) within `2.5 × speed²` (speed =
   driver warp + 3) that the throwable, decayed by `pow(0.75 or 0.875
   paired, distance/speed²)`, would wipe out: a packet lands `(speed² −
   their driver²) × (100 − (defence guess + 5)) / 16000` of itself, and
   `min(1000, 4 × (population guess + 25))` kT must land
   (`FEnumPktAttack`, `10a8:4204`). Equal speeds are skipped. Both
   calculations read the numerator as an unsigned 16-bit word, so a
   faster defending driver can still be targeted (`21:2b94`, `21:1699`).
   The amount to throw is that need
   divided by the decay, in 70 kT packets of whatever mineral is most to
   hand; the driver is aimed at warp 3 over its own; the target's
   cooldown is set to three years; bit 7 marks more owed when the flight
   is over a year (`speed² < distance`).
3. **Scanning**, with no scanner packet just sent (bit 4) or more owed:
   a direction is rolled (`Random(7)`, plus one when it repeats the
   last) and `IdGetBestScannerDest` (`10a8:282a`) takes a point on the
   galaxy's edge that way — the galaxy is `400 × size + 400` across —
   jittered along the edge by `Random(0.3 × edge) − 0.15 × edge` and
   stepped inward by up to the speed squared; the planet nearest that
   point, not ours and a year's flight or more off, is the target. One
   packet of the mineral most to hand goes into the queue when 170 kT of
   it are left (`FAddPacketToQueue`, `10a8:2bc0`), at warp 3 over the
   driver's; the target's cooldown is set and bit 4 raised — or, with
   more owed, the old target kept and bit 7 cleared.

The population and defence guesses are read from the planet itself (a
quarter of the population; the defences over ten) rather than the
`uPopGuess` nibbles the file carries.

#### The Cybertron's design slots

`EnsureCyberAiShdefs` (`10a8:4826`); the fittings are the part-class
bytes at `10a8:46f8` by the word offsets at `10a8:46b0`
(`cyber::fitting`). A draw of *n* tries rolls `Random(c)` with `c`
counting down from *n*.

| slot | role | hull | when |
|-----:|------|------|------|
| 0 | mine layer | Frigate (5), entry 12 | the starting design retired at skill 2+ once no ship is left, from turn 6; drawn whenever retired |
| 1 | colony ship | never redrawn | |
| 2, 3 | colonist freighters | Privateer (11), entries 10 and 11 | from turn 21; 3 twenty years after 2 |
| 4, 5 | destroyers | Destroyer (6), entries 0–4 / 5–9 | from turn 31 (5 twenty years after 4): the set's first until turn 75, then five countdown tries |
| 6–9, 10–13 | warship groups | Nubian (29) 33–35, three tries; Battleship (9) 29–32, four; 26–28, three — each success moving down a slot; Cruisers (7) 17–25 fill the rest by slot; the fourth slot a Nubian bomber (16), else Battleship bomber (15), else B-52 (19) 14 then 13 | the first from turn 41, the second thirty years after the first's base |
| 14, 15 | starbase defenders | Battleship 26–32 (seven tries), else Cruiser 17–25 (nine), else Destroyer 0–9 (ten) | from turn 31; 15 twenty years after 14 |

`tests/cyber.rs` runs it in the Berserkers' seat: the starting scouts
scrapped, the groups drawn on the hulls the table names, warships queued
and sent hunting. On the tutorial's world the Cybertron — a race that is
not Packet Physics, with a starbase that has no driver — never settles a
second planet: its colony ship finds nothing colonisable in scanner
range in year 0 (the nowhere mark it sets lands past the homeworld, so
another colony ship is queued all the same), its scouts are scrapped,
and no packet flies to scan for it. Even a base without a driver
chooses a scanner destination at warp 3 and can queue a packet.
The four-bit routing speed then reads 15 (`21:1970`).

### The Rototill's turn

`DoRototillAiTurn` (`1098:1e22`) is `ai::rototill::turn`, the simplest
of the five middles. It hands `IroEnsureAi` no plan and 15 % from turn
20; its `EnsureCAShdefs` (`1098:3020`) is an empty routine — the
Rototill **never designs a ship** and builds only what the player began
with; it merges nothing, rates no armada and recycles nothing. In order:

1. `IroEnsureAi`, `EnsureCAShdefs`, and `ValidateStarbaseHistory` (run
   for it by `IroEnsureAi`).
2. The planets that could be settled are counted (unowned, scanned, opt
   value positive), and the planet marks made: unowned scanned planets
   get their mineral worth (`vlpbAiPlanet[+1]`); an own planet hostile
   as it stands is marked `[+2] = 1` and passed over; somebody else's
   planet is marked `[+10]` (1, 2 with a starbase) and `[+3] = 1` when
   its opt value is positive.
3. **The planet pass**, in planet order: an own planet with a starbase
   and over 99,900 people (`rgwtMin[3] > 999`) skips the pass if a
   ship slot above 16 is queued. In year 0 two scouts are added to a
   temporary list but the save flag stays clear (`19:185c`). After
   that, one colony ship (slot 1) is queued at the first
   such planet each year, while none exist or the ships plus one are
   fewer than the planets to settle.
4. **The first fleet pass**, the Automitron's (`automitron::drop_pass`)
   with `FIsTurinDroneAiAttack` listing the attack fleets, the miners
   (slots 7, 8) with orders left to their own rung: in deep space with a
   leg the leg's planet is claimed (`[+1] |= 0x80`); at an unowned
   planet that one, even when idle; at an owned planet the orders are
   blown away (`19:1900`).
5. **The second fleet pass**: miners at a planet worth under four move
   to the best of the rest (`FEnumCalcMinerDest`, `1088:5f32`: a
   claimed planet passed over three times in four) and dig there at warp
   6 (`0x1163`). With no leg: a colony ship (slot 1) — empty and away
   from an own planet of 5,000 people, at an own starbase it waits, else
   it goes to the nearest own starbase (only when its engine is not one
   of the first two) or is scrapped; otherwise `IdNearestColonizablePlanet`,
   2,500 colonists from the own planet it sits at (`XferAiSupply(…, 3,
   0x19)`), `FColonizeAiFleet` and the planet claimed — with nowhere to
   go the routine would try a wormhole (`FGotoWormholeAiFleet`), not
   kept; a transport: `IdTargetFreighter` from the starbase-history
   planet, else the first own starbase (with none, the rest of the
   fleets are left); bombers aboard (13, 14): the armada at warp 4, in
   deep space from the first own starbase planet, waiting at an own
   starbase while under two of either bomber, by `FEnumCalcArmadaDest`;
   scouts (slot 0): on the Quick Jump 5 with under 2 mg of fuel,
   scrapped; else `IdTargetScout`.
6. `HandleBasicAiTasks`, `FillProductionQueue`.

`tests/rototill.rs` runs it in the Berserkers' seat: no design drawn in
forty years, scouts out, colony ships settling and replaced.

### The Macinti's turn

`DoMacintiAiTurn` (`10a0:0008`) is `ai::macinti::turn`. The Macinti is
the Alternate Reality opponent: its colony ships carry an Orbital
Construction Module (part class 40), which only an Alternate Reality race
may build — run under any other race it cannot draw them at all — and its
haulers move people between its planets by the resources they would make
there. In order:

1. `IroEnsureAi(vrgbMacintiRes, 8, &ishdefSBLatest, 15)`; no starbase
   history.
2. **Slot 7** holds a second colony-ship design for the first forty
   years, or while a live colony design sits there; once the Enigma
   Pulsar (engine 15) can be built and no ship of it is left it is
   retired for a warship (`local_66` = "early colony"; `local_38` = the
   last warship slot, 6 or 7).
3. `MergeAllShdefs` with `0x37c` (2–6, 8, 9) or `0x3fc` (2–9), then
   `1`, `0xc000` (the miners) and `0x3000` (the Destroyers).
4. The potencies (`10a0:0138`): 6, from turn 131 `6 + (turn − 120)/20`,
   at most 50; half; 6, from turn 116 `6 + (turn − 100)/22`, at most 12;
   half less one, at most 3 — written to the shared `vrgAiArmadaPotency`.
5. The recycling period 50/70/100. `CheckAiShdefStatus` over 12–13 (an
   old Nubian unmarked), 14–15 (period 5000: the miners never go old),
   10–11, 8–9, 2–4 and 5 to the last warship slot. Once mining robot 6
   can be built and slot 15 is live, the older miner design — 15 when
   14 already carries robot 6 (unless 15 does too, the Enigma Pulsar
   cannot be built, or 14 has it), else 14 — is retired when no ship of
   it is left, so that `EnsureMacintiShdefs` redraws it. From turn 81,
   `SplitOutShdefs` for the old designs, then slots 0, 1, {14, 15} and
   {10, 11}.
6. `EnsureMacintiShdefs` (`10a0:2e9c`), below; `EnsureMacintiStarbase-
   Designs` (`1090:7688`) refreshes bases from the catalogue. Upgrades
   use `Player::mac_starbase_recycle` and `PctPlanetCapacity`
   (`1048:6b2c`): `(max/2 + pop × 100)/max`, capped at 999.
   Alternate Reality uses the fitted starbase hull for the maximum.
   Without a usable hull the capacity percentage is zero.
   `FShouldWeBuildColonizers`. The colony slot is 1 when its
   design has the Enigma Pulsar, else 7 while it holds a live colony
   design, else 1; with slot 1 chosen while slot 7 is still the early
   colony slot and slot 1's design is over five years old, the old
   slot-7 ships under way are sent home.
7. **The counts**: fleets with miners (14, 15), mine layers (0),
   Destroyers (12, 13), freighters (10, 11 — one under way to a planet
   with colonists marks it bound, `vlpbAiPlanet[+14] |= 1`), and
   warships (2–9). Own planets are marked `[+13] = 1` (what
   `FShouldPlanetBuildColonizer` steps over). From turn 121, with the
   engine at index 13 buildable, one Genesis Device per twenty recorded
   planets (at most ten) may be queued (`20:05d4`). Other players' planets get their worth
   (`min(popguess/250 + 1, 6)`, plus one for a starbase).
8. **The planet pass**, over own planets in AI order with a starbase,
   over 19,900 people, a starbase design not in slot 0 (nor slot 1 from
   turn 26), and a queue under 24 long holding no ship:
   - **packets**, from turn 121 at a driver of warp 10 or more and a
     million people, one roll in four, with no packet queued: the first
     mineral over 5,000 kT from a random start round the three goes to
     the own planet with the least of it (under 100,000) that has such a
     driver within 302 light years. It sends only when the recipient
     has less than a fifth of the sender's stock (`20:0a28`). It sends
     that fifth, at most
     20,000 kT, in hundred-kT packets at warp 11 — and the planet is
     done;
   - a freighter (newest of 10, 11), one roll in three, under 64 fleets
     and under a quarter of the planets owned;
   - a colony ship when `FShouldWeBuildColonizers` says so (unless over
     40 fleets carry one past turn 120 or over 100 carry one), else
     eight times in a hundred; never over 49 fleets past turn 120; every
     mineral at 30 kT or the planet is done; then by
     `FShouldPlanetBuildColonizer` (over the planets not ours): one,
     from turn 5 one more past 2,300 growth and 35 resources at skill 1
     or more, a third past 3,600 and 50 at skill 2 or more;
   - a miner (newest of 14, 15), one roll in two, under sixty miner
     fleets and 5,000 ships, where the miners here dig 1,000 mines'
     worth or less (`CMineFromLpfl`): where three times the
     concentrations summed is over what they dig and at least 151, one;
     else under thirty fleets, nine rolls in ten;
   - mine layers, four, one roll in four, under sixty layer fleets and —
     the routine's own slip — under 7,500 ships of the newest *miner*
     design, the fleet here under ten (under seventeen one in ten), and
     `Random(2 × here + 1)` zero;
   - "rich", as the routine tests it (`local_9c`): the *first* mineral
     under 5,000 kT is germanium;
   - bombers (newest of 8, 9): under 140 warship fleets and (under sixty,
     or over 2,000 resources): past 110 fleets one roll in three; else
     where a `FPotentMacWarFleet` here holds under `potency[2]` bombers
     — twelve on a rich planet, four otherwise — and the planet is done;
   - a Genesis Device with 75 terraforming steps, at a million people
     with none queued, unless germanium is the first mineral under
     2,000 kT. Sum the three concentrations. Below 15 always build;
     below 30 first try two chances in three. On failure or a sum of
     30–59 try four chances in five. Reopening the queue replaces an
     unavailable device or exhausted terraforming with zero-count
     alchemy (`26:0734`);
   - Cruisers (newest of 2–4), or one roll in three the newest
     Battleship: from turn 21, under 130 warship fleets and (under
     fifty, or over 2,000 resources), on a planet not rich only one roll
     in three; ten on a rich planet (and the planet is done), two
     otherwise;
   - Destroyers (newest of 12, 13), up to twenty paid for in full, under
     eighty fleets (sixty from turn 120) and 2,000 ships.
9. **The first fleet pass**: a leg to a space object over 200 light years
   off is blown away (the routine does this to every fleet in the game;
   here to our own). Mine layers from turn 41: a buddy
   (`FFindBuddyAndJoinUp(0, 0, 72, 108)`) over 55 layer fleets (over 40,
   two rolls in three), a wander one in five, else Lay Mines; under way
   a current task is cleared. Otherwise, with no miners (or under way):
   attack fleets (`FIsAiAttack`) are listed and a warship claims its
   planet; an empty transport bound for a planet not ours has its orders
   blown away. Miners with no leg: Remote Mining where they are; a buddy
   (`14, 15, 72, 108`) over 58 miner fleets (over 48, two in three); at
   an own planet whose concentrations sum under 30 (under 60 one in
   three), `FRetargetMiner` (`10a0:3e7e`: the own planet within 80 light
   years worth the most — ironium × 8, boranium × 10, germanium × 7 —
   when over six fifths of the one they sit at, at warp 6 with no task
   on the travel leg, `20:2385`); else one
   roll in ten. The tail: before turn 11 the starting scouts and slot-2
   ships are scrapped; a colony ship with no leg is scrapped at a planet
   once slot 1 is the colony design while slot 7 still is one; at skill
   2 or more at an unowned planet it settles there with colonists, or
   goes home without, and at a small foreign planet waits; else it
   takes `pop/10` colonists (at most 25) from the own planet it sits at
   and goes to the nearest colonisable planet, or is scrapped at a
   planet when there is none; the old slot-7 colony ships under way are
   sent home when due.
10. **The haulers**: every transport with no leg, on battle plan 4, by
    `IdTargetMacFreighter` (`10a0:39d9`): at an own planet over a quarter
    full and over 99,900 people it weighs `pop/20` colonists against
    every own planet within 200 light years no hauler is bound for — the
    resources gained there by the colonists that arrive (3 % lost within
    50 light years, 6 within 100, 9 within 150, 12 within 200) against
    the resources lost here — and goes when the gain beats the loss by 5
    (10 from turn 81, 15 from turn 161); failing that a fifth of a
    mineral over 2,499 kT here goes to the own planet within 200 light
    years with the least of it, under 200 kT; failing that the fullest
    own planet within 200 light years (capacity less 2, 4, 6 past 50,
    100, 150 light years) with a score over zero. The leg is at warp 4,
    unloading everything.
11. **The last pass**: old ships scrapped at an own planet (one in five
    without a starbase) or sent home; a fleet with warships (2–9, slot 7
    excepted while it is a colony slot): with 101 warship fleets or
    more (91, one roll in three) a buddy (`2, 9, 100, 200`) when
    `Random(100)` beats the ships aboard less ten, else one roll in
    twenty; else `TargetMacArmada` (`10a0:4146`, `TargetCyberArmada`'s
    twin with `FPotentMacWarFleet` — ships in 2–4 plus twice 5–7, and
    twice the Battleships in 8–9 when short — and the bombers in 8–9);
    an attack fleet not chasing a fleet joins a buddy (`12, 13, 36, 72`)
    over 70 Destroyer fleets (50 from turn 121; 60/40 one roll in three),
    unless it holds twenty of the newest Destroyer and rolls nineteen in
    twenty; else `IdTargetAttack`.
12. `HandleBasicAiTasks`, `FillProductionQueue`.

#### The Macinti's design slots

`EnsureMacintiShdefs` (`10a0:2e9c`); the fittings are the part-class
bytes at `10a0:2a44` by the word offsets at `10a0:2a06`
(`macinti::fitting`).

| slot | role | hull | fitting | when |
|-----:|------|------|---------|------|
| 0 | mine layer | Frigate (5) | 10 | skill 2+, no ship of a non-Frigate design left, Bio > 3, Elec > 4, Con > 5, Prop > 5, Energy > 5 |
| 1 | colony ship | Colony Ship (15) | 20: `[8,40]` | retired and redrawn once the Enigma Pulsar can be built, no ship is left and its engine is not the Pulsar |
| 2 (early) | starting design | — | — | retired before turn 20 once no ship is left |
| 2–4 | cruisers | Cruiser (7) | 25–28, five tries | retired; each twenty years after the one before |
| 5–7 | warships | Nubian (29) two in three, else Battleship (9) | 29; 11–14 (slot 5), 15–18 (6), either (7), five tries | retired; each twenty years after the one before |
| 7 (early) | colony ship | Colony Ship (15) | 20 | before turn 40 while retired |
| 8, 9 | bombers | Battleship bomber, else B-52 (19) | 19; 8 / 9 | Weapons > 13; 9 fifteen years after 8 |
| 10, 11 | freighters | Large Freighter (2), slot 10 else Medium (1) | 24 | retired |
| 12, 13 | escorts | Nubian, else Destroyer (6) | 30; 0–3 / 4–7, five tries | Weapons > 4 & Prop > 5; Weapons > 9 & Prop > 8 |
| 14, 15 | miners | Ultra-Miner (24) at skill 2+ (15 past Con 14), else Maxi-Miner (23); 14 falls back to Miner (22) / Mini-Miner (21) | 22 / 21; 22 / 23 | retired |

`tests/macinti.rs` runs it in the Berserkers' seat — no Alternate
Reality race, so no colony ship can be drawn: the starting scouts and
miners scrapped, the recycling table kept, the designs on the hulls the
table names.

### What the corpus confirms of the personalities

`crates/stars-core/tests/differential_ai.rs` runs every computer player's
turn of every year of both games — 3,200 player-years — and compares what
it wrote with the next year's host file. The turn is run on the player's
**own view** of the year, not the host's: its `.mN` file, plus the
planets its `.hN` history remembers, plus the rest of the universe file
as planets never seen. That view is what the original's `DoAiTurn` had,
and it matters: a planet absent from the player's files is *unknown*
(mark `0x10`), which the Robotoid and the Macinti settle and the others
do not, and a planet the history still calls the player's own but the
file no longer lists has been lost and behaves as unowned. Fleet ids are
per player, so a fleet is matched on owner and id together. These host
snapshots do not supply the original orders seed. The following figures
measure agreement with later outcomes, not seeded order parity.

| What | Agreement over both games |
|------|---------------------------|
| Research field and share (`IroEnsureAi`) | 3,200 of 3,200 player-years |
| Designs drawn, by slot and hull (`Ensure…Shdefs`) | 341 of 342; 274 of those with the same fittings — the rest are the `Random`-drawn ones |
| Colony-ship targets (`IdNearestColonizablePlanet`) | 1,911 of 2,019 legs to the same planet (Automitron 76/79, Cyber 436/464, Macinti 302/343, Robotoid 924/946, Rototill 46/46, TurinDrone 127/141) |
| Queued colony ships | 100 of 106 |
| Queued ships, every slot | 1,046 of 1,733 — the warships and scouts gate on `Random` |
| Starting scouts broken up by turn 21, 6, 11 (Robotoid, Cybertron, Macinti); the Automitron's colony ship in year 0 | every case |
| Lay Mines, Remote Mining, Colonize on the slots each personality gives them to | 15,000 waypoints, none astray |

Three things that are easy to miss:

* `EnsureTurinDroneShdefs` runs **after** `CheckAiShdefStatus` and
  `SplitOutShdefs` (`1088:3936`, `1088:3942`), not before: a slot the status check
  retires that year is redrawn the same year.
* The research share is only carried by a logged field record (above): the Rototill's
  15 % stands from year 0.
* The Cybertron's yearly planet words are written through a stale pointer (above):
  nothing a colony ship, a freighter or a defender fleet marks is read back, so a
  colony ship is queued in the year one found nowhere to go, and the freighters' bound
  and unloaded counts never build up.

To check choices made by `Random`, run both engines from the same
pre-order files with the same seed. Compare the resulting `.xN` records
and draw limits as described in [Comparing orders](#comparing-orders).

### Other queue sources

Eighteen functions call `AddItemToQueue`. Besides the two above, the AI-side
ones are `FQueueAiDefenses` (`1090:939a`), `FQueueAiScanner` (`1090:90d6`),
`QueueAiStarbases` (`1090:8524`), `FUpgradeAiStarbase` (`1090:882a`),
`AddMinesToBlockedQueues` (`1090:1792`), `QuickBuildDefenses` (`1090:6a7e`,
reached from `FixPlanetsUnderAttack`), `FAddPacketToQueue` (`10a8:2bc0`),
`DoCyberPackets` (`10a8:1a78`), `FAIFling` (`1090:7dd6`) and
`iAddAttackFleet` (`10a8:4eba`), plus each personality routine directly.
Cyber's own planet pass queues terraforming before ship groups (`21:0d2b`).

## Source

- `DoAiTurn` (`1088:0000`) — dispatch table and turn preparation.
- `DoTurinDroneAiTurn` (`1088:3670`) — the worked example above.
- `DoMacintiAiTurn` (`10a0:0008`), `EnsureMacintiShdefs` (`10a0:2e9c`),
  `EnsureMacintiStarbaseDesigns` (`1090:7688`), `FPotentMacWarFleet`
  (`10a0:42ec`), `TargetMacArmada` (`10a0:4146`), `IdTargetMacFreighter`
  (`10a0:39d9`), `FRetargetMiner` (`10a0:3e7e`), `PctPlanetCapacity`
  (`1048:6b2c`).
- `DoRototillAiTurn` (`1098:1e22`), `EnsureCAShdefs` (`1098:3020`),
  `FEnumCalcMinerDest` (`1088:5f32`).
- `DoCyberAiTurn` (`10a8:002a`), `EnsureCyberAiShdefs` (`10a8:4826`),
  `TargetCyberArmada` (`10a8:51a4`), `DoCyberFreighter` (`10a8:37b0`),
  `DoCyberPackets` (`10a8:1a78`), `iAddAttackFleet` (`10a8:4eba`),
  `FShouldPlanetBuildColonizer` (`1090:9f30`), `IWarpMAFromLppl`
  (`1090:5d5e`), `IdGetBestScannerDest` (`10a8:282a`),
  `MoveToNearestPlanetOrEnemy` (`1090:7040`).
- `DoAutomitronAiTurn` (`1098:01e0`), `EnsureISShdefs` (`1098:1938`),
  `FPotentISWarFleet` (`1098:012e`), `IdTargetScout` (`1090:61de`),
  `IdNearestUnknownPlanet` (`1090:15a4`), `XferAiSupply` (`1090:0ad0`).
- `DoRobotoidAiTurn` (`1088:0312`), `EnsureRobotoidShdefs` (`1088:20ae`),
  `FPotentRobWarFleet` (`1088:31bc`), `FShouldWeBuildColonizers`
  (`1090:476a`), `IdTargetAttack` (`1090:1ffe`), `FFindBuddyAndJoinUp`
  (`1090:9d18`), `IdRandomPlanetNearby` (`1090:5f54`), `FChangeAiShdef`
  (`1090:08a2`).
- `FillProductionQueue` (`10a8:2ce2`), `FFillProdMinesAndFactories`
  (`10a8:2d72`), `AddItemToQueue` (`1090:3e50`).
- `FQueueAiTerraforming` (`1090:8d28`) and `HandleBasicAiTasks` (`1090:95a4`).
- `GetResourcesAvailable` (`1090:56d0`) and `GetProdQCost` (`1090:57c0`) —
  what the production decision reads, via `CMaxOperableMines`,
  `CMinesOperating` and their factory counterparts.
