# What the turn comparisons reached

This is the line map for the [rule audit](rule-audit.md), at `9104f53`.
The entry point is `compare_turn`: read a host and a universe, replay the
orders, generate one year and write the host and every player's turn. It is
not a game-creation run, a projection of next year's budget, a client's
orders session or a run of the computer players. No test run contributed
to these counts. The **5,367** retained comparisons comprise 4,015 new
cases, 289 kept years, 737 earlier constructed cases and 326 other played
years. They compared 77,682 files and 192,571,001 draws. Thirty archived
comparisons which did not agree in every byte are excluded.

One `-C instrument-coverage` profile per comparison. Keep a profile only
if the host and **all** players pass the record check, the lists of random
limits agree to the end, and a separate run compares the actual files
byte for byte. The latter includes the earlier years in an unanswered
turn file. Merge just those profiles with `llvm-profdata merge -sparse`.
The counts are `llvm-cov report` lines, not the number of source lines
between the first and last rule. The notes below use `llvm-cov show
--show-instantiations=0` line numbers. A count of zero need not indicate
an untested rule: for example the break at `turn:2622` ran thousands
of times but the closing brace at 2623 has count zero.

## Turn files

| File in `crates/stars-core/src`, without `.rs` | Lines hit / counted | % |
|---|---:|---:|
| battle | 843 / 890 | 94.72 |
| bombing | 324 / 334 | 97.01 |
| combat | 1346 / 1372 | 98.10 |
| dismantle | 187 / 188 | 99.47 |
| events | 252 / 252 | 100.00 |
| flight | 775 / 786 | 98.60 |
| ground | 304 / 338 | 89.94 |
| minefield | 401 / 414 | 96.86 |
| mining | 130 / 161 | 80.75 |
| orders | 774 / 822 | 94.16 |
| packet | 444 / 449 | 98.89 |
| patrol | 283 / 295 | 95.93 |
| population | 139 / 145 | 95.86 |
| produce | 477 / 483 | 98.76 |
| production | 385 / 874 | 44.05 |
| relations | 21 / 58 | 36.21 |
| replay | 570 / 706 | 80.74 |
| research | 147 / 261 | 56.32 |
| save | 1057 / 1208 | 87.50 |
| score | 199 / 261 | 76.25 |
| stargate | 190 / 288 | 65.97 |
| terraform | 226 / 229 | 98.69 |
| transport | 616 / 647 | 95.21 |
| turn | 2111 / 2157 | 97.87 |
| victory | 111 / 121 | 91.74 |
| visibility | 405 / 428 | 94.63 |
| wormhole | 93 / 93 | 100.00 |

## Reading the zeroes

Line numbers here refer to the **zero-count lines** in each range, not
to all the lines between them. A well-formed host has full planets with
positions from the universe, a player in `0..16` for each fleet, that
player's designs and plans, and stacks naming occupied slots. This is
important: feeding a damaged file to the Rust decoder is not a comparison
of a rule with a turn the original wrote. **Open** below means that the
absence of a hit is not by itself a proof of impossibility.

### Order files and tasks

* `replay:92–111` is the direct file entry rather than `replay_logs`.
  The short-record, absent-player and rejected-order arms at 162–170,
  177–204, 212–213, 221–230, 234–235, 240–246, 252–258, 263–269,
  274–280, 285–291, 296–302, 307–313, 320, 325–326, 333, 338–344,
  353–354, 361, 372–373, 380, 385–392, 396–397, 404, 415–416, 426,
  431–432 and 439 are not the successful operation. 442–445 collect
  unsupported record types. 466,469 reject transfers with no owned fleet
  end. 539,543–546,552,577,585 guard the player, slot, edit and plan
  limits. 611,614,618 require a valid task and existing waypoint.
  639,642,645,654,657,671,689,727,739,773,802,808,832,839,848 cover
  bad or empty stack moves, missing ships, self merges and wrong owners.
  861,868,904,910,916,944,947,977,989,1008,1020 require missing or
  foreign objects, a non-contiguous waypoint or a missing design table.
  No claim about every malformed or stale log is made here.
* `orders:105,129,132,147,170,235` are non-cargo objects, zero changes,
  the no-destination sentinel, bad kinds and unresolved objects. The
  caller skips zeroes and does not write to space. 136,182,185,255
  use a client's partial knowledge: a host does not have an unknown
  enemy hold or a merely sighted planet. 399–401 and 615–628 are
  convenience entry points outside the four passes. 424,440,529,
  581,587,605 require a missing world, no drops for an id just collected,
  or no owner after settlement. 559 is a closing brace. 725 is a failed
  Transport dispatch, 886 a negative fleet owner, 948,972–982 a missing
  or short recipient design table. 1059,1062 repeat the dispatch test
  (lone waypoint in orbit); 1079 would need a route without a valid end.
* `transport:90,95,168,182,209` are missing objects, slots or a
  non-Transport waypoint. 338–339 are a retained unknown space object;
  the original's four kinds have their own paths. 121,133,391,409,421,
  445,527,534,638 are excluded by the kind, action and pass tests above
  them: planets have no fuel, packets only carry minerals, space has no
  supply and `None` has already been skipped. 464,503 would repeat the
  unload half of an already consumed set order. 590,830 are ends of blocks.
  For optimal fuel the original sets the loaded amount to zero and jumps
  straight to the next item (`22:445e`–`4470`, jump to `49f6`), never
  making the ordinary load. Hence 539,632,786–791 cannot record a
  positive load. A give-back is nonpositive, so 771,842 do not report
  one either. The original contains the tests even though they cannot
  succeed.
* `dismantle:81` is a nonexistent design. `patrol:55,58,154` are an
  invalid owner or a fleet without its current waypoint; 108–116 is the
  standalone sweep. The turn does each player's patrol between scans.

### Movement and battles

* `flight:100,385,519,890,893` require a missing player or invalid
  owner. 587–588,624,652,685,822 are closing spans, not separate
  messages. The bare out-of-fuel message **did** run with a ship
  missing its engine. With a complete design warp one is free.
* `stargate:88–118,139–206` are the safe-leg and waypoint previews.
  The actual jump calls `verdict` and `jump`; the comparisons include
  exactly five ranges and five masses as well as exceeding them.
* `minefield:87–89` is a radius query; the host uses squared distances.
  125,130,133,319,346,712 require an invalid kind, nonpositive count
  or missing design/part. At 206 even a single operating layer lays
  more than one mine before halving. 249 is an end span. 615 is screened
  by the zero-length test at the start of the crossing search.
  At 743 a positive hit would have to do less than 1/500 armour damage
  per ship. Even after shields it does at least 50 per engine. Across
  the 32 hulls, filling each compatible slot with an upper bound of
  1,500 for armour, 65 for a shield or 50 for a mechanical part gives
  at most 59,000 armour for three engines (hull 29), short of the
  necessary 25,000 per engine.
* `combat:185–187` is the public single-encounter entry; the turn
  carries the firing row between encounters. 132,149,235,238,241,245,
  284,646,649,785,791,803,806 are missing plans, ships, owners or
  designs. 225,313,773 are block ends. 317 needs fewer than two sides
  after finding both an attacker and a target; 1177 needs a token
  without either a base or a fleet. 1498 and 1749 guard empty forces
  and fewer than two tokens after admission. The overflow cases include
  a second salvage packet refused for lack of room.
* `battle:57–65,156–160,217–226,592–597,1199–1201,1643–1654`
  pack or display a square, sum movement, name an enum, decode old
  damage or enter the firing pass without its stopping index. 211 is
  an unknown tactic. 300 needs no torpedoes or zero accuracy, 427 a
  zero divisor; live stacks fire positive volleys. 987 needs nonpositive
  accuracy despite at most 95% jamming and base accuracy at least 20.
  1414 follows an exhaustive choice among the tied best squares.
  1104 needs a sapper to hit an unshielded ship; `target_worth` gives
  this zero and `select_target` requires a positive score.
* `bombing:105,130,417,420` need bad stacks, bombs or planet ids.
  189,198,221 are outside normal defended worlds: unowned, no available
  defence, or AR without its station. 328,502 are block ends.
  538 would require destruction of installations, no people killed
  and no interception: ordinary bombs that break buildings have a
  minimum kill, while smart and retro bombs do not break buildings.
* `ground:83–85,482–511` are the standalone strength and technology
  estimators, not the actual combined landing and battle-wreckage pass.
  201,204 guard invalid owners and nonpositive landings. 277 requires
  defence greater than nonnegative attack power but no positive defence.
  318 requires a defeated owner and no positive landing left to claim it;
  even the AR zero-strength claim still counts.

### Economy and the end of the year

* `turn:142–144,1011–1022` are other entries. 296,476 skip partial
  sightings; 485,522,538,562,800,1052,1158,1208,1613,1746,1755,
  2002,2108,2111,2343,2347,2526,2568,2670,2867 require an invalid
  id, player, location, standing or short design table. 1043 is the
  no-route guard after a valid route was found. 397,951,959,1110,
  1113,1421,1455,1498,2623,2863 are closing spans. 1790 would require
  a newly produced packet decaying to nothing on the half move. It
  starts with at least 25 kT of each nonzero mineral (`packet:267`),
  and loses at most the greater of 10 kT and a quarter of it.
* `packet:106` is a rate other than 1–3 after no-decay was excluded.
  252–253,257–258 repeat the driver and destination checks in the
  direct launch API. In a turn `produce` cancels the order first.
* `produce:61` is zero output with queued work on an owned world;
  ordinary inhabited worlds make at least one resource. 322,344,368
  follow checks on the item, remaining capacity and terraform target.
  466 is a built ship routed at zero warp: it starts fuelled, with
  warp one free. 475 is a block end.
* `production:62–79,216–218,251–285,444–446,747–919,1162–end`
  are the standalone budget, labels, status, inventory and queue
  estimates, not queue execution. 46 would require a zero sum with
  both resource amounts positive. 98,574 are closing spans. 326 uses
  tutorial-session prices, distinct from a tutorial galaxy. 696,717
  are alchemy and non-auto fallback limits; the queue treats alchemy
  specially. 1006,1021,1136 require a missing base or an invalid
  part/item.
* `mining:24,30` need no owner or an empty AR world. 84 is an end
  span. 117–142 estimate rather than roll. 197 requires a concentration
  above the mine-years numerator, 249 a missing design.
* `population:38` is a negative fleet owner. At 141 hundredths of
  deaths were already raised to at least one. 193 would require ten
  million hundredths in the growing population branch, above the
  carrying capacities that permit growth. 226–228 is the standalone
  update without a station.
* `terraform:318` would need a target with no change. At 256–278 the
  low and high candidates lie strictly either side of the current value
  and an already ideal axis gives `None` for Help. 592,598 recheck the
  existence of a movable axis after it was selected.
* `research:49–72,100–106,438–451,464–521,559–605` are names, raw
  settings, projections or benefit lists. 358 guards a level already
  at the cap after the caller picked a field below it.
* `score:72,83,89,100,175` are invalid equipment or an absent player.
  325–344,389–426 decode scores from turn/history files, not host
  inputs. 468,472 replace or trim an existing long history; a fresh
  host load has no prior timeline. `victory:46–48,52–54,61–63` are
  public settings helpers and 217 is a fallback for an unknown condition.
* `relations:40,42,59–65,94–109,142–169` encode or display relations,
  list the other players or group them for the UI; 76 is self-regard.
  `visibility:145–147` queries a view. 223 is initial-file cloak.
  203,206,229,247,250,292,295,302,317,320,338,341,461,473,485,
  491,528,626 need missing players, fleets, designs, planet positions
  or a base without an owner. At 585 empty fleets have been removed
  before the end-of-year scan.
* `save:306–364,1567–1576,1598–1682` write history or race files.
  451–456 are the fallback for writes outside a generated year. 595
  needs an unknown trait. 797,978,1116,1302,1321,1463,1496 are ends
  of expressions or blocks. 939,942,954,998,1028 require missing or
  invalid visible objects. 1043,1095 are initial-game mass. 1499
  writes a space-object kind outside the four generated by the game.
  **Open: 130**, a nonzero host password. The original refused the
  synthetic password inputs; that does not prove this is unreachable.
* `events` and `wormhole`: no zero-count lines.

## Other files in the same binary

These are whole-module figures too. In particular `message` contains
the text renderer, not just construction of the records; measuring a
host does not measure their display. Ranges below group the **unhit**
lines, not the whole interval. Boundary cases without a proof are
called out rather than silently credited.

| File | Hit / counted | % | What did not run |
|---|---:|---:|---|
| advantage | 264 / 269 | 98.14 | 426–432: further cuts after reducing human growth to 1. See below. |
| components | 23 / 68 | 33.82 | 345–356,5827–5838,5864–5872,5887–5912: lookup and layout helpers, including hull slot positions. |
| design | 581 / 659 | 88.16 | 293–295,494–515,585–587,884–886,1114–1131,1176–1213: other design queries and classification. 338,634,964,983,1045,1088,1091: missing/invalid parts, non-base upgrades, out-of-range cloak and lookup fallbacks. 704: price of a CA terraforming part, not the queue's terraform cost. |
| fleet | 446 / 651 | 68.51 | 197–199,328–331,475–482,534–763: queries, waypoints and ETA. 274,291,369,431,436,446: absent design, zero mass or out-of-range scoop. 965,994: empty-stack division guards. |
| hab | 71 / 72 | 98.61 | 137: an AR world's hull was supplied but its station is absent. |
| lib | 163 / 183 | 89.07 | 287–291,687–706: client sightings and owner queries; 612,615: missing universe data. **559: global object limit, open** (see the stress tests in the audit). |
| load | 458 / 563 | 81.35 | 119–123,237–278,287,313–316,385,398,408,451–479,490–494,502–504,518–520,575–580,606,610,630,642–650,661,696,707,723,737–738,765: client detail levels, missing or ill-formed blocks and unknown object data. |
| message | 22 / 975 | 2.26 | Display strings and client-side filters are not generated text in a turn file. The messages themselves were checked in the player files. |
| movement | 77 / 135 | 57.04 | 40–63,75,79,101–105,130–148,242–256: movement/ETA helpers; 203,206: absent or invalid engine slot. |
| parts | 249 / 288 | 86.46 | 85–99,145,254–257,510,542–544,589–613: part queries, unknown type, station-only exclusions and other views. |
| planet | 52 / 55 | 94.55 | 209–211: population in people, not in hundreds as the turn uses it. |
| race | 55 / 127 | 43.31 | 91–121,137,212–230,264–267,282–300,307–312: names, direct field queries and conversion outside a loaded host turn. |
| resources | 100 / 118 | 84.75 | 19,22,41,58,87,160,181: unsupported AR installations, absent world/base or zero colonists-per-resource; 108–115,133–135: separate budget interfaces. |
| rng | 44 / 47 | 93.62 | 78–80: separate deterministic-turn constructor, not seeding from the comparison's command line. |
| scanning | 44 / 60 | 73.33 | 31–44: separate scan query, not the visibility pass. |
| startup | 15 / 38 | 39.47 | 453–482: starting designs, not another year. |

`browser` (0/92), `history` (0/201), `host` (0/264), `newgame`
(0/1394), `opponents` (0/55), `presets` (0/3) and `scoresheet` (0/211)
are not the comparison entry point. In particular running `host::next_year`
would also make the computer players' orders instead of accepting the
supplied ones. `src/ai`, formats, dependencies and examples are outside
the measurement.

`advantage` at growth one starts with 22,650 points including the growth
rebate. Even completely immune bands give at most
`100² × (7+5+6) × 11³ / 10 / 2000 / 24` points of innate cost at that
growth. With the bounded race stats the remaining costs cannot use up
the balance. The high-end economy and five- and six-cheap-field cases
reached the earlier price adjustments, not the last two fallback loops.
