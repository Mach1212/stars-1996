# The password dialogs

Two dialogs, and they are not the same one. `IDD_NEW_PASSWORD` (141) sets the
password; `IDD_PASSWORD` (140) asks for it.

## Change Password

Commands (Change Password...), the **last item** of that menu (id `0x10e`, no
accelerator). `NewPasswordDlg`, `IDD_NEW_PASSWORD` (141).

### The template

199x70 dialog units, eight controls, of which two are the labels:

| id      | control  | x, y | w x h | what it is                    |
|---------|----------|------|-------|-------------------------------|
| `0xffff`| static   | 6, 6 | 60x12 | `New Password:`               |
| `0x10c` | edit     | 68, 4 | 73x14 | `ES_PASSWORD`                |
| `0xffff`| static   | 6, 24 | 60x12 | `Retype Password:`           |
| `0x10d` | edit     | 68, 22 | 73x14 | `ES_PASSWORD`               |
| `1`     | button   | 155, 4 | 40x14 | `OK`                        |
| `2`     | button   | 155, 22 | 40x14 | `Cancel`                   |
| `0x76`  | button   | 155, 40 | 40x14 | `&Help`                    |
| `0x7e2` | static   | 8, 47 | 135x23 | the note, filled in at run time |

The three buttons run down the right at `x = 155`, each 40 by 14 and eighteen
apart — the same column, at the same pitch, as the prompt's. The note is the
widest thing on the dialog and sits under everything else.

**There is no box for the old password**: the game stores a salt of the password rather than the password (see
`docs/formats/orders-x.md` and `stars_formats::password`), and anyone who can
open the file can change it. The dialog only asks for the new one, twice.

`WM_INITDIALOG` sends both edits `EM_LIMITTEXT` with **16**, so sixteen
characters is what can be typed — one short of the seventeen the buffer behind
them would take (`GetWindowText(..., 0x12)`). Both constants are in
`stars_formats::password`.

### What OK does

The two boxes are folded to salts and **the salts are compared**, not the text:

```c
lSalt  = LSaltFromSz(new);
lSalt2 = LSaltFromSz(retype);
if (lSalt2 != lSalt) { alert; focus and select the first box; stay open; }
```

Two strings that fold together therefore count as the same password. That is of no
consequence, as a salt is all the game ever compares. On a mismatch a message box
(string `0x00eb`) says so, and the first box gets the keyboard.

When they match:

* **a player** logs the salt as an `rtChgPassword` record — `WriteMemRt(0x24, 4,
  &lSalt)`, order type 36 with a four-byte payload;
* **the host** (`idPlayer == -1`) sets the salt and writes the host file there
  and then, rolling back if the write fails. The salt goes into the `.hst` as a
  type-36 block after the player blocks — see
  [`../formats/hst.md`](../formats/hst.md#the-hosts-password-changepassword-type-36).

That difference is what the note at the bottom of the dialog says: string
`0x035c` for a player, because the new password travels in the turn they submit
and only binds from the next one, and string `0x035d` for the host, because a
host password is effective immediately. In host mode the **caption** also
changes, to string `0x035e`, `Change Host Password`.

An empty password is how a password is removed: `LSaltFromSz("")` is `0`, and
`0` means none.

## The prompt

`PasswordDlg`, `IDD_PASSWORD` (140), put up by `FCheckPassword` (`1040:58d8`).
145x60 dialog units and five controls: a static filled at run time (string
`0x035f`, *Enter the password:*) at 6, 6; one `ES_PASSWORD` edit (`0x10c`) at
6, 22; and OK, Cancel and Help down the right at `x = 96`, each 40 by 14 and
eighteen apart. Its caption is just `Stars!`. The edit is limited to **fifteen** characters — one fewer than the
Change Password dialog allows.

### When it appears

`FCheckPassword` asks for nothing at all if any of these holds:

* the file carries no password (`lSaltCur == 0`);
* it is the password already given this session (`lSaltLast == lSaltCur`),
  which is why the same password is asked for once rather than once per file;
* the player is a computer player (`fAi`);
* `stars.ini`'s `[Misc] DefaultPassword` (`vszDefPass`) folds to the same salt.
  A password kept there is stored in plain text, which is worth knowing before
  keeping one.

Otherwise it prompts — except in validate mode, where it fails instead of
asking, because there is nobody there to answer.

Which salt is being asked for comes from the file being loaded: a player's file
names its player in the header and that player's salt is the one
(`lSaltCur = rgplr[iPlayer].lSalt`), while a host file names none and is guarded
by the host's own salt, which it carries in a type-36 block after the player
blocks.

### Getting it wrong

The typed text is folded and compared against the salt. A wrong answer is
counted in `vcPasswordFailures` — a session-long counter that is never reset —
and costs a **wait** before the next attempt, from a three-step ladder:

| failures so far | wait |
|-----------------|------|
| under 10        | 1 second |
| under 100       | 5 seconds |
| 100 or more     | 10 seconds |

The original calls `Delay` with those three constants, which freezes the program.
That ladder is the only thing standing between a stored salt and a dictionary.

A right answer is remembered (`lSaltLast = lSaltCur`), and the loader carries
on. **Cancelling fails the load** — the original goes `goto LError` — so the
file is dropped and whatever was already open stays open.

### Who gets asked

Only somebody at the keyboard. With `ini.fValidate`, the batch mode,
`FCheckPassword` refuses instead of asking, because there is nobody to answer.

The salt gates the interface and has never encrypted anything, so `stars-formats`
and `stars-core` read a file under a password without asking. Every real save in
`fixtures/` carries a salt, and the test that encodes them all again is this case.

## In the client

`crates/stars-client/src/dialogs/password.rs` has both dialogs
(`NewPasswordDialog`, `PasswordDialog`). `files::open_file` says which salt a file is
under: the player's, the race's or the host's. The password typed last opens
everything under the same one without asking again (`World::is_locked`), and the
host's new password is written into the `.hst` at once
(`files::set_host_password`).

What differs from the original:

* there is no wait after a wrong password;
* `DefaultPassword` is not read, and there is no batch mode.

The **Help** buttons ask for `0x43c` (`NewPasswordDlg`, `1040:5f65`) and `0x441`
(`PasswordDlg`, `1040:5c5f`). The guide has no page for the second, and says so. See
`help.md`.
