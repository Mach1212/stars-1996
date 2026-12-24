# The menu bar

There is exactly one menu resource, `0x6d4`, and it holds the whole bar: six
menus, in this order. Ids are the `WM_COMMAND` values, and the accelerator is
part of the item's own text after a tab — **text, not a binding**: the
accelerator table is separate, and at least one key (F3) has an id that is on
no menu at all.

The resource is only half the story. `InitializeMenu` (`1020:5560`), the
`WM_INITMENU` handler, decides every frame what is greyed, what is ticked,
and what the File menu's tail holds; that is written up under each menu
below and gathered in [What the handler decides](#what-the-handler-decides).

## `&File`

| id | item |
|----|------|
| `0xed8` | `&New...\tCtrl+N` |
| `0x081` | `Custom &Race Wizard...` |
| `0xed9` | `&Open...\tCtrl+O` |
| `0x071` | `&Close` |
| `0xeda` | `&Save\tCtrl+S` |
| `0xedb` | `Save &And Submit\tCtrl+A` |
| | — |
| `0x0d5` | `&Print Map` |
| | — |
| `0xee2` | `E&xit` |

`InitializeMenu` rebuilds the tail of this menu every time it opens: it
deletes ids `0x10cc`–`0x10d4` and reinserts up to **nine most recently used
files** from `vrgszMRU`, each captioned `&1 ` and the whole path — not the
file's name alone — and inserted by position at index 9, which puts them
between the last separator and `E&xit`.

The list lives in `stars.ini`, which `ReadIniSettings` (`1000:1db3`) reads
at startup:

```ini
[Files]
File1=C:\STARS\GAME.M1
File2=...
```

Three rules come out of that routine and out of `FLoadGame` (`1070:303d`),
which is what promotes an entry:

* a value of **fewer than four characters is no entry** and is thrown away;
* after reading, the slots are **compacted**, so a missing `File3` does not
  strand `File4`;
* promotion compares **case-insensitively** (`_fstricmp`) and
  short-circuits — a game already at the front is not promoted and nothing
  moves, which is also what decides whether the file needs writing again.

`File1` does double duty: `ReadIniSettings` copies it into `szBase` and sets
the startup-file bit, so a launch with nothing else to go on **reopens the
game last played**.

## `&View`

Its own spec: `view-menu.md`.

## `&Turn`

| id | item |
|----|------|
| `0x06a` | `&Wait for New` |
| `0x069` | `&Generate\tF9` |

Two items, and the tutorial names the menu by name: *"For a change of pace,
instead of hitting F9, select Generate from the Turn menu."*

`&Generate` is greyed only when no game is open. `&Wait for New` is greyed
then too, and in a **single-player** game, where there is nobody to wait
for.

**Several years in a row** have no item, only keys (accelerator table 116): **F12**
generates 10, **Ctrl+F12** 100 and **Shift+F12** 1,000 (`4:31f0` in 2.60i), after *"Are
you sure you want to force generate %d turns in a row?"*. Holding down Shift and Ctrl
together ends the run after the year in hand (`4:34cf`; the Player's Guide says that one of
them is enough, which is wrong). Only a single-player game can do it; in
any other the keys do what `&Generate` does. Nobody plays the years in between, so the
new turn opens with the note on how many years were read (`message-pane.md`).

**Stars! Progress** (dialog 393) is on the screen meanwhile, in the middle, with
`Generating data for the Year %d` and a gauge of blue blocks, each a pixel short of a
square. Its frame has no box for a menu, and the player cannot close it. The tutorial,
whose years are made already, lets the gauge fill for half a second.

What `&Wait for New` does (`CommandHandler`, `1020:2f7a`, the `0x6a` arm):
if the player's `.mN` on disk already carries a later year (`FNewTurnAvail`)
the new turn is opened — after an OK/Cancel word when the open one has
unsaved changes, which cannot be turned in — and otherwise the orders are
written **submitted** (`gd.fSubmit`) with the history beside them, the
frame's caption becomes *waiting for the new turn*, and a ten-second timer
(`uTimerId`, `HostTimerProc`) asks `FNewTurnAvail` until the turn appears
and is opened.

## `&Commands`

| id | item |
|----|------|
| `0x07d` | `&Ship Design...\tF4` |
| `0x07e` | `&Research...\tF5` |
| `0x7dc` | `&Battle Plans...\tF6` |
| `0x7de` | `&Player Relations...\tF7` |
| | — |
| `0x10e` | `&Change Password...` |

Five items and one rule. The production queue is **not** here: it is reached
from the planet tile's Change button and from the `q` key.

Two of the five are greyed in a single-player game. `&Player Relations...`
goes dead outright. `&Change Password...` goes dead only while there is no
password set — a lone player can still take one **off**, so the item stays
alive while `lSaltCur` is non-zero.

## `&Report`

| id | item |
|----|------|
| `0x8fd` | `&Planets...\tF3` |
| `0x8ff` | `&Fleets...\tF3` |
| `0x900` | `&Others' Fleets...\tF3` |
| | — |
| `0x901` | `&Battles...\tF3` |
| | — |
| `0x05f` | `&Score...\tF10` |
| | — |
| | `&Dump to Text File` ▸ `0x055` `&Universe Definition`, `0x054` `&Planet Information`, `0x053` `&Fleet Information` |

**All four show F3, and none of them is the F3 accelerator.** The text after
the tab is drawn, not bound. The key has an id of its own — `0x8fe`, which
appears on no menu — and `CommandHandler` (`1020:448f`) turns it into one of
the four by asking what is open:

```c
if (hwndReportDlg == 0)            wParam = 0x8fd;  /* Planets */
else if (vprptCur == &vrptPlanet)  wParam = 0x8ff;  /* Fleets */
else if (vprptCur == &vrptFleet)   wParam = 0x900;  /* Others' Fleets */
else                               wParam = 0x901;  /* Battles */
```

and the open path then **closes** Battles rather than reopening it
(`1020:4727`). So F3 walks round: nothing, planets, your fleets, everybody
else's, battles, nothing again. Esc closes whichever is up.

Two more things the handler does. The item of the report that is open
carries a **check mark** — `CheckMenuItem(..., MF_CHECKED)` on the way in,
and `ReportDlg`'s `WM_DESTROY` takes it off again. And **Battles is the only
one of the four that toggles**: choosing any other while it is already open
closes and reopens it, but choosing Battles while Battles is up just closes
it, which is the same test the F3 cycle leans on.

## What the handler decides

`InitializeMenu` runs on `WM_INITMENU`, so all of this is decided as the menu
drops rather than stored anywhere.

| item | greyed when |
|------|-------------|
| `&Generate` (`0x69`) | no game |
| `&Wait for New` (`0x6a`) | no game, or single-player |
| `&Player Relations...` (`0x7de`) | no game, or single-player |
| `Save &And Submit` (`0xedb`) | no game, or single-player |
| `&Change Password...` (`0x10e`) | no game, or single-player **with no password set** |

Single-player is bit 2 of the `GAME` flag word at `+0x10` — the same word
whose other bits the tutorial's world sets (see `tutorial.md`).

Ticked, rather than greyed:

| item | ticked when |
|------|-------------|
| `Toolbar` (`0xb3`) | the toolbar is showing |
| `Player Colors` (`0x98d`) | `grbitScan & 0x2000` |
| `Zoom` ▸ one of nine | by **position**, `iScanZoom + 4` |
| `Window Layout` ▸ one of three | by position, `iWindowLayout` |
| the open report | see `&Report` above |

And the whole **`&View` menu is greyed** — by position on the bar, not by id
— while there is no scanner window. With one, every item of the Zoom submenu
is re-enabled on the way past.

## How a menu follows the mouse

These are the menus of Windows 3.1, and those that pop up beside a button or on
the map are too (`TrackPopupMenu`). Later versions differ in most of this:

* the lines follow the pointer **only while a button is held**. With a menu open
  and no button down, moving the mouse changes nothing, on the bar's titles
  neither;
* **pressing** a title opens its menu with no line chosen. Letting go there leaves
  it open and goes to the **first line**, as a key does that opens a menu.
  Pressing the same title again and letting go closes it;
* with the button held, going to another title opens that menu;
* letting go on a line chooses it, and letting go anywhere else closes the menu;
* a press beside an open menu closes it and is **for what lies there** as well: a
  planet clicked on the map while a menu is open is selected by that click;
* a pale grey line lies outside the black frame at the right and below. It begins
  a pixel further down and to the right than the frame.

`crates/stars-client/src/win/menu.rs` works the same way.

## `&Help`

| id | item |
|----|------|
| `0x9c2` | `&Introduction` |
| `0x101` | `&Player's Guide\tF1` |
| | — |
| `0x100` | `Technology &Browser\tF2` |
| `0x9c5` | `&Tutorial` |
| | — |
| `0x063` | `&About Stars!...` |

`&Tutorial` is how the tutorial is started, which string `0x51a` says out
loud: *"To make the tutorial reappear complete your task or choose Tutorial
from the Help menu."*

## What the settings keep

The original writes `stars.ini` into the Windows directory. The client keeps the
same names and values in its settings (`Settings` in
`crates/stars-client/src/world.rs`), which the browser stores between visits.

* The recently used files, under `File1` to `File9`, with the promotion above.
* Each report's columns, sort and window, written up in `reports.md`.
* The scanner: its view and overlays, both ship filters, the minefield filter, the
  coverage percentage, the zoom, the toolbar and the window layout, written up in
  `scanner.md`.
* The four zip orders and the five production templates. They share one section,
  `[ZipOrders]`, with the orders under `ZipOrders1` to `ZipOrders4` and the
  templates under `ZipOrdersP1` to `ZipOrdersP5`, and both are nibble-coded into the
  letters `a` to `p`; see `tutorial.md` and `production.md`.
* `MineralScale`, and `PlanetTiles` and `ShipTiles`, the arrangement of the tiles;
  see `planet-pane.md`.

The original also keeps the frame window's own place, `[Windows] Main`, whose last
two fields are a **width and a height** rather than the far corner the report
windows store there; see `reports.md`. With no readable value the frame comes up
maximised, which is the one default `GetIniWinRc` gives only to that key, and a
window left **minimised** comes back maximised too, because `InitInstance` asks for
`SW_SHOWMAXIMIZED` on either bit. What goes out is the **restored** rectangle, which
`GetWindowPlacement` hands over. In the client the main window always fills the
screen, so there is nothing to keep.

The **last selection and message** are kept as well, under three more `[Windows]`
keys and one in `[Files]`.

`Selection` is `%c%c%d`: a letter for the kind — `N` nothing, `P` a planet,
`S` a ship, `E` a space object — then the player as a letter counting from
**`B`**, then the id. Fewer than three characters, or a player letter
outside `B`–`Q`, throws the whole thing away.

`RestoreSelection` (`1020:2708`) then decides what to do with it, and the
gates are the interesting part:

* nothing is restored at all unless **the player and the game id both
  match** — `GameID`, stored as lowercase hex;
* a fleet that has gone falls back to the **home world**, and so does a
  planet that has gone *or is no longer yours*;
* if even that is no use, it goes looking for something;
* a stored `E` is neither of the two kinds the routine tests for, so it
  falls through to the block at the end and is read as a **planet** id;
* and the message comes back only when the **turn matches too**
  (`[Files] Turn`), so a newer year starts at the first message. The stored
  number is one-based, which is how `0` means nothing was stored.

The client keeps all of it, and falls back to the home world.

The **four typefaces** come from `[Fonts]`, under `Arial`, `ArialBold`,
`ArialItalic` and `ArialBoldItalic`. `FCreateFonts` (`1000:0a90`) fills any
empty slot from its built-in names — `Arial`, `Arial Bold`, `Arial Italic`,
`Arial Bold Italic` — and then makes nine fonts out of the four: 6, 7 and
8 point from the first, 8 point from all four, 10 point from the first two,
and one more from the **bold** face with `lfEscapement` `0xc4e`, which is
315° and is the angle the filtered-message watermark is written at. The
four `dyArial*` line heights every dialog is laid out against are measured
off those.

The section is **read and never written**. `WriteIniSettings` has no `[Fonts]` in it
at all, so it is a preference edited by hand. A name has to be more than four
characters and fewer than thirty-two, or the slot keeps its default.

The client does not read it. It has fonts of its own, with the widths of the
original's letters (`crates/stars-client/src/gfx/font.rs`).

The map is on no menu: Escape closes the report that covers it.

## In the client

`crates/stars-client/src/main_window/mod.rs` does what the menu says, and
`main_window/circle.rs` the part that has to do with files: new, open, close, save,
generate. The menus are read from the original's resource, so they have its items,
separators and marks.

The menus answer as Windows 3.1's do (`win/menu.rs`), seen in a pod:

* A title and a line answer to the mouse from the pixel after their first to the one after their
  last, to the right and down. A line takes no notice of the frame below it or at its left.
* Only the left button is for a menu. While one is open, or a title is lit, the right button does
  nothing at all, and neither does a letter with Ctrl.
* A second click on the title closes the menu, a double click leaves it open. F10 closes it as Alt
  does.
* A pop-up menu takes the line under the pointer as it opens, before the mouse moves. One that a
  key opened has its first line in hand, and the pointer nothing until a button goes down. The
  scale of the minerals is such a menu too: the left button opens a menu that is for the right.
* The right button does nothing to a menu that the left one or a key opened.
* A menu that has no room at the right of its place opens to the left of it.

What is gray follows the table above (`gray_menu`). What differs:

* **Generate** hands the turn in and generates the year in a single-player game. In a
  game with others it only hands the turn in, as **Wait for New** does.
* **Wait for New** does not watch for the next turn in a game of files.
* The gauge of **Stars! Progress** goes by the years of a run, not by the steps of each
  year, which take a moment. It fills for a quarter of a second at least, to be seen.
* **Close** and **Exit** both ask whether to save, and then go to the title screen,
  as there is nothing to quit to in a browser. Close of the main window's system menu,
  Alt+F4 and a double click on its box are Exit. Restore and Minimize of that menu are
  enabled, as in the original, and do nothing: the main window fills the screen and
  there is no desktop behind it.
* **Print Map** gives a PDF (`print-map.md`), and **Dump to Text File** gives the
  three text files (`dump.md`), as downloads.

## Save, and Save And Submit

`&Save` (`0xeda`, Ctrl+S) and `Save &And Submit` (`0xedb`, Ctrl+A; the
accelerator arrives as `0x428` and is turned into `0xedb` at
`1020:4d98`) share one arm of `CommandHandler` (`1020:53a0`). With no
scanner window it complains that no game is loaded; a host session
(`idPlayer == -1`) writes the host file instead. Otherwise it first asks
`FNewTurnAvail`: a newer turn on disk means what is open is stale, and
it says so — `idsNewTurnAvailable`, or `idsSorryTurnHasAlreadyGenerated`
with OK/Cancel when there are unsaved changes — and loads the new turn
rather than saving. Failing that it sets **`gd.fSubmit` to whether the
item was Save And Submit**, writes the log (`FWriteLogFile`) and the
history (`FWriteHistFile`), and marks the game clean.

`gd.fSubmit` is the whole difference between the two: `WriteBOF` (`1050:0e52`)
writes it as bit 8 of the order file's `dts` word, which `stars-formats` reads as
`FileHeader::flag_done`. The host's `CFindTurnsOutstanding` calls a file without it
*partially done* and counts it among the turns still out. The item is greyed without
a game or in a single-player game (`InitializeMenu`).

In the client `files::save_turn` writes the orders and the history, submitted or not.
The turn of a game on a server goes to the server instead (`multiplayer/play.rs`).
There is no question about a newer turn: orders of another year are left alone when a
turn is opened.

## New Game: the seed

`GenerateWorld` (`1078:43b8` to `43d4`) gives every game but the tutorial
`GetTickCount()` as its `GAME.lid`, the milliseconds on the clock, and the universe is
generated from it. No two games come out alike, and none can be generated again.
The client takes the browser's clock the same way (`new_game::seed`).
