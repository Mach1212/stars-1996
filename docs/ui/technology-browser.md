# The Technology Browser and the note about a part

Status: **rebuilt as 2.60i has them**, compared page by page with the original. The addresses are those
of 2.7j unless a line says otherwise.

`BrowserDlg` (`10d8:1ed8`) is the window, `DisplayComponentInfo` (`10d8:2ac6`) draws the panel in it, and
`Popup` (`10c0:0c7c`) shows the same panel as a note about a part. `MANUAL.PDF` pp. 8-2..8-3 describes the
browser.

In this project: `stars_core::browser` is the walk, `stars_client::dialogs::browser` the window,
`stars_client::part` the panel and the note.

## The window

It is **modeless**: it stays open beside the main window, which can be used as before. It can also be
used while a dialog of the main window is open, the designer for one: Windows keeps the player only from
the window a dialog belongs to. A dialog that closes leaves the main window in use, not the browser.

* **F2** (command `0x088`) and **Help > Technology Browser** (`0x100`) open it, or close it when it is open.
  The line of the menu has a check mark while it is.
* **Goto** on a message about a part opens it at that part. When it is open already it only changes what
  it shows: the list keeps its line, and the window stays where it is among the others.
* It opens on the first armor, with `All` and an empty box, and in the middle of the screen or where it
  was left since the program started.
* Closing the game closes it.

Dialog resource **128** has five controls, which the program places again around the panel it creates
(class `starsbrowser`). With `line` = 14, the height of Arial 8, and `wide` = the width of `<- Prev` in
bold Arial 8 and 14 more:

| id | what | x | y | w | h |
|----|------|---|---|---|---|
| `0x42e` | `<- Prev` | 6 | 6 | `wide` | 3 `line` / 2 |
| `0x10b` | the list | `wide` + 12 | 6 | 332 - 2 `wide` | 18 `line`, dropped |
| `0x42f` | `Next ->` | 350 - `wide` | 6 | `wide` | 3 `line` / 2 |
| | the panel | 6 | 33 | 344 | 262 |
| `0x10a` | `Show Only Available Technology` | 6 | 301 | 344 - `wide` | 3 `line` / 2 |
| `0x002` | `Close` | 350 - `wide` | 301 | `wide` | 3 `line` / 2 |

The list has string `0x42e`, `All`, and the sixteen kinds after it, `0x42f` to `0x43e`.

### Keys

The main loop has no dialog manager for this window, so **Tab** and **Enter** do nothing, a button is
pressed with **Space**, and the list takes the keys of a list. **Escape** closes the window while it is in
use (`FHandleKey`, `stars.c`). The same routine closes a note with Escape and, when neither is there, an
open report, whichever window is in use.

While a dialog is open its own loop reads the keys, and none of this happens: Escape does not close the
browser, and the keys of the menu do nothing in it.

The keys of the menu work over it. So do those that the game hears in any window of its own: the digits,
`,`, `.`, `[`, `]`, Backspace, Delete, Up, Down, Home and End, unless the list has the keyboard, and `+`,
`-` and `v` even then.

For want of a dialog manager the heavy border of the default button does not follow the keyboard either.
`<- Prev` and `Close` both have it as the window opens. When the window comes back into use the button that
has the keyboard gets it, or else `Close`. A window that is not in use shows neither border nor focus, and
its list closes.

## The walk

Prev and Next go from part to part, with `All` through all kinds and around, and otherwise within the kind
of the part that is shown, which after Goto need not be the list's.

* With the box **checked** they stop only at what the player can build now.
* With it **empty** they stop at everything but the parts that the Mystery Trader has and has not given
  (`FShouldPartBeHidden`): 227 of the 239 parts.
* Next goes on with the first part of the next kind. Prev enters a kind at number **100** and counts down
  to its last part, and every number it tries is one of the **351** a press has. So with the box checked,
  Prev gives up where Next would have found something, and the panel says `None Available`.
* A line of the list shows the first part of its kind, or with the box checked the first that can be
  built, or nothing. Changing the box shows nothing new by itself.

## The panel

344 by 262 pixels in the browser. In a note the border takes one pixel on each side off that.

* The name, in the middle at the top.
* The picture at (5, 21), 64 pixels square. A hull has the picture of its ship.
* The price, beside the picture: what one costs **this player**, and the mass if it has one. A starbase's
  hull and what only a starbase carries show half of theirs, rounded up. See
  [design.md](../formulas/design.md).
* `Tech Req:` and the levels it asks for, with the field in dark red while the player is short of it, or
  `--- None ---`.
* Below them `Available`; or `UnAvail` in dark red, when a trait of the race rules it out; or `Cost:` and
  the resources that the missing levels still take (`CostOfDevelopingItem`), from 100,000 on in thousands.
* The facts, in a sunken box. When Bleeding Edge Technology doubles the price of an available part, the
  words `Bleeding Edge` lie across the box in white.
* At the foot a note in small print: mostly the trait of a race that the part takes. It is dark red when
  the part is ruled out.

### The facts

| kind | what the box says |
|------|-------------------|
| Engines | the graph of the fuel used at each warp; a column of yellow dots where warp 10 harms it; the last warp that uses no more than 120% is blue |
| Scanners, planetary scanners | how far away fleets are seen, and what is seen of planets |
| Ship hulls | fuel, cargo, armor, initiative, and what the fuel transports and mine layers do |
| Starbase hulls | whether it has a dock and how large, armor, initiative |
| Shields, armor | the strength, and what else the part does |
| Beam weapons | power, range, initiative, and for sappers and gatlings what they hit and sweep |
| Torpedoes | power, range, initiative, accuracy |
| Bombs | the share of the people and the number of buildings it takes |
| Electrical, mechanical | a sentence |
| Orbital | what it is for, the limits of a gate or the warp of a driver, and a warning in dark red |
| Mine layers | mines a year, and the speed, the odds and the damage of their field |
| Mining robots, terraforming | a sentence with the rate or the reach |
| Defenses | the graph of how much of the planet is covered, up to a hundred of them, against plain and smart bombs |

The texts are the program's own strings, read from the player's copy at run time. A few words are not among
the strings but in the program: `Bleeding Edge`, `Num`, `Standard`, `Smart`.

The yellow dots are the map's brush for standard minefields (`rghbrPat[0]`), which the map lays anew
whenever it paints minefields, so that they stay on the universe as it scrolls. The column has them
wherever the map left them when the page was painted.

### A hull's picture

In the browser the pointer has a question mark over the picture of a hull. While the mouse button is held
there, a note shows the hull with its slots empty. It gives the price of the **tables**: the copy of the
hull it is drawn from never went through `UpdateShdefCost`.

## The note about a part

The same panel shows above and to the left of the pointer while a button of the mouse is held on:

| where | what |
|-------|------|
| a planet's Status tile | the scanner, and the defenses if there are any |
| a planet's Starbase tile | the mass driver |
| the designer | the picture of a part in the list, or a part in a slot, with the right button |
| Research | a line of the expected benefits |
| the planets' report | the Defense column |
| the Selection Summary | the picture of a minefield: the mine layer that lays its kind |

The defenses are the best the owner can build (`FGetBestDefensePart`). A War Monger never gets beyond
Missile Batteries.

## What differs

* Lines of the two graphs are smoothed, as those of the map are.
* The slanted words lie up to three pixels off the original's, whose letters are turned one by one by
  Windows.
* The yellow dots always lie as the map lays its brush when it paints itself whole at full size, which
  is how four games showed them as they opened. In the original they lie elsewhere after the map was
  painted at another zoom, and after it painted only a small part of itself: that goes through a picture
  in memory, for which it moves the brush by the map's place on the screen.
* Escape while a note of a dialog shows closes that dialog in the original, and the note with it. Here
  it does nothing.
