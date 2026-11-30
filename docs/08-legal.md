# Legal and licenses

The founder does not want to set up a company or hire a lawyer yet. These rules apply anyway.

## Company

- None yet. The Stripe account is verified through the founder's father.
- Register as self-employed (OSVČ) at around 20,000 CZK per month or on big growth.
- Note: legally, the seller is whoever owns the Stripe account (the father). Income and taxes are his.

## Mojang

- **Never** copy decompiled Mojang code.
- No Minecraft assets in our files. They come from the player's install.
- No "Minecraft" in the name or logo.
- Microsoft login: our own Azure app, approved by Mojang (confirmed 2026-11-18). Never use another launcher's client ID.
- Mojang can revoke the approval. Then nobody can log in. Follow the rules even when nobody enforces them today.

## Cosmetics and capes

- Mojang's rules reportedly forbid selling capes and anything that looks like a cape. That includes a "free" cape inside a paid bundle.
- Known and accepted risk: on 2026-11-17 the founder chose to sell capes as cosmetics later. The BETA cape still comes with every beta purchase.
- The explicit permission to sell cosmetics is in the **server** section of the Usage Guidelines. It does not automatically cover a client.
- The EULA limits making money from mods.
- Early access = paying for access to the client. Riskier than selling cosmetics.
- Fallback if early access is not allowed: free beta, paid cosmetics only.
- Sources: [Minecraft EULA](https://www.minecraft.net/en-us/eula), [Usage Guidelines](https://www.minecraft.net/en-us/usage-guidelines).

## Other projects' code

- **Horizon** is LGPL-3.0-or-later since 2026-11-15 (MIT before). Inspiration is fine. Never copy its code. We have not copied any.
- **Do not copy** code from GPL/LGPL projects: ViaVersion, ViaFabricPlus, ViaProxy, Iris, OpenJDK.
- `cargo-deny` in CI checks dependency licenses.
- Project rules in `CONTRIBUTING.md`: no GPL code.

## Mods and licenses

Features and ideas are not protected. Code is.

| Original mod license | What we do | Where |
| --- | --- | --- |
| Feature / idea (no code) | Write from scratch | Built into the client |
| MIT, Apache | Port + credit the author and license | Built in or in the store |
| GPL, LGPL | Port as a **separate open-source mod** under the same license (the client is GPL-3.0 since 2026-11-29, but hard rule 1 in `CONTRIBUTING.md` still keeps foreign GPL code out of the client). | Store only, optional install |
| ARR, PolyForm, no license | Only with **written permission** from the author | As agreed |

- Machine-translated code (Java → Rust) is still the author's code. Crediting is not enough.
- For GPL, the line between "separate mod" and "part of the client" is a grey zone. The mod talks to the client only through the public mod API.
- Sodium reportedly uses PolyForm Shield. Check the current license.
- Why the risk is real:
  - An Iris developer made Horizon delete code (October 2026).
  - A DMCA request to GitHub, hosting, Stripe or TikTok can stop the launch.
  - A "Mako steals mods" scandal destroys "we are trustworthy".

**How to get permission from an author:**
1. Message them on Discord, e-mail or GitHub: what we want to port, that it is a free GPL-3.0 client that may sell cosmetics, and what we offer (credit, link, revenue share).
2. Consent must be **written**. Save a screenshot or the e-mail.
3. Record it in `MODS_PERMISSIONS.md`: mod, author, date, terms.

An "official port" with the author's blessing is also good marketing.

## Age and GDPR

- **Age: 13+.**
- At sign-up we read the age group from the Xbox account (`agg` in the XSTS token: Adult / Teen / Child). Microsoft does not give the exact age.
- Under 15 (the Czech limit): checkbox "created with a parent, and the parent agrees".
- Respect child Xbox account restrictions (chat, multiplayer). Mojang returns them in player attributes (`privileges`). If chat is disabled, our chat and friends must be disabled too.
- Store only the data we need. See [05-security.md](05-security.md#backend).
- DSA: chat and friends need moderation and a way to report content.

## Consumers (EU)

- Clear withdrawal-waiver checkbox. See 07-money.md (internal doc).
- No fake scarcity or fake numbers in marketing.

## Brand

- Name: **Mako Client**. Check the "Mako" trademark on [TMview](https://www.tmdn.org/tmview/).
- Website art is our own. No Minecraft textures, logos or screenshots of Mojang art as branding.
