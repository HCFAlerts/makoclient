# Decisions

Add every new decision here, with the date.

| Date | Decision | Why |
| --- | --- | --- |
| 2026-11-09 | PvP client in Rust, closed source | Monetization, own product |
| 2026-11-09 | Own engine, not a Horizon fork. Horizon (MIT) only as inspiration. | Full control over code and quality |
| 2026-11-09 | Multiplayer only | Smaller scope |
| 2026-11-09 | Versions: 1.8.9 first, then 1.21.11, then 26.x | The PvP community is on 1.8.9; Horizon does not support it |
| 2026-11-09 | Windows and Linux from day one, macOS later | Founder has a Windows PC and a Linux laptop; a friend tests on Mac |
| 2026-11-09 | Name: **Mako Client** | The Mako brand exists (makomc.eu), logo is done |
| 2026-11-09 | Marketing now (TikTok), in parallel with code | Validate demand before the engine is done |
| 2026-11-09 | Early access 15 USD, per-channel discount codes to 7.99 USD | Feather precedent; codes show where players come from |
| 2026-11-09 | Friend invite; the invited friend gets an "Invited" cape | Viral loop |
| 2026-11-09 | No cape in the paid bundle; wings or aura instead | Mojang's rules reportedly forbid selling capes |
| 2026-11-09 | Manual waitlist: YouTubers + daily giveaways | Control over waves, hype |
| 2026-11-09 | Refund within 48 hours + clear checkbox | A refund is cheaper than a chargeback |
| 2026-11-09 | Stripe Managed Payments, maybe PayPal later | Stripe handles VAT |
| 2026-11-09 | No company yet; Stripe through the father; OSVČ at ~20,000 CZK/month | Founder is 16, no income yet |
| 2026-11-09 | Launcher in Tauri, in-game UI on wgpu | Small launcher, own in-game look |
| 2026-11-09 | Team: founder + friend + AI | |
| 2026-11-09 | Age 13+, age group from the Xbox account, parent checkbox under 15 | GDPR in Czechia |
| 2026-11-09 | From mods only ideas; code only by license or with permission | DMCA risk and loss of trust |
| 2026-11-09 | Faster roadmap: early access March 2027, public beta May 2027 | AI writes code fast |
| 2026-11-09 | Everything in the repo in English | AI agents work in English |
| 2026-11-09 | Pull at start, commit and push at end of every task | Founder switches between two machines daily |
| 2026-11-09 | Commits authored by the founder only, no AI attribution anywhere | Founder's choice; enforced by a commit hook |
| 2026-11-09 | Website: clean, own pixel art, no third-party scripts or fonts | Privacy promise, no Mojang assets |
| 2026-11-09 | Logo lockup "mako client": "client" next to "mako", blue, Poppins SemiBold (self-hosted, OFL) | Founder's choice; Poppins matches the wordmark |
| 2026-11-09 | Tagline: "The #1 PvP optimized client, built in Rust." | Founder's choice |
| 2026-11-09 | No "early access" pill on the website | Looked generic |
| 2026-11-09 | Speed tools: mimalloc, Tracy (optional), fat LTO + panic=abort, divan benches, nextest + cargo-machete in CI | Measure and optimize from day one |
| 2026-11-09 | "Unmaintained" advisories only fail CI for our direct dependencies | `ttf-parser` (via winit) is unmaintained but not vulnerable |
| 2026-11-09 | Targets: 1.8.9, 1.21.11 and 26.x, in that order. No other versions. Next version starts when the previous one is ban-free and benchmarked. | These cover most players; each version is its own work |
| 2026-11-09 | A published, reproducible FPS and input-lag benchmark is the main proof and the main TikTok hook; compare also with vanilla + Sodium | Players only believe numbers they can check |
| 2026-11-09 | Release (early access) ships 1.8.9 and 1.21.11 together; early access moves to April 2027 | Most PvP players are on one of these two; one version is not enough to launch |
| 2026-11-09 | Physics crate is version-aware (rulesets); 1.8.9 first, 1.21.11 next | Avoid a rewrite for the second version |
| 2026-11-09 | Start `mako-difftest` with a standalone Java 17+ math oracle in Linux and Windows CI | Catch numerical mismatches before adding full vanilla movement traces |
| 2026-11-11 | Updates: Stable and Experimental channels, automatic install on launcher start, hosted on updates.makoclient.com (Cloudflare Worker with static assets) | Founder wants updates to reach players without manual installers |
| 2026-11-11 | Launcher: Feather-style flat panels on Servers and Settings, ocean art stays on Play | Founder picked Feather screenshots as the model |
| 2026-11-09 | BETA cape concept (`brand/concepts/beta-cape-concept.webp`) | Free for all beta testers, never sold |
| 2026-11-10 | Launcher foundation: Tauri 2, static local UI, direct launch of the sibling client executable | Provide a usable launcher now without a frontend dependency stack or unsigned downloads |
| 2026-11-10 | Match vanilla 1:1 like Horizon: Java oracle mod in the real game + Rust probe + behaviour ledger; never write Rust from decompiled method bodies | Provable parity without Mojang code in the product |
| 2026-11-10 | Two layers: vanilla core (proven 1:1) + named patch switches on top; gameplay-visible patches only when the server allows | Improve on vanilla without ban risk |
| 2026-11-10 | 1.8.9 movement oracle: Legacy Fabric dev mod in the real client, shared JSON scenarios, committed bit-exact traces, Rust probe in CI | Proves physics parity on every push without shipping or reading Mojang code |
| 2026-11-10 | Launcher merged into `main`; Windows ships as a portable zip and a per-user NSIS installer (Start Menu and desktop shortcuts, Mako icon, version info, full uninstall) | One app for players on `main`; installs without admin rights and leaves nothing behind |
| 2026-11-10 | Per-user Linux desktop install with a GTK application ID matching the desktop entry | GNOME can launch, identify and group the app with its own icon; installed game and launcher survive build cleanup |
| 2026-11-10 | Take strong visual inspiration from the original 2023–2024 Feather generation: icon rail, blurred scenery, flat panels and a prominent launch area | Founder's requested visual direction; retain Mako colours and original assets |
| 2026-11-10 | Launcher follows the 2025 Feather launcher and its successor Dawn instead of the icon rail: frameless window with our own top bar (tabs, player chip, window buttons), solid dark panels, a banner card with the launch action in the upper third | Founder's direction after seeing the icon-rail version; retain Mako colours and original assets. Replaces the layout part of the row above |
| 2026-11-10 | In-game UI in our own wgpu layer: rounded panels drawn by SDF, Poppins (OFL, bundled with `OFL.txt`) rasterized by `fontdue` (MIT/Apache/Zlib) into a glyph atlas on demand; chat translations read from the player's own 1.8.9 jar at runtime | Fast, our own look from `11-ui-design.md`, no Mojang assets in the repo |
| 2026-11-10 | Launcher and game update together through `tauri-plugin-updater` (minisign signatures, HTTPS only, `requireSignedVersion`); self-update only for the Windows per-user NSIS install and the Linux AppImage, other installs only show that a newer version exists; endpoint and public key are build-time settings (updater off when missing); TLS through the platform (`native-tls`) because the rustls verifier pulls `webpki-root-certs` (CDLA-Permissive-2.0, not allowed by `cargo deny`); manual upload of release files at first | Official, audited updater with signed artifacts; the game binary ships inside the same bundle so both stay in step; no new licence exceptions |
| 2026-11-10 | Other players use the default Steve/Alex skin (chosen from the UUID like vanilla) read from the player's jar; no session server calls yet, the `textures` property is parsed for later | No network calls to Mojang without a privacy and caching plan; vanilla shows the same default until a skin loads |
| 2026-11-11 | Audio stack: cpal 0.18 (Apache-2.0) for output, lewton 0.10 (MIT OR Apache-2.0) for Ogg Vorbis, own mixer, crossbeam-queue for the lock-free voice queue. Sounds read at runtime from the player's asset index (`indexes/1.8.json`), never committed | Pure Rust, permissive licences, WASAPI on Windows and ALSA (PipeWire, PulseAudio) on Linux; full control over vanilla volume categories, pitch and 16-block linear falloff |
| 2026-11-11 | Launcher drops all cards, pills and chips: our 4K pixel-art ocean (generated by `tools/render-launcher-art.mjs`) fills the window at a whole number of device pixels per art pixel; tabs, player name, window buttons and lists are plain text, icons and hairline rows; "Launch" is the only solid shape; the game state is a quiet line under Launch | Founder found the panel-and-banner layout "really bad" and asked for a big picture and no boxes. Replaces the panel and banner part of the 2026-11-10 launcher row; the top bar stays |
| 2026-11-11 | With vsync off and no Immediate present mode (native Wayland on GNOME/Mutter, which has no tearing control), the renderer presents at most four frames per monitor refresh (at least 2 ms apart), draws the frames in between off screen and keeps at most three frames in flight; X11, Windows and vsync on are unchanged | Presenting every frame in Mailbox mode (about 1000 commits per second) makes Mutter hand buffers back late: the client stalled about 3-5 ms in `vkAcquireNextImageKHR` once per refresh, whatever the swapchain size. Details and numbers in [benchmarks.md](benchmarks.md#native-wayland-frame-time-lows-2026-11-11) |
| 2026-11-11 | ARM64 is a supported target on Linux and Windows; Raspberry Pi 4/5 is the proof machine for the performance headline. macOS stays later | Founder asked for ARM support; Linux and Windows already ship, so ARM belongs there first; Apple Silicon stays with the later macOS work |
| 2026-11-11 | Launcher gets four more generated pixel-art scenes (shark breach, floating island, dusk, storm) for news cards, server tiles, the empty state and the changelog; smaller title and tabs, larger brand; Feather-like dark cards with soft corners | Founder found the look "mid" and asked for more art, a smaller version title and nav, and a bigger logo. All art comes from our own generator |
| 2026-11-11 | Server UI state lives in `mako-world` (`Scoreboard`) and the client `ServerUi`; GUI atlas corner (768..784, 256..264) holds the default skin faces for the tab list | Keeps packet types shared and the atlas change small |
| 2026-11-12 | Launcher drops its Servers page and the launch destination: Launch always opens the game main menu. Game versions and mods are data-driven lists in Rust (`GameVersion`, `Mod` with a source field); 1.21.11 is listed as coming soon, the Mods tab shows the planned built-in PvP mods as coming soon, and mods will come through peakstone.app | Founder: servers and destination were useless, the game has its own server browser; the launcher must be ready for version switching and mods. Every mod must stay fair and disableable by servers (hard rule 5) |
| 2026-11-12 | Microsoft sign-in with our own Azure app (client ID built in, `MAKO_MSA_CLIENT_ID` overrides it at build or run time), device code flow, own `mako-auth` crate on the existing `reqwest`/`native-tls` stack; refresh token only in the OS keychain (`keyring`), access tokens only in memory; the game gets the session on stdin; owner gate: the launcher starts the game only for a signed-in account that owns Java Edition, the release game refuses to start without that session; a separate Dev build (cargo feature `dev`, own name `Mako Client Dev` and identifier `eu.makomc.launcher.dev`, updater off, never published) skips the gate | Mojang's App ID review requires ownership and authentication before gameplay on every server. `azalea-auth` needs nightly Rust and caches tokens in a file; Horizon (MIT) was only a reference for the flow, no code was copied. The founder needs a build for testing until Mojang approves |
| 2026-11-12 | Game options live in our own `options.txt` in the Mako config directory (vanilla-style `key:value` lines and key names, LWJGL 2 key codes, plain units instead of vanilla's encoded floats), sound volumes stay in `settings.json`; defaults follow vanilla 1.8.9 (FOV 70, render distance 12, Max Framerate 120, VSync on, GUI scale Auto); fullscreen is borderless; Right Shift can never be bound to a game action | A vanilla-like file is easy to read and to compare with the real client, but we never touch the player's `.minecraft/options.txt`. Plain units avoid vanilla's lossy encodings. Borderless fullscreen avoids mode switches. Right Shift is reserved for the Mako mod menu ([15-in-game-ui.md](15-in-game-ui.md)) |
| 2026-11-12 | Keep releasing normal builds while Mojang reviews the Azure app (a short-lived hold was lifted the same day) | 0.1.5 already requires Microsoft sign-in, so newer releases change nothing about sign-in; holding only kept the new UI from players |
| 2026-11-12 | Launcher settings save on change. Automatic updates install signed releases after the game closes, with a restart notice. Turning Automatic updates off leaves installation manual | Apply preferences as the player changes them and avoid asking for an update click while keeping the game session intact |
| 2026-11-12 | Show upgrade progress across launcher pages, wait until the restart notice appears before an automatic install, and confirm the installed version on reopen | Keep the update visible through the Windows installer handoff |
| 2026-11-12 | Keep updater status in the Settings check row and use a short notice over other pages for restart and installation. Bundle Peakstone's official mark. Use browser sign-in with PKCE by default and keep the device link as an alternative | Prevent updates from moving the layout and let players sign in without entering a code |
| 2026-11-12 | Update the Dev build first and wait for the founder's confirmation before publishing any official launcher or client release | Give the founder a local build to review before it reaches the update channels |
| 2026-11-12 | Peakstone's Mako side is built in the existing `Jan1k1/peakstone` repo (keep its Next.js marketplace, add a `mako_mod` content type, Rust for the package tool, CDN snapshots and immutable files); the contract is `docs/peakstone-api.md` | Reuses working payments, reviews and moderation; scale comes from the CDN, not from a rewrite |
| 2026-11-12 | Player skins and capes are downloaded only from `https://textures.minecraft.net/texture/<hash>` (URLs from the player list `textures` property, or the public session server profile for the own player), checked and converted off the render thread, and cached on disk in the client cache folder (`%LOCALAPPDATA%\mako-client\skins`, `~/.cache/mako-client/skins`) | Matches vanilla 1.8.9; no Mojang assets in the repo, no token sent, no third-party skin servers |
| 2026-11-12 | On Windows the renderer tries Direct3D 12 first and falls back to the other backends; `WGPU_BACKEND` overrides it. The Windows client draws straight from `about_to_wait` instead of waiting for `RedrawRequested` | On an RX 6650 XT the AMD Vulkan present path capped the client near 1500 FPS (acquire plus present about 0.5 ms per frame); Direct3D 12 renders the same pixels at about 2.5-2.9 k FPS. See [benchmarks.md](benchmarks.md#windows-fps-ceiling-2026-11-12) |

## Proposals (not decided yet)

| Proposal | Where |
| --- | --- |
| Mods in a WASM sandbox | [05-security.md](05-security.md#mods-wasm-sandbox-proposal) |
| Backend never sees Microsoft tokens (verify via `hasJoined`) | [05-security.md](05-security.md#login-to-our-backend) |
| Backend hosted in the EU (Hetzner) | [03-architecture.md](03-architecture.md#backend) |
| Azalea as reference for the 26.x adapter | [03-architecture.md](03-architecture.md#existing-open-source-libraries) |
| Website on makoclient.com served by the Cloudflare Worker `mako-site` (static files from `web/`, `tools/site-worker/wrangler.jsonc`), no trackers | [README.md](README.md) |
| Peakstone (peakstone.app) is the marketplace for Rust-based WASM mods, with one-click install in the launcher; ecosystem of marketplace, client and server software | [14-peakstone.md](14-peakstone.md) |
| Singleplayer in the first release via Mojang's official server jar downloaded at runtime; Right Shift mod menu; sign-in before Launch; Mako default theme | [next-steps.md](next-steps.md) |
| Work split from 2026-11-13: founder owns Minecraft versions, the launcher and built-in client features; Eda owns in-game UI, custom features and Peakstone, then media | [10-organization.md](10-organization.md) |
