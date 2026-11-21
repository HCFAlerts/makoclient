# What Mako Client sends

Checked against the code on 2026-11-21 (`main` at `ae5d8c87`). If we change what we collect, we change this list first.

## Our pledge

- No ads. Not in the website, the launcher or the game.
- We do not sell or share player data.
- No third-party trackers or analytics in the website, the launcher or the client.
- We never receive your Microsoft, Xbox or Minecraft tokens. They go only to Microsoft, Xbox and Mojang. The refresh token stays in your operating system keychain; the access token stays in memory.
- Everything below is the full list. A request that is not listed here is a bug. Tell us.

Builds made for development (the `dev` feature or a debug build) skip our telemetry. The exceptions are marked in the table.

## What goes to our own servers

All hosts are under `makoclient.com`. Each Worker is documented in `services/<name>/README.md`.

| # | What | Host | What is sent | When | Your choice | Code |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | Update check | `updates.makoclient.com` | Channel (Stable or Experimental), OS, CPU type, current launcher version. Not stored by us. | When the launcher starts, then every 6 hours, only with Automatic updates on. Also when you press Check for updates. | Settings, Automatic updates. Only builds made with an update address and key check at all. Dev builds never check. | `crates/mako-launcher/src/main.rs:675`, `crates/mako-launcher/src/main.rs:700`, `crates/mako-launcher/src/update.rs:388`, `tools/package-launcher-windows.ps1:41` |
| 2 | Crash report | `telemetry.makoclient.com/v1/crash` | Client version, OS, CPU type, graphics card name, graphics API and driver, error text, place in the code, thread name, backtrace. Home folder, user name and tokens are removed first. No install ID. If the game ended without an error text, a report with no text is sent. | Queued when the game crashes or ends unexpectedly. Sent on the next start of the game. Release builds only. | **On by default.** Turn off in Settings, Privacy, Send crash reports. | `crates/mako-client/src/telemetry.rs:53`, `:103`, `:353`, `crates/mako-client/src/main.rs:151`, `crates/mako-launcher/src/preferences.rs:72` |
| 3 | Usage statistics | `telemetry.makoclient.com/v1/session` | One summary per play session: a random install ID, client version, OS, CPU type, graphics card and driver, seconds played, number of frames, average FPS, 1% low FPS, render distance, window size. | Queued at a clean exit, sent on the next start. Release builds only. | Off until you allow it (Settings, Privacy). Turning it off deletes the install ID and unsent summaries. | `crates/mako-client/src/telemetry.rs:88`, `:257`, `:328` |
| 4 | Benchmark result | `bench.makoclient.com/v1/result` | Client version, OS, CPU name and cores, RAM size, graphics card and driver, resolution, refresh rate, FPS average and lows, frame times, GPU time, time to a full view, render distance. No install ID, no name. | After each finished benchmark run. Release builds only. | Same switch as usage statistics. | `crates/mako-client/src/benchmark.rs:301`, `:502`, `:519` |
| 5 | Quick setup result | `telemetry.makoclient.com/v1/quick-setup` | Launcher version, OS, CPU type and name, cores, RAM size, refresh rate, battery state, target FPS, and per tested graphics API and setting: graphics card, driver, result, average and 1% low FPS, plus the chosen settings. No install ID. | Once, when Quick setup (Optimize) finishes. | Same switch as usage statistics. **This request is not skipped in Dev builds.** | `crates/mako-launcher/src/main.rs:229`, `crates/mako-launcher/src/quick_setup.rs:28`, `:745`, `:785` |
| 6 | Beta access check | `account.makoclient.com` (`/v1/config`, `/v1/login/start`, `/v1/login/finish`, `/v1/me`) | A random server ID from us, your Minecraft name, and a short-lived token that we give you. Mojang confirms to us that you joined that server ID. Your Microsoft or Minecraft token is not sent to us. We store your UUID, last known name, first and last login. | After every sign-in (also when you switch account) and when you press recheck. Not in Dev builds. | **No switch.** It runs even while the beta gate is off. Not sure whether this host is live yet: its README says "Nothing is deployed yet". | `crates/mako-launcher/src/account.rs:419`, `:530`, `crates/mako-launcher/src/beta.rs:197`, `crates/mako-auth/src/backend.rs:62`, `:71`, `:98`, `services/account-worker/README.md` |
| 7 | Screenshot publish | `shots.makoclient.com` | The PNG only. | Only when you press Publish. | **Nothing is sent today.** The upload address is not set in the client, so the button says "Coming soon". | `crates/mako-client/src/screenshot_upload.rs:11`, `:30` |
| 8 | Waitlist | `waitlist.makoclient.com` | Your email address (and the time, set by our server). | Only when you submit the form on the website (join or remove). | You choose. | `web/index.html:196`, `:209`, `services/waitlist-worker/README.md` |
| 9 | Website visit | `makoclient.com` | A normal page request. Cloudflare sees your IP address, like any web host. The site has no scripts from other hosts, no cookies, no analytics. | When you open the site. The beta page also loads `checkout.json` from the same site. | You choose. | `web/beta.html:182`, `tools/site-worker/wrangler.jsonc` |
| 10 | Pages opened in your browser | `makoclient.com/beta.html`, `makoclient.com/#waitlist` | Your Minecraft name in the part of the address after `#`. A browser never sends that part to the server. | Only when you press Get beta access, Join the waitlist, or a shop button in the game. | You choose. | `crates/mako-launcher/src/account.rs:182`, `:186`, `crates/mako-client/src/store.rs:3`, `:66`, `crates/mako-client/src/app.rs:4120` |
| 11 | Payment | Stripe (the payment link set in `web/checkout.json`; empty today) | Your Minecraft name as payment reference. Stripe handles card data and your email for the receipt. We never see your card. | Only when you pay. | You choose. | `web/beta.html:170`, `services/account-worker/README.md` |

What our servers do not keep, according to their READMEs: no IP address, no user agent, no player name (except row 6 and row 11), no chat, no server address. The IP address is used in memory only, as the key for a rate limit.

Not sure, please check in the Cloudflare account: `services/telemetry-worker/wrangler.jsonc` and `services/shots-worker/wrangler.jsonc` have `observability.enabled` set to `true`. Cloudflare Workers Logs may then hold request metadata. The other Workers have it off.

## What goes to Microsoft, Xbox and Mojang

These go straight from your computer to the company. We are not in the middle.

| # | What | Host | What is sent | When | Your choice | Code |
| --- | --- | --- | --- | --- | --- | --- |
| 12 | Microsoft sign-in | `login.microsoftonline.com` (and `microsoft.com/link` for the device code) | Our app ID, the login code from your browser, and later the refresh token to get a new access token. | When you sign in, and when the launcher renews a saved sign-in. | Signing in is needed to play online. | `crates/mako-auth/src/microsoft.rs:61`, `:86`, `:115`, `:167`, `crates/mako-auth/src/browser.rs:32`, `crates/mako-auth/src/lib.rs:50` |
| 13 | Xbox Live | `user.auth.xboxlive.com`, `xsts.auth.xboxlive.com` | The Microsoft access token, then the Xbox token. | During sign-in and renewal. | Same as row 12. | `crates/mako-auth/src/xbox.rs:59`, `:84` |
| 14 | Minecraft services | `api.minecraftservices.com` | The Xbox token, then the Minecraft access token: login, ownership check, profile (name, UUID, skin). | During sign-in and renewal. | Same as row 12. | `crates/mako-auth/src/minecraft.rs:77`, `:102`, `:147` |
| 15 | Join a server | `sessionserver.mojang.com` (`/session/minecraft/join`) | Minecraft access token, your profile ID and the server hash. | When you join an online-mode server, and as part of row 6. | You choose which server you join. | `crates/mako-client/src/net.rs:138`, `crates/mako-auth/src/session.rs:75` |
| 16 | Skins and capes | `textures.minecraft.net`, `sessionserver.mojang.com` (`/session/minecraft/profile/<uuid>`) | The texture address (from a server or from your profile); your own UUID to read your own profile. | When a player skin or cape is needed, when your own skin is shown, and for your head picture in the launcher. | None. | `crates/mako-auth/src/skin.rs:33`, `:46`, `crates/mako-client/src/skins.rs:156`, `:320`, `crates/mako-launcher/src/account.rs:328` |
| 17 | Game files | `piston-meta.mojang.com`, `piston-data.mojang.com`, `launchermeta.mojang.com`, `launcher.mojang.com`, `resources.download.minecraft.net` | A download request. User agent `MakoLauncher/<version>`. No account data. | Only when the launcher has to download Minecraft 1.8.9 files because no install is found. | None. | `crates/mako-launcher/src/download.rs:16`, `:306` |

## What goes to servers you choose

| # | What | Host | What is sent | When | Your choice | Code |
| --- | --- | --- | --- | --- | --- | --- |
| 18 | Server list refresh | Each server in your list | A normal Minecraft status ping. | When the server list opens or you press Refresh. | Remove a server from the list. | `crates/mako-client/src/menu.rs:356`, `crates/mako-protocol/src/status.rs:129` |
| 19 | Playing | The server you join | The Minecraft protocol: your name, movement, chat and so on. | When you join. | You choose the server. | `crates/mako-client/src/net.rs:125` |
| 20 | Server resource pack | The address that the server gives | A plain download request. The server sees your IP address. | After you accept the server's resource pack prompt. | You can decline. | `crates/mako-client/src/packs.rs:35`, `crates/mako-client/src/app.rs:3386` |
| 21 | Links in chat | The link you click | Nothing from us. The game asks first, then opens your default browser. | Only after you confirm. | You choose. | `crates/mako-client/src/links.rs:31`, `crates/mako-client/src/app.rs:3786` |
| 22 | LAN games | Local network only (multicast `224.0.2.60:4445`) | The game only listens. It does not send. | While the multiplayer menu is open (not checked in detail). | None. | `crates/mako-client/src/lan.rs:112` |

## What is written on your computer and not sent

- Launcher settings: the launcher config folder, `preferences.json`.
- Refresh token: your operating system keychain (`crates/mako-launcher/src/keychain.rs`).
- Client log: `client.log` in the launcher log folder.
- Crash report file for you to read: `crash-reports` in the `mako-client` config folder. Row 2 is a separate, shorter copy.
- Telemetry queue and install ID: `telemetry` in the `mako-client` config folder.
- Benchmark result files: the `mako-client` config folder.

## Open points for the founder

- Row 2: crash reports are on by default and the launcher does not ask. The telemetry Worker README says the client sends only after the player agreed. Either ask once, or change the README and the website text.
- Row 5: the Quick setup result is sent even in Dev builds. The website page in PR #303 says Dev builds never send.
- Row 6: the beta check sends the player name with no switch and while the gate is off. Decide whether to run it only when the gate is on.
- The Workers Logs setting on the telemetry and shots Workers.
