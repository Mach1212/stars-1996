<img src="assets/icon.svg" width="64" height="64" alt="">

# Stars! 1996

Stars! is a turn-based space strategy game for Windows 3.1, from 1996. This is a rebuild of it in Rust
that runs in the web browser as WebAssembly, without an emulator, and with multiplayer over a server
instead of files sent by email.

**Play it at <https://stars.mach12.net>**, alone against computer players or with others.

## What is here

| Path | What it is |
|---|---|
| `crates/stars-core/` | the engine: a game's state, its turns and its computer players |
| `crates/stars-formats/` | reads and writes the original's files |
| `crates/stars-client/` | what a player sees: the windows, drawn like the original's at any size |
| `crates/stars-web/`, `web/` | the client as WebAssembly, the page it runs in, the homepage and the chatbot's page |
| `crates/stars-server/` | sends the game to browsers, hosts games between people and runs the chatbot |
| `crates/stars-dosbox/` | runs the original in DOSBox, for the chatbot to compare the rebuild with |
| `crates/stars-protocol/` | what the client and the server say to each other |
| `deploy/` | a Helm chart for a server of your own |
| `docs/` | how the original works: its formulas, files and screens |
| `notes/specs/` | what the game, its multiplayer and its hosting should be |
| `tools/reference/` | runs the original, to compare the rebuild with |

The tests read saved games that are fetched separately:

```sh
tools/fetch-fixtures.sh
cargo test --workspace
```

## Running it

The server needs a folder with your own copy of `STARS.exe` and `STARS!.HLP`, release 2.60i, for the
pictures and texts:

```sh
nix develop
tools/build-web.sh /tmp/web
ORIGINAL_DIR=<folder> WEB_DIR=/tmp/web DATA_DIR=/tmp/data cargo run --release --package stars-server
```

Then open <http://localhost:8080>. [docs/hosting.md](docs/hosting.md) says how to host it for others, with
Docker or Helm, and [docs/extensions.md](docs/extensions.md) how to extend it.

## Comparing with the original

The original is not in this repository. The tools need a folder with your own copy of `STARS.exe`,
release 2.60i (SHA-256 `5770dade2db0e11918631d5c128c0bf7ab48e371f7b2267a4ff02531bb8e198e`).

**Its turns.** `oracle` runs the original's own machine code without its interface: first the computer
players' orders, then the turn. The same game and the same seed always give the same files, and
`compare_turn` generates the turn with the engine and lists every record that differs:

```sh
tools/reference/build-oracle.sh /tmp/oracle
/tmp/oracle/build/oracle STARS.exe <game folder> <BASE> orders <seed>
cp -r <game folder> <after>
/tmp/oracle/build/oracle STARS.exe <after> <BASE> turn <seed>
cargo run --release -p stars-core --features trace --example compare_turn <game folder> <after> <BASE> <seed>
```

**Its interface.** `original.sh` starts it in Windows for Workgroups 3.11 in DOSBox-X, on a display of its
own that `xdotool` can drive. The folder also needs `STARS!.HLP` and an installed `WINDOWS`:

```sh
export STARS_REFERENCE=<folder>
tools/reference/original.sh start <game folder> 'S:\GAME.M1'
tools/reference/original.sh shot screen.png
tools/reference/original.sh stop
```

`pod.sh` does the same in a pod on a Kubernetes cluster, in a namespace of its own:

```sh
tools/reference/pod.sh up one <game folder> 'S:\GAME.M1'
tools/reference/pod.sh do one key:F4 shot:screen.png
tools/reference/pod.sh down
```

## License

The code is under the [MIT license](LICENSE). The engine, the file formats and `docs/` began as
[stars-like-rust](https://github.com/dparnell/stars-like-rust), and the reference tools run on the harness
of [stars-decomp](https://github.com/recompgames/stars-decomp). Stars! itself, its art and its texts belong
to their owners.
