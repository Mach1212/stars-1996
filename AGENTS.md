# Stars! 1996

## Specs

`notes/specs/` says what the USER wants, one document per topic, always as it stands now. When the USER
states a wish, a change or a decision, update the specs in the same turn, before the code. Only what the
USER said or accepted goes in: no history, no dates, no guesses. Read them before planning or reviewing.

## The original is the judge

The game is a rebuild of `STARS.exe`, release 2.60i. When the code, a document in `docs/` or another port
says one thing and the original does another, the original is right.

- **The engine** (`crates/stars-core`) has to generate the turn the original generates. Check a change with
  `tools/reference/oracle.c` and the `compare_turn` example, on several games and years.
- **Both draw from the same random numbers.** One draw too many or too few changes everything after it, so
  `compare_turn` with `PORT_TRACE`, beside the oracle's trace, shows the first step that is wrong. Fix that
  one first.
- `docs/` says how 2.60i works. Correct it where the original shows it to be wrong.
- What no kept game reaches is not proven either. Build a game that reaches it, and compare that.
- Passing tests do not prove a rule. Many were written from the same reading of the game as the code.

## Never commit

The original's program, help, art and texts, a serial number, or anything from 1Password.
