# The scanner's toolbar

`TbWndProc` (`1068:0000`) and `DrawToolbar` (`1068:06f0`). A single row above
the scanner holding **eighteen buttons and one combo box**, hidden and shown
with View (Toolbar). `MANUAL.PDF` p. 5-12: *"There are six exclusive scanner
views, which you can use with one or more overlays. Use the toolbar above the
scanner to select views and overlays."*

## The layout table

`DrawToolbar` walks a table of **29 signed bytes** left to right, starting at
x = 4:

```
0 1 2 3 4 5 -1 6 -1 7 -2 -3 -1 8 -1 9 -1 11 17 -1 10 -1 12 13 -1 14 15 -1 16
```

A non-negative entry is a button index; `-1` is a six-pixel gap, `-2` a
two-pixel one, and `-3` the coverage combo. `DxOfBtn` (`1068:0bb2`) gives the
widths: 29 for a button, 11 for buttons 13 and 15, 6 / 2 for the gaps, and 60
or 70 for the combo depending on the height of the font.

The table lives in the **toolbar's own code segment** at offset 0, which is why
the decompiler renders the read as `*(char *)i` — a load from nowhere. It is
recovered from the disassembly, where the instruction is
`MOV AL, byte ptr CS:[BX + 0x0]`.

**The buttons are not in the order they appear.** The table interleaves them —
`… 9, 11, 17, 10, 12, 13 …` — so laying them out is the only way to see the
row. And what comes out is exactly the order `MANUAL.PDF` pp. 5-12..5-15
introduces them in:

| # | button | what it is | shown pressed when |
|---|--------|-----------|--------------------|
| 0 | Normal | the default view | `grbitScan & 0xf == 0` |
| 1 | Surface Minerals | view | `== 1` |
| 2 | Mineral Concentration | view | `== 2` |
| 3 | Planet Value | view | `== 3` |
| 4 | Population | view | `== 4` |
| 5 | No Player Information | view | `== 5` |
| 6 | Add Waypoints Mode | mode | `& 0x10` |
| 7 | Scanner Coverage | overlay, with the combo beside it | `& 0x20` |
| 8 | Mine Fields | **opens a menu**, does not toggle | `& 0x40` **and** all four groups shown |
| 9 | Fleet Paths | overlay | `& 0x80` |
| 11 | Planet Names | overlay | `& 0x400` |
| 17 | Ship Count | overlay | `& 0x1000` |
| 10 | Idle Fleets | filter | `& 0x100` |
| 12 | Ship Design Filter | filter | `& 0x200` |
| 13 | …its menu | narrow | never |
| 14 | Enemy Ship Class Filter | filter | `& 0x800` |
| 15 | …its menu | narrow | never |
| 16 | Zoom | opens the zoom menu | never |

That agreement is what identifies the buttons whose pictures are ambiguous on
their own. Two are pinned independently: button 8 by `ExecuteButton`, which
opens a minefield menu with a per-owner toggle each (`grbitScanMines`, four
bits); and button 13 by the same function, which lists the player's own sixteen
designs against `grbitScanShip`. Between them they fix both ends of the row.

The six views are a **radio group**, not toggles: `ExecuteButton` sets
`grbitScan = itb + (grbitScan & 0x3ff0)`, replacing the low four bits and
leaving every overlay alone. Pressing the view already showing does nothing.

## The pictures

`hdibToolbar` (id 178) is 432 by 23 — **eighteen cells of 24 by 23, one row**,
and every button's picture is used exactly once. `DrawBitmapButton`
(`1068:078c`) draws a 3-D frame, then blits `ibtn * 0x18` from it with a plain
`SRCCOPY`. A narrow button gets only the first **7** pixels of its cell, and a
pressed button has both frame and picture nudged a pixel down and right.

The sheet's background is keyed **magenta** (`FF00FF`, colour-table entry
253), and nothing in the blit is transparent: what makes it disappear is
`FGetSystemColors` (`1018:08d2`), which writes `COLOR_BTNFACE` straight into
that entry of the DIB's colour table when the system colours are read — and
entry 249 of the designer's plaque (id 449) with it. `Art::image` does the same with
the 3.1 face (`art::SYSTEM_COLOURED`, `Pack::bitmap_recoloured`).

## How a button is drawn

`DrawBitmapButton` (`1068:078c`) draws each one with eight `PatBlt`s and a
couple of fills, and the shape is worth having exactly because it is what makes
the row look like Windows 3.1 rather than like a modern toolbar.

The button is **28 pixels tall** — rows `y` to `y + 0x1b` — and as wide as
`DxOfBtn` says. Around it goes a **one-pixel ring**: lit along the top and the
left, shadowed along the bottom and the right, with the four corner pixels laid
in one at a time so the ring reads as rounded rather than square. Inside that
is a one-pixel face. When the button is down the lit and shadowed edges **swap
over**.

The three colours come from Windows: `GetSysColor(15)`, `(20)` and `(16)` —
`COLOR_BTNFACE`, `COLOR_BTNHIGHLIGHT`, `COLOR_BTNSHADOW`, kept in
`crButtonFace` and friends. The client uses the **3.1 defaults**: `C0C0C0`, `FFFFFF`, `808080`. The
same face fills the whole strip (`WM_ERASEBKGND`), and the largest window
layout draws a **black line down the strip's left edge**.

**`fDown` is a distance, not a flag.** It is 0, 1 or 2, and the picture is
blitted at `pt + (2 + fDown, 2 + fDown)`:

| `fDown` | what it means | what changes |
|---|---|---|
| 0 | up | the face runs two pixels wide down the inner bottom and right |
| 1 | latched — the view showing, or an overlay on | the bevel turns over, the picture moves a pixel, and the inner bottom and right keep a one-pixel face |
| 2 | held down under the pointer | another pixel again, and the bottom-right corner is lit back up |

`FIsButtonDown` (`1068:0c3a`) only ever answers 0 or 1: the second pixel comes
from the mouse being held. So a latched button and a pressed one look
**different**, which a single "is it on" flag cannot say.

## The coverage combo

An **editable** combo box of Windows 3.1 (`CBS_DROPDOWN`), not a plain list. The
game reads its text, takes the leading digits, insists that what follows is
either nothing or a `%`, and clamps the result to `2..=100`; anything else reads
as zero and clamps up to 2. The line of the list that goes with a percentage is
`(100 - pct) / 10`: the list runs from 100% down in tens, and is a line higher
than its ten lines.

The game itself does three things with it (`TerminateToolbarFocus`):

* **Enter** in the field takes the percentage that is written, writes it with its
  sign, and gives the keyboard back to the frame;
* **Escape** there gives up what is written for the percentage in force;
* **whenever the list closes** (`CBN_CLOSEUP`), however it closes, the game takes
  what is written, as Enter does. Escape closes the list too, and gives up.

A percentage other than the one in force turns the coverage on.

All else is the combo box's own. This is what 2.60i was seen to do:

* the press that gives the field the keyboard **selects all** of it and does no
  more. Further presses put the caret, dragging selects, and a double press
  selects a word with the spaces after it. The right button does nothing;
* **Up and Down work without the list**: they write the line above or below into
  the field, all of it selected. Page Up and Page Down write the first and the
  last line. Alt with Up or Down drops the list, and closes it again;
* after something was **written**, the first Up or Down takes the line that
  begins with it, so `5` gives 50%, or the first line when none does;
* as the **list drops**, by its button or by the keys, it shows the line that
  begins with what is written, and the field takes that line in full: `3`
  becomes 30%. When no line does, the list shows its first line as chosen and
  the field keeps its text;
* with the list dropped the arrows and the page keys do the same, and the field
  follows at once. Home, End, Left, Right and what is typed stay the field's,
  and so does a press there. Writing takes the bar off the list;
* a **press on a line** moves the bar with the pointer for as long as the button
  is held, and nowhere while the pointer is beside the lines. Letting go on a
  line takes it. Letting go beside them closes the list with the line it had
  before. The press that drops the list counts as well, once the pointer has
  been on the list: press the button, go to a line, let go. Letting go without
  that leaves the list open. The pointer alone, with no button down, moves
  nothing;
* a press of either button **beside the list** that takes the keyboard closes it
  (the map, the tiles, a button of the message pane), and the left one is for what
  lies there as well: a planet clicked on the map is selected. A press on the
  toolbar, the summary or the message's text takes the keyboard from nobody: it
  does what it does, and the list stays. The client puts the list away while that
  button is down. A press on the list's own button only closes it;
* a press elsewhere while the field has the keyboard, with the list up, takes
  the keyboard away and nothing else. **What was written stays in the field**,
  though the map goes on with the percentage as it was, until the field has the
  keyboard again and Enter takes what stands there or Escape gives it up;
* a text too long for the field moves **by whole letters**, as far as it takes to
  show the caret, and only letters that fit whole are drawn: five digits fit.
  Without the keyboard it shows from its start again;
* at the first and the last line Up and Down change nothing, and what is
  selected stays selected.

The manual explains what it is for (p. 5-13): the overlay is drawn as though
every scanner were only that effective, so a player can see how close a ship
with matching cloaking would get.

## The tooltips

`TbWndProc`'s `WM_MOUSEMOVE` arm calls `ShowTooltip(itb + 0x166, &rc)` with the
button's rectangle in screen coordinates, and `-3` — the combo — uses `0x178`.
So the nineteen strings are one **contiguous block in button order**, which is
an independent confirmation of the order the layout table gives:

| id | | id | |
|---|---|---|---|
| `0x166` | Normal View | `0x170` | Idle Fleets Filter |
| `0x167` | Surface Mineral View | `0x171` | Planet Names Overlay |
| `0x168` | Mineral Concentration View | `0x172` | Ship Design Filter |
| `0x169` | Planet Value View | `0x173` | Design Filter Menu |
| `0x16a` | Population View | `0x174` | Enemy Ship Class Filter |
| `0x16b` | No Player Info View | `0x175` | Enemy Class Filter Menu |
| `0x16c` | Add Way Points Mode | `0x176` | Zoom Menu |
| `0x16d` | Scanner Coverage Overlay | `0x177` | Ship Counts Overlay |
| `0x16e` | Mine Fields Overlay | `0x178` | Scanner Effective % |
| `0x16f` | Fleet Paths Overlay | | |

Note that they are **not** the names the manual uses — "Normal View" rather
than "Normal", "Mine Fields Overlay" rather than "Mine Fields" — so a button
has two names and the tooltip wants the game's.

**The timing is the interesting part**, and it is what makes a tooltip feel
like the program's own rather than the toolkit's:

* the pointer must rest for **700ms** before the first one appears —
  `SetTimer(0x39e, 700)`;
* but one that follows **within 400ms** of the last closing appears **at
  once** (`GetTickCount() <= vtickTooltipLast + 400`), so running along the row
  reads every button without waiting again;
* a 50ms timer watches the pointer: the tooltip goes when it leaves the
  button's rectangle, and in any case after **ten seconds**;
* any click takes it away, and so does a mouse move over the tooltip itself;
* while a button of the bar is **held** no tip shows, whatever the pointer
  passes: the bar follows the mouse itself then. Once the button is up, a tip
  begins for what the pointer is on, unless it is still where the bar last saw
  it move, as after a plain click;
* the tips go on showing while the list of percentages is dropped.

**The window**: `dxTip + 6` by `dyArial8 + 6`, so the text has a three-pixel
margin; filled with `hbrTooltip` — `HbrGet(0x9fffff)`, the pale yellow —
framed one pixel in `hbrWindowFrame`, and written in Arial 8 in `crWindowText`
with a transparent background. It is placed at the **pointer's x** and a line
and a half below it (`pt.y + dyArial8 * 3 / 2`), and pulled back to
`frame width - dxTip - 5` when it would otherwise run off the right edge.

## The state it starts in

`stars.ini` supplies the defaults, and `InitStuff` names them:

| setting | default |
|---------|---------|
| `grbitScan` | `0xe0` — the Normal view, with **scanner coverage, mine fields and fleet paths already on** |
| `grbitScanMines` | `0xf`, masked to four bits — every group shown |
| `vpctRadarView` | `100`, capped there |
| `grbitScanShip`, `grbitScanEShip` | `0` — both ship filters empty |

There is a sanity check beside them: if `grbitScan & 0xc00f` is more than 5 —
a view out of range, or one of the top two bits set — `grbitScan` and the
design filter are both cleared.

## The Mine Fields menu

Button 8 **does not toggle**; it opens a menu. Two commands, a rule, then a
tick for each of four groups — yours, friends', neutrals', enemies' — held in
`grbitScanMines`, a bit each. The overlay's own bit is `0x40`.

Three things about it differ from the two ship filters, and all three are the
sort of detail that is invisible until you look:

* **The overlay follows the filter exactly.** Unticking the last group turns
  the overlay **off**, and ticking one turns it on. The ship filters only ever
  switch themselves *on*; this one switches both ways.
* **Opening the menu with the overlay off empties the filter first.**
  `ExecuteButton` clears `grbitScanMines` before building the menu when
  `grbitScan & 0x40` is clear, so a player who turned the overlay off and comes
  back finds nothing ticked rather than their old choice.
* **The button shows pressed only when all four are shown.** A narrowed menu
  leaves it up, which is how the toolbar says the overlay is on but limited
  without opening anything.

There is no invert: this menu has two commands where the ship filters have
three.

The four groups are the ones the relations table gives — see
[`stars_core::relations::Party`] — and they are the same grouping the manual
gives the minefield colours by (p. 5-14): yours blue, friends yellow, enemies
and neutrals red. The map shares a colour between the last two; the menu keeps
them apart.

## The two ship filters

Buttons 12/13 and 14/15 are each a toggle with a menu hung off it, and the
thing to get right is that **they apply to different fleets**. `CShipsScanVis`
(`1058:4bf4`), which is what counts the ships the Ship Count overlay writes:

* the **Ship Design filter** (`0x200`, mask `grbitScanShip`) narrows only *this
  player's own* fleets, and picks by **design slot** — bit `n` is design `n`;
* the **Enemy Ship Class filter** (`0x800`, mask `grbitScanEShip`) narrows only
  *everybody else's*, and picks by the hull's **class**, which it reads from
  `(huldef.wFlags >> 10) & 0xf` — which the engine has as
  `Hull::category`;
* a fleet neither applies to is counted whole.

So the two never fight over the same fleet, and turning both on filters your
ships one way and theirs another at the same time.

The eight classes are Colony, Freighter, Scout, Warship, Utility, Bomber, Miner
and Fuel Transport, and every ship hull falls in one; see
[`stars_core::design::ShipClass`]. A **starbase** stores category 0, which
would read as a colony ship, so it is refused rather than misfiled.

Both menus open with the same three commands — all, invert, none — then a rule,
then the entries. The design menu lists only the slots that hold a design,
skipping any whose `fFree` bit is set, and **each entry keeps its own slot's
bit**: emptying a design does not renumber the others. Both menus are built
from the same three strings in the original, so the enemy one is headed "All
Designs" too.

One touch worth keeping: **ticking something while the overlay is off turns the
overlay on**, because there is no sense in choosing a design and seeing nothing
change. Unticking the last one does *not* turn it off again, and the "none"
command does not either — the original only ever switches it on.

## In the client

`crates/stars-client/src/main_window/toolbar.rs`, `toolbar/percent.rs` for the
coverage combo, and `win/menu.rs` for the menus.

Reproduced: everything above, compared with 2.60i: the row and its pictures, the
buttons up, latched and held, the list of percentages and what can be written
there, the four menus, the tooltips and their timing, and what is kept in
`STARS.INI` (see `scanner.md`).
