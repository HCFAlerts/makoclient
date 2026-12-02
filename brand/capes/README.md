# Reward capes

| Cape | Intended recipient | In-game texture (64 × 32) | HD artwork |
| --- | --- | --- | --- |
| Mako Beta (bug reporter) | Players who report a bug (claim code) | [Beta](../../crates/mako-client/assets/capes/mako-beta.png) | [Waves, 600 × 960](bug-reporter/cape-waves.png), [animated](bug-reporter/cape-waves.gif) |
| Contributor | People with at least 100 commits merged into makoclient/makoclient (claim code) | [Contributor](../../crates/mako-client/assets/capes/contributor.png) | [600 × 960](contributor/cape.png), [animated](contributor/cape.gif) |

## Store capes (paid)

| Cape | Item | Price | Art |
| --- | --- | --- | --- |
| Sakura | `mako_sakura` | €2.99 | [preview](shop/sakura/cape.gif) |
| Storm | `mako_storm` | €2.99 | [preview](shop/storm/cape.gif) |
| Abyss | `mako_abyss` | €2.99 | [preview](shop/abyss/cape.gif) |
| Supporter | `mako_supporter` | €9.99 | [preview](shop/supporter/cape.gif) |

Drawn by `tools/shop-capes.py` (shapes and the Mako shark only), then `tools/cape-frames.py --label NAME` for the HD grid. Prices are set on the account server, not in the client.

The client draws the back of a cape on a 10 × 16 pixel face. Own capes can also ship an HD animated front face: `tools/cape-frames.py` turns the animated preview into the frame grid the client uses (`crates/mako-client/assets/capes/*-hd.png`). The client has room for six HD capes (two bands of three).

The bug reporter cape concept has [600 × 960 artwork](bug-reporter/cape.png), a [4.5-second animated preview](bug-reporter/cape.gif), and a [static 64 × 32 game texture](bug-reporter/texture.png). The wave variant has [600 × 960 artwork](bug-reporter/cape-waves.png), a [4.5-second animated preview](bug-reporter/cape-waves.gif), and a [static 64 × 32 game texture](bug-reporter/texture-waves.png).

Older artwork: [Beta concept](../concepts/beta-cape-concept.webp), [Invited concept](../concepts/invited-cape.webp), [HD](hd/).
