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
and settings of tasks without settings. No comparison rules were changed.

A separate run traced the returned AX and the requested limit at both exits
of `Random` (`8:880f`, `8:882d`). Replaying the port's limits through
`Rng::randomize(seed)` matched every pair. The two oracle runs produced
byte-identical files. Unless noted, the turn seed was 12345. Numbers of
players, items, hulls, tasks and fields below are zero-based.

## Evidence by rule

Rows can overlap: for example, the same ship can test a weapon, a tactic and
a target. **Fixed** means the same scenario matched after the named change.

| Area | Constructed cases and observed branches | Result |
|---|---|---|
| Primary traits | Each of HE, SS, WM, CA, IS, SD, PP, IT, AR and JOAT at population 7,500 hundreds; trait-specific cases below | Same |
| Lesser traits | Each bit 0–13 separately, with equipment and a production queue. IFE, TT, ARM, ISB, generalized research, recycling, mineral alchemy, no ramscoops, cheap engines, OBRM, no advanced scanners, low starting population, bleeding edge and regenerating shields | Same for those turns. Low starting population changes wizard setup, not an existing colony; a turn with the bit set cannot test its starting grant. |
| Population | HE, AR and JOAT at 100 and 16,000 hundreds, perfect vs `[0,0,0]` hostile world; crowded intermediate population; IS freighter grew from 100 to 107 hundreds | Same growth and deaths. AR score fixed in `15b8a8d`: the station cap changed 791 resources to 716. |
| Combat weapons | All 24 beam entries including gatlings and sappers; all 12 torpedoes and missiles. Six attacking ships versus five with shields, Jammer 50 and deflectors; Battle Nexus and Energy Dampener variants | Same |
| Combat decisions | Six tactics × eight primary targets against a starbase, plus dump cargo, three hostile sides and a friendly pair against the third. 89 combat turns including the weapon and trader cases | Same. Selecting a target class is not proof of every tie-break among equally good targets. |
| Trader equipment | Mini Morph with Enigma Pulsar, Langston Shell, trader armor, Multi Function Pod, Multi Cargo Pod, Anti Matter Torpedo and Multi Contained Munition. Alien Miner on an unowned world, Hush-a-Boom, portable Jump Gate and 95%-paid Genesis Device | Same; the munition's laying function was fixed in `38cd87c`. |
| Bombing | Each of 15 bomb entries at 0 and 80 defenses with original environment set for retro bombs. Normal and smart attacks blocked by an AR station; armed escort destroyed the station in the retro case | Same. AR has no surviving ground colony to bomb once the base falls. A fabricated inhabited AR world without a base raised interrupt 0 in the original; not counted. |
| Landings | Direct `.X` drops of 250 hundreds against 200, JOAT vs WM attackers, JOAT vs IS defenders, 0 or 60 defenses, alone or with a second invader. Two colony ships meeting at a neutral planet at waypoint 0 and on arrival | Same |
| Packets | Physical warps 5–13 (stored 1–9) × no catcher or each of nine drivers, PP minerals `[500,600,700]` at a nonideal planet; ordinary thrower control; paired drivers with IT and non-IT receivers | Same catch, damage and terraforming. Unavailable base equipment was marked as a gift; fixed in `1a18b35`. |
| Stargates | All seven gate types, IT and JOAT, empty, colonists only, minerals only, mixed and overweight loads; 265 ly through a 250 ly gate, 40 IT survivors vs 39 JOAT. Shipborne gate from deep space | Fixed in `1a18b35` and `cf79161` (source planet in single-cargo notices). |
| Laying | MCM vs adjacent beam, both layer hulls, standard, heavy and speed-bump dispensers, 100-million cap, stationary and moving. One MCM at warp 5 en route laid 20 for SD, none for JOAT | Fixed in `38cd87c` |
| Mine traversal | Warps 1–10 through all three kinds. Forced hits with engine 9: standard at 5/6/7 using seeds 32/12/3, then seed 1 at 8–10; heavy 7–10 and speed bump 6–10 with seed 1 | Same. At or below safe speed the original makes no hit roll. |
| Decay, sweeping, detonation | Each kind with laser, sapper, gatling or starbase; own and enemy fields over armored scouts and Mini Mine Layers, including speed bumps | Fixed in `85d6bd2`: surviving hits prevent repair; speed bumps still send notices. |
| Flight | All 16 engines at warp 8, scoops 10–15 at warp 4 with one unit of fuel; running dry, IFE and Cheap Engines failure at warp 9, seed 6 | Same. Shared cruise calculation in `d0fa33f`; the original turns exercise it through route and patrol orders. |
| Remote mining | Neutral vs own planet, AR vs JOAT, current and arriving orders, Alien Miner. AR own-world minerals included the orbital contribution | Same |
| Terraforming | Three queued steps; CA automatic, orbital help on friendly and own worlds, enemy with base blocking harm and without base allowing it | Same |
| Scrapping | Dock, bare owned world, unowned planet and space, with and without Ultimate Recycling, current and arriving tasks | Same, including deferral on arrival |
| Transfers | Direct mineral gifts and withdrawals, transfer task data 0 and 1 while orbiting planet 23 or in space, stationary, damaged and arriving fleets | Direct cargo same; fleet recipient, repair and heading fixed in `889ac1a`. |
| Waypoint tasks | None, Transport, Colonize, Remote Mining, Merge, Scrap, Lay Mines, Patrol, Route and Transfer at the current waypoint and on a three-light-year approach | Same after `38cd87c`, `889ac1a`, `6007e88` and `30ef779` |
| Transport settings | Codes 0–9 for ironium at both timings, including exact amounts, dunnage, set amount and waypoint; fill and wait at 0%, 25%, 55% and 100% | Same |
| Patrol and route | In-range and out-of-range candidates, earlier/later observers, no route, owned, neutral and allied destinations via planet-routing orders | Fixed in `6007e88`: retained task, planet route and observer-specific mark |
| Stealing and detection | SS with ordinary, Pick Pocket and Robber Baron scanners against fleet and planet at both timings. Direct withdrawals vs automatic loads. Ultra-Stealth Cloak at seven distances from 30–250 ly with 0, 1 or 3 tachyons | Fixed in `30ef779`: automatic theft refused despite cargo visibility. At 120 ly one detector revealed the ship; at 160 it took three. |
| Repairs | Moving, stationary in space, neutral orbit, own planet, Orbital Fort and dock, with baseline, IS, Fuel Transport and Super-Fuel Xport, plus damaged station | Same outside the detonation fix `85d6bd2` |
| Research | Six current fields × eight next choices, 0–100% in steps of five against a funded queue, excluded planet, tech ceiling, SS, generalized and slow separately and together | Same |
| Random events | Turn 110, seeds 3, 8, 24 and 264 respectively: trader arrival, minerals, climate and meteor | Same |
| Wormholes | Paired ends at stability 0–3 after 0 and 50 years, jump at seed 15, transit to `[1250,1300]` | Same |
| Trader encounters | All twelve part bits, six and ten tech levels, already held part, no gift, all three ships, full designs, late game, regenerating shields, repeat visit, underpayment moving vs stationary. Seeds 1–5 and 12345 | Fixed in `9fddee8`: conditional field draws, chance of nothing, ship initialization and arrival notice |
| Victory and elimination | Planet share, tech, score, margin, production, capital ships and highest score at year; shared win, too early, elimination and last survivor | Same |
| Letters | Private, broadcast, private after research and reply after research. Type-9 count 0 or 4, with letter following it | Fixed in `5ec617c` |

## Limits of the comparison

Two extra cases sent a private letter and a broadcast together, with and
without a research order. Both reached the correct players in order and all
28 draws per case matched. The first type-40 record in the two-letter file
differs only in its four-byte `lpmsgplrNext`: the original writes a pointer
into its live Win16 heap, Rust writes zero. The next record and the single
broadcast in the other player's file match. That allocation address is not
part of the game state and was neither imitated nor ignored by the comparator.

No original files accompany this table. The regression tests use generated
or hand-built states. Each commit also went through the twelve recorded
years A45, A49, B24, B42, B47, B49, C28, C8, D14, D16, D17 and D24 with
player files enabled.
