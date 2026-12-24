# hosting

- one monorepo holds the website, the WASM build and the server. it is public, on the USER's GitHub
- people can run their own servers, and make their own extensions
- the USER hosts a server for everyone, on their own cluster
- people who host a server set their own SMTP credentials
- a Helm chart hosts it
- the USER's server is at `stars.mach12.net` for now
- it is a completely separate website from mach12.net, built the same way: Clerk for accounts, and the same SurrealDB
- secrets come from 1Password. what is not there, the agent asks for

## player files

- The client writes a person's `.h`. The host returns and keeps each computer's `.h` alongside the turn files. Each history combines the map, turn and previous history, with type 41 memory for computers only.
- Histories match 2.60i record for record. They include known planets, message filters, players met, ship and starbase designs seen, and up to 101 years of scores. The client recalls them when opening a turn.
- Computers give orders from their own files in the original order with the original random draws. The host carries them out like other players' orders.
- The host gets the starbase catalogue and the names of random and computer races together from the resource pack.

## monitoring

- the dashboard of mach12.net has a section for the USER with this site's stats, to monitor it: players, active games and the like
