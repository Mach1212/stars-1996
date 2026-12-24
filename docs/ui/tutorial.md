# The tutorial

The original ships a tutorial that walks a new player through **36 years of a
sample game**. It uses nearly every screen of the program, and says in the
game's own words what each is for.

Addresses of the form `10f8:0fbc` are release 2.7j's, those of the form
`31:66c6` are 2.60i's.

## Shape

| piece | routine | what it is |
|-------|---------|-----------|
| the text | `CchTutorString` (`1100:5a14`) | 80 pages of 8 paragraphs |
| the step machine | `FTutorTaskDone` (`10f8:0fbc`) | one predicate per page |
| stepping on | `AdvanceTutor` (`10f8:0a30`) | checks, steps, redraws |
| starting | `StartTutor` (`10f8:06b4`) | |
| stopping | `EndTutor` (`10f8:0c02`), `FAskKillTutor` (`10f8:0f36`) | |
| the window | `TutorDlg` (`10f8:0000`), `ShowTutor`, `DrawTutorText` | |
| the world | `CreateTutorWorld` (`1078:5e5e`) | the sample game itself |
| complaints | `TutorError` (`10f8:67ae`) | |

`tutor` is one global: `idt`, the first paragraph of the page; `idtBold`, the
paragraph that is emphasized, which is how a page points at the one thing to do
next; `idsError`, a complaint; `idh`, a help topic; and a handful of flags.

`AdvanceTutor` steps `idt` by **eight** and loops while the next page's task is
already done, so a page that was satisfied in advance is skipped. Past `0x27f`,
the last paragraph of page 80, it says that the tutorial is over (string
`0x20a`; `0x204` in 2.60i) and calls `EndTutor`. Fifty-five call sites reach it:
after a click on the map, a change of selection, a message read, a waypoint
added.

One thing stops the loop: **bit 3 of `tutor.fVisible`**, the *wait for the turn*
bit. The last page of every year sets it as it reports itself done, thirty-seven
pages in all, each with the emphasis on the paragraph that asks for the next
year. `AdvanceTutor` then leaves the page up and sets `idh` to `0xdb6` instead of
stepping. The frame clears the bit when the new year arrives (`1020:1093`) and
asks again. Every arm but the first year's answers *done* for a page of an
earlier year, so the old page steps aside, finished or not.

`StartTutor` runs the same loop before it shows anything, so a new game **has to
open with something to do**. Page 1 asks for the messages to be read, and
`GenerateWorld` (`1078:0136`) gives every player five of them: four playing tips
(`idm 0x7f` to `0x82`) and `idmHomePlanetPeopleReadyLeaveNestExplore` (`0xa9`)
about the home planet.

## The text

The words of the tutorial are the game's own, so **none of them is in this
repository**. They are read from the player's or the server's copy of
`STARS.exe`, as the pictures are.

`CchTutorString` uses the coding of the main string table: a count of nibbles for
every text, a start for every block of 64, and an alphabet that the running sum
of the nibbles indexes, with `0xf` as an escape that adds fifteen and stands for
no character. Only the tables differ, and all of them sit in one segment:

| table | 2.7j, segment `0x1100` | 2.60i, segment `0x10f0` | what |
|-------|------------------------|-------------------------|------|
| characters | `0x59c8` | `0x20a` | the alphabet the running sums index |
| blocks | `0x59b4` | `0x256` | one word for each block of 64: where its nibbles begin |
| lengths | `0x5734` | `0x26a` | one byte for each paragraph |

A page is eight consecutive paragraphs because `idt` steps by eight, and the page
number in the window's title is `idt / 8 + 1`: 80 pages, 640 paragraphs, about
48,000 characters.

`crates/stars-formats/src/resources/text.rs` reads the table (`TUTORIAL`), and
`crates/stars-formats/src/tutorial.rs` has the numbers of pages and paragraphs.

## The step machine

`FTutorTaskDone` (`31:66c6` in 2.60i) is a `switch (game.turn)` over **37 turns**.
Inside each is a chain of `if (tutor.idt == n)`, one for each page. Every arm sets
`tutor.idtBold` to the paragraph the player should be reading and asks a predicate
whether the thing has been done. Most of the questions come from a vocabulary of
**fifteen** verbs:

| verb | uses | what it asks |
|------|------|--------------|
| `FCheckSelection` (`10f8:6af4`) | 68 | is *that* object selected |
| `FCheckFleetWP` (`10f8:6df4`) | 66 | does fleet *f* have waypoint *n* at *x* |
| `FCheckMessages` (`10f8:6c48`) | 60 | have the messages been read, or with `fFilter`, has this kind been filtered out |
| `FCheckQueue` (`10f8:7442`) | 35 | is *that* in the production queue |
| `FCheckSummary` (`10f8:69e2`) | 18 | is the summary pane showing *that* |
| `FCheckColonizeWP` (`10f8:70c0`) | 16 | a colonize task set where it should be |
| `FCheckCargo` (`10f8:7664`) | 15 | is the right cargo aboard |
| `FCheckXferWP` (`10f8:7280`) | 13 | a transport task set up, **actions only** except `UnloadExact` and `SetAmount`, where the figure counts too |
| `FCheckShipBuilder` (`10f8:7964`) | 12 | a design built to spec |
| `FCheckResearch` (`10f8:6da4`) | 11 | the research settings |
| `FCheckScanner` (`10f8:685c`) | 5 | the scanner's view and filters |
| `FCheckBuilderPart` (`10f8:77d8`) | 5 | a part in a design slot |
| `FCheckTemplate` (`10f8:666e`) | 3 | the default template equals one of two canned queues at `10f8:663a`: flag, count and every entry |
| `FCheckZip` (`10f8:6460`) | 1 | a zip order |
| `FCheckPlanetRoute` (`10f8:6f86`) | 1 | a planet's route |

Two things the arms ask are read straight off a count byte rather than through a
verb:

* **how many orders a fleet has** (`pfl->cord`), which is how the tutorial checks
  that a waypoint has been *deleted*. Page 16 is done when Armed Probe #1 no
  longer has its six;
* **how many entries a planet's queue has**, which is how it checks that something
  has been *added*. Page 18 is done when the home world's queue has grown to
  three.

Both are compared in three ways: fewer, exactly, not exactly. The arms use all
three.

Some figures behind the verbs:

* `FCheckCargo` wants 25 kT of colonists in a Santa Maria, 50 in the two of page 26,
  **210** in a Teamster and 630 in the three merged ones of page 67.
* `FCheckMessages` with `fFilter` tests `bitfMsgFiltered` and nothing else. It does
  not ask whether the year has a message of that kind.
* `FCheckTemplate`'s table is in the tutor's own code segment, at `10f8:663a`: two
  `ZIPPRODQ1` records, of which the default template has to match one **exactly**,
  the no-research flag, the count and every packed entry.
* A waypoint that is aimed at a fleet holds the fleet's **whole object word**, its
  owner included, which is how page 34 can ask for `0x200`.
* No page asks `FCheckLayingWP`, `FCheckPatrolWP`, `FCheckBtlPlan` or
  `FCheckFleetName`.

## How a page decides

Each arm is a tree of questions, and every way through it ends in one of four
things: a paragraph to emphasize while something is still to be done, the page
done, the year done, or (page 11 only) the paragraph left as it was. Which
paragraph is emphasized depends on what is in hand and which dialog is up in **63
of the 80** pages, so a plain chain of checks, one paragraph for each, does not
carry it. On pages 4 and 45 the paragraph simply follows the fleet or the planet
that is in hand (`10f8:0fbc`, the `idt == 0x18` arm, and `10f8:3a0c`).

Three flags besides the *wait for the turn* bit take part:

* **bit 10**, what the page remembers. Some arms set or clear it; four things
  outside set it too: a pop-up let go (`24:00b6`), the production dialog closed
  either way (`26:08d6`), the battle closed (`29:0afe`), and a line picked in a
  planet's production tile (`9:0782`). A new page forgets it.
* **bit 9**, Complete Turn: `FCheckSelection`, `FCheckScanner`, `FCheckTemplate`,
  `FCheckZip` and `FCheckMessages` with a filter say yes, and the last three do the
  thing as well: they set the default template, keep the zip order, and filter the
  group of messages.
* **bit 5**, asking quietly: a wrong order is not complained of. Arms use it where
  an order can still be the one of the page before.

`TutorError` shows a complaint when it is another than the last one, and the same
again only on the fourth time it is asked for after that.

A page that waits for the turn is still asked, so its paragraph can change: on
page 37 it does when the last message is read.

## The years are files

Turn > Generate does **not** generate anything while the tutorial runs. The
program carries the player's file for each year, `0x2713` in the resource
`0x2712` and `0x2715` in `0x2714`, and `FWriteTutorialMFile` writes the next one
to `tutorial.m1` (`4:326e` on). Past year 36 the host takes over, from the `.hst`
that is written with year 36. That is why the pages can name fleets by their
numbers. The orders of `0x2711` are what Complete Turn gives.

Opening the first player's file of a tutorial game starts the tutorial, from the
title screen as well.

## `grbitScan`, in full

`FCheckScanner` compares against `grbitScan`, whose bits `ExecuteButton`
(`1068:0db6`) sets for the toolbar. The six views are a radio group in the **low
nibble**, and switching between them keeps `grbitScan & 0x3ff0`. Every toggle owns
one bit:

| bit | button |
|-----|--------|
| `0x000f` | the chosen view, 0 to 5 |
| `0x0010` | `Add Way Points Mode` |
| `0x0020` | `Scanner Coverage Overlay` |
| `0x0040` | `Mine Fields Overlay` |
| `0x0080` | `Fleet Paths Overlay` |
| `0x0100` | `Idle Fleets Filter` |
| `0x0200` | `Ship Design Filter` |
| `0x0400` | `Planet Names Overlay` |
| `0x0800` | `Enemy Ship Class Filter` |
| `0x1000` | `Ship Counts Overlay` |
| `0x2000` | `Player Colors`, which is the View menu's own |

## What the pages have the player use

The pages state what the controls they name do. This is where each is, below
`crates/stars-client/src/`:

| the page has the player | routine of the original | here |
|-------------------------|-------------------------|------|
| walk the fleets with **n**, or **Prev** and **Next** | `SelectAdjFleet` (`1050:3d32`) | `main_window/command/actions.rs` |
| press a tile's **Goto** | `rghwndBtn[1]` | `main_window/command/actions.rs` |
| open the production queue with **q** | | `main_window/command/actions.rs`, `dialogs/production.rs` |
| add ten items at once with **Shift** | `ProdCommandHandler` (`10d0:1994`) | `dialogs/production.rs` |
| read on with **Next** or the down arrow | `MessageWndProc` (`1030:5c92`) | `main_window/messages/` |
| find the selection with **v** | `CtrPointScan` | `main_window/map/`, see [the keys](scanner.md#the-keys) |
| open the reports with **F3** and sort them | `ReportColumnPopup` (`1108:74d4`), `SortReportCache` (`1108:589c`) | `reports/` |
| generate the year with **F9** or from the Turn menu | menu `0x6d4` | `main_window/circle.rs` |
| split, split all and merge | `FFleetSplitAll` (`1038:3a00`), `MergeFleetsDlg` (`1080:3376`) | `dialogs/split.rs`, `dialogs/merge.rs` |
| pick a zip order from the **blue diamond** | `vrgZip`, `ZipOrderDlg` (`1080:0175`) | `main_window/command/menus.rs`, `dialogs/zip_orders.rs` |
| move cargo in the gauges | `TransferDlg` | `dialogs/transfer/` |
| drag the fuel gauge of another fleet | `ClickInShipOrders` (`1050:7cda`) | `main_window/command/actions.rs` |
| press in the Summary pane for explanations | `MineClick` (`1028:3e7b`) | `main_window/summary/popups.rs` |

`SelectAdjFleet` with a step other than zero walks **the player's own** fleets, in
the order of the Fleets report, moves by the step from where the selected fleet
sits and **wraps** at both ends. With a step of zero it is Goto: take command of
that fleet and nothing more. It also puts what it lands on in the middle of the
map.

The buttons of the fleet pane are `rghwndBtn`, wired in `ShipCommandProc`
(`1050:2640`):

| index | button | what it does |
|-------|--------|--------------|
| 0 | `Cargo` | cargo to and from what is chosen in the Other Fleets Here tile |
| 1 | `Goto` | take command of that fleet, `SelectAdjFleet(0, id)` |
| 2 | `Merge` | ships to and from that fleet |
| 3 | `Goto` | the planet the fleet is orbiting |
| 4, 5 | `Prev`, `Next` | walk your own fleets |
| 6 | `Rename` | dialog `0x7e3` |
| 7 | `Xfer` | cargo to and from the planet, or `Jettison` in deep space |
| 8 | `Split` | the Ship Transfer dialog with a new fleet |
| 9 | `Split All` | |
| 10 | `Merge` | dialog `0x52` |

## The blue diamond

`DrawShipWayPtOrders` (`1050:0912`) draws it with `DrawDiamond(hdc, rc, hbrBBlue)`
beside the Transport cargo table and remembers where it put it in `rgrcRef[5]`,
which is what makes it a click target. A press of the right button raises a menu
of **saved cargo orders**:

| entry | string | what |
|-------|--------|------|
| `QuikLoad` | `0x238` | load everything |
| `QuikDrop` | `0x23a` | unload everything |
| four slots | `0x4be` `<Unused %d>` | whatever has been saved into them |
| `<Customize>` | `0x4c0` | opens `ZipOrderDlg` |

2.60i has `WaitLoad` and `Clear` as well (`fleet-pane.md`). `QuikDrop` empties the
hold; `QuikLoad` is its opposite.

`ZipOrderDlg` (`1080:0175`), captioned `Customize Zip Orders` (`0x231`), is four
radio buttons naming the slots, a painted list of what the chosen one holds, and
three buttons: **Import** (`0x816`) copies the current waypoint's cargo table into
the slot and asks for a name through the rename dialog (`0x7e3`), rename (`0x41b`)
does the naming alone, and **Delete** (`0x817`) empties the slot. An unnamed slot
is called `Custom n`.

`vrgZip` is four slots of `0x18` bytes: a validity byte, the same five
`ITEMACTION` words a Transport waypoint carries, and a name kept beside them at
`0x526e + i * 0x18`. The production dialog has a diamond of its own over
`vrgZipProd` (`production.md`).

Neither is in a save. Both live in `[ZipOrders]` of `stars.ini`, the orders under
`ZipOrders1` to `ZipOrders4` and the templates under `ZipOrdersP1` to
`ZipOrdersP5`, and both are **nibble-coded into the letters `a` to `p`**, four
letters a word, so that the whole thing is printable ASCII. The client keeps them
in its settings under the same names and in the same coding.

The two codings are not the same. A template's four letters are the word's
nibbles, plain, from the bottom up. A zip order's put the **action first** and
then the quantity from its bottom nibble up:

```text
p[0] = bits 12..15   the action
p[1] = bits  0..3    the quantity, low nibble
p[2] = bits  4..7
p[3] = bits  8..11
```

`ReadIniSettings` takes an order only when the value is at least twenty characters
and under thirty-three and the first twenty are all in `a` to `p`; twenty exactly
is five words and no name. A template needs its second character to be a count
under thirteen, that many words after it, and a name under thirteen characters.
The loop over the templates ends by forcing the name of slot 0 to `<Default>` and
marking it valid.

## The reports, and their sort

`SortReportCache` (`1108:589c`) knows **four** reports, planets, your fleets,
everybody else's fleets, and battles, and each keeps `icolSort`, `iSubsort` and
`fAscending` of its own. When one is sorted by a new column, the routine copies
the current column, subsort and direction into `vicolSortPrev`, `viSubsortPrev` and
`vfAscendingPrev` **before** it overwrites them, so that the comparator can break
ties with the sort before. `reports.md` has the rest, and `menus.md` how F3 goes
from one report to the next.

Three pages ask about the sort, and they ask for different things:

* page 46, about the Value column, goes on as soon as **any** report is open, so
  the sort by Value, column 4, only chooses which paragraph is emphasized;
* page 55 asks for the column, the direction and the mineral:
  `icolSort == 0xb && !fAscending && iSubsort == 3`;
* page 59 asks for `icolSort == 2`, the population, so that sort has to be done.

## The tutorial's own world

`CreateTutorWorld` (`1078:5e5e`) hand-places nothing. It fills in a `GAME` and calls
`GenerateWorld` like any other new game, so everything about the tutorial's galaxy
comes from these settings and one seed:

| field | value |
|-------|-------|
| `cPlayer` | 2 |
| `mdSize` | 0, tiny: 400 light years |
| `mdDensity` | 0, sparse |
| `mdStartDist` | 1, close |
| flags | `0xe8` |
| `lid` | `0x008cef49` |
| `rgvc[7]`, `rgvc[8]` | `0x80`, `0x81` |
| seed | `Randomize(0x499602d2)`: 1,234,567,890 |

The flag word `0xe8` is bits 3, 5, 6 and 7: **tutorial**, accelerated BBS play,
visible scores and **no random events**. Bit 2, single-player, is *not* among
them. And the **seed is not the game id**: almost every game seeds its generator
from its own `lid`, and this one calls `Randomize` with a constant that has nothing
to do with it.

Player 0 is the default race named `Humanoid`; player 1 is a computer player named
`Berserker`. Accelerated BBS play gives the home worlds 100,000 colonists.

`stars_core::newgame::tutorial` has the settings and the seed, and
`crates/stars-core/tests/tutorial_seed.rs` compares what comes of them with
`fixtures/games/tutorial/tutorial.xy`, the galaxy the original makes: all 24
planets, their places and their names. Planet `0x0c` is **Prune**, `0x0d` is **Stove
Top**, the home world, `0x10` is **90210** and `0x0f` is **Alexander**, the worlds
the early pages name.

While the tutorial runs, bit 11 of `gd` is set (`StartTutor`), and a factory costs
**two of every mineral** instead of four germanium (`../formulas/production.md`).
The original's own files give these figures for the start:

* `tutorial.m1` at turn 3 has 390, 458 and 609 kT of ironium, boranium and
  germanium on Stove Top;
* `tutorial.h1` has resources of 125, 152 and 181 for the first three years.

## The Hint button: `tutor.idh`

**Hint** (`0x76`) is `WINHELP(hwnd, szHelpFile, HELP_CONTEXT, tutor.idh)`
(`TutorDlg`, `10f8:01bd`; `PanicDlg` the same at `10f8:0311`). Nothing sets `idh`
for a page as such: the checks leave it behind. Every `FCheck*` helper saves it on
entry, sets its own topic while it is failing, and puts the saved value back as it
passes. After an arm has run, `idh` therefore holds the topic of the check that
stopped the chain, the one whose paragraph is emphasized. Several helpers end by
asking `FCheckSelection` about the fleet or planet concerned and take *its* topic
if that fails too, so the page on selecting things wins whenever the object is not
in hand.

What each helper leaves, read off the decompilation (all are context numbers of
`STARS!.HLP`, `help.md`; the titles are the file's):

| helper | topic | title |
|--------|-------|-------|
| `FCheckSelection` (`10f8:6af4`) | `0x36b1` when what is wanted is what the message in front points at; `0x5ea` when a planet is wanted and a fleet at it is in hand; `0x5e6` when a fleet is wanted and its planet is in hand; else `0x5f6` | Messages Pane / Location Tile / Fleets in Orbit Tile / Selecting an Object to Command |
| `FCheckSummary` (`10f8:69e2`) | `0x36d2` | Key to the Scanner |
| `FCheckMessages` (`10f8:6c48`) | `0x36b1` | Messages Pane |
| `FCheckFleetWP` (`10f8:6df4`) | `0x5f6` no such fleet; `0xbf6` waypoint not there; `0xbf7` wrong place; `0x5ef` wrong task; `0x5ee` wrong warp; then the selection's | the selection's /  Adding Fleet Waypoints / Moving Fleet Waypoints / Waypoint Task Tile / Fleet Waypoints Tile |
| `FCheckColonizeWP` (`10f8:70c0`) | `0x5f2`, unless the cargo check at the home world or the waypoint check under it fails | Colonize |
| `FCheckXferWP` (`10f8:7280`) | the waypoint's, else `0x5ef` for the wrong actions, then the selection's | Waypoint Task Tile |
| `FCheckLayingWP` (`10f8:6ff4`), `FCheckPatrolWP` (`10f8:71ac`) | `0x5f8`, `0xc17`, the waypoint's under them | Lay Mine Fields / Patroling |
| `FCheckCargo` (`10f8:7664`) | `0x433`, then the selection's | Cargo Transfer Dialogs |
| `FCheckQueue` (`10f8:7442`) | `0x5e3` in the first two years, `0x423` after, then the selection's | Production Tile / Production Dialog |
| `FCheckResearch` (`10f8:6da4`) | `0x42e` | Research Dialog |
| `FCheckScanner` (`10f8:685c`) | `0x36b8` for the view, `0x36c6` for the zoom | Choosing Your View of the Universe / Zooming |
| `FCheckPlanetRoute` (`10f8:6f86`) | `0x5fb` | Route |
| `FCheckShipBuilder` (`10f8:7964`) | `0x42a` | Ship Designer |
| `FCheckBuilderPart` (`10f8:77d8`) | `0x42a` designer shut; `0xbe0` up but not editing; `0xbdf` wrong part | Ship Designer / Editing an Existing Ship Design / Designing a New Ship from Scratch |
| `FCheckZip` (`10f8:6460`) | `0x44a` slot empty with the dialog up, `0x5f0` with it shut; `0x5ef` wrong actions | Custom Zip Orders dialog / Transport / Waypoint Task Tile |
| `FCheckTemplate` (`10f8:666e`) | `0xc2d`, set even as it passes | Production Templates |
| `FCheckBtlPlan` (`10f8:760a`) | `0xc21` | Changing the Contents of a Battle Plan |
| `FCheckFleetName` (`10f8:690a`) | `0xbee` | Naming Fleets |

The arms that read the game directly set a topic outright where they
need one: `0x5ee` (Fleet Waypoints Tile) around Repeat Orders, `0x5ed`
(Other Fleets Here Tile) for the fuel page and for picking a fleet out at
a planet, `0x5ec` (Fleet Composition Tile) for a split or merge to start
and `0x453` (Merge Fleets dialog) once it has, `0x1771` (Keyboard
Shortcuts) for page 3's fleet and for the design-count pages, `0x5e3`
before the queue-length reads of pages 23 and 25, `0x423` before those of
pages 22 and 33, and `0x3e9` with the designer shut on pages 56 and 63,
a number the file has **no topic for**, so the original's Hint puts up
WinHelp's *topic does not exist* there. So does `AdvanceTutor`'s `0xdb6`
(`10f8:0aff`), set while a page waits for the turn.

## How it is done here

All of it is in `crates/stars-client/src/tutorial/`:

| file | what |
|------|------|
| `mod.rs` | `tutor` itself (`Run`), `AdvanceTutor` (`advance`), starting and leaving (`start`, `end`), complaints, Redo Turn and Complete Turn, and what the ship designer and the Merge Fleets dialog allow while the tutorial runs |
| `pages.rs` | the eighty pages as data (`STEPS`) |
| `checks.rs` | the answers to what the pages ask, with the topic and the complaint each leaves |
| `game.rs` | the program's files of the years |
| `window.rs` | the tutor's window and the Panic! dialog |

**A page is a list of rules**, and the first that applies decides: say a paragraph,
leave it as it is, turn the page, rest until the next year, or hand over to rules
of its own. A page with no rule left is done.

**The pages are asked as time goes by** (`tick`), which covers every place the
original calls `AdvanceTutor` from. What the state of the game does not show, a
dialog that opens or closes, the sort of a report, the parts in the designer, a
pop-up let go, the windows tell the tutorial themselves (`Tutorial::did`). Whether
the player did something since the last time, which is what the repeated complaint
counts, is worked out from the orders, the selection, the message on show, the
view of the map and those tellings.

**The window** draws the template of the original with the paragraph to do next
inverted, light on dark. It stays on top, passes the keys on to the game, and
hides with its Hide button; it comes back when it has something new to say, or
from Help > Tutorial.

**The years** come from the resources of the original as above. Panic!'s Redo Turn
opens the year's file again, and Complete Turn also gives the year's orders,
reads the messages and does what bit 9 stands for.

**What the player had is given back.** `StartTutor` sets the view of the map, the
overlays and the sort of the Fleets report its own way, and the default production
template is one of the tutorial's own, `ZipOrdersP5`. When the tutorial is left
before its end, all of these are the player's again (`end`). After the last page the
game goes on as the tutorial had it, and its template becomes the player's.

The tests beside `mod.rs` play from the original's files and need `STARS_REFERENCE`
to name a folder with a copy; without it those that read them do nothing.

### Compared with the original

Both programs were taken through all 36 years with Complete Turn and Generate. The
pictures at the start and at the end of every year differ only in the shapes of
letters. The decisions of all 80 pages were compared with those of the original's
own routine, with hundreds of random situations for each.
