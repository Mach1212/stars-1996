# The fleet pane

Status: **layout, geometry and text recovered**; the tiles are reimplemented
in the client and compared with 2.60i on its own screen.

The addresses and string numbers in this document are release 2.7j's. Where
2.60i was seen to differ, the text says so; the client's constants carry
2.60i's string numbers.

There is no separate fleet window. The fleet pane is the **planet pane's
window** showing a different set of tiles: `PlanetWndProc` (`1048:0000`) draws
`rgtilePlanet` when a planet is selected and `rgtileShip` (`1120:090e`) when a
fleet is, and `SetPlanetTitleBar` (`1048:3dec`) puts the fleet's name in the
title bar instead of the planet's.

## The tiles

Seven 16-byte `TILE` records, read out of the binary the same way as the planet
pane's — so the same two words per record, a **line count** and a pixel
remainder that `InitTiles` folds together as `dyFull + yTop * dyArial8`. See
`planet-pane.md` for the frame, the geometry and the open flag, which are
shared.

| # | column | lines | extra | `grbit` | draws | title |
|---|--------|-------|-------|---------|-------|-------|
| 0 | left | 1 | 85 | `0x80` | `DrawPlanShipBitmap` (`1048:3336`) | the fleet, as a picture |
| 1 | left | 3 | 5 | `0x40` | `DrawShipPlanet` (`1050:17b6`) | the planet it is at, or **`In Deep Space`** |
| 2 | left | 11 | 19 | `0x20` | `DrawShipOrders` (`1050:0000`) | **Fleet Waypoints** |
| 3 | left | 6 | 12 | `0x100` | `DrawShipWayPtOrders` (`1050:0912`) | **Waypoint Task** |
| 4 | right | 7 | 14 | `0x01` | `DrawShipCargo` (`1050:1a54`) | **Fuel & Cargo** |
| 5 | right | 12 | 16 | `0x200` | `DrawFleetComp` (`1050:1e72`) | **Fleet Composition** |
| 6 | right | 6 | 22 | `0x04` | `DrawPlanetShipList` (`1048:377e`) | **Other Fleets Here** |

**Four** tiles down the left column here where the planet pane has three. The
last is shared with the planet pane — the same routine, in the same place on
the right — so whichever you have selected, the pane's bottom right always
answers "what else is here?".

### `grbit` does not mean the same thing in both tables

`EnsureTileSize` (`1048:58df`) walks the two tables in **two loops with
different rules**, so a tile's resize cannot be read off its `grbit`:

| `grbit` | planet table | ship table |
|---------|--------------|------------|
| `0x80` | 10 | 10 |
| `0x04` | `(dyArial8 + 4) * 2` | `(dyArial8 + 4) * 2` |
| `0x40` | `(dyArial8 + 2) * 2` — the production queue | 6 — the location tile |
| `0x01` | nothing — Minerals On Hand | `dyArial8 * 4 + 2` — Fuel & Cargo |
| `0x08` | nothing | — |
| `0x100` | nothing | 2 |
| `0x20` | — | `dyArial8 + 9` |
| `0x200` | — | `dyArial8 * 3 + 8` |

Only `0x80` and `0x04` agree, and `0x04` is the one tile the two tables really
do share. Everything else has to be carried per record.

## Other Fleets Here

`DrawPlanetShipList` does not decompile — the decompiler dies on it — so this
was read out of the binary instruction by instruction.

It titles itself by which pane it is in: **`Fleets in Orbit`** (string `0x0338`)
when a planet is selected and **`Other Fleets Here`** (`0x0339`) when a fleet
is, the "other" being that fleet, which it leaves out — the caller passes it as
`idSkip`.

The tile is not a list of names. It is a **dropdown** of what is here, sized to
the tile and placed over it, and under that a **`Fuel `** gauge and a
**`Cargo `** gauge (strings `0x02ea` and `0x02e9`) for whichever is chosen,
their labels aligned on the wider of the two. Below them the routine positions
three buttons across the tile's foot.

Two states turn the gauges off, and both are reproduced:

* **nothing selected** — the combo returns `CB_ERR`, and the tile draws no
  gauges and disables its buttons;
* **not known in full** — the object's detail is not `7`. Full detail is only
  ever had of one's own fleets, so somebody else's is listed but not measured.

The cargo gauge is drawn by a different routine from the fuel gauge
(`1110:044e` against `1050:44b6`) because it is **segmented**: a bar each for
ironium, boranium and germanium, and one for colonists, in the colours the game
gives them elsewhere. That is reproduced too.

### The three buttons: Goto, Merge, Cargo

The pane's buttons are one array, `rghwndBtn[13]`, created once in
`PlanetWndProc` (`1048:09c8`) and captioned from the strings at `idsCargo2`
(`0x19f`, decoded from the nibble-packed table at `1010:6e32`): `[0]` is
**Cargo**, `[1]` **Goto**, `[2]` **Merge**. `DrawPlanetShipList` places
them across the tile's foot (`1048:3d40`), each `(width − 10) / 3` wide and
`dyArial8 × 3 / 2` tall, in the order `rghwndBtn[(i + 1) % 3]` — so the
tile reads **Goto | Merge | Cargo** — and shows `rghwndBtn[i]` for each
except that in the planet pane (no fleet passed) the Merge button stays
hidden (`1048:3d99`), leaving Goto and Cargo with a gap between.

Their enabling (`ENABLEWINDOW` at `1048:391f`, `1048:39f4` and
`1048:3db8`): Cargo whenever the dropdown has a choice; Goto only when the
choice is a fleet of the player's own (`iPlayer == idPlayer`, and not a
thing); Merge whenever there is a choice.

`ShipCommandProc` (`1050:2640`) wires them for the fleet pane: **Cargo**
looks the choice up (`FLookupOrbitingXfer`) and raises the Cargo Transfer
dialog over the fleet in hand and it (`TransferStuff(…, 0)`); **Goto**
takes command of it (`SelectAdjFleet(0, id)`); **Merge** raises the Ship
Transfer dialog over the two fleets (`TransferStuff(…, 1)`). In the planet
pane (`PlanetWndProc`) Cargo raises the same dialog with the **planet** on
the left. Both dialogs are in `cargo-transfer.md`. The manual (page 5-5)
describes the three in that order: drag the Fuel gauge to move fuel,
Goto to take command, Merge to move ships, Cargo to move cargo.

The dropdown lists the mineral packets and salvage at the spot after the
fleets (`FLookupOrbitingXfer` walks the things of kind 1 at `sel.pt`),
named by `PszGetThingName`; for one of those the tile draws a single
gauge, its minerals against its shell (`DrawThingGauge` from
`1048:3cb3`), Goto is dead, and Cargo raises the dialog over the fleet in
hand and the packet. Reproduced: `PaneFleet::packet`, `pane_packet_choice`
and `pane_packet_gauge`.

### The Fuel gauge is a control

`ClickInShipOrders` (`1050:7cda`; the gauge branch at `1050:8b82`, the
rectangle `rgrcRef[1]`): a press or drag in the tile's **Fuel** gauge, when the choice is a fleet of the
player's own, sets **that fleet's** fuel to the pointer's share of its
tank. With a fleet in hand the difference comes out of, or goes into, the
fleet in hand — the new figure is held between the other's fuel less the
fleet in hand's free room, and the smaller of its tank and the two fleets'
fuel together (`local_e8`, `local_f0`). With a planet in hand the gauge
can only come down. On release the other fleet is stored first and then
the one in hand (`FLookupFleet(-1, …)` twice), so the log's transfer
record names the other fleet first with its gain as the quantity. This is
`App::drag_fleet_fuel`, which page 56 of the tutorial needs.

## Where it is

`DrawShipPlanet` (`1050:17b6`) titles its tile with the planet the fleet
is orbiting, or `In Deep Space` when it is not, and places Goto and
Xfer/Jettison across it; the `Mining Rate per Year:` row belongs to the
Waypoint Task tile's Remote Mining note, below, not to this one.

## Fleet Waypoints

A table of the leg the fleet is on:

| row | notes |
|-----|-------|
| `Coming From` | where this leg started |
| `Next Way Pt` | where it ends |
| `Warp Factor` | the speed set for the leg |
| `Distance` | in light years |
| `Travel Time` | the distance over the square of the warp |
| `Est Fuel Usage` | `%ldkT` |

Under the table sit the **Repeat Orders** checkbox (`hwndRepCB`, checked
from bit 9 of the fleet's `det`) and the blue diamond at the right
(`rgrcRef[12]`); the battle-plan dropdown is the Fleet Composition tile's,
not this one's.

## Waypoint Task

What the fleet will do when it arrives. `DrawShipWayPtOrders` (`1050:0912`)
draws the tile and `UpdateOrdersDDs` (`1050:93ee`) fills its dropdowns, and
both work on **`sel.iwpAct`** — the waypoint the scanner has in hand, not
always the first leg. Set a different waypoint on the map and this tile follows
it.

It is up to three controls deep.

**The task**, across the whole tile. Ten entries, strings `0x63` to `0x6c`, one
per id in order, so the caption *is* the id:

| id | caption | id | caption |
|----|---------|----|---------|
| 0 | `(no task here)` | 5 | `Scrap Fleet` |
| 1 | `Transport` | 6 | `Lay Mine Field` |
| 2 | `Colonize` | 7 | `Patrol` |
| 3 | `Remote Mining` | 8 | `Route` |
| 4 | `Merge with Fleet` | 9 | `Transfer Fleet` |

**A second choice**, for the four tasks that need one. The ten payload bytes
are a union, and each task reads its setting from a different word:

| task | word | list |
|------|------|------|
| `Lay Mine Field` | 0 | ` for 1 year ` … ` for 5 years`, then `iindefinitely` |
| `Patrol` | **1** | ` within %d l.y.`, then ` any enemy` — labelled `Intercept` |
| `Transfer Fleet` | 0 | the other players, named with capital, plural and "the" |
| `Transport` | 0–4 | one word per cargo |

Patrol's setting is in word **one** because word zero is the warp it patrols
at, which the original draws as a gauge under the dropdown.

`iindefinitely` is not a transcription slip. String `0x386` really does carry a
doubled letter where its neighbours in the same list (` within %d l.y.`,
` any enemy`, ` for %d year%c`) all have a leading space, so the space was
typed as an `i`. The table is transcribed rather than corrected.

**Transport's cargo table**, an action and a quantity for each of the five
kinds, shown **one cargo at a time**: a cargo dropdown — the tile's second —
then an action dropdown for that cargo and a quantity box where the action
takes one, with the blue diamond beside the cargo row. The cargo dropdown
lists **fuel first** and then the four hold kinds: `UpdateOrdersDDs` maps its
index 0 to slot 4 and index *n* to slot *n* − 1, while the stored words stay
in slot order. Each word is packed
`quantity:12, action:4`, so no quantity can exceed 4095.

The ten actions are strings `0x6d` to `0x76`, again one per code in order —
`(no action)`, `Load All Available`, `Unload All`, `Load Exactly...`,
`Unload Exactly...`, `Fill Up to %...`, `Wait for %...`, `Load Dunnage`,
`Set Amount to...`, `Set Waypoint to...`. Two details are worth having:

* **`Load Dunnage` becomes `Load Optimal`** (string `0x77`) when the cargo
  chosen is fuel. It is the only entry whose wording depends on the cargo.
* The quantity box is **greyed** for codes 0, 1, 2 and 7 — the four that say
  "all", "none" or "whatever is left" and so need no figure.

The unit beside the box follows the cargo — `kT` for the three minerals, `00`
for colonists, who are counted in hundreds, `mg` for fuel — except that
`Fill Up to %` and `Wait for %` override all three with `%`.

**The note**, under everything, red when it is a warning. Which note appears
when is the original's; the wording in this project is its own, since the
original's notices are authored prose.

| task | note |
|------|------|
| `Scrap Fleet` | the fleet is broken up, some minerals recovered |
| `Merge with Fleet` | **warning** unless the waypoint's class is a fleet |
| `Colonize` | **warning** when no design aboard has a Colonization Module or an Orbital Colonization Module (a `SPECIAL_M` slot holding item 0 or 1); else a **warning** with no colonists aboard; otherwise the dismantling note |
| `Remote Mining` | **warning** when no ship carries a mining robot (`CMineFromLpfl` is 0); a plain note that only uninhabited planets can be mined when the waypoint is not a planet, or the planet is somebody's — the owner's own counts, unless they are Alternate Reality; a **warning** that nothing can be estimated when the planet's `det` is 1 or less; otherwise the `Mining Rate per Year:` row, `EstMineralsMined` with the fleet's robots, the three figures in the mineral colours (`App::waypoint_mining_rate`) |
| `Lay Mine Field` | how many mines a year, or a **warning** with no layer aboard |

Patrol has no note but a second control: under the Intercept dropdown,
`Warp Factor` and a gauge (`rgrcRef[18]`, `DrawFleetGauge` with no fleet)
of the warp the fleet patrols at, task word 0, 0 to 10, set by a press or
drag along the bar (`ClickInShipOrders`, its `0x12` case). Recorded as
`Patrol warp gauge`.

### The warp gauge

The Fleet Waypoints tile's warp is a **gauge**, not a figure
(`rgrcRef[0]`, `ClickInShipOrders` `1050:7cda`): a bar of eleven steps
that a click or a drag sets to the pointer's fraction of its width in
elevenths, written into the leg in hand; on the first leg it
is the fleet's own speed. In 2.60i the steps are warp 0 to 10 and, one
further, the stargate (`Use Stargate`), and the bar is yellow instead of red
at that step and at warp 10 when the fleet's engines do not hold warp 10.
The keys `,` and `.` take the leg in hand a step down and up. Page 71 has Teamster #4's leg home lowered to
warp 5 on it. A fleet with no leg has only where it stands, and the tile's
task is set there — Scrap Fleet, Lay Mine Field — so `task_waypoint` falls
back to waypoint zero.

### Merge, and the Merge Fleets dialog

`rghwndBtn[10]` is **Merge** (`ShipCommandProc`, `1050:2640`): it gathers
every live fleet of the player's standing where the fleet in hand
stands, the fleet in hand among them, and raises `MergeFleetsDlg`
(`1080:3376`) — a list to tick, with a mark on any fleet that has orders
beyond where it stands, **Select All** and **Select None**, OK and
Cancel. With exactly two fleets at the spot both start ticked; with more,
only the fleet in hand. On OK the ticked fleets merge into the fleet in
hand when it is ticked, otherwise into the first ticked, which is taken
in hand first; `FFleetMergeAll` (`1038:34d8`) adds their ships, cargo and
damage into it and deletes them. Fewer than two ticked merges nothing.
The tile's button is enabled only when there is another fleet to merge.

### Choosing Merge with Fleet picks the fleet

`ShipCommandProc` (`1050:2640`), on the task dropdown changing: the task
is written, the ten payload bytes zeroed — Patrol clears its two words,
Transfer its one, and **Lay Mine Field starts at five years** — and then,
for Merge with Fleet on a waypoint that does not already name a fleet
(`1050:3653`), a fleet is found for it. The design this fleet has most of
is the key; the player's own live fleets standing on the waypoint's
point, other than this one, are walked in list order: one with ships of
that design is taken, and the search ends at the first such that has no
orders beyond where it stands; failing any, the first fleet at all is
taken, a fleet with no further orders replacing one that has. The
waypoint's class becomes *fleet* and its id that fleet's full word, which
is how page 48's Prune reads *Cotton Picker #6* once the Mini-Miner is
told to merge there. With nobody there the task stays on the planet
waypoint, which is the warning above.

### Where the patrol list parts company

The binary's own list has **twelve** entries: eleven ` within %d l.y.` from 50
to 550 in fifties, then ` any enemy`. The engine's
`stars_core::patrol::patrol_range` — written from `save.c` — treats the
setting that would be 550 as "as far as it takes" instead, giving eleven. The
two cannot both be right, and this has not been settled against our own
binary: the multiply-by-fifty the range would need does not appear in it, so
the reader has yet to be found.

The client's tile offers the twelve entries, as 2.60i's tile does, and writes
the setting as the original writes it. What the engine makes of the eleventh
is `patrol_range`'s matter still.

## Fleet Waypoints

`DrawShipOrders` (`1050:0000`): a list box four rows tall of the fleet's
waypoints (a click takes one in hand, as a click on the map does), then one
location row — `Next Way Pt` while the fleet's own position is in hand,
`Coming From` and the stop before when a later waypoint is — and the leg
into the waypoint in hand: `Distance`, `Warp Factor` (a gauge when a later
waypoint is in hand), `Travel Time` and `Est Fuel Usage` in red when it is
more than the tank holds. Along the foot the **Repeat Orders** checkbox
(`fRepOrders`) and a blue diamond.

In 2.60i the list tells of a choice when the mouse button is let go. While it
is held only the highlight moves — it follows the height of the pointer
wherever that goes, the first row above the list and the last below it — and
the rows under the list, the Waypoint Task tile and the map wait for the
release. A press on the empty part of the list chooses nothing and only gives
it the keyboard. With the keyboard, Up, Down, Home and End move the choice at
once, and Delete or Backspace delete the chosen waypoint, never the first.

## Fuel & Cargo

`DrawShipCargo` (`1050:1a54`): `Fuel` and a gauge, `Cargo` and a gauge, then
ironium, boranium, germanium and colonists as figures, each name in its own
colour. In 2.60i a press in the Cargo gauge is the Xfer button; one in the
Fuel gauge does nothing.

## Fleet Composition

`DrawFleetComp` (`1050:1e72`): the ship list (`hwndFleetCompLB`, five
lines; three in the small layout), one row per design in the fleet with
how many of it; then a row **`Battle Plan:`** in bold with `hwndBattleDD`
filling the rest of the width — `FillBattleDD` (`1050:9a36`) puts
`Battle Plans...` (`idsBattlePlans`) first and then the player's plans by
name, and selects the fleet's plan one down; `ShipCommandProc` answers a
pick of the first entry by raising the Battle Plans dialog and any other
by setting the fleet's `iplan` to the index less one. Under it, in the
full layout, **`Est Range`** — `EstFuelUse` with `fRangeOnly` at
`IFindIdealWarp`'s warp, the fleet's fuel over what a thousand light
years would burn, `%ld LY`, or `Infinite` when they would burn nothing
(the figure `0x3b9aca00`) — and **`Percent Cloaked`**
(`PctCloakFromLpfl`), `None` or `%d%%`, both right-aligned against the
width of `9999 LY`. Then Split, Split All and Merge across the foot,
each `(width − 10) / 3` wide.

The ship list is a list box of Windows, and `ShipCommandProc` answers its
`LBN_SELCHANGE` with the note of the chosen design (`grPopupShdef`,
`Popup(hwndFleetCompLB, 10, 10)`). On 2.60i that comes to this:

* A press chooses the design under the pointer, and the choice follows
  the height of the pointer while the button is held, wherever it goes: the
  first design that shows when it is above the list, the last when below.
  The note opens when the button is let go, also after a press on the
  design that was chosen already.
* The note hangs from the point ten pixels into the list, wherever the
  pointer is, so in the usual arrangement of the tiles it lies in the top
  left corner of the screen. It stays until a mouse button is let go the
  next time, anywhere; that click does nothing else.
* It tells the damage of the fleet's ships of the design in dark red, as
  `Damage:` and `<ships>@<percent>%`: the hurt share of the ships, and
  the stored damage over five, each at least one.
* The list gives up the keyboard when the note opens. It has the keyboard
  after a press on its empty part, which chooses nothing and opens no
  note: dots then surround the chosen design, or the first when none is
  chosen, and a key that chooses a design opens its note as a press does.
* No design is chosen any more once a transfer of cargo or ships, a split
  or a merge was accepted: the list is filled anew then.

The cruising warp behind `Est Range` is `IFindIdealWarp`'s (segment 10,
`0x6800`, in 2.60i): the fastest warp that burns no more than 120, then down
to a free warp one, two or three steps below it — for every engine but the
Trans-Galactic Mizer Scoop and the Galaxy Scoop, engines 14 and 15 — and 9
instead of 10 for all but the five engines that hold warp 10. A fleet of
Fuel Scoops therefore reads `Infinite`.

## Keys, the right button and the keyboard

Seen in 2.60i:

* `n` and `p` do what Next and Prev do: they go through the planets or the
  fleets in the order of the Planets or the Fleets report (`ReportPlanSort`
  and `ReportFleetSort` in `stars.ini`, the low byte the column and `0x100`
  for rising), which without a setting is by name, falling. With Shift on a
  planet they go to the next or the previous planet with a starbase that has
  a dock.
* `f` takes the player's first planet, unless that is in hand; then the first
  fleet, unless that is in hand.
* `q` opens the production dialog of the planet, `r` the Rename dialog of the
  fleet, which opens at the corner of the pane.
* Delete and Backspace delete the waypoint in hand, never the first; `,` and
  `.` take its leg a warp down and up.
* These keys are the window's. A list or a field that has the keyboard takes
  them instead — the task lists, the list of the other fleets, the ship list,
  the queue, the amount — but for the battle plan list and the waypoint list,
  which leave them to the window (the waypoint list keeps Up, Down, Home and
  End). A press on the pane's ground, with either button, gives the keyboard
  back to the window.
* A list that drops down and has the keyboard changes its choice at once with
  the arrows, Home, End, Page Up, Page Down and a letter, open or closed; an
  open one stays open, and neither Escape nor Enter closes it. A press beside
  an open list closes it and does what it would have done without the list.
  The keys of the menu work over an open list, and so do the window's own over
  that of the battle plans.
* The right button does nothing in the pane but on the two diamonds. On the
  one of the Fleet Waypoints tile it opens the menu of what is at the
  waypoint — the planet or `Deep Space`, the other fleets, then minefields,
  packets, wormholes and traders, the one the waypoint is aimed at checked
  (wormholes and traders are as `scan.c` has them, not seen in 2.60i).
  On the one of the Transport task it opens the zip orders: `QuikLoad`,
  `QuikDrop`, `WaitLoad`, `Clear`, the player's own up to four, and
  `<Customize>`. The left button on a diamond shows a note that says so. A
  menu opens with its corner at the pointer; letting the button go on a line
  chooses it, at the corner leaves the menu open, beside it closes it; a
  press beside it closes it and does nothing else.

## What this project does

`crates/stars-client/src/main_window/command/`, the planet pane's files with
those of the fleet's tiles beside them: `picture.rs`, `location.rs`,
`waypoints.rs`, `task.rs`, `cargo.rs`, `composition.rs` and `orbit.rs`, with
`menus.rs` for the two diamonds and `dialogs/rename.rs` and
`dialogs/zip_orders.rs` for the two dialogs that are the pane's own.

Reproduced, and compared with 2.60i on its own screen for the fleets of
several games, races and years — one ship and several designs, in orbit and in
deep space, with and without fuel, cargo, further waypoints and other fleets
at the place — in the three window layouts: the seven tiles with their texts,
figures, gauges and colours; every task of the Waypoint Task tile with its
second choice, the Transport table with its amounts, and the notes; the lists
with their keys, open and closed; the warp gauges; Repeat Orders; the battle
plan; Prev, Next and Rename; the fuel gauge of the other fleet; the menus of
the two diamonds, the zip orders and their Customize dialog. The records the
original writes are the same byte for byte for every task and its settings,
for a leg's warp, a deleted waypoint, Repeat Orders, the battle plan, a new
name and fuel moved between two fleets.

What waits for a window that is not this pane's: `Battle Plans...` in the list
of plans (`open_battle_plans`). The dialogs behind Xfer, Cargo, Split, Split
All and Merge are in `cargo-transfer.md`.

The fleet's picture is drawn from the game's own ship sheets — see
`../formats/resources.md` — with the owner's race emblem over its bottom-left
corner, as `DrawFleetBitmap` overlays it.

The first tile is laid out as `DrawPlanShipBitmap` (`1048:3336`) lays it out:
the picture twelve pixels in and six down (two in the small layout), and the
buttons — Prev, Next and Rename for a fleet; Prev and Next for a planet — in a
**column to its right**, each `dyArial8 * 3 / 2` tall and three apart,
starting two pixels above the picture, and as wide as the tile's inside less
95. The tile has no words of its own in the original: the picture and the
buttons are the whole of it.

Which ship stands for the fleet is `IshdefPrimaryFromLpfl` (`1038:3e1c`): the
design with the most ships, compared strictly so a tie stays with the earlier
design slot. One twist, and it is narrow — a **fuel transport**, hull 25 or 26,
has its count docked by one once chosen, so it loses a tie it would otherwise
have won and nothing more. A tanker that really is the most numerous ship still
holds the picture. In 2.60i a fleet of more than one design has a white cross
in a corner of the picture for each further design, up to three — top left,
top right, bottom right — and a `+` after the design's name in its own.

One thing this project has to say that the original does not: a fleet id is the
**player's own numbering**, so two players each have a fleet 1. The dropdown
remembers what is chosen by owner *and* id, which is what the original's own
combo item data amounts to.
