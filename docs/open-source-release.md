# Open-source release: audit and plan

Status: 2026-11-29. Founder decisions made: GPL-3.0, history kept, backend private, the public repo `makoclient/makoclient` becomes the main repo. Preparation is merged on the private `main` (#615, #618, #620). **No announcement yet:** the repo goes public and the website is deployed together on launch day, chosen by the founder.

Goal: release Mako Client for free under GPL-3.0, with no waitlist and no payment.

## Audit scope

A mirror clone of `Jan1k1/mako-client` was scanned: all 241 branches, 9 tags and all 470 `refs/pull/*` refs. That covers 5,996 paths and every blob that ever existed. GitHub keeps `refs/pull/*` forever, even after a branch is deleted, so if this repository is made public, everything in them becomes public too.

## Findings

### Secrets and private data

- No real secrets anywhere in the history. That means no private keys, tokens, Discord webhooks, Stripe keys or passwords. The only matches are test fixtures: the fake RSA header in `mako-auth` certificate tests, the `{"sub":"jeb"}` JWT in launcher-link tests, and `"private-session-value"` in the diagnostics redaction test.
- `services/discord-worker/set-token.sh` contains the Cloudflare account id. An account id is not a secret, but it is not needed in a public repo.
- LAN addresses appear in test data and in two tool READMEs (`192.0.2.10`). They are harmless, but can be removed.
- Commit author emails: the history carries two personal Gmail addresses, one of them containing the founder's full name. A public history would publish both.

### Mojang code and assets

- No Minecraft jars, class files, textures, sounds, language files or decompiled sources in any ref. The `.ogg` files are generated sine-wave fixtures. `resource-pack.zip` holds only a `pack.mcmeta`. The capes, launcher art and website art are our own.
- `field_NNNN` names in particle tests are Legacy Yarn names (CC0) recorded by the oracle mod. They are field names in JSON traces, not copied code.
- `tools/worldgen-189/VanillaWorld.java` drives the real game by obfuscated class and field names through reflection. It is a probe, not copied code.
- **Risk: unmerged agent branches.** 32 `devin-cloud/*` branches (1.21.11 work, unmerged, up to 180 commits ahead of `main`) come from an agent that read Minecraft bytecode in other runs (see the clean-room incidents of 2026-11-22/23). Their provenance cannot be verified. None of the 58 Devin commits are on `main`.

### Copied code with other licenses

- No GPL, LGPL or other foreign license headers on `main`. The only SPDX headers are in `crates/peakstone-host` (`MIT OR Apache-2.0`, our own Peakstone host library).
- Allowed dependency licenses in `deny.toml` are MIT, Apache-2.0, BSD, ISC, Zlib, Unicode-3.0, BSL-1.0, CC0, MPL-2.0, MIT-0 and Unlicense. Fonts are under the SIL OFL. All of them are compatible with GPL-3.0.
- `docs/images/feather/` holds three screenshots of a competitor's launcher (Feather). They are not code, but they should not be in a public repo.

### Authors on `main`

| Author | Commits | Note |
| --- | --- | --- |
| Jan1k / vypnitoo (founder) | 1,926 | |
| Claude | 38 | AI tool identity (cloud sessions) |
| edaontop | 16 | About 2,700 lines of launcher UI (2026-11-17 to 11-24). **Needs written agreement to release under GPL-3.0.** |
| Gero Rabenfeld | 3 | 16 lines of Clippy and docs fixes (2026-11-14). Identity unknown; ask or rewrite those lines. |

## Licence

- **GPL-3.0** (recommended): real open source. Anyone may use, change and share it, but every copy they distribute must stay GPL-3.0 with source. Nobody can take Mako, close it and sell it.
- "No commercial use" licences (for example PolyForm Noncommercial) are *source-available*, not open source. The community will point that out, and they cannot be combined with GPL, which forbids extra restrictions.
- AGPL-3.0 only adds a network-server clause, which does not matter for a desktop client.
- The founder keeps the copyright to their own code and can still sell it or relicense it. Accepting outside contributions without a contributor agreement would limit that later.

## Plan

Done on 2026-11-29: edaontop agreed to GPL-3.0 (through the founder). "Gero Rabenfeld" was a cloud agent's random git identity (3 small commits on 2026-11-14) and is mapped to the founder. Internal business docs (vision and market, marketing, money, next steps, risks, cosmetics backend, competitor and store plans) moved to `docs/internal/` in `Jan1k1/mako-backend`.


1. Get edaontop's written agreement to GPL-3.0, and settle Gero Rabenfeld's 3 commits.
2. Do **not** flip `Jan1k1/mako-client` to public. Making it public would also publish every issue, PR description and comment, which contain infrastructure notes, plus all `refs/pull/*` and the `devin-cloud/*` branches.
3. Create a new public repository with only `main`:
   - **Option A (recommended): history of `main`**, with author emails rewritten to the GitHub noreply address (`git filter-repo --mailmap`, run on a copy; the private repo stays untouched). This shows the months of work.
   - Option B: one fresh commit. It is simpler, but loses the record of the work.
4. Before the first push, remove or move:
   - `docs/images/feather/`;
   - `services/` (Stripe, claim codes, telemetry backend; keep it private or publish separately later);
   - `set-token.sh` and the LAN addresses in tool READMEs.
5. Add `LICENSE` (GPL-3.0 text) and set `license = "GPL-3.0-only"` in `Cargo.toml`. Update `AGENTS.md`: "closed-source", hard rule 6 (dependencies must allow closed source) and the rule against mentioning AI tools. Add one honest line about AI help to the README and the website.
6. Website and account service:
   - remove the $15 early access and the waitlist;
   - refund anyone who already paid (founder, in Stripe);
   - add a donation link if wanted;
   - add an in-game showcase video;
   - stop saying "the only 1.8.9 client in Rust".

## Launch day

1. Build the public copy from `main` with `git filter-repo`:
   - strip `services/`, the Feather files and the moved internal docs from all history;
   - rewrite author emails with a mailmap;
   - replace the LAN address.
2. Create `makoclient/makoclient` (public) and push `main`. Then set the repository up:
   - require approval for workflow runs from outside contributors;
   - allow auto-merge;
   - protect `main`.
3. CI: GitHub-hosted runners are free for public repositories, so move CI off the self-hosted pve runner. A self-hosted runner on a public repository can run code from strangers' pull requests.
4. Deploy `mako-site` from `main` (the free-download site, #618). Publish a GitHub release with the Windows installer.
5. Archive `Jan1k1/mako-client` (it stays private), then announce on Discord.
