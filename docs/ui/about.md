# The About box: Help (About Stars!...)

The addresses, string numbers and counts below are release 2.7j's. The client has 2.60i's.

`CommandHandler` answers menu id `0x63` (`1020:3050`) with
`DialogBox(hInst, 90, hwnd, About)`; `About` is at `1018:1252`.

## The template

Dialog resource 90, `About Stars!`, 192 by 175 dialog units in MS Sans
Serif 8:

| id | class | at | text |
|----|-------|----|------|
| — | static, `SS_ICON` | 8, 8, 18×20 | `StarsIco` — the game's icon |
| — | static, centred | 36, 8, 156×8 | `Stars! for Microsoft Windows` |
| — | static, centred | 36, 18, 156×17 | `The Advanced Interstellar Strategy Game` |
| `0x401` | static, centred | 4, 32, 184×8 | `Demo Version` — overwritten at `WM_INITDIALOG` |
| — | static, centred | 4, 48, 184×8 | the copyright line |
| — | static, centred | 4, 60, 184×66 | `Published by empire Interactive` |
| `0x41f` | static | 4, 70, 184×66 | empty — the credits roll through it |
| — | static, centred | 4, 140, 184×8 | the web address |
| `0x76` | button | 32, 156, 48×14 | `&Order Info...` |
| `0x1` | button | 112, 156, 48×14 | `OK` |

The publisher's static is 66 units tall and overlaps the credits; that
is the resource as shipped, and since a centred static draws on its top
line nothing shows for it.

## What the procedure does

- `WM_INITDIALOG` (`1018:12a0`): `iAbout1st = -11`, `iAboutPartial = 0`;
  control `0x401` gets `SzVersion()`, and a fifty-millisecond timer
  starts (`SetTimer(hwnd, 0xe, 0x32, 0)`).
- `SzVersion` (`1018:1212`) is `wsprintf(idsVersionD02dC, 2, 0x3c, 'j')`
  — the string is `Version %d.%02d%c`, so the box says **Version
  2.60j**. (The file is called 2.7j; the box does not.)
- `WM_ERASEBKGND` fills the client with `hbrButtonFace`; `WM_CTLCOLOR`
  hands every static the same brush.
- `WM_TIMER` (`1018:1320`) is the roll. `iAboutPartial += 2`; when it
  reaches `dyArial8` it is zeroed and `iAbout1st` steps on, wrapping to
  `-11` past `0x4e`. Then, on control `0x41f`'s DC, in `rghfontArial8[1]`
  (Arial 8 **bold**), button-face behind and `crButtonText` in front,
  clipped to the control: ten lines from `iAbout1st`, each `dyArial8`
  tall and centred (`RcCtrTextOut`), the first shifted up by the
  partial; lines below zero are skipped and the loop stops past `0x4c`.
  Line *n* is string `idsDesignProgramming + n` — `0x277` to `0x2c3`,
  seventy-seven of them: the two designers, the AI, the artists, the help
  file, the technical adviser, the music, the sound effects and thirty-five
  play testers, with blank lines between the headings. Starting at `-11`
  means the roll begins empty and the first line rises in from the
  bottom.
- `WM_COMMAND`: `1` or `2` (OK, Esc) kills the timer and ends the dialog;
  `0x76` runs dialog **97** — `empire Interactive Ordering Information`,
  172 by 124, six centred lines and an OK,
  with `OrderInfo` at `1018:151e` — over it.

## In the client

`crates/stars-client/src/dialogs/about.rs` lays the box out from the original's own
template, 90, with its icon, its texts and its version line, and opens template 97
over it with **Order Info...**. All of that is read from a copy of the original at
run time; none of it is in this repository.

The credits roll two pixels every 55 milliseconds, which is what a timer of 50
comes to on Windows 3.1. 2.60i has 69 lines of them, from string `0x270`. The first
line of the place where they roll is taken by a sentence of the client's own, which
says that this is a rebuild and not the original program; the credits go by below
it.

OK and Escape close either box, and the frame can't be used while one is open.
