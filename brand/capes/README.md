# Reward capes

| Cape | Intended recipient | In-game texture (64 × 32) | HD artwork |
| --- | --- | --- | --- |
| Mako Beta (bug reporter) | Players who report a bug (claim code) | [Beta](../../crates/mako-client/assets/capes/mako-beta.png) | [Waves, 600 × 960](bug-reporter/cape-waves.png), [animated](bug-reporter/cape-waves.gif) |
| Contributor | People with at least 100 commits merged into makoclient/makoclient (claim code) | [Contributor](../../crates/mako-client/assets/capes/contributor.png) | [600 × 960](contributor/cape.png), [animated](contributor/cape.gif) |
| Pizza Orbit | M00nNeo only, who chose the design (claim code) | [Pizza Orbit](../../crates/mako-client/assets/capes/pizza-orbit.png) | [600 × 960](pizza-orbit/cape.png), [animated](pizza-orbit/cape.gif) |

The client draws the back of a cape on a 10 × 16 pixel face. Own capes can also ship an HD animated front face: `tools/cape-frames.py` turns the animated preview into the frame grid the client uses (`crates/mako-client/assets/capes/*-hd.png`). The client has three HD slots and gives them to the HD capes on screen, so any number of capes can have HD art.

## Adding a cape without a client update

The capes above are built into the client. New capes are published to the cape catalog on `https://updates.makoclient.com/cosmetics/catalog.json`; the game loads it at every start and caches it for offline starts. A catalog cape with the item id of a built-in cape replaces the built-in art.

1. Make a folder with three files:
   - `cape.json`:

     ```json
     {
       "item": "night_sky",
       "label": "Night Sky",
       "hint": "Designed by a creator",
       "locked": "Ask the creator for a code",
       "about": "Stars over a quiet sea. Made by a creator for their viewers.",
       "order": 40
     }
     ```

     `item` is the id the backend grants (1 to 64 characters of `a-z`, `0-9` and `_`). `label` is at most 40 characters, `hint` and `locked` 120, `about` 600. `order` sorts the Locker and Store (built-in capes use 10, 20, ...; the default is 1000). The Store names the item "`label` cape".
   - `texture.png`: the 64 × 32 cape texture (at most 64 KiB).
   - `hd.png` (optional): the HD frame grid from `python3 tools/cape-frames.py cape.gif hd.png` (150 × 240 frames, at most 256 frames and 8 MiB). The script writes the frame time into the PNG as `frame_ms`; pass `-FrameMs` to override it.
2. Check it without uploading: `tools\publish-cosmetics.ps1 path\to\folder -DryRun`. This reads the live catalog and prints the new one.
3. Publish: `tools\publish-cosmetics.ps1 path\to\folder`. It uploads the PNGs to the R2 bucket `mako-cosmetics` as `cosmetics/files/<sha256>.png` and rewrites `cosmetics/catalog.json`. Running it again for the same item replaces that cape.
4. Make a claim code for the item (`services/account-worker/tools/codes.mjs` in the private backend).

Remove a cape from the catalog with `tools\publish-cosmetics.ps1 -Remove <item>`. Its files stay in R2.

One-time setup before the first publish: `npx wrangler login`, `npx wrangler r2 bucket create mako-cosmetics`, then the next `tools\publish-updates.ps1` deploys the `mako-updates` Worker with the R2 binding (`tools/updates-worker/wrangler.jsonc`). Until then the catalog address answers 404 and the game uses its built-in capes.

## Artwork

The bug reporter cape concept has [600 × 960 artwork](bug-reporter/cape.png), a [4.5-second animated preview](bug-reporter/cape.gif), and a [static 64 × 32 game texture](bug-reporter/texture.png). The wave variant has [600 × 960 artwork](bug-reporter/cape-waves.png), a [4.5-second animated preview](bug-reporter/cape-waves.gif), and a [static 64 × 32 game texture](bug-reporter/texture-waves.png).

Older artwork: [Beta concept](../concepts/beta-cape-concept.webp), [Invited concept](../concepts/invited-cape.webp), [HD](hd/).
