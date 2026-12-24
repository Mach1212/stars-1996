# Waypoint tasks

Every one of the ten tasks is simulated, and constructed turns of each matched
[2.60i](rule-audit.md).

A waypoint carries a task in the low nibble of its flags word (`ORDER.grTask`,
see [`waypoint.md`](../formats/waypoint.md)), performed when the fleet reaches
it. `SatisfyOrders` (`10b0:6798`) runs the whole set, several times a year:
the turn pipeline calls it with a **pass** number and each task acts on the
pass it belongs to.

| id | task | pass | state |
|---:|------|------|-------|
| 0 | none | — | — |
| 1 | Transport | every pass: odd unload, even load | transcribed (`transport.rs`, below) |
| 2 | Colonize | the first it is seen on | simulated |
| 3 | Remote Mining | 3 | simulated (`mining.md`) |
| 4 | Merge | 2 and 4 | simulated |
| 5 | Scrap | 1 | simulated |
| 6 | Lay Minefield | 3 | simulated (`minefields.md`) |
| 7 | Patrol | end of turn | simulated |
| 8 | Route | 4 | simulated |
| 9 | Give | 4 | simulated |

The four passes are `DoOrders(0)`'s 1 and 2 **before** the fleets move and
`DoOrders(1)`'s 3 and 4 after, `DropColonists` settling each pass's landings
before the next (`crate::orders::execute_tasks_pass`). So a task set on the
waypoint a fleet already stands at runs before it flies — a Scrap set at
home scraps in pass 1, and a Scrap on a waypoint reached this year waits for
next year's pass 1 — and `MoveFleets` holds a fleet whose current order is a
Transport still in progress or a Lay Minefield (`10b0:33c5`).

The task is **consumed** when it runs, which is why every waypoint in a saved
game that has already been reached reads `0`.

A fleet whose task has ended, done or refused, and which has no waypoint beyond
it, has completed its orders, and the player is told so once (`0x4e`). A fleet
that is gone says nothing. Neither does a Route, nor a Lay Minefield whose
years have run out.

A fleet that was kept out of a battle for want of room (`combat.md`, *Who
fights*) performs no arrival task. This mark is distinct from having bombed.

## Transport (1)

`10b0:686a`–`80f5`, transcribed in `crates/stars-core/src/transport.rs`. The
far side is the waypoint's object: the planet the fleet orbits, a fleet, a
mineral packet (minerals only, and no fuel), or deep space, which has nothing to
load and takes minerals, that are gone then (`ChgCargo` fills an empty planet it
forgets, `10:3aec` in 2.60i). What may be **taken** is
`iSteal`: 3 at the player's own planet, 1 for their own fleet, else zero.
In 2.60i `SatisfyOrders` passes that zero to `GetFleetScannerRange`
(`22:3ff4`, `22:4120`), which adds scanner permissions only to a **nonzero**
word (`7:3327`). Pick Pocket and Robber Baron expose cargo, and a direct
cargo order can take it, but a Transport waypoint cannot. A load from a side that may not be taken from
waits, even when there is nothing to load, and on pass 4 is given up with
`0x11f`/`0x120`/`0x123`.

Two stand-ins: at an **unowned** planet with another fleet of the player's
here all turn and carrying mining robots, the load is that fleet's dig (the
planet's surface, reported as `0x7d`); a **fleet of the player's own** with no
hold, here all turn at the player's planet, is a tanker, and minerals asked of
it come off the planet.

`ChgCargo` limits a change to a packet first by what it holds of that
mineral, then by **signed** room (`10:3b67`–`3bda` in 2.60i). Even a
positive deposit can thus run backwards: with 139 kT in a 130 kT packet,
unloading boranium takes 9 kT of boranium out instead. The packet adds
the low word of the change. Hand transfers use the same limit.

In a hand transfer the two ends are not interchangeable. 2.60i writes
back a packet only at the **second** end (`9:6b52`–`6bba`). With a
packet first it works out the amount on a copy, changes the fleet,
and leaves the packet's store where it was.

At a Transport waypoint even a packet that has moved is found by its
full id alone (`22:41bd`, `7:01a0`–`01de`). An order for a missing object
is cancelled; only an object still there but **not** a packet gets the
futile-pursuit notice (`22:41ee`–`4225`).

For a planet, 2.60i checks permission and supply on the world the fleet
orbits (`22:3f74`, `22:42ec`), but changes the cargo at the **waypoint's**
planet id (`22:46bd`, `22:47fa`). With inconsistent orders these can be
different worlds. Even a fleet in space can unload minerals this way.

Each item is one of the five kinds with an action and a quantity:

| action | unload pass (1, 3) | load pass (2, 4) |
|---|---|---|
| Load All | — | all the far side has |
| Unload All | all aboard | — |
| Load Exact | — | the quantity |
| Unload Exact | the quantity | — |
| Fill Up To % | — | to the percentage of capacity |
| Wait For % | — | the same, and the task waits while short |
| Load Dunnage | — | after everything else, whatever room is left (a second round) |
| Set Amount To | down to the quantity | up to it, saying so (`0x121`/`0x122`) when the far side falls short |
| Set Waypoint To | give the far side up to the quantity | take its excess, even if that is nothing: in space the fleet waits for it and gives up (`22:4540`) |

Fuel's Load Dunnage is **load optimal fuel**: once the rest is aboard, the next
leg's need is found (`EstFuelUse`, asked again until the lighter tank settles)
and the excess given back; with no next leg all the fuel goes back; short of
the need the task waits, and says why on pass 2 (`0x3c`/`0x3d`) or gives up on
pass 4 (`0x126`).

Unloading **colonists** onto a planet not the player's is a landing
(`FQueueColonistDrop`, `ground.md`) — refused with a message onto a planet
nobody lives on (`0x55`: it must be colonised), by an Alternate Reality captain
(`0x56`), or under a starbase (`0x135`); colonists cannot go to another
player's fleet (`0x155`) or into space (`0x165`); a fleet whose owner counts
the player an enemy takes nothing at all. Whether somebody lives on a planet is
noted as `DoOrders` begins, before the battles (`PLANET.fWasInhabited`), so
troops may still land on one that has only just been bombed empty.

An unload pass keeps the task with each item done set to nothing, in the
settings of the order itself, so that they are gone when a patrol takes their
place; a load pass
consumes it (`idmHasCompletedAssignedOrders` when nothing lies beyond) unless
something is still waited for — a "Wait For" not met, a refused load before
pass 4, fuel short — when the fleet stays put for it. Tests:
`crates/stars-core/tests/transport.rs`.

A fleet that was scrapped, given away or destroyed this year (`fDead`) keeps its
ships and hold until the files are written, and the far side is looked up by
number alone (`LpflFromId`): an order aimed at it still finds what it had.

## What the corpus contains

Counting every waypoint block in `fixtures/`:

| task | waypoints |
|------|----------:|
| none (0) | 201,913 |
| Colonize (2) | 21,198 |
| Transport (1) | 15,526 |
| **Lay Minefield (6)** | **6,892** |
| Remote Mining (3) | 1,557 |
| Patrol (7) | 40 |
| Merge (4), Scrap (5), Route (8), Give (9) | **0** |

Four tasks have no example in the corpus.

## Merge (4)

The waypoint must name a **fleet** — the class nibble decides, since a bare id
cannot tell planet 7 from fleet 7 — belonging to the same player, alive, and not
this fleet. Its ships and cargo move into that fleet and this one ceases to
exist: the original is `Merge2Fleets(dest, this, 1)`, so the fleet *carrying*
the order is the one that goes. Anything else cancels the order: where the
waypoint names no fleet, or one that is gone, with `0xf5`, for another player's
fleet with `0xf6`, and for the fleet itself without a word.

A merge that goes through is told with `0xf7`: the fleet that is gone by its
name word and the other by its full word (`../formats/message.md`). If the
fleet that is gone had said it completed its orders (`0x4e`), that is taken
back.

## Scrap (5)

Transcribed from `CreateSalvage` (`10f0:7ee8`), which is what the scrap arm
calls:

```
for each mineral kind:
    recovered = Σ over design slots: (ships × design.ore_cost[kind]) / 3
    recovered += whatever the hold carries of that kind
    if orbiting a planet:
        planet.surface[kind] += recovered × (planet has a starbase ? 8 : 5) / 10
```

A third of each ship's build cost, in other words, of which the planet keeps
**80%** with a starbase and **50%** without. The third is truncated per design,
not over the sum. Scrapped in **deep space**, each mineral less a quarter
(`recovered -= recovered >> 2`, `10f0:814b`) is dropped as a **salvage**
object where the fleet stood (`DropSalvage`), for anyone to load. Fuel and
colonists aboard are not recovered either way. A **Bleeding Edge Technology**
race's designs are re-costed at its current levels first (`UpdateShdefCost`
on a copy, `10f0:7f4e`) — `ShipDesign::true_cost`.

## Route (8)

`AutoRouteFleet` (`1080:1e52`). A fleet sitting at one of its owner's planets
that has a route destination set is given a waypoint to that planet. The
destination is `PLANET.idRoute & 0x3ff`, stored **one-based** so that zero can
mean "no route", which is why `stars_core::Planet::route_dest` subtracts the one
on the way in and adds it back on the way out.

The speed is `IFindIdealWarp`'s, or "warp 11" — the gate — when both planets
are the owner's with a gate on the starbase, the fleet carries nothing and its
heaviest design would jump undamaged (`stargates.md`); below warp 9 with a dock
at the far end, the fastest warp up to 9 whose range covers the leg; then
walked down while it costs no more years, and lower while the tank will not
stretch. The light years are the distance plus 0.999, cut off, also for the
gate, and the years are those divided by the warp twice, cut off each time:
72 light years take 2 at warp 5 as at 6 (`16:1667` in 2.60i). The new leg
carries the Route task on, so the chain continues, and
the player is told (`0x127`, or `0x128` when the warp came out 0 for want of
fuel). `crate::turn::auto_route_fleet`.

The Route arm of `SatisfyOrders` (`22:4eb0` in 2.60i) runs this on **any** pass for
a fleet with nothing beyond its waypoint at an owned planet with a route; on
the last pass a fleet that cannot be routed on is given work instead
(`AutoFleetOrder`, `ship2.c`): at a planet nobody owns — or the owner's own,
for an Alternate Reality race — a fleet with mining robots merges into
another of the owner's fleets on the spot that mines under 4,000 kT a year,
or, failing one, is set to Remote Mining where it is. Work or none, it has the
default battle plan from then on (`16:1934` in 2.60i).

The current waypoint keeps Route even when the next leg is added, or there
is no work to replace it. Only a lone waypoint in orbit can add a leg. The
host and owner planet records carry the route flag and one-based destination.
Even a route back to this same planet gets a second waypoint (`16:1404`),
normally at warp 2 for the zero distance.

## Lay Minefield (6)

The most-used of these tasks by a wide margin, and the one with a subsystem
behind it: [`minefields.md`](minefields.md) covers laying, growth and what a
field does to a fleet that flies through it. The arm is at `10b0:999e`:

```
if (iPass != 3) skip
if (!fleet.fHereAllTurn && GetRaceStat(player, rsMajorAdv) != raMines) skip
cMines = CLayMinesFromLpfl(lpfl, -1, -1);
if (cMines == 0) { message 0xbf, "no mine layers"; cancel }
if (this waypoint's task is still 6) {
    if (ord.union.word0 == 0)      ord.grTask = 0;    // the years ran out
    else if (ord.union.word0 != 5) ord.union.word0 -= 1;
}
... lay cMines mines ...
```

A **Space Demolition** fleet also lays on the way: with no task where it is and
Lay Minefield on its next waypoint, it lays on pass 3 and spends no year of the
countdown.

The player is told how many mines of each kind were laid, with `0xc3` for a new
field and `0xc4` for one that was there already. Once one kind has gone into a
field that was there, the kinds after it are told with `0xc4` as well.

The task's payload is a **countdown of years**, and `5` means *indefinitely* —
it is never decremented and the task is never cleared. All 6,836 well-formed
lay-mines waypoints in the fixtures hold `(5, 5)`: everybody chose
"indefinitely", and the second word looks like the setting the countdown started
from. Keeping that payload through a load and a save is why
`stars_core::fleet::Waypoint` carries the task's raw bytes.

## Patrol (7)

Forty waypoints in the corpus, every one of them with an **all-zero payload**,
which turns out to be the answer rather than a dead end: the payload is the
patrol's warp and range, and zero means the defaults.

The task is not run by `SatisfyOrders` at all. It is run while each player's
turn file is **written**, because what a patrol does is decided from that
player's own view of the galaxy; this engine runs it at the end of a generated
year, which is the same moment.

`FCheckPatrolWP` (`10f8:71ac`) — a tutorial check, not the implementation —
gives away where the range lives: `ORDER + 0x0a`, the second word of the task
union. The first word is the patrol's warp. The rules are in `save.c`:

- **A fleet inherits the patrol.** If the first waypoint has no task but the
  second patrols, the first takes the task and both its settings.
- **A fleet already chasing a fleet is left alone.**
- **The search.** Every other player's fleet **on the patroller's map**
  (`lpflTarget->fInclude`, the year's view — `scanning.md`) is considered
  from where the patroller is — or, for a fleet in deep space with repeat
  orders, from where it is *going*. A candidate must be one the fleet's
  battle plan will attack
  (`FAttackPlayer`, `10f0:ae06`) and must match the plan's **primary target
  class** (`FMatchTarget`, `1038:6612`).
- **One patroller per target.** A target that is not marked (`FLEET.fMark`)
  beats a nearer one that is, and the chosen target is marked, even if it turns
  out to be too far away. Every mark is forgotten as a player's file is begun
  (`SetVisPFInit`, `14:5b1b` in 2.60i), so only the player's own patrols count.
- **The range** is `iDist × 50 + 50` light years, except that the tenth
  setting, which would be 550, means *as far as it takes*. Every patrol in the
  fixtures is set to `0`, so fifty light years.
- The patroller's file marks the chosen candidate in bit 7 of byte 5 of its
  partial fleet record, even when out of range (`14:38db` in 2.60i).
- If the best target is inside the range, and not where the patroller already
  is, a waypoint naming that **fleet** is inserted after the first, and the
  player is told (`0xff`, with both fleets).
- **The new leg** is a copy of the next one, task and all, if there is one. If
  not, it is a Patrol with the same settings, and with Repeat Orders a second
  leg leads back to where the fleet is now. Its warp is the one in its
  settings, or the fleet's ideal warp when that is `0`.

Two rules worth having on their own, because combat wants them too:

**Who a fleet will attack** (`FAttackPlayer`): the "attack who" byte of its
battle plan decides — `0` nobody, `1` enemies, `2` anyone who is not a friend,
`3` everyone, `4 + n` only player `n` — against the fleet owner's own relations
table.

**What counts as a target** (`FMatchTarget`): the **hull's** category, not what
is fitted to it. `1` is a freighter, `2..=4` the armed hulls, `5` a bomber and
`7` a fuel transport; "unarmed ships" means a fleet with no armed hull in it.
The original also takes an "exact" flag, and with it clear — which is how the
patrol search calls it — anything matches None, Any or Starbase. With it set,
as `ValidateWaypoints` calls it (`movement.md`), nothing does.

## Give (9)

Hand a fleet to another player. The arm is at `10b0:932b`, on pass 4, and the
block is long enough that the community reconstruction gives up on it — but
what it does comes apart into four rules.

**Who gets it** is `TASKSELL.iPlrX`, the first word of the task data
(`22:507f`), not the planet or fleet the waypoint names. It is counted among
the **other** players: an
index at or above the giver's own is shifted up by one, so the stored number is
a position in the list of everybody else. It has to land on a player who is in
the game.

**A fleet carrying colonists cannot be given** (`10b0:9436`, testing
`FLEET.rgwtMin[3]`). People are not a gift.

**The receiving player must have room for the designs.** Each design the fleet
uses is looked for first among those the recipient was **given** before
(`fGift`), by hull and by what is fitted (`IshFindSimilarDesign`). One of their
own does not count, however alike. Only the rest need a free slot, which the
original finds by walking their design array for one whose in-use bit is clear.
If any design has nowhere to go, the whole gift is refused. At the end of every
year a ship design its owner could not build is marked as given too. In
2.60i the loop at `22:0be0` visits just the sixteen ship slots. An unavailable
weapon, mass driver or gate on a starbase does not mark it as a gift.

**Then it changes hands**: the original builds a fleet for the recipient and
copies the position and orders across; this engine renumbers the fleet into the
recipient's numbering, remaps its stacks onto their design slots and stops it
where it stands.

In a constructed 2.60i turn the same fleet at planet 23 went to player 1 or
2 according to whether the word was 0 or 1. The new fleet does not inherit
the giver's stationary mark: damage of 200 dropped to 195 on transfer.
The refusals and their words are the original's
(`10b0:932b`): a player not in the game or dead (`0x148`); a **computer
player**, who takes nothing, or anyone whose relation to the giver is
*enemy* (`0x14c`, "snub your gift"); colonists aboard (`0x149`); no free
design slot for a design the recipient was not given before, or 512 fleets
already (`0x14a` to the giver, `0x14b` to the recipient). A gift that goes through
is announced to both (`0x14d`, `0x14e`). Both messages point at the fleet as the
recipient has it and carry its name word (`../formats/message.md`), the giver's
with the old number and design, the recipient's with the new ones. A design
gained this way starts with nothing built, and then the ships of the gift are
counted.

## Source

- `SatisfyOrders` `10b0:6798`; the arms cited above.
- `Merge2Fleets` `1050:c9f6`, `CreateSalvage` `10f0:7ee8`,
  `AutoRouteFleet` `1080:1e52`, `CLayMinesFromLpfl` `1080:2886`,
  `FCheckPatrolWP` `10f8:71ac`.
- Task ids: `grTask*` in the reconstructed `enums.h`, matching
  `stars_formats::task`.
