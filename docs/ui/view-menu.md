# The View menu

Status: **reproduced**. Toolbar, Zoom, Window Layout and Player Colors are
compared with release 2.60i.

Menu resource, submenu 1, in the original's own order:

| id | item | |
|----|------|-|
| `0x0b3` | `&Toolbar` | checkable |
| | — | |
| `0x1068` | `&Find...` | Ctrl+F |
| | `&Zoom` ▸ | `0xf3d`…`0xf45`, nine sizes |
| | `&Window Layout` ▸ | `0x082`…`0x084` |
| `0x098d` | `Player &Colors` | checkable |
| | — | |
| `0x09c` | `&Race...` | F8 |
| `0x09e` | `&Game Parameters...` | |

## Toolbar

Hides and shows the scanner's toolbar. `MANUAL.PDF` p. 2-9 offers it as a way
to make room: *"If the screen still seems too cramped try hiding the Toolbar
using the menu item View (Toolbar). Most of the Toolbar functions are
available"* from the menus.

The map takes the room and puts the selection in its middle, and does so again
when the toolbar comes back.

## Zoom

The same nine sizes the toolbar's magnifying glass offers — 25, 38, 50, 75,
100, 125, 150, 200 and 400 percent — which are the nine steps `iScanZoom`
has. The menu is a second way to the same thing, and the current size is
ticked.

## Window Layout

`iWindowLayout`, set straight from the menu id (`wParam - IDM_VIEW_LAYOUT_0`),
after which the original calls `EnsureTileSize` — passing whether the layout is
the small one, the only one it treats specially — and `RefitFrameChildren`.

| layout | the messages are | the summary is | the toolbar is |
|--------|------------------|----------------|----------------|
| Large Screen | below the tiles | below the messages | over the map only |
| Medium Screen | below the tiles | below the map | over the whole width |
| Small Screen | as Medium, with lower tiles | | |

The panes meet at **bars** eight pixels wide that the mouse drags: an upright one
between the tiles and the map, and one above the messages and one above the
summary. Where two meet, both go along. While they are dragged a shaded bar shows
where they would go, every other pixel turned over, and the panes follow when the
button is let go. The pointers over them are the cursors 258 (sideways), 260 (up
and down) and 263 (both ways).

How far they go:

* the tiles are **198 to 396** pixels wide, one column or two, and leave the map
  100 in the Large layout and 200 in the others;
* the messages stay at least `dyArial8 * 13 / 2 + 10` high and the summary
  `dyArial8 * 13 - 36`;
* the bar above the messages stays 50 pixels below the top in the Large layout
  and 100 in the others;
* the bar above the summary leaves the messages their least height in the Large
  layout. In the others it leaves the map 100 pixels, with a sign turned round:
  a bar that is taken too far up ends as far down.

`[Windows]` keeps the sizes, as `Style1Width`, `Style1Height` for the messages and
`Style1Height2` for the summary in the Large layout, and as `Style2…` for the two
others. They start at 396, 110 and 192.

## Player Colors

See `scanner.md` — it colours planet names and ship counts, and nothing else.

## Race

`IDM_RACE_EDIT1`. Opens the race wizard on the player's own race, read-only —
six pages walked with Back and Next. See `race-wizard.md`.

## Game Parameters

It is the **Advanced Game** wizard shown read-only: three dialog resources,
**390**, **391** and **392**, all 261 by 210 dialog units and carrying the same
five-button footer the race wizard's pages carry, at the same `y = 190`. So the
window is paged here too, and the pages are the resource's own:

| | page | controls | holds |
|-|------|----------|-------|
| 1 | Universe | 27 | `Game Name:`; five sizes `Tiny`…`Huge` (`0x3e8`–`0x3ec`); four densities `Sparse`…`Packed` (`0x3ed`–`0x3f0`); four player positions `Close`…`Distant` (`0x3f1`–`0x3f4`); seven option checkboxes |
| 2 | Players | 5 | the footer alone — the list is built at run time |
| 3 | Victory Conditions | 13 | `Victory is declared when a player:` and seven **bare** checkboxes, twelve units square, at x = 10 |

Page 1's `< Back` and page 3's `Next >` carry `WS_DISABLED`, so the ends stop
rather than wrap, exactly as the race wizard's do. Page 3's checkboxes carry no
captions and no value controls: each condition's words and its setting are made
alongside the box, which is why the template alone describes an almost empty
page.

`MANUAL.PDF` p. 2-3 sends a player to that third page for exactly this:
*"To view the winning conditions once the game has begun, choose the View
(Race) menu item, then turn to page 3 of the View Game Parameters dialog that
appears."*

### What the option checkboxes settle

The seven on page 1 are read straight from the game's flags word by
`NewGameDlg` (`1078:7f60` onwards), and pairing each checkbox with the bit it
is set from corrects one of them:

| checkbox | bit | caption |
|----------|-----|---------|
| `0x3f8` | 0 | `Beginner:  Maximum Minerals` |
| `0x3f9` | 1 | `Slower Tech Advances` |
| `0x3fa` | 5 | `Accelerated BBS Play` |
| `0x3fb` | 7 | `No Random Events` |
| `0x3fc` | **4** | **`Computer Players Form Alliances`** |
| `0x3fd` | 6 | `Public Player Scores` |
| `0x41a` | 8 | `Galaxy Clumping` |

Bit 4 is `fAisBand` in the NB09 symbols, which reads like a handicap band and
was taken that way here. The dialog says it makes the computer players **form
alliances**. The two flags with no checkbox on this page — `fSinglePlr` and
`fTutorial` — belong to the New Game dialog in front of it.

What the game was set up with, and — on page 3 — what has
to be done to win it. `MANUAL.PDF` p. 2-3 sends a player there for exactly
that: *"To view the winning conditions once the game has begun, choose the View
(Race) menu item, then turn to page 3 of the View Game Parameters dialog that
appears."*

Everything on it comes out of the `.xy`'s game block, which is the only place
it is kept: a `.mN` or `.hst` alone knows none of it, and the window then says
so rather than inventing anything.

**With one exception: the year.** The `.xy` is written once when the game is
created and its `turn` counter stays at zero for ever after — all four years of
the `no-random-events` fixture carry `turn = 0` — so the year comes from the
save's own header instead. See `../formats/xy.md`.

The victory conditions are the Score sheet's, listed the same way, with a
condition the game is not playing for shown greyed beside its setting.

## What this project does

`crates/stars-client/src/main_window/layout.rs` divides the window and moves the
bars; `main_window/mod.rs` does what the menu says.
