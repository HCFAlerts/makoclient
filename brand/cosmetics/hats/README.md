# Hats

The first model cosmetics. Each folder is one hat in the form the cosmetic catalog takes:

| File | What it is |
| --- | --- |
| `geometry.json` | Bedrock geometry (`minecraft:geometry`, format 1.12.0), the file Blockbench exports |
| `texture.png` | The texture, at most 64 × 64, the same size as `texture_width` × `texture_height` in the geometry |
| `item.json` | Catalog entry: `item`, `label`, `hint`, `locked`, `about`, `order`, `category` (`hat`), `attach` (`head`), `tags`, `source`, `price_coins`, optional `over_armour` |
| `preview.png` | Front, three-quarter, side and back view on a plain head, rendered by `make_hats.py` |

| Hat | Item id | Cubes | Texture | Price (coins) |
| --- | --- | --- | --- | --- |
| Shark Fin Beanie (Mako blue, white teeth, stepped fin) | `hat_shark_beanie` | 7 | 64 × 32 | 700 |
| Gold Crown (ruby and sapphires) | `hat_gold_crown` | 16 | 32 × 32 | 900 |
| Top Hat (blue band, gold buckle) | `hat_top_hat` | 4 | 64 × 64 | 600 |
| Halo (floating ring) | `hat_halo` | 8 | 16 × 16 | 800 |
| Pirate Tricorn (gold trim, skull) | `hat_tricorn` | 7 | 64 × 64 | 700 |
| Cozy Winter Hat (ear flaps, pompom) | `hat_winter` | 8 | 64 × 64 | 500 |

All six are our own designs. The prices are placeholders for the founder to change in `item.json`. Nothing here is uploaded: publishing is a separate step (`tools\publish-cosmetics.ps1 brand\cosmetics\hats\hat_halo -DryRun`, then without `-DryRun`).

`py -I brand/cosmetics/hats/make_hats.py` rebuilds every file (needs Pillow).

## Making a hat in Blockbench

1. New model, format **Bedrock Entity**, format version 1.12 or newer. Use a 64 × 64 or smaller texture.
2. Build on the standard player: the head cube sits at y 24 to 32, the model faces north (-z). A hat is a bone with a few cubes above and around the head. Put cubes that wrap the head at least 0.6 outside it (`inflate`), so they do not share a plane with the skin's hat layer (0.5).
3. Paint the texture. Cube faces may use box UV or per-face UV; every face must stay inside the texture.
4. Export the Bedrock geometry as `geometry.json`, save the texture as `texture.png`, and add `item.json` (copy one from this folder).
5. Check it: `tools\publish-cosmetics.ps1 <folder> -DryRun`. The game checks the same limits again when it loads the item.

Limits: geometry file 256 KiB, 64 bones, 256 cubes, bones nested at most 8 deep, texture at most 64 × 64, coordinates within 512. A file that breaks a limit drops only its own item.

`attach` is one of `head`, `body`, `back`, `left_shoulder`, `right_shoulder`, `waist`, `feet`. The model follows that part of the player (head turn, sneaking, arm and leg swing, sleeping, riding). Coordinates are those of the standard player, so a shoulder pad is modelled at the shoulder, not at the origin. `feet` cubes go to the left or right leg by the side they are on. A helmet hides a `head` item, a chestplate a `body` item and boots a `feet` item, unless `item.json` sets `"over_armour": true`.

Rotations on bones and cubes are read in the Bedrock way (degrees, about the pivot, bones nest through `parent`). These six hats use none; check a rotated cube in the game before relying on it.
