# The Battle Plans dialog

- **Status:** verified against 2.60i, pictures and orders, for players of
  two races in 2401 and 2450 and in a game with one person in it
- **In the program:** `BattlePlansDlg`, `NewPlanNameDlg`,
  `FDeleteBattlePlan`; the templates `IDD_BATTLE_PLANS` (2013) and
  `IDD_RENAME` (2019)
- **Manual reference:** `MANUAL.PDF` p. 15-14
- **Implemented in:** `crates/stars-client/src/dialogs/battle_plans.rs`
  (`BattlePlansDialog`) and `dialogs/rename.rs`
  (`RenameDialog::battle_plan`); the tile opens it through
  `open_battle_plans` in `main_window/command/mod.rs`

A player carries a short list of battle plans and a fleet points at one of
them by its number; this dialog edits one plan at a time. It opens from
Commands (Battle Plans..., command 2012), with **F6**, and with the first line
of the **Battle Plan** list in the Fleet Composition tile.

## The template

239x115 dialog units:

| id      | control  | what it is                                    |
|---------|----------|-----------------------------------------------|
| `0x817` | button   | `&Delete`                                      |
| `0x41c` | button   | `&Copy`                                        |
| `1`     | button   | `Close`, the default button                    |
| `0x76`  | button   | `&Help`, topic 1081                            |
| `0x41e` | combo    | `&Plan:` — the player's plans by name          |
| `0x41b` | button   | `&Rename...`                                   |
| `0x41f` | combo    | `P&rimary Target:`                             |
| `0x420` | combo    | `S&econdary Target:`                           |
| `0x421` | combo    | `&Tactic:`                                     |
| `0x422` | combo    | `Attack &Who:`                                 |
| `0x41d` | checkbox | `D&ump Cargo`                                  |

The lists stand on the gray of the dialog, not on white. They are filled when
it opens, and **the number of a line is the value that is stored**, which is
what fixes the enumerations below.

## The enumerations

**Tactic** (strings `0x194`–`0x199`), the low nibble of byte 1:

| value | name                    |
|------:|-------------------------|
| 0     | Disengage               |
| 1     | Disengage if challenged |
| 2     | Minimize damage to self |
| 3     | Maximize net damage     |
| 4     | Maximize damage ratio   |
| 5     | Maximize damage         |

**Primary / secondary target** (strings `0x18c`–`0x193`), the two nibbles of
byte 2:

| value | name               | value | name             |
|------:|--------------------|------:|------------------|
| 0     | None/Disengage     | 4     | Bombers/Freighters |
| 1     | Any                | 5     | Unarmed Ships    |
| 2     | Starbase           | 6     | Fuel Transports  |
| 3     | Armed Ships        | 7     | Freighters       |

**Attack who** (strings `0x78`–`0x7b`), byte 3: `Nobody`, `Enemies`,
`Neutrals & Enemies`, `Everyone`, and then every **other** player by name,
stored as `4 + player`. The list has no line for the player, so the numbers
after his own are one apart. In a game with one person in it (bit 2 of the
game's flags) the list holds `Everyone` alone and is disabled.

**Dump Cargo** is bit 7 of byte 1, the bit above the one that deletes a plan.

## Which plan is shown

The dialog opens on the plan of the selected fleet, and on the first when a
planet is selected. **The first plan can be neither renamed nor deleted**: both
buttons are disabled while it is shown. Close and Escape both close the dialog
and keep what was changed. Opened from a fleet's tile, the fleet gets the plan
that was shown last.

## When the host is told

The dialog works on a copy of the plan shown and writes it down (log record
type 30) when the player goes to another plan, copies, deletes or closes, if it
counts as changed. It counts as changed as soon as one of the four lists of
targets, tactic and opponents says anything at all: it gets the keyboard or
loses it, its list drops or closes, or another line is chosen. Going through
the lists with Tab therefore writes the plan as it was. The same plan chosen
again for a fleet writes nothing.

## Copy, Rename and Delete

* **Copy** makes a plan like the one shown, last in the list, and asks for its
  name. The name offered counts up: `(n)` at the end becomes the next digit,
  with `(0)` after `(9)`, and any other name gets ` (2)`, unless it is longer
  than 27 letters. Cancel keeps the plan with the name offered. A player can
  have **fifteen** plans; Copy does nothing then, though the host takes a
  sixteenth.
* The dialog for a **name** takes 31 letters. It opens 70 pixels right of and
  below the corner of this one, and leaves no trace of where it was put.
* **Delete** asks (string `0x34a`) when a fleet uses the plan. Every fleet at or
  past the plan moves one down, and the plan before it is shown.

The question for a name has the pressed button for its owner in 2.60i, so a click on this
dialog brings it to the front and the question waits unseen behind it. The client keeps
the question above.

After the dialog for a name the keyboard is on the first button that can be
used, while the button that was clicked goes on looking like the default one;
Enter closes the dialog then. When the last deletion brings the first plan and
disables Delete under the keyboard, no key does anything until the mouse gives
the keyboard to another control: that is Windows', and is kept.

## Where the client differs

* **A deletion is written once.** With one of the four lists having the
  keyboard, Alt+D on a plan that a fleet uses writes the deletion **twice** in
  2.60i: the question takes the keyboard from the list, the plan counts as
  changed, and going over to the plan before writes it again with the mark of
  a deleted one. The host then deletes the next plan too.
* **The tile shows the plan the fleet has.** 2.60i works on a copy of the
  selected fleet, and goes on showing the plan from before the dialog was
  opened, until the fleet is selected anew. After a deletion that copy still has
  the old number, which the dialog opens on the next time.
* **The dialog can be used after the question about fleets.** 2.60i leaves it
  with a white title and deaf to every key until it is clicked, and lets it be
  closed below the open question.
