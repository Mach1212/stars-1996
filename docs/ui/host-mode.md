# The Host Mode dialog

`HostModeDialog`, `IDD_HOST_MODE` (115). In the original this is not a dialog
over the game — it **is** host mode. `FOpenGame` (`1020:58f4`) finds a host
file has no player of its own (`idPlayer == -1`) and calls `BringUpHostDlg`
(`1020:5ffc`), which marks the host file in use, hides the frame and runs this
dialog in a loop, so a host sees nothing else — no map, panes or reports —
and the dialog's Close is `DestroyCurGame` and the title window.

## The template

260x220 dialog units. Fifteen controls, and a large empty area on the left:

| id      | control | what it is                          |
|---------|---------|-------------------------------------|
| `0x409` | static  | the game's name (`game.szName`)      |
| `0x40a` | static  | the file's base name (`szBase`)      |
| `0x7e0` | static  | `Next year is:`                      |
| `0x407` | button  | `&Generate Now`                      |
| `0x408` | button  | `&Auto Generate`                     |
| `0x7df` | button  | `&Password...`                       |
| `2`     | button  | `&Close`                             |
| `0x76`  | button  | `&Help`                              |
| `0x7e1` | static  | time since the last change           |

Everything from y=28 down the left-hand side is **painted**, not laid out:
that is the player list, and `DrawHostDialog2` (`1020:6240`) is what draws it.
The template alone would describe a dialog with no players in it — every
control it does place is either in the two header rows or at `x >= 190`.

The five buttons run down the right at `x = 190`, each 65 by 14 and twenty
apart from `y = 54`.

## The player list

One row per player: a blue diamond, the player's number, their name and where
their turn has got to. `DrawHostDialog2` lays it out in pixels rather than
dialog units:

```
first row      y = 0x30
row pitch      dyArial8 + 4
diamond        dyArial8 + 1 square at x = 6
number column  right-aligned at dyArial8 + 10 + extent("#16:")
the sentence   four pixels past that
```

— and the number column is measured from the **literal** `#16:` (`idsN16`), not
from the widest row, so it does not move as the list changes.

The two pieces of text, exactly:

* the number is `"#%d:"` (`idsD2`), so it reads `#1:` and not `1.`;
* the rest is a **sentence** — `"%s are %s."` (`idsSS`, whose stored form
  carries a run of trailing spaces) with the player's **plural** name and the
  status word, so a row reads `The Humanoids are turned in.`

**`fNoHostNames`** changes that. It is bit 6 of the `gd` word that also holds
`iCurGraph`, `fMusic` and `fPerPlayerDumps`, and when it is set the row format
becomes `" %s"` — the status alone, with no name at all. A host who should not
know which player is which still sees who is being waited for. `CFindTurnsOutstanding` works the status out and puts it
in `rgOut`, which indexes seven consecutive strings from `idsTurned` (`0x02cc`)
— with *dead* at `0x02cb`, index `-1`:

| `rgOut` | status | outstanding? |
|--------:|--------|--------------|
| -1 | dead | no |
| 0 | turned in | no |
| 1 | still out | yes |
| 2 | partially done | yes |
| 3 | corrupted | yes |
| 4 | not on the right year | yes |
| 5 | not in the right game | yes |

The first two are drawn in dark green (`RGB(0, 127, 0)`) and the rest in dark
red; a player marked `fHacker` gets ` - HACKER` after the status, nine characters
that the original counts by hand.

How the status is reached, from `CFindTurnsOutstanding`:

* a **computer player** is never waited for and is simply *turned in*;
* a **dead** player is *dead* and is not waited for either;
* otherwise the `.xN` beside the game decides. Missing is *still out*; one that
  will not decode is *corrupted*; one for another game or another year says so;
  and one whose header does not carry the submitted flag (`flag_done`,
  `gd.fPartialTurn`) is *partially done*.

The count of outstanding turns is what `Generate Now` asks about.

## Generate Now

The original reads the modifier keys as the button goes down and turns one
generation into a run of them — `iPassCnt` is 9 with Shift, 99 with Ctrl and
999 with both — then asks before doing any of it: one question for forcing a
run (string `0x0562`) and another for generating with turns still out. The
client asks both in the original's words.

Generating writes the new files for everybody, because that is what a host
generation is: the submitted orders are replayed, the year runs, and every
player gets a turn file. In the client that is `files::next_year`, which calls
`stars_core::host::next_year`. A player who left no orders gets the year behind
those that are in the file already
([`blocks.md`](../formats/blocks.md#a-file-can-contain-several-files)).

## Auto Generate

The button starts a watch: every ten seconds host mode counts the turns still
out, and the moment none are it generates the year and writes everybody's
files. That is `HostTimerProc`, on the `SetTimer(NULL, 0x0D, 10000, ...)` beat
`BringUpHostDlg` starts when the dialog returns `-1`. While it waits, the
original writes what it is waiting for into the frame's title — `Host Mode %d
Player(s) Out`, strings `0x031b`, `0x0421` and `0x031c`.

One thing stops it: `gd.fAllAis`, every player being a computer player. Then
there is nobody to wait for and the host would generate for ever, so the button
is disabled and the original says why (string `0x02c8`).

### The options that are not there

`IDD_HOST_OPTIONS` (1026), `Auto Generate Options`, is in the resources — a
checkbox *When all players are in.* and three force-generate radio buttons, two
with empty captions to be filled at run time from the fragments `Every …
hours.` and `Up to … minutes after … player(s) are left out.` (strings
`0x050c`, `0x050d`, `0x0510`, `0x0511`, `0x0518`). The `TIMER` struct behind it
has the fields to match: `mdForce`, `fAutoGenWhenIn`, and a union of `hrsForce`
with `minForce:12, cPlr:4`.

**None of it works in 2.7j.** Read out of `stars.2.7j.exe`:

* `DrawHostOptions` (`1020:7706`) is ten instructions — `push bp; mov bp,sp;
  sub sp,2; push si; push di; pop di; pop si; mov sp,bp; pop bp; retf`. It
  draws nothing, so the two empty captions stay empty and the numbers are never
  painted.
* `HostOptionsDialog` (`1020:75ce`) handles `WM_PAINT` (calling that stub),
  `WM_ERASEBKGND`, `WM_INITDIALOG`, `WM_CTLCOLOR` and `WM_COMMAND` for OK,
  Cancel and Help — and nothing else. It never reads a control, and never sets
  one from `vtimer`.
* Nothing in the program writes `vtimer` (`1120:3ef0`) except one instruction
  in `InitStuff`, `mov word ptr [0x3ef2], 1` — `fAutoGenWhenIn = 1`. Every
  other reference is the same four-part test
  `(!gd.fAllAis && (vtimer.fAutoGenWhenIn || vtimer.mdForce))`, and `mdForce`
  is never anything but zero.
* The host dialog's template has no `Options` button either: `IDC_HOST_OPTIONS`
  (`0x405`) is handled in `HostModeDialog` but no control carries that id.

So the feature was taken out of the interface and left in the code. Auto generate
has exactly one setting, hard-wired on: *when all players are in*. The original's
own `fAutoGenWhenIn = 1` makes the button live in every game with a person in it.

## Time since last change

`ctickLast` is reset whenever a player's status changes, and the dialog redraws
on a **ten-second timer** — the original's `SetTimer(hwnd, 0, 10000, NULL)` —
which is also when it scans again for order files. The elapsed time is written in
one of four formats: `%d seconds` under a minute,
then `m:ss`, then `h:mm:ss`, then `d days h:mm:ss`.

## Who plays a seat

A press on a player's diamond opens a menu that says who gives the player's orders:
a person, the computer the seat was made for, or a computer that stands in for a
person who is away. The original flips the player's
password salt and marks the files again when this changes.

The **Password...** button sets the **host's** password, which is not the local
player's, and writes the host file at once. See `change-password.md` and
[the host's password](../formats/hst.md#the-hosts-password-changepassword-type-36).

The **Help** button is `WINHELP(HELP_CONTEXT, 0x440)` (`1020:753f`), the Host Mode
page of the guide (`help.md`).

## In the client

`crates/stars-client/src/dialogs/host.rs` is the dialog, with every control and text
of the original's. Opening a `.hst` shows it over the empty desktop, with none of
the game behind it. A new game with several people in it opens there too; one with
a single person opens that person's turn.

What differs:

* **Auto Generate** can be pressed only when every turn is in, and then generates one
  year. It does not wait for turns that are out, because no file can arrive in the page's
  own storage while it is open.
* A run of years shows **Stars! Progress** (`menus.md`), which the original's host does not
  unless its settings ask for it.
* **Wait for New** hands the turn in and does not open this dialog (`menus.md`).
* The list has no ` - HACKER` (`fHacker`) and never hides names (`fNoHostNames`): a race that
  costs too much is refused when it is chosen, and there is no `stars.ini` to put
  `NoHostNames` in.
* The **Auto Generate Options** dialog is not there, because it does nothing in the
  original either.

Games on a server need no host mode. The server generates them itself.
