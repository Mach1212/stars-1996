# hosting

- one monorepo holds the website, the WASM build and the server. it is public, on the USER's GitHub
- people can run their own servers, and make their own extensions
- the USER hosts a server for everyone, on their own cluster
- people who host a server set their own SMTP credentials
- a Helm chart hosts it
- the USER's server is at `stars.mach12.net` for now
- it is a completely separate website from mach12.net, built the same way: Clerk for accounts, and the same SurrealDB
- secrets come from 1Password. what is not there, the agent asks for

## monitoring

- the dashboard of mach12.net has a section for the USER with this site's stats, to monitor it: players, active games and the like
