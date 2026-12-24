# UI: the Cargo Transfer dialog

- **Status:** verified — fleet to planet, fleet to fleet and fleet to
  packet (the fleets-here tile's **Cargo**), the planet pane's form,
  deep-space **Jettison**, and the Ship Transfer mode (**Split**, and the
  tile's **Merge**)
- **Ghidra routine(s):** `TransferDlg` (`1050:5686`), `DrawXferDlg`
  (`1050:6908`), `GetXferLeftRightRcs` (`1050:6b46`), `FSetupXferBtns`
  (`1050:6bea`), `DrawFleetCargoXferSide` (`1050:72de`), `DrawPlanetXferSide`
  (`1050:79ca`), `DrawThingXferSide` (`1050:7088`), `DrawThingGauge`
  (`1110:044e`), `FTrackXfer` (`1050:5a16`), `XferSupply` (`1050:64cc`),
  `ChgCargo` (`1050:6034`), `UpdateXferBtns` (`1050:66a8`),
  `LogMakeValidXfer` (`1048:99f6`)
- **Manual reference:** `MANUAL.PDF`, the Fleet pane's Xfer button
- **Implemented in:** `crates/stars-client/src/dialogs/transfer/`
  (`TransferDialog`; `hold.rs` has what each side gives and takes,
  `board.rs` what the cargo and the ship transfer share),
  `dialogs/split.rs` (`SplitDialog`, `split_all`), `dialogs/merge.rs`
  (`MergeDialog`); the tiles open them through `open_cargo`,
  `open_split`, `open_ship_transfer` and `open_merge` in
  `main_window/command/mod.rs`

Three buttons raise it, each through `TransferStuff` (`1050:51fe`) with
two objects and a mode:

* the **Xfer** button on the fleet pane's location tile ("Orbiting Stove
  Top"): the fleet in hand and the planet it orbits (`ShipCommandProc`,
  `rghwndBtn[7]`). The tutorial uses it on pages 12, 14, 19, 23 and 26 to
  load colony ships and freighters. In deep space the same button reads
  **Jettison** (`idsJettison2`, `DrawShipPlanet` `1050:17b6`) and raises
  the dialog with `grobjOther`, id `-1`, on the right — **Deep Space**
  (`idsDeepSpace`, drawn by `DrawPlanetXferSide` as a planet with nothing
  on it). The button is dead, and a click in the tile only beeps
  (`ClickInShipOrders`), while a thing of kind 1 — a packet or salvage —
  lies at the fleet's point; the manual (page 14-3): "You cannot jettison
  cargo if there is salvage at the same location." Before the dialog
  opens `TransferStuff` walks the log (`EnumLogRts`) and puts what this
  fleet has already jettisoned this turn on the space side, so it can be
  picked up again until the turn is generated;
* the **Cargo** button on the Other Fleets Here tile: the fleet in hand
  and whatever the tile's dropdown shows (`rghwndBtn[0]`, looked up with
  `FLookupOrbitingXfer`) — another fleet, the player's own or not, or a
  mineral packet or salvage at the spot (`grobjThing`, named by its
  `idFull`; the manual, page 6-13, *Stealing Mineral Packets*);
* the same button on the planet pane's Fleets in Orbit tile: the
  **planet** on the left and the chosen fleet on the right
  (`PlanetWndProc`).

`TransferStuff` copies both objects into `pxfer` (`FLookupObject`) and the
dialog works on the copies; on OK it stores the left copy and then the
right (`FLookupFleet(-1, …)` / `FLookupPlanet(-1, …)`), and
`LogChangeFleet` / `LogChangePlanet` fold the two stores into one
`LogMakeValidXfer` record naming the left object first with each quantity
what it gained.

## The template

Dialog resource `Cargo Transfer`, at `0x3461d5` in the executable: 280 by
163 dialog units and three controls, all along the foot — **OK** (id 1) at
(155, 145), **Cancel** (id 2) at (200, 145) and **Help** (`0x76`) at
(245, 145), each 30 by 13. Everything above them is painted. The same
template serves the **Split** button, titled `Ship Transfer`
(`idsShipTransfer`), and is stretched half again when a fleet has more than
ten designs to split.

## What is painted

`GetXferLeftRightRcs` cuts the client area in two at the middle, insets each
half by four vertically and by `4 + (dyArial8 + 3)` horizontally, then lets
each half back out by `dyArial8 + 1` on its outer side. In each half:

* a **square** as wide as the half, in a raised frame, with a **title bar**
  a line and two tall carrying the fleet's or planet's name;
* six **rows** under it, a line and six apart, starting three under the
  title bar, their labels right-aligned 75 pixels in: `Fuel`, `Cargo`,
  `Ironium`, `Boranium`, `Germanium`, `Colonists` (`idsFuel` and the five
  after it);
* a fleet of the player's own has a **gauge** on every row, from 81 pixels
  in to four from the edge (`DrawFleetGauge`) — fuel against the tank, the
  cargo total against the hold, and each kind against the hold;
* another player's fleet (`iPlayer != idPlayer`) has all six labels but
  **figures** in sunken frames where the gauges would be — `%ld mg` for
  fuel, `%ld kT` for the holds — and nothing on the cargo row
  (`DrawFleetCargoXferSide`);
* a planet has figures for the four holds (`%ld kT`) and neither a fuel
  row nor a cargo row (`DrawPlanetXferSide`); deep space is drawn the
  same way under `Deep Space`;
* a packet or salvage (`DrawThingXferSide`) is titled by `PszGetThingName`
  and starts a row lower, level with the cargo row: `Packet Shell`
  (`idsPacketShell`) over gauges for the three minerals, each against the
  shell — `wtMax × 10` — the shell row segmented in the mineral colours,
  labelled `%ld of %ldkT` (`DrawThingGauge`); no colonists row and no
  fuel row.

Down the middle (`FSetupXferBtns`) go pairs of arrow buttons, `dyArial8 + 3`
square, one pair for each of the four holds and one for fuel, each pair on
its row — none for the cargo total. The fuel pair is left out when the other
side is a space object. `UpdateXferBtns` (`1050:66a8`) deadens an arrow
whose giver has none of the kind (`ChgCargo` with no change reads the
figure) or whose taker, if a fleet, has no room (`GetFuelFree`,
`GetCargoFree`); a planet's fuel arrow is always dead, and so are a
packet's colonist arrows. Over every gauge of the player's own lies an
invisible button that makes it a drag target (`FTrackXfer` refuses the
drag on a side whose `iPlayer` is not the player's), and over a packet's
three mineral gauges too, the drag measured against the shell.

## What the controls do

`FTrackXfer`:

* an **arrow** moves one unit while held, ten with Shift, a hundred with
  Ctrl, a thousand with both. The **left** arrow moves cargo **into the
  left side** (`XferSupply` with a positive count: what the right side has,
  as far as the left has room — `ChgCargo` on each copy), the **right**
  arrow into the right. `ChgCargo` (`1050:6034`) moves no fuel on a planet,
  which has no tank, and no colonists on a fleet not known in full
  (`det != 7`, another player's), so minerals and fuel can be handed to a
  stranger's fleet but nobody's people move; on a thing it moves the three
  minerals only, never past the shell (`wtMax × 10`; `wtMax` is the mass
  over ten rounded up, which `FPacketDecay` keeps current — see
  `stars-core::orders::packet_capacity`), so a packet gives up all it has
  and takes back only up to the next ten kilotons;
* a **press or drag in a gauge** reads the pointer's distance along the bar
  (less two pixels of frame) as a share of the tank or hold, and moves the
  difference between that and what is aboard. Dragging to the far end fills
  the hold, which is what page 12 means by "drag in the Colonists gauge
  until the hold carries 25kT".

The dialog works on **copies** of both sides (`pxfer`), so every move shows
at once and nothing reaches the game until **OK**, when `TransferStuff`
writes the difference as one `LogMakeValidXfer` order — a bit per cargo kind
moved and one quantity per bit. **Cancel** drops the lot.

## What 2.60i does that the above leaves out

Seen on the original, release 2.60i, unless a point says that it is only
read from the code:

* Each **OK** writes its own record. Two transfers between the same two,
  one after the other, stay two records; nothing adds them up.
* The player's own copy of the game takes what was given away: a planet
  of somebody else's or of nobody's shows the minerals and colonists put
  down on it when the dialog opens again, and gives them back, and so
  does a fleet of somebody else's. Such a fleet is taken to have room for
  32,000 of fuel and of cargo (`LGetFleetStat` of a fleet not known in
  full), and no colonists go on or off it.
* What lies in deep space is what the player's fleets at that point threw
  away this year, and can be taken back. Only orders with quantities of 8
  or 16 bits count: `FEnumCalcJettison` passes over the 32 bit record
  (read from the code).
* A press in a gauge counts only on a fleet of the player's own, and with
  a packet or salvage on the right only for the three minerals, on both
  sides. The right side also has such places when it is deep space, but
  whether a press there does anything hangs on memory that
  `TransferStuff` never sets; it did nothing when tried.
* An arrow towards a packet or salvage is dead only when the giver has
  nothing of the kind (`UpdateXferBtns`): into a full packet it stays
  alive and moves nothing (read from the code, not tried).
* The dialog does not answer `WM_CTLCOLOR`, so its three buttons stand on
  the window color: their corner pixels are white, and the dots around
  the label of the button with the keyboard are dark gray on the face
  and black on the light edge. The Merge Fleets dialog gives its buttons
  the face color, as the Player Relations dialog does.
* The dialog opens where it was left the last time, the Ship Transfer at
  the same place (`ptStickyTransferDlg`). The original forgets the place
  when it ends: after the dialog was moved and the game left through
  File, Exit, `STARS.INI` has no entry for it.
* The list of the tile keeps its choice after a cargo transfer, and
  starts over at its first entry after ships were split off, moved or
  merged (`FillShipDD`).

## What this project does

`TransferDialog::new` takes the two ends as the tiles name them — a fleet
or a planet of the player's on the left, and a planet, a fleet, a packet
or salvage, or space on the right — and copies what each holds into two
`Side`s (`hold.rs`): a planet or space without limits and without fuel,
a fleet with its tank and hold, a packet with its shell. `pass` is
`XferSupply`, `Side::change` is `ChgCargo`, `can_pass` decides which
arrows are dead. **OK** gives one `CargoTransfer` order with what the
left side gained; `Game::give` carries it out on the player's copy of
the game, as the host will. The space side starts with what the orders
of this year threw away there.

The places of the dialogs are kept in the settings (`TransferDlg` for the
cargo and the ship transfer, `MergeFleetsDlg`). The browser keeps the
settings between visits, so unlike the original's the places outlive one.

## The Split and Merge buttons: Ship Transfer

The same template, titled `Ship Transfer`, with a row for each design
aboard either side (`rgXferValidHulls`, in slot order) instead of the
cargo rows: the fleet in hand on the left, on the right either a new fleet
(**Split**, `LpflNewSplit`; named for the next free fleet number, which is
how page 26 knows the split-off ships become **Fleet #10**) or the fleet
the Other Fleets Here tile is showing (the tile's **Merge**,
`ShipCommandProc` `rghwndBtn[2]`, `TransferStuff(…, 1)` with two fleets),
a pair of arrows a row, and OK, Cancel and Help along the foot. The right arrow moves
one ship of that design across, ten with Shift and so on as the cargo arrows
do; the left arrow brings one back. OK writes a split record and then a
ships record naming the new fleet, which — as `LpflNewSplit` (`1038:3372`)
does — has a copy of every waypoint the old one had, its battle plan and
whether its orders repeat, and the lowest number none of the player's
fleets has. Cancel, or OK with no ship moved, leaves no record and no
fleet. Between two existing fleets OK writes one ships record — the fleet
in hand named first, each quantity what it gained, so negative for ships
crossing to the other — and a fleet left with no ships is gone
(`FDeleteFleet` in `TransferStuff`; the replay drops an emptied fleet).
When that is the fleet in hand, the player goes on with the other. A
fleet of one ship has nothing to split and the button is dead. By
`FTrackXfer` a fleet has 32,766 ships of a design at most: an arrow that
would pass that moves one ship at a time and then goes dead (not tried
on the original).

**Split All** (`FFleetSplitAll`) needs no dialog: every ship but the first
becomes a fleet of its own, each with a split record and a ships record
of one ship, in the order of the designs. Fuel and cargo are shared out
by what the ships hold (`FleetTransferCargoBalance`).

## The Merge button of the fleet: Merge Fleets

Dialog resource `Merge Fleets` (82): a list of the player's fleets at the
point of the fleet in hand, itself among them, in the order of their
numbers, with ` *` behind those that have somewhere to go; **OK**,
**Cancel**, **Select All**, **Unselect All** and **Help**. Several can be
selected: a press selects a fleet or lets it go, the arrow keys move the
dots without selecting, and the space bar selects or lets go the fleet
the dots are on. Two fleets are both selected at first, of more only the
one in hand. Select All leaves the dots on the last fleet and scrolls
there; Unselect All moves nothing.

**OK** merges the selected fleets into the fleet in hand, or into the
first of them when that one is not selected, which the player then
commands; with fewer than two selected nothing happens. One record names
the fleet that stays and then the others, in the order of the list
(`LogMergeFleet`). The dialog opens where it was left
(`ptStickyMergeFleetsDlg`).

Not reproduced: the beep a click in the location tile gives while salvage
forbids a jettison.
