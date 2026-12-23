# multiplayer

People open the website, which opens the browser version of Stars!, and click Multiplayer on the main screen. That is a real multiplayer client, with a backend service behind it.

- modern multiplayer: no turn files by email, and no shared volume
- people form games, set up AI players, and play alone or with others through invites
- in the client, a person can:
  - add other users as friends
  - see public games
  - see what games their friends are playing

## accounts

- accounts are Clerk's
- Stars! gets a Clerk app of its own. until then it uses the Clerk key in 1Password

## emails

- the server emails people when they are invited to a game, when a new turn is available, and when a game starts or ends
- the USER's server sends through Brevo, from a sender address that fits Stars!

## Discord

- there is no Discord server yet. it has a placeholder until there is one
