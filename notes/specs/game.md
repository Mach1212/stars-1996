# game

Stars! (1996), rebuilt in Rust and compiled to WASM. It runs in the web browser, with no DOSBox and no Wine.

- the whole game, playing just like the original, with the same UI as the original
- everything is one-to-one with the original, except for the features the USER asks to add
- the reference is the USER's own `STARS.exe` (release 2.6i): analyze it, and play it in DOSBox test pods to see its UI and how it handles things
- an existing Rust port may be the base, but it is not trusted: verify that it is feature-complete and functional
- incomplete features get built too, such as Find+ in the Player's Guide: the USER wants a complete game

## new games

New Game and Advanced New Game match 2.60i for the same seed, record for record in `.xy`, `.hst` and every `.m` and `.h`. Compare planet names and positions, home worlds, fleets, designs, leftover points, races, computer names and victory conditions. Cover every size, density and start distance, clumping, maximum minerals, slow tech, accelerated BBS play and no random events, with one to sixteen players, random races and every computer personality.

## computer orders

The six computer personalities at every skill level give the same orders and make the same random draws as 2.60i. The comparator names and skips differences confined to the ten uninitialized task bytes of a waypoint with no task. It compares all other bytes and record order.

## look

- the UI emulates the DOSBox experience, in a 4:3 frame: the aged UI is part of the fun
- the resolution is higher than the original's, and not tied to 720p or 1080p
- anti-aliasing and a nice font, so that it scales well on modern monitors
- the original art and help text are used

## main screen

- it has one button the original does not: Multiplayer (→ `multiplayer.md`)
