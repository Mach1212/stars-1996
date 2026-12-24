# game

Stars! (1996), rebuilt in Rust and compiled to WASM. It runs in the web browser, with no DOSBox and no Wine.

- the whole game, playing just like the original, with the same UI as the original
- everything is one-to-one with the original, except for the features the USER asks to add
- the reference is the USER's own `STARS.exe` (release 2.6i): analyze it, and play it in DOSBox test pods to see its UI and how it handles things
- an existing Rust port may be the base, but it is not trusted: verify that it is feature-complete and functional
- incomplete features get built too, such as Find+ in the Player's Guide: the USER wants a complete game

## look

- the UI emulates the DOSBox experience, in a 4:3 frame: the aged UI is part of the fun
- the resolution is higher than the original's, and not tied to 720p or 1080p
- anti-aliasing and a nice font, so that it scales well on modern monitors
- the original art and help text are used

## main screen

- it has one button the original does not: Multiplayer (→ `multiplayer.md`)
