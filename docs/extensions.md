# Extensions

Whoever runs a server can extend the game without changing it. An extension is a folder in
`EXTENSIONS_DIR` with a file `extension.json`:

```json
{
  "name": "Night watch",
  "description": "Tells our chat when a year has begun, and paints the toolbar black.",
  "script": "night.js",
  "hooks": [{ "url": "https://chat.example.com/stars", "secret": "a long random word" }]
}
```

Everything but the name can be left out. The server reads the folders when it starts, and serves their files
under `/extensions/<folder>/`.

## Scripts

A script is a JavaScript module that runs in the page of everyone who plays on the server. Its default export
is called once with an object:

| | |
|---|---|
| `base` | the address of the extension's folder |
| `ask(ask)` | asks the server something as the player, and promises the answer |
| `onNews(listener)` | calls `listener` with everything the server tells the player: `{ lobby }` or `{ turn }` |
| `setPicture(bitmap, address)` | shows a picture of the extension in the place of a bitmap of the original, by its number |

```js
export default async function (stars) {
  await stars.setPicture(178, "toolbar.png");
  stars.onNews(({ turn }) => {
    if (turn) new Notification(`It is the year ${2400 + turn.year}`);
  });
}
```

## Hooks

The server sends each address a `POST` when a game starts (`"event": "started"`), a year begins
(`"new_year"`) or a game ends (`"ended"`), with the game as everyone may see it. The header
`x-stars-signature` is `sha256=` and the HMAC of the body with the hook's secret, in hex.

## Programs that play

A program can do whatever a player can, so a computer player of your own is a program that takes a seat. It
signs in with a key: `Multiplayer > Account > New Key...` makes one for its account.

```sh
curl https://stars.example.com/api/ask --header "Authorization: Bearer stars_..." \
  --json '{ "open_turn": { "game": "3ufm8szjhn" } }'
```

The body is one `Ask` of [`crates/stars-protocol`](../crates/stars-protocol/src/lib.rs), the answer an
`Answer`, both as JSON, with files as base64. What is refused comes back with the status 422 and the reason
as text. A turn comes as the files the original wrote for a player (`.xy`, `.m`, `.h`), and
`save_orders` takes their `.x`. `crates/stars-formats` reads and writes all of them, and `docs/formats/`
describes them.

To hear of a new year at once, open a WebSocket at `/online`, or use a hook.
