# Golden test vectors

Small, stable data files (JSON/CSV/hex) that pin down exact expected outputs.
They are loaded directly by tests in `stars-formats` and `stars-core`, so the
docs and the code cannot drift apart.

- Each vector is described by a doc created from
  `../templates/test-vector-template.md`.
- Keep files tiny and deterministic; record their provenance.

## Contents

| File | Covers | Provenance |
|------|--------|------------|
| `planetary-economy.json` | Maximum population, growth and death, resources, mining and concentration decay, scanner combination, warp travel | Every case is a rule stated in `MANUAL.PDF`; each section names the page and the Ghidra routine it exercises |
| `new-game.json` | Universe generation: planet counts, coordinate bands, environment and mineral shape, homeworlds, advantage points, starting technology, designs and fuel | Read out of `fixtures/incoming/turn0/`, a real three-player game exactly as `GenerateWorld` left it |
| `combat.json` | Battle movement, torpedo accuracy, starting squares, ranges and damage | The manual's worked examples, and tables read from the binary |
| `components.json` | One entry of each shape of component table | Raw bytes of `stars.2.7j.exe`, with their addresses |
| `research.json` | What a level costs and how a year's research is shared out | The manual and the Exodus fixture |
| `order-attr-nib.json` | The `.xN` waypoint-task operation (record type 11): what each payload decodes to and whether the host accepts it | Read out of the replay arm at `1048:c3f0`. The one operation no fixture can supply, because nothing in the client writes it |
| `hull-schematics.json` | Where every hull's slots and cargo space sit on the ship designer's schematic | Read out of `rghuldef` (`1008:29f0`) and `rghuldefSB` (`1008:4872`) in `stars.2.7j.exe`: `HULDEF.rgbrc` and `HULDEF.wrcCargo` |

`planetary-economy.json` is deliberately sourced from the **manual** rather than
from the engine's own output, so a failure means the implementation has drifted from the
documented game rather than merely from its own earlier behaviour. It is
consumed by `crates/stars-core/tests/golden_vectors.rs`.
