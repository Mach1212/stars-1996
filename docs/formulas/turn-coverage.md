# What the turn comparisons reached

The [rule audit](rule-audit.md) says how years are compared: read a host and a universe, replay the
orders, generate one year, and compare the host and every player's turn with what 2.60i wrote. This is
which lines of the engine those comparisons ran, measured at `9104f53`.

**5,367** comparisons count: 289 kept years, 326 other played ones and 4,752 constructed for rules that no
played game had reached. They compared 77,682 files and 192,571,001 draws. A comparison counts only when
the host, all players' files and the list of random limits are the same to the end. Thirty that did not
agree in every byte are left out.

To measure again, build `compare_turn` with `RUSTFLAGS="-C instrument-coverage"`, write one profile for
each comparison, merge those of the equal ones with `llvm-profdata merge -sparse`, and read
`llvm-cov report`.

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

## What did not run

* **What is not a year's rule.** `production`, `research`, `relations`, `stargate`, `score` and `save` also hold
  what the client asks for: estimates, names, lists, previews, and history and race files. New games and
  computer players are compared on their own.
* **What a file the original wrote cannot contain**: an owner, a planet, a design or a plan that does not
  exist, a fleet without a waypoint, a record cut short.
* **What cannot happen by arithmetic**, though the original tests for it too:
  * Optimal fuel never loads with the ordinary order after it (`22:445e`).
  * A minefield always does at least one part in 500 of the armour: 50 for each engine, while the hulls hold
    at most 59,000 for three engines.
  * A new packet has at least 25 kT of each mineral, and half a move takes at most 10 kT or a quarter.
  * Bombs that break buildings kill somebody, and those that do not kill break none.
  * A built ship starts with fuel, and warp one is free.

## Still open

* A host file with a **password**: 2.60i refused the ones that were made for a test.
* More than about 3,600 **objects in space**: 2.60i's own loading runs over the 64 KiB it has for them, and
  stops or keeps a part. Here all are kept, up to the 4,050 that `LpthNew` allows.
