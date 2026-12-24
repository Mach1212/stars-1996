# How the original works

What is known about Stars! 2.60i and what the rebuild goes by, plus how to run and extend a server.

| Path | What it is |
|---|---|
| [`hosting.md`](hosting.md) | running a server of your own |
| [`extensions.md`](extensions.md) | extending the game on your server, and programs that play |
| [`formulas/`](formulas) | the rules: one document for each part of a turn, and the computer players in [`ai.md`](formulas/ai.md) |
| [`formats/`](formats) | the files: `.xy`, `.hst`, `.m`, `.h`, `.x` and `.r`, record by record, and the resources of `STARS.exe` |
| [`rng/`](rng) | the random numbers |
| [`ui/`](ui) | the screens: one document for each window |
| [`vectors/`](vectors) | inputs with the results they have to give, which the tests read |
| [`templates/`](templates) | what a new document of each kind starts from |

## What to trust

The original is right, whatever a document says. Most of the documents describe release 2.7j, and 2.60i where
it was found to differ. Not every line has been checked against 2.60i. `tools/reference/` runs the original to
find out.

An address like `28:2f52` or `10e0:444c` is a place in the original's code, as segment and offset. The short
segments are 2.60i's, the long ones 2.7j's.
