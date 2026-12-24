# RNG notes

- [`prng.md`](prng.md): the generator, its algorithm, how it is seeded and where it is
  used, read from `STARS!.EXE` (`FUN_1038_8a58`, `FUN_1038_89e4`).

Stars! has **one** algorithm, L'Ecuyer's combined LCG: two Park–Miller sub-generators
(Schrage's method) combined by subtraction. It runs twice, on states of their own:

* for the **file cipher**, seeded from the header of a file:
  `stars_formats::StarsRng` (`crates/stars-formats/src/crypt.rs`), which reproduces
  real files byte for byte; see also `../formats/blocks.md`;
* for the **game**, seeded by `Randomize`: `stars_core::rng::Rng`
  (`crates/stars-core/src/rng.rs`), which turns the state into a result differently.

New notes start from `../templates/rng-notes-template.md`.
