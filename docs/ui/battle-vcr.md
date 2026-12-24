# The battle VCR

`BattleVCR` (`10e8:0000`) opens it and `VCRDlg` (`10e8:0e90`) runs it, with
`DrawVCR` (`10e8:1c62`) painting the board and `SetVCRBoard` (`10e8:08d8`)
winding the recording to a step. A player reaches it from a battle message's
**View** button, or from the Battles report.

The VCR **plays the recording** rather than fighting the battle again, because the
state of the random numbers is not in the save files. What the recording holds is in
`../formats/battle.md`, and what it means in `../formulas/combat.md`.

## The controls

Dialog resource **160**, `Battle VCR`, 260 by 270 dialog units. Seven buttons
in one row along the foot, all 32 by 13 at `y = 244`, and nothing else — the
whole 260 by 244 above them is the board and the two token panels, painted
rather than placed:

| id | x | caption |
|----|---|---------|
| `0xa1` | 4 | `\|<<` |
| `0xa2` | 39 | `<` |
| `0xa3` | 76 | `>/\|\|` |
| `0xa4` | 114 | `>` |
| `0xa5` | 150 | `>>\|` |
| `1` | 187 | `&Done` |
| `0x76` | 224 | `&Help` |

The five transport buttons carry **icons** at run time — `rghiconVCR`, seven of
them loaded in `FCreateStuff` (`1000:0014`) — so the captions above are what
shows without them. They are the resource's own text either way, and the third
one says what it is: `>/||` is a single button that plays *and* pauses.

## Which buttons are alive

`EnableVCRButtons` (`10e8:48f6`) decides that, and where the focus goes, from
one number — `viStepVCRCur`, the step the board stands at. It runs from **-1**,
the board before anything has happened, to `vcStepVCR`:

| buttons | alive when |
|---------|-----------|
| `0xa1`, `0xa2` — back to the start, step back | `(unsigned)viStepVCRCur < 0x8000`, which is `>= 0` written the short way |
| `0xa3`, `0xa4`, `0xa5` — play, step, to the end | `viStepVCRCur < vcStepVCR` |

and then, because the button under the pointer may have just been disabled, it
**moves the focus by hand at either end**: to `0xa3` (play) at the start, and to
`1` (Done) at the end. In between it leaves the focus where it is.

### The thick edge

`SetFocus` moves the dots around a label and nothing else. The thick edge of the
button Enter presses is a style of the button (`BS_DEFPUSHBUTTON`) that only
Windows' dialog manager moves, so at either end the edge stays behind on the button
that was pressed, and **a disabled button does not draw it**: after `>>|` Done has
the dots and no button the edge. The edge shows again on that button once it can be
used. What 2.60i does under Windows 3.11, as seen on its screen:

* The dialog's own default button is **play** (`0xa3`, the one with style
  `0x50010001`), not Done. Enter presses the button with the keyboard only when
  that has the edge, and play otherwise: at the last phase, where play is
  disabled, Enter does nothing, and at the first it plays.
* When the player gives the keyboard to a button with the mouse or with Tab, that
  button takes the edge from all others. But **a button that already has the edge
  while another has the keyboard gives it up** when the keyboard comes to it: the
  edge goes to play, or to no button while play is disabled. And a press on the
  button that **has the keyboard** but not the edge gives it the edge beside the
  one that has it. So after `|<<`, a click on play and a second `|<<` at the end,
  no button has the edge, and the replays of a battle show it by turns on play
  alone and on play and `|<<` both.
* While another window is in use, the note below among them, no button has the edge
  or the dots. Afterwards the button with the keyboard has both.

That `-1` is worth keeping. It is a real state, not an empty one: the board
stands with every token where it began and nothing yet done to it, which is
what `SetVCRBoard` rebuilds from the recording's token list whenever the player
steps backwards past a frame it has already applied.

## Winding backwards

`SetVCRBoard(iStep)` only ever moves **forward** through the record list. To go
back it first rebuilds the whole board from the recording's own token table —
resetting every token's ships, damage and shields — sets `viStepVCRCur` to -1,
and then replays from the beginning up to the step asked for. Round changes are
noticed on the way, and every token with the regenerating-shields bit has its
shields put back at each one.

## The board

`DrawVCR` paints ten squares by ten of `dxyVCRSquare` pixels — 32, or 64 when
the window is large — three apart, from an origin of (10, 10), inside a sunken
frame. Every square is framed in black; an empty one is filled black
(`PatBlt BLACKNESS`), and an occupied one shows the stack on it through
`DrawFleetBitmap` (`1050:490e`): the design's own picture from the small ship
sheet (or the large), the owner's emblem over its bottom-left corner — eight
pixels on the small picture, sixteen on the large — and, for every further
stack on the same square up to three, a small cross in the next corner. When
the focus token stands on the square it is the one shown; otherwise the first.
The focus square (`viVCRFocus`, or the square `vbrcVCRFocus` names when no
token is picked) is framed in blue two pixels wide (`hbrBlue`).

Clicking a square picks the stack on it out, and the next stack along on the
next click; `PopupVCRMenu` (`10e8:4518`) offers the same choice from the right
button.

## The shots

`AnimateAttack` (`10e8:3ac2`) runs after the board for a record with kills.
It works through the kills a target at a time, or-ing their `grfWeapon` flags
(`KILL` byte 1 — see `../formats/battle.md`):

| bit | meaning | drawn |
|-----|---------|-------|
| 0 or 1 | a beam | two lines from the near edge of the attacker's square — a third of a square either side of its centre, on the edge facing the target — to the target's centre, in `hpenEnemy` (red) or, with bit 1, `hpenStarbase` (blue); then icon 0 on the target |
| 2 | a torpedo | while `fAnimate`, one of the four torpedo icons flown from the beam's point to the target in eight steps a square, each held `0x23 − 10 × viSpeedVCR` ticks; then icon 1 on the target |
| 6 | torpedoes deflected | no landing burst |

and last, on every target, icon 2 where ships were destroyed and icon 0 where
not. The seven icons are `rghiconVCR`, loaded by name in `FCreateStuff`:
`BANG1ICO`, `BANG2ICO`, `BANG3ICO` — bursts of growing size — and `TORP1ICO`
to `TORP4ICO`, the torpedo's four frames. All are 32 pixels square with an AND
mask; `stars_formats::resources::art::VCR_ICONS` names them. The recordings in `fixtures/games` carry the
flags 1, 4, 12, 196 and 204 — a beam, a torpedo, a torpedo with bit 3, and
torpedoes deflected (`0xc4`, `0xcc`: bits 6 and 7 together).

## The text beside the board

`DrawVCR` writes, from the top:

* `Phase n/N, Round r/R`, the step and its count both counted from one, so that the
  board before anything has happened reads phase 1;
* `Playback speed: s` with its two spin buttons (`viSpeedVCR`, shown one higher);
* once a step stands on the board, whose token acted: the owner's name, and the
  design with its ship count when there is more than one, blue when it is the focus;
* for a shot `attacks` and the target's owner, the target's design (red when ships
  were damaged), `at x,y doing`, the shield damage, the armour damage, `no damage.`
  for torpedoes that all missed, how many ships it destroyed, and the deflection line
  in red.

From 200 pixels down comes the selection: `Selection: x,y`, the focus token's owner,
its design (with the ships lost) in blue, `Dead` or its initiative and moves on one
line, armour and damage on the next, shields, jamming when it has any, the tactic, and
the primary and secondary target classes.

Four pixels under the selection's last line sits a `dyArial8 + 4` square push button
captioned `?` (`DrawBtn` style 8 with the string at `DS:0x1430`, `10e8:3392`).
It is only drawn. `VCRDlg` answers a press of **either button of the mouse anywhere
right of the board, from the board's third row down**, while a token is the focus,
with the `grPopupShdef` pop-up: the token's design drawn with the designer's own
panel, for as long as the button is held, its lower right corner at the pointer.

## The window's own mouse

`WM_LBUTTONDOWN` and `WM_RBUTTONDOWN` share one arm, and `WM_LBUTTONDBLCLK` has
none: of two presses in quick succession the second does nothing, on an arrow of
the speed, on a square or beside the board. The arm asks, in this order:

1. the two arrows of the speed (`rgrcBuildSpin`, which the designer and the race
   wizard use too), see *The arrows of the speed*;
2. the column and row, `(x - 8) / (dxyVCRSquare + 3)`, a division that rounds
   towards nought, so that the eight pixels left of the board and above it count
   as its first column and row;
3. column ten or more in rows two to nine with a token in focus: the pop-up;
4. a square: the left button goes on to the next stack on it, the right one opens
   the menu of its stacks.

### The arrows of the speed

An arrow is one of the game's own buttons (`DrawBtn` styles `0x22` and `0x23`),
followed by `FTrackBtn` in a loop of its own inside the press. It **acts at the
press**, again after 240 ms and then every 80 ms (110 on the clock of Windows 3.1)
for as long as the button is held with the pointer on the arrow; off the arrow it
is drawn up and waits. Letting go does nothing more.

`FGetMouseMove`, which the loop asks, takes **every** message out of the queue
and keeps only the mouse's moves and the left button's release. So while an arrow
is held nothing else happens: no key, no other press, and no timer, which means
the recording **stands still**. What follows from that in 2.60i, as seen on its
screen:

* A press of the **right** button holds an arrow too, and letting the right
  button go does not end the loop. The speed runs to its end while the pointer is
  on the arrow, keys do nothing, and the next click of the left button, wherever
  it is, only ends the hold: it is lost.
* When the loop ends while the recording plays, the timer is set anew, with
  `470 - 120 * viSpeedVCR` ms where play sets `570 - 120 * viSpeedVCR` (in the
  file of 2.60i `add ax, 0x1d6` at `0x98643` against `add ax, 0x23a` at
  `0x982b1`). From then on, until play is pressed
  again, every phase is 100 ms shorter than its speed says, also when the arrow
  changed nothing. **At the highest speed that is -10 ms**, which Windows takes
  for 65526: the recording seems to stop, and goes one phase on every 65.5
  seconds. Play pauses it, and play again runs it at 90 ms.

### The pop-up of a token

`GlobalPD.fToken` makes the designer's panel tell of the **stack** instead of the
design (`buildui.c`, `GetVCRStats`): the mass is the token's (`wt`), there is no
*Max Fuel* line, *Armor* is what the stack has left at this step and *Shields*
`(dpShield - hit) * ships`, and the *Damage* line is the token's. Of a stack with
no ship left nothing is written under the parts. The plaque with the counts shows
for the player's own designs only. The recording **plays on** under the pop-up,
which keeps what it showed when it opened.

The armor of a ship is `hul.dp`, the number in the design's record, never one worked out
from its parts: of another race the player does not know whether it has Regenerating
Shields, which halve the armor that is fitted.

One thing goes wrong in 2.60i: the panel sets `rgrcBuildSpin` to nowhere when it
draws a design that cannot be changed, and Windows puts back what was under the
pop-up itself (the class has `CS_SAVEBITS`), so `DrawVCR` does not run. **After a
pop-up the arrows of the speed are dead** until the window draws itself anew: at a
step, a button of the row, or a press on a square.

The Help button (`0x76`) is `WINHELP(HELP_CONTEXT, 0x43a)` (`10e8:18b3`), the Battle
VCR page of the guide (`help.md`).

## In the client

`crates/stars-client/src/battle/`: `board.rs` winds the recording forward and back,
and `mod.rs` is the window with its buttons, the board, the shots and the text. The
pictures, icons and texts are the original's.

* The window keeps the resource's captions on its buttons.
* There are five speeds. A phase lasts 570 ms at the lowest and 120 less for each
  step up; a frame of a torpedo 35 ms and 10 less. At the highest speed torpedoes
  do not fly.
* The arrows of the speed are the shared `win::look::arrow_btn` and `Repeat`. A
  held arrow takes the mouse and everything else until the left button is let go,
  and the timer after it is the original's, with the stall at the highest speed.
* Shift moves the step buttons by ten phases, Ctrl by a hundred.
* The keyboard and the thick edge are as told under *The thick edge*
  (`Form::hand_keyboard` in `win/form.rs`, which has Windows' rules for the edge).
* A press right of the board shows the pop-up of the stack (`hull::stack_popup`),
  the recording plays on under it (`Window::plays_on`), and the arrows of the speed
  are dead afterwards as in the original.
* The place of the window and the speed are kept in the settings (`VCRWin`,
  `VCRSpeed`).
