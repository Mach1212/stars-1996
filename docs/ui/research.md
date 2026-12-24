# The Research dialog

- **Status:** verified against 2.60i, pictures, numbers and orders, for
  players of several races between 2401 and 2500; the panel of a coming part
  comes with the Technology Browser (below)
- **In the program:** `ResearchDlg`, `DrawResearchDlg`, `FTrackResearchDlg`;
  the template `IDD_RESEARCH` (127)
- **Manual reference:** `MANUAL.PDF` chapter 8
- **Implemented in:** `crates/stars-client/src/dialogs/research.rs`
  (`ResearchDialog`); the numbers come from `stars_core::research` and
  `stars_core::production::projected_research_spending`

Reached with **F5** and from Commands (Research..., command 126). Two columns:
the six fields of study with what they will bring, and what is being
researched now.

## The controls

| id | control |
|----|---------|
| `0x431`…`0x436` | the six fields, as radio buttons |
| `0x43b` | the **Next field to research** list |
| `2`, `0x76` | **Done** and `&Help`, topic 1070 |

The template has their kinds and words only; `WM_INITDIALOG` gives the window
its size and every control its place, from the widest field name and the widest
label. There is no Cancel: Done and Escape both close the dialog and **keep**
what was set. That writes one two-byte order (log record type 34) with the
percentage and the two fields, the next one in the high half of its byte, and
only when something is other than it was.

## Technology Status

The six fields with the level held in each, headed `Field Of Study` and
`Current Level`. Levels run 0 to 26.

## Expected Research Benefits

What the coming levels **of the chosen field** will bring. The dialog walks
every part of every kind, asks how far off it is for a player who researches
that field, and lists those between one and nine levels away, the nearest
first. A part that waits for any other field as well is not counted down and
does not appear, and neither does one that a racial trait forbids. A race with
Total Terraforming is not told of the parts that change gravity, temperature or
radiation alone.

The next level is green, the three after it are dark blue, and the rest is
black. As many lines show as fit between the fields and the foot of the dialog.
The pointer over a line becomes the arrow with the question mark; a press shows
the part's panel, the one of the Technology Browser, while it is held.

## Currently Researching

* `%s, Tech Level %d` — the field and the level being worked on, one above what
  is held;
* `Resources needed to complete:` — that level's cost less what the field has
  banked, or **`Maxed Out`** at level 26;
* `Estimated time to completion:` — the remaining cost by the budget, rounded
  up; **`Never`** when nothing is budgeted. A race with **Generalized
  Research** sends only half its budget to the field in hand, so that takes
  twice as long;
* `Next field to research:` — eight choices: `<Same field>`, the six fields,
  and `<Lowest field>`, stored as 6, 0…5 and 7.

## Resource Allocation

* `Annual resources from all planets:` — the sum over the player's planets.
* `Total resources spent on research last year:` — what the host wrote down.
* `Resources budgeted for research:` — the percentage, with two arrows beside
  it. A press changes it by one, with **Shift** by ten; Ctrl makes no
  difference. Held, an arrow goes on after about a quarter of a second, nine
  times a second: the game asks for every 80 milliseconds, and the clock of
  Windows 3.1, which goes in steps of 55, makes that 110.
* `Next year's projected research budget:` — not simply that percentage: a
  planet with an **empty queue** gives research everything it makes, and one
  with a queue gives the percentage **plus whatever the queue fails to spend**.
  The second is a year of the queue carried out, stopping rules and alchemy
  included; see `production.md`.

Below, a race with **Generalized Research** or **Bleeding Edge Technology** has
a line for each that says so, because both change how research behaves. A press
on the line shows, while it is held, what the trait does.

## What is left

* The panel over a line of the benefits. A press asks for it through
  `open_part_note` in `main_window/command/mod.rs`, which shows nothing until the
  Technology Browser's panel is there (`technology-browser.md`).
