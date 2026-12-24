# The planet pane

The addresses and string numbers in this document are release 2.7j's. Where
2.60i was seen to differ, the text says so; the client's constants carry
2.60i's string numbers.

The pane at the top left of the main window reports the selected planet. It is
not one panel but **six tiles in two columns**, each with its own small title
bar, laid out from a table rather than from code.

Source: `PlanetWndProc` (`1048:0000`), the tile table `rgtilePlanet`
(`1120:07fc`), and the six drawing routines it points at.

## The tiles

The table is six 16-byte `TILE` records — `yTop`, `dyFull`, `grbit`, a function
pointer, a packed word, and a help id. Read out of the binary:

| # | column | lines | extra | `grbit` | draws | title |
|---|--------|-------|-------|---------|-------|-------|
| 0 | left | 1 | 85 | `0x80` | `DrawPlanShipBitmap` (`1048:3336`) | the planet, as a picture |
| 1 | left | 6 | 5 | `0x01` | `DrawPlanetMinSum` (`1048:12b2`) | **Minerals On Hand** |
| 2 | left | 8 | 6 | `0x08` | `DrawPlanetStats` (`1048:1716`) | **Status** |
| 3 | right | 6 | 22 | `0x04` | `DrawPlanetShipList` (`1048:377e`) | the fleets in orbit |
| 4 | right | 10 | 20 | `0x40` | `DrawPlanetProduction` (`1048:2c38`) | **Production** |
| 5 | right | 8 | 15 | `0x100` | `DrawPlanetStarbase` (`1048:22cc`) | the starbase's design name, or `< no starbase >` |

The two number columns are the record's first two words, and neither is a
height on its own. `InitTiles` (`1000:0eb8`) folds them together:

```
dyFull = dyFull + yTop * dyArial8
```

— so the first is a **line count** and the second what is added to it, which is
why Minerals On Hand is six (three minerals, a rule, mines and factories) and
the picture is one line plus eighty-five pixels. `InitTiles` then walks each
column writing every tile's top, so the tops sitting in the shipped image are
*output*, not input, and mean nothing until it has run.

`EnsureTileSize` (`1048:58df`) adjusts three of them when the window layout
changes, matching on `grbit`: the ship list by `(dyArial8 + 4) * 2`, the
production queue by `(dyArial8 + 2) * 2`, and the picture by a flat ten. The
other three are the same size either way.

So the left column is the planet, its minerals and its status; the right column
is what is over it, what it is building and what it is building from.

### The frame

`FDrawTileNC` (`1048:1086`) draws what every tile shares, and the geometry is
all in it:

```
left   = iCol * 0xc6 + 4          two columns, 198 apart, from x = 4
right  = left + 0xbe              190 wide
bottom = top + (open ? dyFull : dyArial8 + 3)
```

and `ReflowColumn` stacks them from `y = 4` with four pixels between one and
the next. Inside that: a 3-D frame around the tile, a title bar one pixel in
and `dyArial8 + 2` tall with a 3-D frame of its own, the title **centred** in
Arial 8 bold in `crButtonText` on `crButtonFace`, a **seventeen-pixel button**
at the title bar's right end with a shadow line down its left, and the body
starting at `top + dyArial8 + 4`.

Bit 7 of the packed word is the open flag — despite the `fPopped` name it is
set when the tile is **open**, and all six ship open. In 2.60i it is the
**button** at the right end of the title bar that clears and sets it: the
tile shrinks to `dyArial8 + 3`, and `ReflowColumn` takes everything below it
up. A press on the rest of the title bar takes the tile along instead: a
dotted frame as large as the tile, or as its title bar when it is closed,
follows the pointer, and where the button is let go the tile is put into the
column the frame's middle is over, before the first tile there whose own
middle lies below it. The arrangement and the open flags are written to
`stars.ini`.

The pane's own title bar is the planet's name (`SetPlanetTitleBar`,
`1048:3dec`), or `Planet View` when nothing is selected.

## Minerals On Hand

| row | format | notes |
|-----|--------|-------|
| ironium, boranium, germanium | `%ldkT` | each named in its own colour |
| — | | a rule across the tile |
| Mines | `%d of %d` | built, of what the population can run |
| Factories | `%d of %d` | |

Alternate Reality has no factories and no population cap on mines, so it gets
`%d*` for the mines it is running and `n/a` for factories.

## Status

| row | format |
|-----|--------|
| Population | grouped with commas |
| Resources/Year | `%d of %d` — what production may spend, of what the planet makes; the first is the second less the research skim |
| — | a rule |
| Scanner Type | the best planetary scanner's name, or `none` |
| Scanner Range | `%d light years` under a hundred, `%d l.y.` at a hundred or more, `%d/%d l.y.` when it penetrates, `none` |
| — | a rule |
| Defenses | `%d of %d` |
| Defense Type | the best defence the player can build, which for a War Monger is at most the Missile Battery, or `none` when none are built |
| Def Coverage | in 2.60i one figure, the share of ordinary bombs that is stopped: the whole percents, a point and the hundredths left over, `%d.%d%%` — without a zero before those, so 69.01 reads `69.1%` — cut off from a single-precision number, not rounded |

Alternate Reality reads `Organic` for its scanner — it scans from the starbase,
by population — and `n/a` down the defence rows, which it cannot build.

Note the units: **under a hundred light years the original spells the words
out** and switches to the abbreviation above it, which is easy to get backwards.

## Production

A list box of five lines, three in the small layout, with the queue in build
order or `--- Queue is Empty ---`; then `Completion:` for the chosen line —
for the first when none is chosen, and nothing for an empty queue — a
`Route to` row, and the buttons **Change**, **Clear** and **Route** across the
foot. Change, and the key `q`, open the production dialog. Clear asks first
(`MB_YESNO | MB_ICONQUESTION`) and then writes an empty queue. Route latches as
Set Dest does, below: the next planet pressed on the map becomes the one new
ships are sent to, the planet itself standing for none, and Ctrl with a press
on the map does the same without the button.

The list tells of a choice when the mouse button is let go, as the lists of
the fleet pane do (`fleet-pane.md`). And 2.60i fills it anew, which leaves no
line chosen — only the highlight goes, `Completion:` then tells of the first
line — when the queue is cleared, when the production dialog or a transfer of
cargo is accepted, when the ship designer closes, and when research is closed
with a change. The last two leave an empty queue's line as it is.

## Starbase

Titled with the base's design name, or `< no starbase >` when there is none.

| row | format |
|-----|--------|
| Dock Capacity | `%lddp`, `Unlimited`, or `none` |
| Armor | `%lddp` |
| Shields | `%lddp` or `none` |
| Damage | a percentage in dark red, or `none` |
| — | a rule |
| Mass Driver | `Warp: %d`, or `none` |
| Destination | the planet packets are flung at, or `none` |

`DrawPlanetStarbase` (`1048:22cc`) draws Dock Capacity from the **hull's**
`wtCargoMax` — `0xffff` is `Unlimited` — and the Damage figure in dark red
(`SetTextColor(0x00007f)`, put back straight afterwards, so it is the one row
of the four with a colour of its own).

The damage figure is held in **500ths of the base's armour**, the unit a
damaged ship stack uses too, so the percentage is the stored figure over five.
The routine rounds the figure **up to five** before dividing, which floors the
reading at one percent: a base scratched by two 500ths still reads `1%`. That
is not academic — the fixtures hold twos, threes and fours; see
[`planet.md`](../formats/planet.md).

Under the two driver rows comes a row of its own: a **Set Dest** button
filling the left third of it, and — only when there is a driver — a gauge
filling the rest.

### The driver, and the `+`

`IWarpMAFromLppl` (`1048:7b10`) walks the starbase design's slots and keeps
the best mass driver in them. The drivers are the orbital specials from index
**7** (`Mass Driver 5`) to index **15** (`Ultra Driver 13`), the seven below
them being stargates, and a driver's rating *is* its warp.

The routine also reports whether a **second** driver of that same rating is
fitted, which the row writes as a trailing `+` and which
[`packets.md`](../formulas/packets.md) counts as one warp faster. It is kept
slot by slot: a strictly better driver takes over and clears the flag, an
equal one sets it. So 5, 5 then 7 is not a pair and 5, 7 then 7 is — and two
drivers **in one slot** are not a pair either, because the routine never
looks past a slot being occupied.

Three gates come first. The planet must be owned, it must have a starbase,
and for **another player's** planet their starbase design must be known in
full (`det == 7`) — otherwise the row reads `none` however much armour the
tile above it is willing to name.

### The gauge

`DrawMassWarpGauge` (`1048:2afa`) draws the launch speed, which is the
planet's own four-bit field plus four, floored at warp 5. The bar is one
segment of the raw field against a total of the **rating less one**, and its
colour says how hard the launch is being pushed:

| speed | brush |
|-------|-------|
| at or under the rating (plus one for a pair) | `hbrPurple`, `0x7f007f` |
| one or two warps over it | `hbrYellow`, `0x00ffff` |
| three warps over it | `hbrRed`, `0x0000ff` |

Three over is also as far as the gauge will be dragged: `ClickInShipOrders`
(`1050:8783`) hands the drag a minimum of 1 and a maximum of the rating less
one, which is warp 5 to the rating plus three. The label is `Warp %ld`,
centred on the bar.

### Set Dest

`ClickInPlanetOrders` (`1048:515c`) tracks the button and latches bit 8 of
the frame's flags word. `ScannerWndProc` (`1058:04bb`) then narrows the next
click's hit test to **planets alone**, takes the planet it lands on as the
destination — except the selected planet itself, which clears the destination
instead — and clears the bit again, so the button arms one click rather than
turning a mode on. A **shift-click** on the map with a planet selected takes
the same path without the button, provided the planet has a driver.

The button is drawn with `DrawBtn` style `8`, or `0xc` — its disabled style —
when there is no driver, and clicking the Mass Driver row itself pops up the
driver's component card (`grPopupComponent` for orbital special
`warp + 2`).

## What is *not* here

The planet's **environment** — gravity, temperature and radiation, with the
habitability value — is not in this pane, which is easy to assume it would be.
The tile table has no room for it: the environment gauges belong to
`DrawMineSurvey` (`1028:065a`), which fills a different pane of the frame. That
pane is its own spec.

## In the client

`crates/stars-client/src/main_window/command/`, a file to a tile: `tile.rs` has
the two tables, the arrangement and the frame; `picture.rs`, `minerals.rs`,
`status.rs`, `orbit.rs`, `production.rs` and `starbase.rs` draw the six tiles
through `ui.rs`, which notes where every control is as it draws; `actions.rs`
is what presses, keys and closed dialogs do, and `orders.rs` the records they
give.

Reproduced, and compared with 2.60i on its own screen for planets of several
games, races and years — with and without a starbase, a mass driver, fleets in
orbit and a queue — in the three window layouts: the tables, the geometry and
the frame; closing and opening a tile by its button and moving it by its
title, kept in `stars.ini`; the six tiles with their texts, figures and
colours, Alternate Reality's included; Prev and Next and the keys `n`, `p`
and `f`; the notes that show while the button is held on the minerals, the
mines and factories, the population and the resources; the queue list with
its choice, Change, Clear and Route; Goto and Cargo of the fleets in orbit;
the mass driver's speed, drawn and dragged, and Set Dest. The records the
original writes for the driver's speed and destination, the route and a
cleared queue are the same byte for byte.

A press of the right button does nothing in these tiles but take the keyboard
from a list.

A list that is dropped down stays for a press that takes the keyboard from nobody, on the
toolbar or the text of the messages (`MainWindow::list_stays`). Alt with a letter opens a
menu over it in 2.60i; here the list goes away first.

The note of the scanner, the defense and the mass driver is the panel of the
Technology Browser (`technology-browser.md`). Set Dest and Route only say what is waited for
(`View::aim`); the press on a planet that ends the wait is the map's
(`map/mouse.rs`).

### What the packed word holds

Each record's word at `+10` is three fields — `column:3, id:4, fPopped:1` —
and all three are kept in `stars.ini` under `[Windows] PlanetTiles`, with
the fleet pane's under `ShipTiles`.

`ReadIniTileSettings` (`1000:1a20`) reads the string a letter at a time. A
`*` moves to the second column, and only the first one does anything, so
there are two columns and no more. Each letter names a tile by its **id**
counting from `a`, and the letter's **case** is `fPopped`: upper is open.
The order of the letters is the order of the tiles — the routine swaps each
named tile up to the next slot as it goes — so the setting carries the
arrangement as well as which tiles stand open.

The six planet tiles are ids 0, 1, 4, 5, 6 and 7, three to a column, so the
shipped setting reads `ABE*FGH`; the seven fleet tiles are 0, 5, 3, 4 and
then 1, 9, 8, which is `AFDE*BJI`.

The client reads and writes all of it — order, columns and open flags
(`Tiles::new` and `Tiles::arrangement` in `command/tile.rs`) — under the same
two names.

### The pane's width

Two columns of tiles at a pitch of `0xc6`, each `0xbe` wide, four in from
the edge: **392 pixels**, whatever the Window Layout — the layout changes
the tiles' heights, never the columns. The pane has **no scroll bar**: in
the Large Screen layout, where it is only as high as the upper part of the
window, the tiles that do not fit are cut off at its foot (at 1024 by 768
that is the fleet's Waypoint Task tile).

### The small layout

`fSmallTiles` is not about the screen. `FrameWndProc` (`1020:072d`) asks
`EnsureTileSize` (`1048:587e`) for `iWindowLayout == 2`, so it is the
**Window Layout** the View menu offers and its smallest setting is the one
that shrinks the tiles.

The routine does not recompute a height: it **moves each by a delta**,
taking the tile's resize off on the way into the small layout and adding it
back on the way out, and it is guarded by a bit saying which state the
tables are already in so that it cannot be applied twice. Two things follow.
The table ships holding the **large** size, so that is the one to treat as
given. And the difference between the two layouts is the resize **once**,
not twice.

Which tiles move, and by how much:

| table | `grbit` | moves by |
|-------|---------|----------|
| planet | `0x80` | a flat 10 |
| planet | `0x04` | `(dyArial8 + 4) * 2` |
| planet | `0x40` | `(dyArial8 + 2) * 2` |
| fleet | `0x01` | `dyArial8 * 4 + 2` |
| fleet | `0x200` | `dyArial8 * 3 + 8` |
| fleet | `0x20` | `dyArial8 + 9` |
| fleet | `0x04` | `(dyArial8 + 4) * 2` |
| fleet | `0x80` | a flat 10 |
| fleet | `0x100` | a flat 2 |
| fleet | `0x40` | a flat 6 |
