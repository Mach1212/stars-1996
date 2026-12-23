<img src="assets/icon.svg" width="64" height="64" alt="">

# Stars! 1996

Stars! is a turn-based space strategy game for Windows 3.1, from 1996. This is a rebuild of it in Rust
that runs in the web browser as WebAssembly, without an emulator, and with multiplayer over a server
instead of files sent by email.

**It is not playable yet.** What works so far is the ground to build it on: the original running where a
program can drive it, and its turn generation as a reference to check the new engine against.

## What is here

| Path | What it is |
|---|---|
| `notes/specs/` | what the game, its multiplayer and its hosting should be |
| `tools/reference/` | runs the original, to compare the rebuild with |

## Comparing with the original

The original is not in this repository. The tools need a folder with your own copy of `STARS.exe`,
release 2.60i (SHA-256 `5770dade2db0e11918631d5c128c0bf7ab48e371f7b2267a4ff02531bb8e198e`).

**Its turns.** `oracle` runs the original's own machine code without its interface. The same game and the
same seed always give the same turn:

```sh
tools/reference/build-oracle.sh /tmp/oracle
/tmp/oracle/build/oracle STARS.exe <game folder> <BASE> <turns> <seed>
```

**Its interface.** `original.sh` starts it in Windows for Workgroups 3.11 in DOSBox-X, on a display of its
own that `xdotool` can drive. The folder also needs `STARS!.HLP` and an installed `WINDOWS`:

```sh
export STARS_REFERENCE=<folder>
tools/reference/original.sh start <game folder> 'S:\GAME.M1'
tools/reference/original.sh shot screen.png
tools/reference/original.sh stop
```

## License

The code is under the [MIT license](LICENSE). Stars! itself, its art and its texts belong to their owners.
