# Hosting a server of your own

One program, `stars-server`, sends the game to browsers and hosts the games people play against each
other. It needs very little: a folder, a copy of the original game, and for multiplayer a free account at
[Clerk](https://clerk.com), which keeps the players' accounts.

The original is not part of this project. The server takes the pictures, dialogs, texts and help from your
own copy of `STARS.exe` and `STARS!.HLP`, release 2.60i (the SHA-256 of `STARS.exe` is
`5770dade2db0e11918631d5c128c0bf7ab48e371f7b2267a4ff02531bb8e198e`).

## With Docker

```sh
docker run --publish 8080:8080 \
  --volume "$PWD/original:/original:ro" --volume stars-data:/data \
  --env DATA_DIR=/data --env PUBLIC_URL=http://localhost:8080 \
  ghcr.io/mach1212/stars-1996:latest
```

The program runs as user 65532, who has to be able to write to `/data`.

## With Helm

```sh
kubectl create namespace stars
deploy/upload-original.sh <folder with the two files> stars
kubectl create secret generic stars --namespace stars --from-literal=CLERK_SECRET_KEY=... --from-literal=SMTP_PASSWORD=...
helm install stars deploy/chart --namespace stars \
  --set url=https://stars.example.com --set existingSecret=stars \
  --set clerk.publishableKey=pk_live_... --set ingress.enabled=true
```

`deploy/chart/values.yaml` explains every value. There is one server and never a second beside it: it is
the one who knows who is online.

Where volumes belong to one node, a claim with [extensions](extensions.md) has to be on the node of the
claim with the original: fill it from a pod that mounts both.

## Settings

| Variable | What it is |
|---|---|
| `ORIGINAL_DIR` | the folder with the two files of the original. `/original` in the image |
| `WEB_DIR` | the page and the client, as `tools/build-web.sh` builds them. Set in the image |
| `LISTEN` | where the server listens, `0.0.0.0:8080` if it is not set |
| `PUBLIC_URL` | where people open the game. Links in emails lead there, and sign-ins for any other address are refused |
| `DATA_DIR` | the folder for people, games and turns |
| `SURREAL_ENDPOINT`, `SURREAL_USER`, `SURREAL_PASS`, `SURREAL_NAMESPACE`, `SURREAL_DATABASE` | a [SurrealDB](https://surrealdb.com) to keep them in instead |
| `CLERK_PUBLISHABLE_KEY`, `CLERK_SECRET_KEY` | the keys of your application at Clerk. Without them people can only play alone |
| `SMTP_HOST`, `SMTP_PORT`, `SMTP_USERNAME`, `SMTP_PASSWORD`, `SMTP_FROM` | your mail server, for invitations, new years, starts and ends. Port 465 speaks TLS from the start, any other switches to it. Without a host nobody gets email |
| `CHAT_API_KEY` | the key of the language model behind the chatbot at `/ask`. Without it, or without Clerk, there is no chatbot |
| `CHAT_API_URL` | a service that speaks OpenAI's Responses API, `https://api.openai.com/v1` if it is not set |
| `CHAT_MODEL`, `CHAT_SERVICE_TIER` | the model, `gpt-6.2-sol` if it is not set, and how fast it should answer, by the service's own names. The model has to search the web, call tools and see pictures |
| `CHAT_QUESTIONS_A_DAY` | how many questions one person may ask, 50 if it is not set. You pay for each |
| `CHAT_ISSUES_TOKEN` | lets the chatbot file the bugs that people tell it of as issues on GitHub. Make a [fine-grained token](https://github.com/settings/personal-access-tokens/new) for that one repository with nothing but "Issues: Read and write". Without it the chatbot files none |
| `CHAT_ISSUES_REPO` | the repository for them as `owner/name`, `Mach1212/stars-1996` if it is not set |
| `CHAT_DOSBOX` | `namespace/name` of what a pod with the original in DOSBox is made of. The chart sets it, see below |
| `DISCORD_URL` | an invitation to your Discord server |
| `EXTENSIONS_DIR` | a folder of [extensions](extensions.md) |
| `STATS_KEY` | lets another program read `/api/stats` with `Authorization: Bearer <key>`: how many people and games there are |

## The original in DOSBox

The chatbot tries things out in the rebuild. It can also start the original, in Windows for Workgroups 3.11 in
DOSBox, do the same in both and say where they differ. That takes a cluster: the server starts a pod for each
person who has something compared, and the pod ends when nobody has used it for ten minutes.

You need the files that are not part of this project in one folder, beside `STARS.exe` and `STARS!.HLP`:

- `WINDOWS`: an installed Windows for Workgroups 3.11, with the driver of the S3 Trio at 1024x768 and small fonts,
  and DOSBox-X's mouse driver for its integration device
- `STARS.INI`: the one that Stars! wrote into `WINDOWS` when you entered your serial number in DOSBox-X with
  [`tools/reference/dosbox.conf`](../tools/reference/dosbox.conf). It only holds on a machine with these settings.
  Without it Stars! asks for the number each time

```sh
kubectl create namespace stars-dosbox
deploy/upload-original.sh <folder with all of them> stars-dosbox
helm upgrade stars deploy/chart --namespace stars --reuse-values --set chat.dosbox.enabled=true
```

Keep that namespace for this alone. The server gets the right to start pods in it, and whoever may start pods in
a namespace can read every Secret there.

## Backups

Everything is in `DATA_DIR`, or in the tables `person`, `game`, `bond`, `file`, `chat` and `chat_list` of the
database. The turns are files as the original wrote them, so a game can also be taken out and played on with
`STARS.exe`.
