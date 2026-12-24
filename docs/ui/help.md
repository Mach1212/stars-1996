# The help viewer: the Help buttons and the Player's Guide

There is no help code in `STARS!.EXE`. Every Help button is one call of
`WINHELP(hwnd, szHelpFile, HELP_CONTEXT, id)` — the import at `14f8:029c`,
thirty-six call sites — and the Help menu's Player's Guide (`0x101`, F1) is
`WINHELP(…, HELP_INDEX, 0)` (`CommandHandler`, `1020:47c9`). Windows'
`WINHELP.EXE` then opens `STARS!.HLP`, the player's guide, on the topic
whose context number was given. The numbers, one per dialog, are tabled in
`../formats/help.md`, which is also where the file's format is.

## What WinHelp 3.1 shows

The viewer is Windows' own, so what the client reproduces is that program's main
window as Windows 3.1 shipped it:

- the caption is the file's title, `Stars! Player's Guide` (`|SYSTEM`
  record 1);
- a menu bar of **File, Edit, Bookmark, Help**;
- a button bar of **Contents, Search, Back, History** and — because the
  file's `[CONFIG]` runs `BrowseButtons()` — **`<<`** and **`>>`**. (The
  same section registers a Find+ button from a `hyprfind.dll`, which did not come
  with the game.)
- the window opens at 710 by 909 thousandths of the screen (`|SYSTEM`
  record 6), not maximised; its system menu and its button with the arrow down are
  Windows' (`reports.md`, The frame); as an icon it shows a book with a question mark
  drawn here, not WinHelp's own picture, which is not ours to ship, and F1 opens it
  again;
- a topic's **non-scrolling region** across the top — the title and, on
  most pages, a green link to the section it belongs to — on white (the
  record's `RgbNsr`), with a rule under it; then the **scrolling region**;
- **hotspots** in green, underlined; a click on one either **jumps** to a
  topic or raises a **popup** — a bordered box at the pointer holding the
  topic, which goes away at the next click or Escape;
- **pictures**, some of them maps: the contents page is one picture of the
  game's screen with eight hotspots on it.

Two numbers the game asks for — the password prompt's `0x441` and the
save-on-exit question's `0x442` — and the menu's `0x9c1` (`0x32ca`) are not
in the file's map. WinHelp answers those with *Help topic does not exist*,
and so does the client.

## Search

WinHelp's Search dialog: *Type a word, or select one from the list* over
the file's keyword list (`|KWBTREE`, 413 words), a **Show Topics** button
that lists the topics the word is filed under (`|KWDATA`, titled from
`|TTLBTREE`), and **Go To** for the one picked. Typing narrows the list to
the words that start with what was typed; picking a word shows its topics
at once, as a double-click does in WinHelp.

## History

WinHelp's *Windows Help History* window: the topics shown this session, the
latest first and as often as they were shown. It opens with the one before the
topic on show chosen. A double click or Enter goes to the chosen one and brings
the guide to the front.

## Keys

The underlined letters of the button bar work without Alt. **Tab** and
**Shift+Tab** go through the hotspots that show and invert the one they came to,
and **Enter** follows it. The arrows, Page Up, Page Down, Home and End scroll.
Escape and Backspace do nothing.

## Pop-ups

A pop-up is laid out as wide as the window, and its box is as wide as its longest
line and eighteen pixels, but no narrower than a third of the window. It hangs
under its hotspot, or stands above it where there is no room. A hotspot in it can
be clicked; a press anywhere else, or a key, closes it and does nothing more.

## Back and browse

**Back** retraces the topics shown, one at a time, and is disabled at the
bottom of the stack. **`<<`** and **`>>`** follow the file's browse
sequences (the topic header's `BrowseBck` / `BrowseFor`) and are disabled
at either end of one — the contents page starts a sequence, so `<<` is
dead there.

## Text

The file names 43 fonts (`|FONT`): Helv and Arial at 8 to 14 points,
Courier for tables of figures, Symbol for a bullet or two. Sizes are the
file's, in half points, at ninety-six dots an inch; the colours are the
file's, with its (1, 1, 0) — WinHelp's "the window's text colour" — drawn
black. Paragraph spacing, indents, alignment and the tables' column widths
(`docs/formats/help.md`) and tab stops are honoured.

Bold and italic text have faces of their own. Of the 134 pictures 129 are bitmaps;
the other five are metafiles around a small bitmap, which is what is shown.

## Which button asks for what

| where | button | context | routine and site |
|-------|--------|---------|------------------|
| Help menu | Introduction | `0x1195` | `CommandHandler` `1020:479e` |
| Help menu, F1 | Player's Guide | *contents* (`HELP_INDEX`) | `1020:47c9` |
| Cargo Transfer | Help | `0x433` | `TransferDlg` `1050:59be` |
| Ship Transfer | Help | `0x438` | `TransferDlg` `1050:59b7` |
| Production | Help | `0x423` | `ProdCommandHandler` `10d0:3393` |
| `<Customize>` | Help | `0x452` | `ZipProdDlg` `10d0:5d8e` |
| Ship Designer | Help | `0x42a`; `0xbdf` in the editor | `SlotDlg` `10c8:25cf`, `25c8` |
| Research | Help | `0x42e` | `ResearchDlg` `10d8:088f` |
| Battle VCR | Help | `0x43a` | `VCRDlg` `10e8:18b3` |
| Battle Plans | Help | `0x439` | `BattlePlansDlg` `10f0:16ac` |
| Player Relations | Help | `0x43b` | `RelationsDlg` `10f0:0434` |
| Merge Fleets | Help | `0x453` | `MergeFleetsDlg` `1080:35f7` |
| Race Wizard, pages 1–6 | Help | `0x3ff`, `0x41d`, `0x420`, `0x408`, `0x411`, `0x421` | `RaceWizardDlg1`…`6` |
| Game Parameters, steps 1–3 | Help | `0x3f4`, `0x3fc`, `0x3fd` | `NewGameDlg`…`3` |
| Change Password | Help | `0x43c` | `NewPasswordDlg` `1040:5f65` |
| Password prompt | Help | `0x441` — *not in the file* | `PasswordDlg` `1040:5c5f` |
| Host Mode | Help | `0x440` | `HostModeDialog` `1020:753f` |
| Score sheet | Help | `0x455` | `ScoreXDlg` `1108:12c1` |
| Find | Help | `0x43d` | `FindDlg` `1058:9400` |
| Tutor | Hint | `tutor.idh` — the topic the page's checks leave as they fail; see `tutorial.md` | `TutorDlg` `10f8:01bd` |

The race wizard's first page, `0x3ff`, points into the middle of a topic
block rather than at a topic header: the offset lands in the text of
*Step 1: Basic Definition*, whose header is the block before's
`LastTopicHeader`, which is how WinHelp resolves it too.

## In the client

`stars_formats::HelpFile` reads the file (`../formats/help.md`), and
`crates/stars-client/src/guide/` shows it:

| file | what |
|------|------|
| `mod.rs` | what the window shows (`Guide`): the topic, the way back, the topics seen; `guide::open` is `HELP_CONTEXT`, and without a number `HELP_INDEX` |
| `window.rs` | the window with its menu, button bar, title region and text |
| `layout.rs` | the text, tables and pictures of a topic, laid out for a width |
| `popup.rs` | the pop-ups |
| `search.rs`, `history.rs` | WinHelp's Search and History |
| `find.rs` | **Find+**, a search by words over every topic |
| `index.rs` | **Index**, the keywords and the titles of the topics in one list |

Find+ and Index have buttons of their own beside WinHelp's six. The file is read
from the pack that is made of a copy of the original. The place and size of the
window are kept in the settings, as WinHelp keeps them in `WIN.INI`.

| `copy.rs`, `annotate.rs` | **Edit > Copy** and **Annotate**, over the multi-line field of `win/memo.rs` |
| `bookmark.rs` | **Bookmark > Define**, the bookmarks in the menu, and **More...** |
| `about.rs` | **Help > About Help** |

## The menus

WinHelp 3.11's menus, seen in a pod of Windows for Workgroups 3.11, are **File**: Open...,
Print Topic, Print Setup..., Find+ (added by the file's `[CONFIG]`), Exit; **Edit**: Copy...,
Annotate...; **Bookmark**: Define..., then the bookmarks; **Help**: How to Use Help,
Always on Top, About Help.... All are enabled there. In the client:

- **Edit > Copy...** opens WinHelp's *Copy* dialog: *Select text to copy to the Clipboard*
  over the topic's words in a field with bars both ways, **Copy** (the default button) and
  **Cancel**. The words are the lines of each text record as the window lays them out, one
  to a line, a picture ending a line; the paragraphs of a table's row run together on one
  line; an empty line after every record; and the file's copyright (`|SYSTEM` record 2) last,
  which is what WinHelp 3.1 makes of a topic. Copy puts what is selected on the clipboard, or
  everything when nothing is. The words can be changed before. Enter presses Copy and Escape
  Cancel, from the text too. It can be made larger; its place and
  size are kept as `C_WindowPosition`, as WinHelp keeps them in `WIN.INI`.
- **Edit > Annotate...** opens *Annotate*: a field for the note, **Save**, **Cancel**,
  **Delete**, **Copy** and **Paste**. Save and Copy are gray while the note is empty, Delete
  while the topic has no note kept; Paste is never gray, as the clipboard cannot be read until
  it is asked for (`Wish::Paste`, which the page answers by typing the clipboard's text).
  Enter breaks the line twice in the field, as WinHelp's does, and Escape does nothing there.
  The note is kept per topic (`Annotation<topic>`), and a topic with one shows WinHelp's
  green paper clip before its first line, which moves along by the clip's width; a click on it
  opens the dialog. The place and size are kept as `A_WindowPosition`.
- **Bookmark > Define...** opens *Bookmark Define*, the name filled in with the topic's title
  and selected, the bookmarks listed by name, **OK**, **Cancel** and **Delete**. OK names
  the place on show, topic and scroll position (`Bookmark1` and on, in the order made), and
  says *Bookmark with this name already exists* for a name taken. A line of the list puts its
  name in the field; Delete removes the bookmark of that name. The menu lists the first nine
  bookmarks as numbered lines, and **More...** when there are more, which opens *Bookmark*:
  *Go To Bookmark* over all of them by name. A bookmark goes to its topic at its scroll
  position.
- **Help > Always on Top** has a check mark, and the window lies above every other, the
  main window included, until it is chosen again; WinHelp forgets it as it closes, and so
  does the client.
- **Help > About Help...** is the box Windows for Workgroups 3.11 shows for WinHelp: *Help*,
  *Microsoft Windows for Workgroups Version 3.11*, Microsoft's copyright, *Help Version
  3.10.425*, the file's copyright, who the product is licensed to (the template's *Unknown
  User* and *Unknown Organization*, as there is no Windows to ask), the product number,
  and the memory and system resources free, which in the browser are what is left of the four
  gigabytes a WebAssembly program may have, in kilobytes and in percent. The icon is the
  question mark of the message boxes, not WinHelp's own.

Three lines stay gray, as there is nothing behind them here:

- **File > Open...** opens another help file; the game has one, and it is in the pack, not in
  a folder the file dialog could list.
- **File > Print Setup...** sets up a printer; the browser has none. In the pod, where no
  printer is installed, it says *No default printer* and *Unable to setup printer*. **Print
  Topic** gives the topic as a text file instead.
- **Help > How to Use Help** opens `WINHELP.HLP`, Windows' help on help, which is not
  here; the pod, which lacks it too, says *Cannot open Help file*.

`guide_check`, an example of `stars-client`, lays every titled topic out and lists
what the guide would not show as the file means it:

```sh
cargo run --release -p stars-client --example guide_check -- <folder with STARS!.HLP>
```
