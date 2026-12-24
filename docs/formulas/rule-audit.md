# Constructed turns against 2.60i

**747 matched turns**, including the unchanged control, 90 battles and
142,344 random calls. Two additional multi-letter turns differed in a Win16
list pointer, as described below. These are comparisons of specific turns,
not a claim about every combination of rules or the frequency of an event.

## What was compared

The starting position was the original wizard's `new:011000:010509`, seed
12345, three human players, 32 planets. Each case began on a separate copy.
The writer opened the host and universe, applied the universe, changed the
scenario, and wrote the host and universe back. Orders, where needed, were
`LogRecord`s in `.X` files. Without changes the original produced identical
host and three player files **byte for byte** and the same trace before and
after that round trip.

For each case the original generated the year on another copy. **Same**
means `compare_turn` with `PLAYER_FILES=1` matched the host and all three
player files, including record order, and `PORT_TRACE` matched every draw
limit in sequence. This is not a raw encrypted-file comparison: the comparator
ignores clock salt, two heading marks in partial fleets, unused waypoint bits
and settings of tasks without settings.

A separate run traced the returned AX and the requested limit at both exits
of `Random` (`8:880f`, `8:882d`). Replaying the engine's limits through
`Rng::randomize(seed)` matched every pair. The two oracle runs produced
byte-identical files. Unless noted, the turn seed was 12345. Numbers of
players, items, hulls, tasks and fields below are zero-based.

## Evidence by rule

Rows can overlap: for example, the same ship can test a weapon, a tactic and
a target.

| Area | Constructed cases and observed branches | Result |
|---|---|---|
| Primary traits | Each of HE, SS, WM, CA, IS, SD, PP, IT, AR and JOAT at population 7,500 hundreds; trait-specific cases below | Same |
| Lesser traits | Each bit 0–13 separately, with equipment and a production queue. IFE, TT, ARM, ISB, generalized research, recycling, mineral alchemy, no ramscoops, cheap engines, OBRM, no advanced scanners, low starting population, bleeding edge and regenerating shields | Same for those turns. Low starting population changes wizard setup, not an existing colony; a turn with the bit set cannot test its starting grant. |
| Population | HE, AR and JOAT at 100 and 16,000 hundreds, perfect vs `[0,0,0]` hostile world; crowded intermediate population; IS freighter grew from 100 to 107 hundreds | Same growth and deaths, and the same AR score: the station's cap gives 716 resources. |
| Combat weapons | All 24 beam entries including gatlings and sappers; all 12 torpedoes and missiles. Six attacking ships versus five with shields, Jammer 50 and deflectors; Battle Nexus and Energy Dampener variants | Same |
| Combat decisions | Six tactics × eight primary targets against a starbase, plus dump cargo, three hostile sides and a friendly pair against the third. 89 combat turns including the weapon and trader cases | Same. Selecting a target class is not proof of every tie-break among equally good targets. |
| Trader equipment | Mini Morph with Enigma Pulsar, Langston Shell, trader armor, Multi Function Pod, Multi Cargo Pod, Anti Matter Torpedo and Multi Contained Munition. Alien Miner on an unowned world, Hush-a-Boom, portable Jump Gate and 95%-paid Genesis Device | Same, with the munition laying mines |
| Bombing | Each of 15 bomb entries at 0 and 80 defenses with original environment set for retro bombs. Normal and smart attacks blocked by an AR station; armed escort destroyed the station in the retro case | Same. AR has no surviving ground colony to bomb once the base falls. A fabricated inhabited AR world without a base raised interrupt 0 in the original; not counted. |
| Landings | Direct `.X` drops of 250 hundreds against 200, JOAT vs WM attackers, JOAT vs IS defenders, 0 or 60 defenses, alone or with a second invader. Two colony ships meeting at a neutral planet at waypoint 0 and on arrival | Same |
| Packets | Physical warps 5–13 (stored 1–9) × no catcher or each of nine drivers, PP minerals `[500,600,700]` at a nonideal planet; ordinary thrower control; paired drivers with IT and non-IT receivers | Same catch, damage and terraforming |
| Stargates | All seven gate types, IT and JOAT, empty, colonists only, minerals only, mixed and overweight loads; 265 ly through a 250 ly gate, 40 IT survivors vs 39 JOAT. Shipborne gate from deep space | Same, with the source planet in the notices about a single cargo |
| Laying | MCM vs adjacent beam, both layer hulls, standard, heavy and speed-bump dispensers, 100-million cap, stationary and moving. One MCM at warp 5 en route laid 20 for SD, none for JOAT | Same |
| Mine traversal | Warps 1–10 through all three kinds. Forced hits with engine 9: standard at 5/6/7 using seeds 32/12/3, then seed 1 at 8–10; heavy 7–10 and speed bump 6–10 with seed 1 | Same. At or below safe speed the original makes no hit roll. |
| Decay, sweeping, detonation | Each kind with laser, sapper, gatling or starbase; own and enemy fields over armored scouts and Mini Mine Layers, including speed bumps | Same. A hit that is survived prevents repair, and speed bumps still send notices. |
| Flight | All 16 engines at warp 8, scoops 10–15 at warp 4 with one unit of fuel; running dry, IFE and Cheap Engines failure at warp 9, seed 6 | Same. Route and patrol orders exercise the cruising warp. |
| Remote mining | Neutral vs own planet, AR vs JOAT, current and arriving orders, Alien Miner. AR own-world minerals included the orbital contribution | Same |
| Terraforming | Three queued steps; CA automatic, orbital help on friendly and own worlds, enemy with base blocking harm and without base allowing it | Same |
| Scrapping | Dock, bare owned world, unowned planet and space, with and without Ultimate Recycling, current and arriving tasks | Same, including deferral on arrival |
| Transfers | Direct mineral gifts and withdrawals, transfer task data 0 and 1 while orbiting planet 23 or in space, stationary, damaged and arriving fleets | Same, with the fleet's recipient, repair and heading |
| Waypoint tasks | None, Transport, Colonize, Remote Mining, Merge, Scrap, Lay Mines, Patrol, Route and Transfer at the current waypoint and on a three-light-year approach | Same |
| Transport settings | Codes 0–9 for ironium at both timings, including exact amounts, dunnage, set amount and waypoint; fill and wait at 0%, 25%, 55% and 100% | Same |
| Patrol and route | In-range and out-of-range candidates, earlier/later observers, no route, owned, neutral and allied destinations via planet-routing orders | Same, with the task that is kept, the planet's route and the mark that depends on the observer |
| Stealing and detection | SS with ordinary, Pick Pocket and Robber Baron scanners against fleet and planet at both timings. Direct withdrawals vs automatic loads. Ultra-Stealth Cloak at seven distances from 30–250 ly with 0, 1 or 3 tachyons | Same. Automatic theft is refused although the cargo can be seen. At 120 ly one detector revealed the ship; at 160 it took three. |
| Repairs | Moving, stationary in space, neutral orbit, own planet, Orbital Fort and dock, with baseline, IS, Fuel Transport and Super-Fuel Xport, plus damaged station | Same |
| Research | Six current fields × eight next choices, 0–100% in steps of five against a funded queue, excluded planet, tech ceiling, SS, generalized and slow separately and together | Same |
| Random events | Turn 110, seeds 3, 8, 24 and 264 respectively: trader arrival, minerals, climate and meteor | Same |
| Wormholes | Paired ends at stability 0–3 after 0 and 50 years, jump at seed 15, transit to `[1250,1300]` | Same |
| Trader encounters | All twelve part bits, six and ten tech levels, already held part, no gift, all three ships, full designs, late game, regenerating shields, repeat visit, underpayment moving vs stationary. Seeds 1–5 and 12345 | Same |
| Victory and elimination | Planet share, tech, score, margin, production, capital ships and highest score at year; shared win, too early, elimination and last survivor | Same |
| Letters | Private, broadcast, private after research and reply after research. Type-9 count 0 or 4, with letter following it | Same, but for the pointer below |

## Limits of the comparison

Two extra cases sent a private letter and a broadcast together, with and
without a research order. Both reached the correct players in order and all
28 draws per case matched. The first type-40 record in the two-letter file
differs only in its four-byte `lpmsgplrNext`: the original writes a pointer
into its live Win16 heap, the engine writes zero. The next record and the single
broadcast in the other player's file match. That allocation address is not
part of the game state.

No original files accompany this table. The regression tests use generated
or hand-built states.

## The lines the played years missed

Start with a kept game, change the position or the orders, write it out,
and give the **same** files and seed 77 to both hosts. The players, races,
numbers, equipment and planets vary with the game. These are single years,
not independent campaigns. The gate row includes the 292 jumps from the
first sweep, not a second count of them.

In addition to `compare_turn` with `PLAYER_FILES=1`, compare every limit
of `Random` in order and the **complete files**. This second check does
not sort records, mask unused bits or clear header bytes. Where a player
file but no order file was present, include its earlier years, marking
the first header as in `host::add_year`. The same seeded turn writes
the files in any order: the header draws have already been made between
scans (`14:5470`–`548f`, [turn order](turn-order.md)).

| Rule | Constructed turns | Equal |
|---|---:|---:|
| Setup without a task | 30 | 30 |
| Gates, permission at either end, friends' cargo, five ranges, five masses, signed survivors, losses over 32,767 | 466 | 466 |
| Flight, dry tank, engine slot, generator and lost quarry | 72 | 72 |
| Transport, remote miners, tankers, friends and enemies, percentages, wait, dunnage and optimal fuel | 408 | 408 |
| Transport at salvage, a moving packet, another kind of object and a vanished target | 162 | 162 |
| Hand transfers and reversals, split stores, merge, design removal and retargeting, tasks, plans, filters and field switches | 468 | 468 |
| Gifts to a dead player, full or nearly full lists of designs and fleets, gaps | 120 | 120 |
| Routes, a gate, a dock, back to the same planet, mixed engines and merging miners | 168 | 168 |
| The Trader: held parts, rerolls, technology limits, computer planets and successive ship gifts | 168 | 168 |
| Minefields, crossing, detonation, replenishment and object counts | 183 | 183 |
| Patrol, pursuit, cloak, gates, tutorial scans and sighting | 162 | 162 |
| Wormhole entry and movement | 30 | 30 |
| Battles, spectators, plans, stations, 13–16 players, over 255 stacks, salvage, jamming, perfect accuracy and very large stacks | 432 | 432 |
| Landings, Alternate Reality, invasions, settlement, artifacts and wreckage | 168 | 168 |
| Bombing, defenses, retro bombs, multi-purpose weapons and small colonies | 144 | 144 |
| Dismantling, parts, recycling credits and space without room for salvage | 84 | 84 |
| Packet drivers, destinations, space, decay, impacts and immunity | 144 | 144 |
| Economy, depleted minerals, yards, scans, Genesis, orbital adjustment, alchemy and dying colonies | 366 | 366 |
| Race limits and prices, long news lists, early and late events, victory, elimination and missing fleet targets | 240 | 240 |
| **Total** | **4,015** | **4,015** |

These 146 case families gave **68,255 files**, **47,574,448 draws**
and **1,489 battles**. For instance the 24 large multi-player battles
had 13, 14, 15 and 16 players four, four, nine and seven times respectively.
The two-player and three-player over-capacity fights distinguish two
different notification paths; simply checking the host misses the latter.

### What differed

| 2.60i (decimal segment, hexadecimal offset) | Change |
|---|---|
| `10:3bc5`–`3bda` | Unloading to an overfull packet can take out its excess. Use the same signed limit for orders and waypoints. |
| `22:41bd`, `7:01a0`, `22:41ee`–`4225` | Look up the packet by id alone. Only an existing non-packet gets the futile-pursuit notice. |
| `22:3f74`, `42ec`, `46bd`, `47fa` | Check the planet in orbit but change cargo at the waypoint's planet, even if the two differ. |
| `9:6b52`–`6bba` | A packet first in a hand transfer is changed on a temporary copy, not written back. |
| `16:1404` | A route back to its origin gets the extra leg too. |
| `10:662f`, `6684`, `22:272c`–`279b` | A light stack's fuel product can wrap. Warp-ten safety tests the first slot's item even at count zero. |
| `30:1525`, `2f3e`, `3372`, `4409` | On PF29, −1 armed ships can attack and count as 65,535 in battle. Both checks matter. The first different draw was at index 1,229; all 1,542 now agree. |
| `30:20b6`, `20bc`, `2503`, `14:4e37` | A fleet left off the board keeps its skip mark in the observer's heading but loses its bombing mark when the outer loop reaches it. |
| `30:6466`, `6b68`–`6b94`, `6d34`–`6d9d` | The notices for two players and a destroyed AR station bypass the no-room notice; a melee reaches it. |
| `30:1bb3`, `1c16`, `5f03`, `5f38`–`5f8e` | A station's named or everyone plan can give the battle an extra side without adding an owner to the mask. Two consecutive boards test reuse of the firing counter. |
| `33:009c`–`00bf` | The last record can have number 511. A later record, even of another kind, makes the same request fail. |
| `33:0871`, `0c91`–`0c96` | A ship gift can push the next Trader customer beyond the old end of the fleet list. |
| `23:2829`–`2833` | Settlement consumes the artifact even when the game option suppresses the reward. |
| `2:5801`, `585a`, `23:1aae`–`1b19` | A generic scanner already queued for AR falls through to index zero. |
| `22:5cc3`–`5ce0`, `23:00a1`, `0155` | Cap recycling per fleet, then add into an unsigned word per planet. |
| `14:5470`–`548f` | Save the file draws with the turn clock; do not substitute a hash of player, year and game id. |

### Controls and limits

* The **292 kept years** still pass `allyears.py`. Of these, 123 were
  replayed with the unmodified reference. For the other 169 the executable
  used by the earlier audit reproduced the archived output files byte for
  byte; the unmodified executable did not. Draws were checked against
  the corresponding runs, not inferred from `compare_turn`'s exit code.
* At full byte precision **289/292** kept years, **737/740** prior audit
  turns and **326/350** other played years pass. Y74, Y81 and Y83 have
  leftover bits or task bytes in waypoints (19/20). In three old Route
  cases (arrival, ends 1, 4 and 12) the original left the two unused high
  bits set. In 24 other years the differences are the transient linked-list
  addresses in [letters](../formats/player-message.md), not their text.
  These 30 are not in the coverage evidence.
* **Not a match:** one additional A45 stress input with 4,050 minefields.
  It gave the same 433 draws but the original wrote 410 fields and the
  port 4,050. The load advances a 16-bit offset by 18 for each object
  (`14:0dd8`–`0e0c`). Only 3,640 whole 18-byte objects fit within
  64 KiB. Do not confuse that limit with `LpthNew`'s check for 4,050
  (`33:0006`). Nine boundary turns with 3,200–3,600 initial fields
  matched; in 15 more the original refused the turn or stopped. The
  wrapped data are not reproduced.
* Refusals, incomplete turns and setup errors are not passes. In
  particular a synthetic nonzero host password produced no comparison,
  and a planet trading with no fleets anywhere can stop at `33:1090`.
  These are not grounds for claiming complete coverage.

See [the coverage](turn-coverage.md) for the file counts, the calls that
are not part of generating a turn, and the limits of the evidence.
