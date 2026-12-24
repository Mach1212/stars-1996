# The report windows

Four windows share one piece of code: **Planets**, **Fleets**, **Others'
Fleets** and **Battles**, listed together on the Report menu, all four
showing F3 — which is one key that walks round them rather than four
accelerators for one command; see `menus.md`. They are the same window with a different `irpt`, and all of it
lives in segment `0x1108`:

| routine | address | what it does |
|---------|---------|--------------|
| `ReportDlg` | `1108:0018` | the window: sizing, scrollbars, clicks |
| `DrawReport` | `1108:0bae` | the header row and the grid |
| `DrawReportItem` | `1108:3398` | one cell |
| `DxReportColHdr` | `1108:305e` | a column's header text and its width |
| `SortReportCache` | `1108:589c` | which rows, and in what order |
| `ICompReport` | `1108:5bb8` | the comparator |
| `ReportColumnPopup` | `1108:74d4` | the menu a header opens |
| `ExecuteReportClick` | `1108:7cd6` | what clicking a row does |

## The state each report keeps

`RPT` is `0x36` bytes, and the four live side by side at `1120:1494`
(`vrptPlanet`, `vrptFleet`, `vrptEFleet`, `vrptBattle`). Every one of them
starts out identical apart from `irpt` and the column count:

| field | offset | start | meaning |
|-------|--------|-------|---------|
| `grbitVisible` | `+0x00` | `0x0000ffff` | one bit per column, set when shown |
| `irpt` | `+0x04` | 0–3 | which report |
| `cFields` | `+0x06` | 15/12/12/15 | how many columns |
| `cFieldFirst` | `+0x08` | 1 | leftmost scrolled-to column |
| `icolSort` | `+0x0a` | 0 | the column sorted on |
| `fAscending` | `+0x0c` | 1 | direction |
| `irowFirst` | `+0x0e` | 0 | first row shown |
| `ptDlg` | `+0x10` | (-1,-1) | where the window was left |
| `ptSize` | `+0x14` | (600,400) | how big it was left |
| `rgbdx[16]` | `+0x1a` | 0 | each column's width, in **half** pixels |
| `cRows` / `cRowsVis` | `+0x2a` | 0 | rows held, rows that fit |
| `iSubsort` | `+0x2e` | 0 | which mineral, for the columns that ask |

`vprptCur` points at whichever is open, and is null when none is — which is
how the tutorial asks "is a report up?".

## The columns

Headers come from four runs of consecutive strings, `iCol` added to the
first: `idsPlanetName` (`0x459`), `idsFleetName` (`0x472`), `idsFleetName2`
(`0x47e`) and `idsLocation4` (`0x48a`).

**Planets** (15): Planet Name, Starbase, Population, Cap, Value, Production,
Mine, Fact, Defense, Minerals, Mining Rate, Min Conc, Resources, Driver Dest,
Routing Dest.

**Fleets** (12): Fleet Name, ID, Location, Destination, ETA, Task, Fuel,
Cargo, Composition, Cloak, Battle Plan, Mass.

**Others' Fleets** (12): Fleet Name, ID, Location, Warp, Mass, Composition,
\# of Ships, Unarmed, Scout, Warship, Bomber, Utility.

**Battles** (15): Location, SB, Sides, Units, Ours, Theirs, Unarmed, Scout,
Warship, Bomber, Utility, Our Dead, Their Dead, Ours Left, Theirs Left.

The five class columns count hulls by the category in `HULDEF+0x7b`:
Scout is 2, Warship 3, Utility 4, Bomber 5, and **Unarmed** is everything
else — colony ships, freighters, miners and tankers together. Battles count
through `CBattleUnits`, whose `grbitBU` is a bitmask: bit 0 our tokens, bit 1
theirs, bit 2 include starbases, and bits 3–7 the five classes. So `0xff` is
Units, `0xfd` Ours, `0xfe` Theirs, and `5` and `6` — bit 2 with no class bit,
which only a starbase can satisfy — are what the **SB** column asks to decide
whether the base there was ours (`O`) or theirs (`T`).

### Widths

`DxReportColHdr` measures the header in the dialog font and then widens it by
a rule per column — twice the text for a planet name, four and a half times
for a fleet's Task, at least fifteen digit-widths for a planet's Starbase —
and rounds the answer up to an even number of pixels, which is why `rgbdx`
can store it in a byte. Nothing here is a stored constant; every width is
computed from the text on the day.

## The sort

### You do not click a header to sort

`ReportDlg` sends `WM_LBUTTONDOWN`, `WM_LBUTTONDBLCLK` and `WM_RBUTTONDOWN`
to the same place. A click **anywhere in the header row** opens a menu, and
the sort is an item on it. The button only decides which one
`TrackPopupMenu` is told to watch for.

The menu, for an ordinary column:

```
Sort by Population
Reverse Sort by Population
────────────────
Hide the Population column
────────────────
Show the Fact column          ← one per hidden column
```

Column 0 is the exception: it is the column that never scrolls off, and it
cannot be hidden. The original writes its Hide item anyway and then lets the
first Show item overwrite it — the entry is built and thrown away, which is
worth knowing only because it explains why the code looks the way it does.
When nothing is hidden the trailing separator goes too.

### Four columns sort by a chosen mineral

The planets' **Minerals**, **Mining Rate** and **Min Conc**, and the fleets'
**Cargo**, open onto a submenu instead:

```
Sort by Min Conc  ▸  Ironium
                     Boranium
                     Germanium
                     ────────────────
                     Weighted Average
Reverse Sort by Min Conc  ▸  (the same four)
```

The names come from a table of `char *` at `1120:04cc` — Ironium, Boranium,
Germanium, Colonists, Fuel — of which the planets' columns take three and the
fleets' Cargo takes four. The last item is `idsWeightedAverage` (`0x55f`) and
sets `iSubsort` past the end of the list, which every comparator reads as
"all of them": for Min Conc that is genuinely an average of a sort, for the
other three a plain sum.

`ReportColumnPopup` hands `PopupMenu` a flat array with two markers in it — a
null entry opens a submenu whose title is the entry after it and whose
contents run to the next null, and `"\xff"` is a separator — and then works
out what was chosen from the **flat index** rather than from any record of
what it built:

```c
iSubsort  = (iSel - 2) % (5 + 3 + (irpt == 1));
if (iSubsort > 3 + (irpt == 1)) iSubsort = 3 + (irpt == 1);
fAscending = iSel < 7;
```

### A bug of the original's

`fAscending = iSel < 7` is right for a three-mineral submenu, where Weighted
Average sits at index 6 and the reverse submenu starts at 8. The fleets'
Cargo column has a fourth name in it, which pushes Weighted Average to index
7 — and the direction test does not follow it. **Sort by Cargo → Weighted
Average sorts descending**, from either submenu. The client does the same.

### The previous column breaks ties

This is the part worth knowing. Sorting does not simply forget what you
sorted by last:

```c
vicolSortPrev  = vprptCur->icolSort;
viSubsortPrev  = vprptCur->iSubsort;
vfAscendingPrev = vprptCur->fAscending;
vprptCur->icolSort = icol;
```

and `ICompReport` ends every comparison with

```c
if (order != 0 || second_pass || (col == vicolSortPrev && sub == viSubsortPrev)
    || vicolSortPrev < 0)
    return order;
col = vicolSortPrev; sub = viSubsortPrev; asc = vfAscendingPrev; second_pass = 1;
```

So sorting by population and then by name leaves equally-named planets in
population order — and the second pass uses the **previous** direction, not
the current one. `vicolSortPrev` starts negative, which is how the very first
sort knows it has nothing to fall back on.

Those three are **globals, not `RPT` fields**. Sorting one report pushes its
column down into the memory the other three will tie-break against. Sort the
planets by population, open the fleets report, sort it by name, and equally
named fleets come out in the order the planets' population sort left in the
globals — which is meaningless, and is what the original does.

`SortReportCache` saves the previous sort too, but only when the column
actually changes. In practice that branch never fires: the menu has already
written `icolSort` by the time it calls, and opening a window re-sorts on the
column it stored.

### What gets sorted

`SortReportCache` builds an array of indices and `qsort`s that, leaving the
objects alone:

| report | rows |
|--------|------|
| Planets | your own planets — `iPlayer == idPlayer` **and** full detail |
| Fleets | fleets you own |
| Others' Fleets | fleets you do not, stopping at `0x3fb` |
| Battles | every recording in the file |

The first two arrays serve more than their reports: Prev and Next in the
command pane and in the production dialog go through them
(`SelectAdjPlanet`, `SelectAdjFleet`), whether the report is open or not.

The last two share one index array (`vlprgidMisc`), so opening either
invalidates the other's cache. The original uses `qsort`, so two rows that even the
tie-break cannot separate come out as its partitioning leaves them.

## Scrolling

Neither bar scrolls by pixels. The vertical one counts **rows** and the
horizontal one counts **columns**, and column 0 is outside both: it never
scrolls away, and the horizontal bar does not even start until past it.

`ReportDlg`'s `WM_SIZE` says how many rows fit —
`(client height - 0x24) / (dyArial8 + 4)` — and `WM_VSCROLL` moves by one
row a line and by `cRowsVis - 1` a page. `WM_HSCROLL` moves by one column
a line and by **three** a page, and turns its position back into a first
column by walking up from column 1, stepping over hidden columns for
nothing and spending one step on each visible one.

`SetHScrollBar` (`1108:7b6c`) works out the range. It walks from the last
column **back** to column 1, taking each visible column's width off the
room left once the name column and the vertical scrollbar have had theirs;
every column that takes the remainder below zero is one more the bar has to
reach. With nothing left over the bar is hidden and `cFieldFirst` goes back
to 1.

Both bars are placed against the grid rather than the window: the vertical
one runs beside the rows only, from `dyArial8 + 6` down, and the horizontal
one sits under the last row, starting at the name column's right edge and
stopping short of the vertical one.

### A second off-by-one

That walk reads the visibility bit of the column **above** the one it is
measuring. `grbit` starts at `1 << cFields` — one past the last column —
and shifts right once a turn, while the width subtracted is the column
below it. With every column shown this cannot be told apart, because
`grbitVisible` starts with all sixteen bits set and the phantom bit is set
too. Hide one column and the column to its **left** is the one left out of
the measurement, so the bar's range comes out one short.

## What survives a restart

`ReadIniSettings` (`1000:1db3`) and `WriteIniSettings` (`1020:7a76`) keep
three things per report in `stars.ini`, two of them in `[Misc]` and one in
`[Windows]`:

| key | holds |
|-----|-------|
| `ReportPlanFld` | `grbitVisible`, the **low word** only |
| `ReportPlanSort` | `icolSort` in the low byte, `fAscending` in bit 8 |
| `ReportPlanWin` | the window's rectangle |

and the same three for `ReportFleet…`, `ReportEFleet…` and `ReportBtl…` —
except that the third report's sort key is spelled **`ReportEFltSort`**,
not `ReportEFleetSort` as the pattern would have it. Spelling it the
obvious way loses that report's sort in silence.

Two things are **not** kept. `iSubsort` is not written, so a report left
sorted on germanium comes back sorted on ironium. And `cFieldFirst` is not
either, so the horizontal scroll starts again at the first column.

A rectangle is seventeen characters — `%c%04d%04d%04d%04d` — one letter for
the window state (`M`, `R` or `I`) and four fixed four-character fields. A
`-` anywhere in a field makes that field negative. Anything of a different
length, or with an unknown letter or a stray character in it, is not a
rectangle and the window falls back to its built-in place. The report
windows are always written with `M`, whatever they actually were, and only
the frame's letter is ever read back.

**The last two fields do not always mean the same thing.** For a report
window they are a right and a bottom, which `ReadIniSettings` subtracts to
get `ptSize`. For the frame's own `Main` they are a **width and a height** —
`GetWindowRc` (`1000:0fd0`) takes `GetWindowPlacement`'s restored rectangle
and subtracts before writing, and `InitInstance` passes the four straight to
`CreateWindow` as `x, y, nWidth, nHeight`. One reader, two writers, and
nothing in the format to tell them apart.

A report is a **window over the map**: `ReportDlg` `CreateWindow`s one, sizes it
from `ptSize`, places it with `StickyDlgPos` and leaves the scanner drawing behind
it.

`StickyDlgPos` (`1040:…`) stores the top-left on the way out and puts the
window back on the way in, pulling it on-screen again if the screen has
since got smaller. **`(-1, -1)` means "centre it"** — the one value it
treats specially, and the one all four `RPT` blocks start at, beside a size
of 600 by 400. `WM_GETMINMAXINFO` will not let one get smaller than
300 by 220.

### The frame

The window is created with a caption, a system menu, a sizing frame and both buttons
at the right of its title (`mdi.c`), and Windows 3.1 does the rest. Made as large as
it gets it covers the whole screen, the main window's title and menu too: its frame
then lies off the screen, so that the title begins in the top row and nothing is drawn
around what is inside. The button at the right then shows two arrows, up over down,
and puts the window back. A second click on the title does the same either way, and
the title no longer moves the window. A button of the title looks pressed only while
the pointer is on it: flat, dark along its top and left, with what it shows a pixel
further right and two lower. The button with the arrow down makes an icon of the
window at the lower left of the screen, which a second click opens again.

The icon is what Stars! paints for it: the window itself, 36 pixels square, with the start
of the first header cell and of the column's name in it (*Planet*, *Fleet*, *Locati*).
Windows puts the first icon 21 pixels in from the left and 72 above the foot of the
screen, the next one 75 further right, and writes the window's title under it in Helv 8,
wrapped to 75 pixels, on the desktop's gray, or on the colour of an active title while
the icon is the window in use. The held mouse moves the icon anywhere. A click on it opens its system menu (Restore, Move,
Maximize and Close enabled; Size and Minimize gray); a double click opens the window.
F3 opens it too, turned to the next report.

The system menu behind the box at the left of the title, by a click or Alt+Space, is
Windows': Restore (gray until the window is as large as it gets), Move, Size, Minimize,
Maximize, Close (Alt+F4) and Switch To... (Ctrl+Esc). Move and Size take the arrow keys,
nine pixels a step, with a dotted outline of the frame, Enter to settle and Escape to
leave it; the first arrow of Size picks the side. A double click on the box closes the
window. In a window with a menu bar the box belongs to the round of the arrows, to the
left of the first title and the right of the last, and Space opens it from a title; in a
dialog or a report F10 or Alt takes it in hand. After Move and a key
the middle of the title follows the pointer, and after Size the side the arrow chose;
before any key the pointer moves nothing. The client has all of this but Switch To..., which stays gray as there is no
other program.

The client keeps the same settings under the same names. It also keeps what the
original forgets, under names of its own: the mineral of the sort, the first column
and the first row shown (`ReportPlanSub`, `ReportPlanFirst`, `ReportPlanRow`), and the sort before
(`ReportSortPrev`).

## Clicking a row

`ExecuteReportClick` selects the object the row is about — the same
selection a click on the map makes, so the panes follow — and then, for
about half the columns, does what clicking that same figure in a pane does.
The two are not alternatives: opening the production queue also leaves the
planet selected.

| report | column | what else |
|--------|--------|-----------|
| Planets | Planet Name | the starbase pop-up, but only for a click in the eight pixels at the right where the bars are drawn |
| Planets | Starbase | the starbase pop-up |
| Planets | Population, Value | the population pop-up |
| Planets | Production | opens the production queue (`ChangeProduction`) |
| Planets | Mine, Fact | the industry pop-up, mines or factories |
| Planets | Defense | the component pop-up for the best defence the race can build |
| Planets | Minerals, Mining Rate, Min Conc | the mineral pop-up, for **whichever third of the cell** was clicked |
| Planets | Resources | the resources pop-up |
| Fleets | Destination, ETA, Task | takes hold of waypoint 1 — but only when the fleet is going somewhere (`FDestIsWP0`) |
| Fleets | Fuel, Cargo | opens the cargo transfer dialog |
| Fleets | Composition | the fleet pop-up |
| Others' Fleets | any | selects it, and moves the map no further than it takes to show it |
| Battles | any | moves the selection to where the battle was; a **second** click opens the VCR |

Two guards. A planets report **refuses the whole click**, selection
included, while the production queue is up — `MessageBeep` and nothing else
— and a fleets report does the same while a transfer dialog is up.

### As 2.60i does it on the screen

* **The press does it**, of either button of the mouse: a pop-up stands with its lower
  right corner at the pointer for as long as the button is held, and a dialog opens
  while the button is still down.
* The dot of a starbase is taken for the **last eight pixels of the name's column**.
* The dialogs are the **main window's**, as if a tile had opened them, so the report
  goes on being used beside them. Only the guards above stop it, each its own report:
  a fleet's row works while the production queue is up, and its Fuel and Cargo open
  the transfer dialog **over** the queue; a planet's row works while cargo is moved,
  and its Production opens the queue over that. When one of them closes, the Battle VCR
  among them, the main window is in use and not the report.
* The right button on a window's title does nothing, not even bring the window to the front;
  on a border it does.
* A press on the black line around a list in a tile leaves the report in use in 2.60i. Here it
  goes to the main window, as one on the list does.
* A report in use beside a dialog hears no keys: Escape and F3 leave it open.
* With no dialog open, a report in use still leaves the main window its accelerators
  and the keys `FHandleKey` and `FHandleChar` read before any window does: the function
  keys, Escape, the digits, `,` `.` `[` `]`, the arrows, Home, End, Backspace, Delete,
  `+`, `-` and `V`. Enter is not among them, and Alt with a letter opens no
  menu of the main window. The letters of the tiles, `Q` for the queue among them, do nothing
  until the main window is in use again.

Two things go wrong when one dialog lies on the other. The queue's dialog never
remembers which planet it is about: `FinishProduction` writes to `sel.pl`, so a queue
that is accepted after a fleet's row was pressed goes to **the planet that fleet is
at**, and the planet in the dialog's title keeps its old one. And when the upper
dialog closes, Windows gives the main window back to the player, which can then be
used though the lower dialog is still open.

While the Others' Fleets report is open, `]` and `[` do the same with the fleet
below and above the row chosen last, whichever window is in use, and past either
end with the one at the other. The first `]` takes the first row. The row chosen
last is not forgotten when the report closes.

Which third of a mineral cell was clicked is worked out as
`for (i = 1; i < 4 && i * dx / 3 <= x; i++)`, then `i - 1`: thirds of the
column's width, left to right, ironium first.

### The pop-ups

The **mineral** pop-up is one that `DrawPopup` builds inline rather than through a
helper:

```
        Ironium
   On Surface: 1234kT
   Mineral Concentration: 45 (30)
   Mining Rate: 12kT/yr
```

Each row reads `Unknown` instead of a figure when there is no figure: no surface
total for a planet nobody has landed on, no concentration for one nobody has
scanned. The rate row is then left out rather than filled in. The note after the
concentration is a home world's: `(30)` while it is below thirty, because a home
world mines as if it were thirty (`MANUAL.PDF` p. 6-5), and `(HW)` above.

**In 2.60i the report forgets to say whether the planet is a home world.** The
pop-ups share one block of data, `GlobalPD`, and `DrawPopup` writes the note when
either of the two words at `+6` and `+8` of it is not nought. The tiles and the
summary pane set them from the planet; `ExecuteReportClick` leaves them as the
pop-up shown before left them (the release the decompiled sources are of sets them).
So the report marks **any** planet a home world after most other pop-ups, and none
after a mineral's pop-up of a tile on a planet that is no home world. What each kind
leaves in the two words:

| pop-up | `+6` | `+8` |
|--------|------|------|
| a mineral, from a tile or the summary pane | the home world's flag; `-1` for a planet not scanned | `0`; `-1` |
| mines or factories | how many there are | how many can be worked |
| resources | what research leaves | as it was |
| a part | where its data is, never nought | the same |
| a design | whether damage is told of | whether the counts are left out (another player's) |
| a hull of the Technology Browser | `0` | as it was |
| a fleet's ships | whether damage is told of (the player's own) | how wide the column of damage is, nought without any |
| a fleet's ships, from the map's status line | as it was | the same width, measured only when `+6` was left set |
| gravity, temperature or radiation | the planet's value, `-1` unknown | the least it can be made, `-1` when it cannot |
| the people of a planet, an owner, a text, the transport orders | as it was | as it was |

Three more are **sentences** rather than tables. `PtDisplayFactoryMineInfo`,
`PtDisplayResourceInfo` and `PtDisplayPlanetPopInfo` each stream a dozen string
fragments together in alternating faces, picking between them on who owns the
planet, whether it is worth anything, and whether there is room to grow. The
resources sentence **stops early** when nothing is allocated to research, rather than
saying so twice, and a hostile world's kill rate is printed in **tenths** of a
percent.

`grPopupShdef` is a design drawn with the designer's own panel, `DrawSlotDlg` and
`DrawBuildSelHull`. Its window is sized from a formula, `dyArial8 * 7 + 0x13a` tall.

`Popup` (`10c0:0c7c`) sizes the panel pop-ups by **running the drawing routine with
`fPrint = 0`** and taking the point it returns.

### The VCR

Two details of `ExecuteReportClick` go with the Battles report. A row moves the
selection to where the battle happened and **returns**; only a click that finds the
selection already there falls through to `BattleVCR`. That call is guarded by
`hwndVCRDlg == 0`, so a recording that plays is never swapped for another. A battle in
deep space has no planet to select, so it opens at once.

## In the client

`crates/stars-client/src/reports/`: `mod.rs` is the window with its bars, its menus
and the sort, `columns.rs` what the four have in common, and `planets.rs`,
`fleets.rs`, `others.rs` and `battles.rs` the cells and sort keys of each. The sort
goes by a key for every cell rather than by a comparison for every column.

The composition and the classes of others' fleets come from the designs the player
has seen (`Game::designs_seen`).

A press on a row does what the table above says, with the pop-ups of the tiles and of
the summary pane (`planet-pane.md`, `fleet-pane.md`, `mine-survey-pane.md`). The two
dialogs are opened by the tiles for what the press took command of, as their own
buttons open them: the report leaves word in the view (`View::wanted`) and wakes the
main window. The pop-ups keep what they leave in the two words (`World::note_left`),
and the report's pop-up of a mineral marks a home world by that.

What differs from 2.60i:

* The queue's dialog writes to the planet in its title, whatever was pressed since.
* When the upper of two dialogs closes, the main window stays out of use until the
  lower one closes too.
* Switch To... of the system menu is gray: there is no other program.
* The pointer does not change to Windows' arrows while a window is moved or sized by
  the keys.

## What the tutorial asks of it

Three pages watch the sort, and they watch different amounts of it. The
arms sit behind two latch bits — bit 9 and bit 10 of the tutor's flag word —
which are what stops a page asking twice.

| page | text | the arm |
|------|------|---------|
| 46 | "Click on the title of the Value column and Sort by Value" | latches as soon as **any** report is open; `icolSort == 4` only chooses the paragraph |
| 55 | "Reverse Sort by Mineral Concentration - Weighted Average" | latches on `icolSort == 0xb && !fAscending && iSubsort == 3` |
| 59 | "Open the Planet Summary Report and sort by Population" | latches on `icolSort == 2` |

None of them asks **which** report is open: the arms test `vprptCur` for a
null and read `icolSort` off whatever it points at.
