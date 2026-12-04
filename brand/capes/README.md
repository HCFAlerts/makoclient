# Reward capes

| Cape | Intended recipient | In-game texture (64 × 32) | HD artwork |
| --- | --- | --- | --- |
| Mako Beta (bug reporter) | Players who report a bug (claim code) | [Beta](../../crates/mako-client/assets/capes/mako-beta.png) | [Waves, 600 × 960](bug-reporter/cape-waves.png), [animated](bug-reporter/cape-waves.gif) |
| Contributor | People with at least 100 commits merged into makoclient/makoclient (claim code) | [Contributor](../../crates/mako-client/assets/capes/contributor.png) | [600 × 960](contributor/cape.png), [animated](contributor/cape.gif) |
| Pizza Orbit | M00nNeo only, who chose the design (claim code) | [Pizza Orbit](../../crates/mako-client/assets/capes/pizza-orbit.png) | [600 × 960](pizza-orbit/cape.png), [animated](pizza-orbit/cape.gif) |

The client draws the back of a cape on a 10 × 16 pixel face. Own capes can also ship an HD animated front face: `tools/cape-frames.py` turns the animated preview into the frame grid the client uses (`crates/mako-client/assets/capes/*-hd.png`). The client has room for three HD capes, and all three are now used.

The bug reporter cape concept has [600 × 960 artwork](bug-reporter/cape.png), a [4.5-second animated preview](bug-reporter/cape.gif), and a [static 64 × 32 game texture](bug-reporter/texture.png). The wave variant has [600 × 960 artwork](bug-reporter/cape-waves.png), a [4.5-second animated preview](bug-reporter/cape-waves.gif), and a [static 64 × 32 game texture](bug-reporter/texture-waves.png).

Older artwork: [Beta concept](../concepts/beta-cape-concept.webp), [Invited concept](../concepts/invited-cape.webp), [HD](hd/).
