# Launcher foundation

## Goal

Ship a polished first Tauri desktop launcher on the launcher branch, with real client launching and local preferences. Microsoft sign-in, online-mode servers, downloads, updates, mods and cosmetics remain separate milestones.

## Plan

1. Add the Tauri workspace binary and a local-only command surface.
2. Build the Play, Servers and Settings screens using the Mako palette, local Poppins fonts and our own ocean artwork.
3. Persist player name, display preferences and server entries. Validate inputs in Rust.
4. Launch the sibling `mako-client` executable without a shell, prevent duplicate launches, track exits and support stopping the client.
5. Test preference validation/persistence and the child-process lifecycle. Verify the rendered UI and native launch flow, then run workspace checks and push the branch.

## Implemented

- Native Tauri launcher with Play, Servers and Settings screens over our own full-window 4K pixel-art ocean, local Poppins fonts and original SVG icons.
- Direct main-menu/offline-server launches with validated arguments and a sibling executable; no shell or downloads.
- Saved profiles, server add/edit/remove, vertical sync and checker textures.
- Process monitoring, duplicate-launch prevention within the launcher, stop/restart, exit reporting and a bounded client log viewer.
- Main-window-only command permissions and a local-resource content security policy.

![Native launcher Play screen](images/launcher-play.png)

## Foundation validation: 2026-11-10

- `cargo fmt --all --check` passes.
- `cargo clippy --all-targets -- -D warnings` passes.
- `cargo test --workspace`: 213 passed; two ignored (the existing local Minecraft asset test and a child-process fixture invoked by lifecycle tests).
- Native client and launcher builds pass.
- Windows and Linux CI build, lint and test steps pass for the implementation commit: [CI run](https://github.com/Jan1k1/mako-client/actions/runs/42787888615).
- `cargo machete` finds no unused dependencies.
- `cargo deny check`: advisories, licenses, bans and sources pass. Its existing unused `BSL-1.0` allowance produces a warning.
- JavaScript syntax checks pass. Browser interaction checks cover navigation, dialogs, settings, server add/edit, safe text rendering, 860px/480px layouts and no external requests or script errors.
- `python tools/test-launcher.py --backend wayland` passes.
- `python tools/test-launcher.py --backend x11` passes, with the client also forced onto X11 via XWayland.
- Each native test saves and reloads preferences across launcher restart, adds/edits/removes a server, rejects invalid settings/addresses, launches the real client against an isolated protocol-47 fixture, observes login and movement packets, rejects a duplicate launch, verifies disconnect status and client log output, and launches/stops the demo.
- The native test found and now guards against a regression where saving settings left Add server disabled. Its temporary-profile cleanup waits for WebKit's final cache writes.

The fixture validates the launcher-to-client flow; it is not a vanilla differential or anticheat test. Microsoft sign-in, online-mode servers, downloads, signed updates, mods and cosmetics remain future work. Closing the launcher leaves the game process running; process tracking is limited to the current launcher session.


## GNOME install and game integration: 2026-11-10

- Merged the game work from `origin/main` at `29ee937` into the launcher branch, retaining entity tracking, knockback/explosions, physics corrections and 22 recorded movement/packet scenarios.
- `python tools/install-launcher.py` installs both binaries into `~/.local/lib/mako-client`, plus the desktop entry and Mako icon. The launcher resolves its game executable beside itself, so Play uses this newly built game rather than an old build directory.
- Enabled the GTK application ID matching `eu.makomc.launcher.desktop` for GNOME application/window matching.
- The installed, stripped binaries pass the full native launch flow on Wayland and X11, including actual client login/movement against the test fixture, demo start/stop and preference persistence.
- The installed desktop entry passes `desktop-file-validate`; GIO discovers and launches Mako Launcher, the icon theme resolves its icon, and the launched process registers the expected GTK application ID.
- The combined workspace passes build, formatting, Clippy and 226 tests (two intentional skips). Dependency/license/advisory checks pass with the pre-existing unused `BSL-1.0` allowance warning.


## Original Feather-inspired visual refresh: 2026-11-10

The [reference study](feather-ui-reference.md) records the first-party 2023 launcher and official mod-menu image displaying February 19, 2024. The launcher now uses a persistent icon rail, a full-window blurred version of our own ocean artwork, crisp dark panels, a prominent full-width Mako-blue launch action, saved-server shortcuts and a separate build-information panel. The existing game-launch, profile, server and log controls remain functional.

Validation: the combined workspace passes formatting, Clippy and all 226 tests. The installed application passes native Wayland and X11 tests; Wayland exercises the new quick-join shortcut and X11 exercises the server-list join path. Browser checks cover navigation, dialogs, safe server-name rendering, settings, narrow layouts, and no external requests or script errors. Native screenshots wait for short UI transitions to finish.


## Closer historical launcher layout: 2026-11-10

Replaced the dashboard-style headings, generic helper copy, development/version badges, fake initials avatar and decorative pills with a shallow header, plain player control, underlined version/destination row, split launch button and flat settings rows. Version naming is now “Minecraft 1.8.9”; the default destination is “Main menu,” matching the current game. The artwork panel uses only original Mako assets and a factual changelog.

The native fixture now checks that server disconnection keeps the game process alive at its own disconnect menu. The game records that reason in the client log. The fixture then terminates only the client matching its unique server address to verify unexpected-exit reporting before testing a new main-menu launch/stop. WebDriver startup waits for both the proxy and native driver endpoints to avoid a connection-refused race.

Validation: formatting, Clippy and all 251 workspace tests pass (two intentional skips). Browser interactions pass at 1180, 860 and 480 px without external requests or script errors. The installed GNOME app passes native Wayland and X11 tests, including real client login/movement, disconnect logging while the game stays open, forced unexpected exit, restart and preference persistence.


## Top-bar layout and frameless window: 2026-11-10

The founder found the icon-rail version dated and the launch action too low. The launcher now follows the 2025 references in the [reference study](feather-ui-reference.md): a frameless window with our own top bar (brand, **Play · Servers · Settings** tabs, player chip, minimize/maximize/close), solid dark panels, and a Play page that opens with a banner card of our ocean artwork. “Launch” and the destination picker sit at the top-left of the banner, at about 28% of the window height instead of about 62%. Running and error states use a strip on the banner's bottom edge, so the launch controls never move. Servers is a card grid with a full-width “Join” per card; Settings uses panel rows with switches and a side card of real version facts. Toasts appear under the top bar and do not take clicks.

The window sets `decorations: false`. The top bar is the Tauri drag region and the capability file adds only the drag, minimize, maximize and close window permissions. The old full-window backdrop image was removed.

Validation: formatting, Clippy and all 288 workspace tests pass (two intentional skips). The native Wayland and X11 tests pass with the frameless window, including real client login/movement, exit/log reporting, restart and preference persistence. Browser checks cover 860, 1024, 1180 and 1600 px widths, all dialogs and a 16-character player name. The screenshot at the top shows this version. Not tested: the frameless window on Windows (dragging, edge resizing and snap behaviour need a check on the Windows PC).


## Windows package: 2026-11-10

`tools/package-launcher-windows.ps1` builds release binaries and writes a portable package to `.local/launcher-windows/`:

- `MakoClient-<version>-windows-x64/` and `MakoClient-<version>-windows-x64.zip` with `mako-launcher.exe`, `mako-client.exe`, `WebView2Loader.dll` (GNU builds only) and `THIRD_PARTY_NOTICES.md`.
- With `-Installer`, also `MakoClient-<version>-windows-x64-setup.exe`: a per-user NSIS installer from `cargo tauri build` (needs `cargo install tauri-cli --version ^2 --locked`). The script passes a config override that enables the bundle and installs `mako-client.exe` as a resource beside the launcher. The Tauri CLI downloads NSIS on first use and rewrites the launcher `Cargo.toml` during the build; the script restores the file afterwards.

Installer behaviour (settings in `crates/mako-launcher/tauri.conf.json`):

- Installs per user into `%LOCALAPPDATA%\Mako Launcher` without administrator rights.
- Creates the "Mako Launcher" Start Menu shortcut and, on the finish page or in silent mode, the desktop shortcut.
- The launcher exe, the shortcuts, the installer, the uninstaller and the Apps list entry use the Mako icon. Publisher "Mako Client".
- The launcher exe carries version info: product and description "Mako Launcher", company "Mako Client", file and product version from `tauri.conf.json`, copyright.
- The uninstaller removes the program files, both shortcuts, the Apps list entry and the remembered install folder (`windows/installer-hooks.nsh`). Player settings (`%APPDATA%\eu.makomc.launcher`) and logs and WebView data (`%LOCALAPPDATA%\eu.makomc.launcher`) stay unless the player ticks "Delete the application data".
- Silent install: `MakoClient-<version>-windows-x64-setup.exe /S /D=<folder>`. Silent uninstall: `"<folder>\uninstall.exe" /S`.
- On ARM64 the same scripts name the files `MakoClient-<version>-windows-arm64` and `MakoClient-<version>-linux-aarch64`, and the update manifest uses `windows-aarch64` / `linux-aarch64`.

Notes:

- Works with the MSVC or GNU toolchain, also from a checkout path that contains a space. GNU `windres` passes include folders to its preprocessor without quotes, so the launcher build script reruns itself with `OUT_DIR` relative to the crate and maps the printed paths back. This needs a target folder whose path relative to the crate has no spaces, which holds for the default `target/`.
- The script fails if a binary imports a DLL that is neither in Windows nor in the package. GNU release builds only need `WebView2Loader.dll` beyond system DLLs; the UCRT is part of Windows 10 and 11.
- The launcher is a GUI-subsystem program in release builds. It starts the console-subsystem game with `CREATE_NO_WINDOW`, so no console window appears; game output goes to `%LOCALAPPDATA%\eu.makomc.launcher\logs\client.log`.
- WebView2 is part of Windows 11. The installer bootstraps it on systems without it; the portable zip does not.

Validation on Windows 11 with the GNU toolchain: the portable zip, extracted to a fresh folder, opens the launcher window with the full UI. Launch starts `mako-client.exe` from the same folder with no console window, the game window renders, and Stop ends it. The silent NSIS install (`/S /D=<dir>`) installs both binaries side by side; the installed launcher starts and stops the game, and the uninstaller removes them.

## Windows app on `main`: 2026-11-10

PR #1 is merged into `main`. The zip and the installer were rebuilt from a checkout path with a space and the default `target/` folder. Workspace formatting, Clippy and 253 tests pass there (two intentional skips).

Installer check (silent install to a scratch folder, Windows 11, GNU toolchain): Start Menu and desktop shortcuts named "Mako Client" point to the installed launcher. The Apps entry shows publisher "Mako Client", version 0.1.0 and the Mako icon. The launcher exe is a Windows GUI program with the version info above; the launcher, setup, uninstaller and shortcut icons are the Mako icon. The installed launcher opened its "Mako Client" window. Launch started `mako-client.exe` from the install folder as its child, the game window rendered, no console window appeared, and Stop ended the game. The silent uninstall removed the install folder, both shortcuts, the Apps entry and the registry key with the install folder.

## Updates: 2026-11-10

The launcher and the game client update together. `mako-client` ships inside the same bundle as the launcher (as a resource beside it in the NSIS install, inside the AppImage on Linux), so one signed update replaces both.

### How it works

- Official Tauri updater plugin (`tauri-plugin-updater`). Updates are minisign (Ed25519) signed, fetched over HTTPS and rejected without a valid signature. The signature also records the version it was made for (`requireSignedVersion`), and an update that is not newer than the running version is ignored, so a forged `latest.json` cannot force a downgrade.
- Build-time settings, read with `option_env!`: `MAKO_UPDATE_ENDPOINT` (https URL of `latest.json`, with `?target={{target}}&arch={{arch}}&current_version={{current_version}}`) and `MAKO_UPDATE_PUBKEY` (the public key text). If either is missing or invalid, or the endpoint is plain `http`, the updater is off and the UI shows nothing about updates. No real endpoint or key is in the repo.
- The request is made in Rust. It carries only the target, architecture and current version in the URL; no player name, UUID, machine id or other identifier. The webview CSP is unchanged, and the webview gets only our two commands `check_for_updates` and `install_update`, not the plugin's permissions.
- A check runs when the launcher starts and every 6 hours while it is open with Automatic updates enabled. This setting defaults to on and saves as soon as it changes. Settings also has a Check for updates button.
- Self-update works only for the Windows per-user NSIS install and the Linux AppImage (detected from the bundle type the Tauri bundler stamps into the binary, plus `$APPIMAGE` on Linux). In the Windows portable zip and the dev install (`tools/install-launcher.py`) the launcher only shows "Version X is available" and never replaces files.
- A status beside Check for updates shows checks, download percentage, verification, installation and errors. With Automatic updates off, Restart to update takes the same slot when ready. A brief notice on other pages announces an impending restart or installation without moving the layout. Rust guards installation while the game is starting or running.
- TLS uses the platform stack (`native-tls`: Schannel on Windows, the system OpenSSL on Linux). The plugin's rustls option pulls `webpki-root-certs` (CDLA-Permissive-2.0), which `cargo deny` does not allow.
- Plain HTTP is allowed only for a local test build: the test passes a Tauri config override (`plugins.updater.dangerousInsecureTransportProtocol`) that is never part of a release.

### Keys (founder)

Create the real key once, on a trusted machine:

```sh
cargo tauri signer generate -w ~/mako-update.key
```

It writes the private key and `mako-update.key.pub` (the public key, safe to share). Choose a password.

- Keep the private key file and its password in a password manager (offline copy as well). Never put them in the repo, on a server, in a chat or in unprotected CI.
- If the private key is lost or leaked, no update can be signed any more (or a leaked key can sign fake updates). Players must then download and reinstall by hand, with a new public key built in. Keep a backup.
- The public key text goes into `MAKO_UPDATE_PUBKEY` when building a release. It is compiled into the launcher.

### Releasing

Set the environment, then run the script for each platform (they may run on different machines; each adds its entries to the same `latest.json` if you copy the release folder over, or merge by hand):

```sh
export MAKO_UPDATE_ENDPOINT='https://<update host>/latest.json?target={{target}}&arch={{arch}}&current_version={{current_version}}'
export MAKO_UPDATE_PUBKEY='<contents of mako-update.key.pub>'
export TAURI_SIGNING_PRIVATE_KEY=~/mako-update.key        # key text or file path
export TAURI_SIGNING_PRIVATE_KEY_PASSWORD='...'           # read from the password manager, not typed into history
tools/package-launcher-linux.sh                            # Linux AppImage
```

On Windows (PowerShell, same variables as `$env:`): `tools/package-launcher-windows.ps1 -Release`. Raise `version` in `crates/mako-launcher/tauri.conf.json` first.

The scripts write `.local/release/<version>/` with the installer or AppImage (the same file is the update payload) and its `.sig`, SHA-256 sums and `latest.json` (via `tools/release-manifest.py`), and print the upload list. They never print, log or write the key or password. Upload by hand: the artifacts to `<base>/<version>/`, then `latest.json` to the endpoint path last. Artifact URLs in `latest.json` are `<base>/<version>/<file>`, where `<base>` is the endpoint without its file name and query.

### Rollback

Publish the last good build again under a new, higher version number (for example 0.3.1 is bad: rebuild 0.3.0's source as 0.3.2, sign and upload it). Players on 0.3.1 then update to 0.3.2. Downgrades to a lower number are refused on purpose, so never re-upload an old version number. To stop a bad rollout quickly, set `latest.json` back to the previous good entry before it spreads.

### Tested

- Unit tests (`cargo test -p mako-launcher`): updater off without endpoint or key, https required unless the test override is on, only NSIS/AppImage installs self-update, the 6-hour schedule, the state sent to the UI, install refused while the game runs, the preference default and persistence (including old files without the field).
- `python tools/test-launcher-updates.py` (Linux): generates two throwaway key pairs in a temp folder, builds AppImage A (0.1.0) and B (0.1.1) with `tools/package-launcher-linux.sh` and a local `http://127.0.0.1` endpoint (test-only config override), and runs A from an AppImage file. Results: a manifest offering a lower version is ignored (nothing downloaded); a manifest announcing 9.9.9 for a build signed as 0.1.1 is rejected; a signature from another key is rejected; a tampered payload is rejected. After each rejection A still runs and the AppImage file is byte-identical. The valid update is downloaded and verified without touching the installed file; "Restart to update" replaces the AppImage with B byte for byte and B starts and contacts the server as 0.1.1. Manifest requests contain only `target`, `arch`, `current_version`. The test runs inside `gamescope --backend headless` and a private D-Bus session, so keys go only to that isolated display and the single-instance check cannot hand over to a launcher you have open. The restart button is reached by keyboard (Tab x5, Enter) because WebDriver could not attach to the AppImage. Rejections are proven by the unchanged file and the server log, not by reading the UI text.
- `python tools/test-launcher.py` on Wayland and X11 passes (updates off in debug builds: the update section and pill stay hidden, `auto_update` defaults on and is saved).
- Not exercised: the "install refused while the game runs" path end to end (unit tested only), the visual look of the update row and pill with updates enabled (no screenshot taken), HTTPS (the test uses http through the override), and a failed install rolling back.
- Not tested on Windows: everything (NSIS self-update, the `-Release` script, Schannel TLS), since no Windows machine was available. The Windows path follows the plugin's documented behaviour and must be tried on the PC before the first public release. Also not tested against a real HTTPS host.

### Founder decisions needed

- Domain and hosting for update files. Suggestion: Cloudflare R2 with a custom domain (fits the free tier), for example `updates.<domain>/latest.json`.
- Create the real signing key (above) and where to store it.

## Full-bleed redesign: 2026-11-11

The founder tested the top-bar build on Windows and found the design "really bad": everything sat in boxed or pill-shaped containers, the art was a small banner, a "Client exited." strip covered it, and a maximized window kept a narrow centred column with wide empty margins. This pass changes only the look; every function stays.

- **Art.** `launcher/assets/ocean.png` is a new 3840x2160 picture of our night ocean: stars, a dithered moon, islands with moonlit edges, the moon path and a shark fin cutting through it. `tools/render-launcher-art.mjs` draws it at 480x270 and scales it up 8x into an indexed PNG (26 KB) with Node's built-in `zlib` only. The output is the same on every run; regenerate it with `node tools/render-launcher-art.mjs`.
- **Full bleed.** The art fills the whole window behind the UI. `app.js` picks the smallest whole number of device pixels per art pixel that still covers the window, so the pixels stay square and the dithering stays even at every size and scale factor (3 px at 1180x780, 4 px at 1920x1080, 6 px at 2560x1440, 8 px at 3840x2160). Soft gradients darken only the top bar, the area behind the title and the bottom dock. Servers and Settings dim the scene further.
- **No boxes.** Tabs, the player name, the window buttons and the destination picker are plain text and icons. The active tab has a glowing underline. Lists are open rows split by hairlines. Inputs are underlined fields and switches are square. "Launch" is the one solid shape: a Mako-blue block with stepped pixel corners and a darker bottom edge.
- **Game state.** The strip is gone. A quiet line under Launch shows the state with a small coloured square and the same actions: "Game closed · Client log", "Game running · Stop · Client log", "Game exited with code 1 · Client log", "Game executable not found".
- **Space.** Sizes follow the window through `clamp()`; there is no fixed column. Play puts the version, Launch and the destination at the top left, the saved servers and "What's new" in a dock at the bottom, and keeps the moon and its reflection free on the right.
- **Dialogs** have no card: the content sits on a dark, blurred backdrop with underlined fields and text actions. The server dialog focuses its name field.
- The top bar keeps its order (brand, three tabs, update notice, player name, window buttons), so the update test still reaches "Restart to update" with five Tab presses. A future "Sign in with Microsoft" control goes between the update notice and the player name.
- The screenshot at the top of this page shows this version at the default 1180x780.

Validation:

- Real launcher, release build with the GNU toolchain on Windows 11: renders at 1180x780, at 1730x687 and maximized at 2560x1392. Minimize, maximize, restore and close work (clicks posted to the webview, window state read back).
- Browser preview with a stand-in for the Tauri commands: screenshots at 860x640, 1180x780, 1746x696, 1920x1032, 2000x1125, 2560x1392 and 3840x2160; the running, closed, exit-code, missing-executable and warning states, a toast, the update states in the top bar and in Settings, and all four dialogs. Add, edit and remove a server (a name with HTML renders as text), save settings and reject an invalid name, launch and stop, client log, changelog and the keyboard order all work. No horizontal scroll, no console errors, no external requests. The plain preview (`node tools/serve.mjs launcher 4322`) still shows "Browser preview".
- Not run here: `tools/test-launcher.py` and `tools/test-launcher-updates.py` (Linux only); the selectors they use are unchanged. Not checked: dragging the window by hand, and the look in WebKitGTK on Linux.

## Channels, automatic install and hosting: 2026-11-11

- **Channels.** Settings has "Update channel": Stable or Experimental (saved as `update_channel`, default Stable). `MAKO_UPDATE_ENDPOINT` may contain `{channel}`; the launcher fills in `stable` or `experimental`. Experimental asks its own manifest first and falls back to the stable manifest when the experimental one is missing (the updater moves on after a non-success status). `tools/publish-updates.ps1 -Channel stable` also writes the stable manifest to the experimental channel when the live experimental version is missing or older, so Experimental is never behind Stable. Saving a channel change clears the old update state immediately and makes Check for Updates available for the new channel. The scheduler checks the new channel on its next cycle if automatic updates are enabled. A lower version on the other channel is never installed (no downgrades).
- **Automatic install.** The launcher waits for the webview to show the restart notice and for the game to close. It then waits four seconds before preparing the installer. Windows uses the NSIS progress window during the handoff. A local version marker lets the reopened launcher confirm the update after it starts the expected version. Failed checks retry after two minutes.
- **Defaults for releases.** `tools/package-launcher-windows.ps1 -Release [-Channel stable|experimental]` now finds everything itself: the endpoint defaults to `https://updates.makoclient.com/{channel}/latest.json?...`, the public key to `%USERPROFILE%\.mako\mako-update.key.pub` and the private key to `%USERPROFILE%\.mako\mako-update.key`. The release goes to `.local/release/<channel>/<version>/`. The manifest is written by `tools/release-manifest.mjs` (Node), because Windows has no Python by default.
- **Key.** Created on 2026-11-11 on the founder's PC in `%USERPROFILE%\.mako\` (no password). Back it up in a password manager or on a USB stick. Losing it means players must reinstall by hand.
- **Hosting.** `tools/publish-updates.ps1 -Channel <channel> [-Version x.y.z]` deploys a Cloudflare Worker with static assets (`tools/updates-worker/wrangler.jsonc`, Worker `mako-updates`) on the custom domain `updates.makoclient.com`. A Worker custom domain creates its DNS record itself, which the wrangler login can do; a Pages custom domain needs a DNS write permission that wrangler cannot get. Deploys are full snapshots, so the script first downloads the live files of the other channel, then adds the new release under `/<channel>/<version>/` and `/<channel>/latest.json` (served with `Cache-Control: no-cache`). Files over 25 MiB are refused (the first installer is 4.6 MiB). One-time setup: `npx wrangler login` (done on 2026-11-11). Live since 2026-11-11: `https://updates.makoclient.com/stable/latest.json` (0.1.0).
- **First signed build.** 0.1.0 built with `-Release`: NSIS installer 4.64 MiB plus its `.sig` and `latest.json`.

## Feather-style panels: 2026-11-11

The founder chose Feather's launcher screens as the model (see [feather-ui-reference.md](feather-ui-reference.md)). Play keeps the ocean art (now a banner, see below). Servers and Settings now sit on a solid near-black page with flat panels: an uppercase page title, a toolbar row with chips and one Mako-blue action, server cards in a grid (icon tile, name and address, square edit and red delete buttons, a blue "Join"), and settings as a two-column grid of cards (bold label left, short muted description right, the control below: rounded toggles with On/Off, round radio buttons for the channel, filled inputs).

## Banner, larger sizes, no underlines: 2026-11-11

Founder feedback on 0.1.2: the art should sit only behind the Launch area with the rest near-black, everything was too small (tabs, servers), no "Version" label above the title, and no underlines.

- **Banner.** The ocean art covers only the top of the Play page (`--banner`: 72% of the window height, 380–1000 px) and fades into `#07090d` with a CSS mask. `app.js` fits the whole-pixel scale to the banner, not the window. Servers and Settings hide it.
- **Sizes.** Base size `clamp(16px, 0.3vw + 0.7vh + 7px, 27px)` (was 14–24 px). Taller top bar, tabs at 1.12 rem, a larger brand, profile, window buttons, Launch block, quick servers, "What's new", server cards, chips, buttons and setting labels.
- **No underlines.** Removed the active-tab line, the destination underline, the section and row separators, the underlined status actions and the underline focus style. The active tab is white with a soft glow; focus is a blue outline.
- Checked in the browser preview at 1180x780, 1746x696 and 2560x1392 on Play, Servers and Settings; no console errors.

## More art, smaller title, bigger brand: 2026-11-11

Founder feedback on 0.1.3: "make more picture arts", the version title and the tabs were too big, "Mako Client" and the logo too small, and the whole look "mid".

- **Art.** `tools/render-launcher-art.mjs` now draws five pictures in one run, all deterministic and from the same palette and pixel style: the existing ocean (unchanged, byte for byte) and four new 240x135 scenes scaled up 4x to 960x540: `breach.png` (a mako shark breaking the water under the moon, 6.6 KB), `isle.png` (a floating island with pines, a lighthouse beam and a waterfall, 5.9 KB), `dusk.png` (a blue-hour sea with a setting sun, clouds lit from below and a small fin, 5.0 KB) and `storm.png` (lightning out of noise-generated clouds, rain and rough waves, 9.2 KB). Run `node tools/render-launcher-art.mjs [output folder]`.
- **Where the art goes.** “What’s new” is three cards with an art thumbnail, a title and one line of real changelog facts (server browser, saved servers and direct connect, automatic updates with Stable or Experimental). Every saved server gets a scene tile on Play and on its Servers card, one scene per server in turn. The empty server list shows the storm, and the changelog opens with the shark. Servers and Settings get a header strip cut from the ocean.
- **Crisp pixels everywhere.** `app.js` `fitArt()` (driven by a `ResizeObserver`) gives each picture the smallest whole number of device pixels per art pixel that covers its box (at least one CSS pixel per 16 px of base size) and frames it on the art-pixel focus point in `data-focus`. Background images only, set through CSSOM, so the content security policy is unchanged.
- **Sizes.** Title “Minecraft 1.8.9” about 70% of before (`clamp(1.8rem, 1.6vw + 1.95vh, 4.5rem)`); tabs at body size (1 rem); shark mark 3 rem; “MAKO CLIENT” 1.3 rem with “CLIENT” in light Mako blue. Launch, destination, status, section labels, links and quick-server rows were scaled to match.
- **Cards.** Dark surfaces with a faint edge and 10 px corners for quick servers and news cards. No pills, no underlines, no boxed tabs; focus is still the blue outline.
- Element IDs and classes used by the native tests are unchanged (`.quick-server .quick-join`, `#whats-new`, `#build-dialog`, …), and the top bar order is unchanged, so the update button is still the 5th Tab stop. The changelog title and the “What’s new” version now follow the running launcher version.

Validation: browser preview served from the worktree, rendered in headless Chrome at 1180x780, 1746x696, 2560x1392, 860x640 and 1180x780 at 125% scale: Play, Servers (with one, three and no servers), Settings, the changelog and the server dialog. Add, edit (a name with HTML renders as text), remove, settings save, quick-server rows and no horizontal scroll checked by script; no console errors and no external requests. `cargo fmt --all --check`, `cargo clippy -p mako-launcher --all-targets -- -D warnings` and `cargo test -p mako-launcher` pass. Not run here: the native `tools/test-launcher.py` and `tools/test-launcher-updates.py` (Linux only), and the real Windows window (drag, minimize, maximize, close code is unchanged).

## Versions and mods, no servers: 2026-11-12

The founder: the launcher must be ready for switching game versions and for mods, and the saved servers and the launch destination were useless (the game has its own server browser).

- **Removed.** The Servers tab and page, the server dialogs, the quick "Servers" rows on Play and the Destination picker, with their CSS and the launcher-side server and destination code (`Server`, `Target`, `--connect`). Launch always opens the game main menu. Old `preferences.json` files that still contain `servers` load without a warning; the field is ignored and dropped on the next save (unit test `old_files_with_servers_still_load`).
- **Versions.** `crates/mako-launcher/src/versions.rs` holds the `GameVersion` list: id, display name, protocol and an available flag. Now: Minecraft 1.8.9 (protocol 47, available) and Minecraft 1.21.11 (protocol 774, not available). Play shows a "Version" picker next to Launch; versions that are not available stay in the list, disabled, as "Minecraft 1.21.11 · Coming soon". The title follows the chosen version. The choice is saved as `game_version` (default `1.8.9`) and passed to the game as `--game-version <id>`. Saving or launching with an unknown or unavailable version is refused. A file that names a version this build does not offer (for example after a downgrade) falls back to 1.8.9 on load. The current game ignores the flag; a multi-version game reads it, and a new version is one new list entry.
- **Mods.** Mods will come through peakstone.app, the founder's mod platform. The new Mods tab says "Mods are coming soon via peakstone.app" as plain text: the launcher has no opener plugin, so it does not link, and it makes no request (the CSP is unchanged). Below are category filters (All, PvP HUD, Performance, Visual), a search field and cards for the planned built-in PvP mods: keystrokes, CPS, FPS, armor status, potion status, coordinates and toggle sprint, each marked "Coming soon". Filters, search, the settings buttons and the switches are disabled. The cards and categories come from `crates/mako-launcher/src/mods.rs`: a `Mod` has id, name, description, category (`pvp_hud`, `performance`, `visual`), source (`builtin` or `peakstone`) and an available flag. Preferences have `enabled_mods`, a list of source plus id, empty for now; validation accepts only available mods, so nothing can be enabled yet.
- **Rules for mods.** Hard rule 5 in `AGENTS.md` applies to every mod, built in or from peakstone.app: no unfair advantage (no reach, aim assist, autoclicker, X-ray, ESP or anything a server would call cheating), and every mod can be turned off by servers through the server API. The Mods page says this too.
- **Kept.** The ocean banner, "What's new" cards (the "Saved servers" card now says it is the game's list), Settings, the update notice and "Restart to update", window controls, keyboard focus and the CSP. The top bar order is brand, Play, Mods, Settings, update notice, so "Restart to update" is still the 5th Tab stop for `tools/test-launcher-updates.py`. The "Sign in with Microsoft" area at the top right is untouched.
- **Native test.** `tools/test-launcher.py` no longer uses `.quick-server` or a fixture server. It starts from an old preferences file with servers, checks the tabs, the version picker and the Mods page, rejects invalid names, versions and mods over IPC, launches through Launch, rejects a duplicate launch, opens the client log, kills the game to check the unexpected-exit state, launches and stops again, and checks persistence after a restart. The login and movement check against a protocol-47 fixture is gone, because the launcher no longer connects the game to a server.

Validation: browser preview (`node tools/serve.mjs launcher <port>`) in headless Chrome at 1180x780, 1746x696, 2560x1392 and 860x640 on Play, Mods and Settings: no horizontal scroll, no console errors, no external requests; 7 mod cards with all controls disabled; the 1.21.11 option disabled. The screenshot at the top of this page shows Play at 1180x780.
## Microsoft sign-in and the owner gate: 2026-11-12

### What the player sees

- **Sign in with Microsoft** opens the default browser and returns to the launcher through an OAuth authorization-code callback with PKCE. The launcher listens on IPv4 loopback and validates the random state before exchanging the code. **Via link** opens the device sign-in page and shows a code for manual entry. Cancel stops either attempt.
- Signed in: the player name becomes the Minecraft name, with the skin head (face plus hat layer, made in Rust as an 8×8 PNG `data:` URL), and **Sign out**.
- On start the launcher refreshes a saved sign-in silently.
- Clear messages: no Xbox profile, Xbox not in the region, adult verification, child account outside a family, Xbox ban, Xbox privacy blocks online play, no Minecraft licence, no Minecraft profile yet, **"Mojang has not approved this app yet, so Minecraft sign-in does not work yet."** (HTTP 403 on `login_with_xbox`), too many attempts, offline, sign-in expired.

### Owner gate

- Launch asks the Minecraft services every time: if the Minecraft token has less than an hour left, the whole chain is refreshed from the refresh token; otherwise entitlements and profile are checked again. Only an account that owns Java Edition (`game_minecraft` or `product_minecraft`) and has a profile can start the game. This applies to the main menu, the demo, offline-mode and online-mode servers.
- No network means no start. There is no offline fallback.
- A build without a valid client ID cannot start the game: "This build of the launcher has no Microsoft sign-in, so it cannot start the game."
- The release game (`mako-client` built without `debug_assertions` and without the `dev` feature) refuses to start without `--session-from-stdin`. Debug builds of the game still start without it, so `cargo run -p mako-client` for headless bots, difftests and the local test servers keeps working. The benchmark and Tracy builds use `--features dev`.

### Client ID

- Built in: `da60a994-91b6-429f-b875-ae0dbd7a5baa` (Azure app "Mako", personal Microsoft accounts only, public client flows on, no secret). Client IDs are public.
- The browser flow requires `http://localhost` under **Mobile and desktop applications** in the Azure app registration. Confirm it with a real account in Dev before publishing an official build. Dev stores Microsoft refresh tokens under `eu.makomc.launcher.dev`, separate from the official launcher.
- Build time: `MAKO_MSA_CLIENT_ID` replaces it; set to an empty value to build without sign-in.
- Run time: the environment variable `MAKO_MSA_CLIENT_ID` overrides the built-in value (empty or unset = built-in value).

### Dev build

For testing while Mojang has not approved the app. Cargo feature `dev` on `mako-launcher` and `mako-client`; normal and release builds do not have it, so the gate always applies there.

- Starts the game without sign-in, with the offline player name, like before.
- The Play page has a **Singleplayer** button next to Launch (see "Singleplayer in normal builds" below). It starts the client with `--singleplayer`. The client builds an in-memory Rust overworld. There is no Java runtime and no official server jar. The in-game Singleplayer button opens the same world.
- Shows a **DEV** mark in the top bar. Sign-in still works there.
- Updater off.
- Own product name **Mako Launcher Dev** and identifier `eu.makomc.launcher.dev`: its own install folder, Start Menu entry, data folder, settings and single-instance lock, so it installs next to the normal app.
- Windows installer: `tools\package-launcher-windows.ps1 -Dev -Installer` writes `.local\launcher-windows\MakoClient-Dev-<version>-windows-x64-setup.exe` (and the portable `MakoClient-Dev-<version>-windows-x64.zip`). `-Dev` refuses `-Release`, and `tools\publish-updates.ps1` refuses any release folder that contains a Dev file.
- Linux install: `python tools/install-launcher.py --dev` installs it as **Mako Launcher Dev** in `~/.local/lib/mako-client-dev` with its own menu entry, next to the normal app. Add `--release` for optimized binaries.
- Local runs: `cargo run -p mako-launcher --features dev`. `python tools/test-launcher.py` needs a Dev launcher (`cargo build -p mako-client -p mako-launcher --features mako-launcher/dev`) because it plays offline against its fixture.

### Tested (mock servers only, no real Microsoft calls)

- `mako-protocol`: server hash with the public examples (`Notch`, `jeb_`, `simon`), CFB8 against the NIST SP 800-38A vector and across split reads and writes, RSA with a generated 1024-bit key, malformed and oversized Encryption Requests, a full encrypted online login against a fake server, a failed session join, a bad key and a repeated request.
- `mako-auth`: device code (pending, slow down, declined, expired, cancelled, broken replies), refresh and `invalid_grant`, Xbox and XSTS bodies, every XErr code, `login_with_xbox` 403 and 429, no licence, no profile, invalid profiles, skin URL checks, session join and its errors, the stdin handoff (round trip, size limit, invalid input), offline.
- `mako-launcher`: client ID default and overrides, the keychain splitting with the 2560-byte limit, sign-in → only the refresh token stored under the profile UUID → session for launch, restore on start, add, switch and remove accounts, the account list file, migration of the old single token, cancel, no licence, no client ID, the Dev versus normal gate decision, the skin head, and the stdin handoff to a real child process with the token absent from the arguments.
- Not tested yet: the real Windows Credential Manager and Secret Service, the UI in the native window, a real Microsoft account, a real online-mode server.

### Can only be tested after Mojang approves the app

1. Sign in with a personal Microsoft account that owns Java Edition: code, browser confirmation, name and head appear.
2. Restart the launcher: the sign-in comes back without a code (keychain).
3. Launch: the game starts with the Minecraft name.
4. Join an online-mode 1.8.9 server (for example a vanilla server with `online-mode=true`): the login passes, the server shows the right UUID and skin.
5. Sign out, then Launch: the launcher refuses.
6. An account without Java Edition: "does not own Minecraft: Java Edition".

Before approval, steps up to XSTS can be checked: Sign in should end with the "Mojang has not approved this app yet" message.

## Launcher polish: 2026-11-12

The founder's feedback on the 0.1.6 launcher: a plain "Sign in with Microsoft" link, an editable player name although the name comes from the account, a "mid" version picker, a green status dot and "·" separators that looked "AI-made", an odd green "Running" state and a launch area that sat too low.

- **Sign in with Microsoft.** A button that follows Microsoft's sign-in branding: the four-square Microsoft logo (inline SVG: `#f25022`, `#7fba00`, `#00a4ef`, `#ffb900`) before the text "Sign in with Microsoft", on the dark-theme fill `#2f2f2f` with white Segoe UI semibold text (Poppins where Segoe UI is missing). While a sign-in starts or a saved one is checked, it says "Signing in…". The device code line and "Cancel" are unchanged.
- **Account in the top bar.** Signed in: the skin head (face plus hat layer, 8x8, scaled up pixelated, 1.75 rem) and the Minecraft name with a small caret. It opens a menu with "Sign out". Without a skin, a neutral dark square stands in for the head. Signed out: only the sign-in button. Normal builds no longer show the editable "MakoDev" name or the "Player name" setting card. Dev builds (no sign-in needed) keep both.
- **Skin cache.** The launcher fetches the active skin only from `https://textures.minecraft.net/texture/<hash>` (the hash is checked; other hosts are refused) and caches the PNG in the app cache directory as `skins/<hash>.png` (at most 256 KB). The texture hash names the content, so a cached file never goes stale, and a signed-in start shows the head without a download. Only the head `data:` URL goes to the web view, never a token. Unit test: `skins_are_cached_by_texture_hash_and_reused_without_a_download`.
- **Version picker.** A button next to Launch, the same height, with a cube icon, a small "Version" label and the chosen version. It opens a list: "Minecraft 1.8.9" with "PvP" under it and a check mark, and "Minecraft 1.21.11" with "Latest release", dimmed and marked "Coming soon". `GameVersion` has a new `summary` field for that line. Keyboard: Arrow Down or Up opens the list; arrows, Home and End move; Enter or Space picks; Escape closes and returns focus to the button; Tab closes. A click outside closes it. The list opens upward when there is no room below. The account menu uses the same code.
- **Game state.** The status dot and the "·" separators are gone. While the game runs, Launch becomes a calm dark "Running" block with a thin light edge (no green, no glow). The line under it holds two small text buttons with icons: "Stop game" and "Client log". After an exit the line shows the state ("Game closed", or "Game exited with code 1" in soft red) and "Client log".
- **Layout.** The banner is a grid: the title and launch row sit at about two thirds of the banner height instead of at its bottom edge, so the launch area is higher. The banner still fills the free height, so the page stays stable when maximized.
- **Browser preview.** `node tools/serve.mjs launcher <port>` has stand-in states in the query string: `?account=signed-in` (a stand-in name and an original 8x8 head drawn in code), `?account=waiting`, `?session=running`, `?session=failed` and `?dev`. Launch and "Stop game" switch the stand-in state.
- **Native test.** `tools/test-launcher.py` reads the version picker from `#game-version[data-value]` and `#version-list [aria-disabled]`, and waits for `#launch-status[data-tone=error]` instead of the removed status dot.

Validation: browser preview in headless Chrome at 1180x780, 1920x1040 and 2560x1392 (signed out, signed in, waiting with Dev, running, failed): no horizontal scroll and no console errors. The keyboard path through the version list was checked in a browser. `cargo test -p mako-launcher -p mako-auth` and `cargo clippy -p mako-launcher -p mako-auth --all-targets -- -D warnings` pass. The native `tools/test-launcher.py` run was not repeated. The screenshot at the top of this page shows Play signed in at 1180x780.

## Account panel: 2026-11-12

The account control moved into a panel. The top bar shows one button: the skin head and Minecraft name when signed in, or a blank head and "Sign in" when not (Dev builds without sign-in show the player name and open Settings). The button opens the Account panel, a small dialog: signed in, it lists the account with its head and "Sign out"; signed out, it shows "Sign in with Microsoft" with the Microsoft logo and "Use a code instead" (device code). While a device code is pending, the code and "Cancel" appear in the panel. Several accounts are described in the section below.

The "What's new" cards on Play became a short strip: "Server browser and saved servers" and a Peakstone entry that opens the Mods page.

## Centred launch and lifecycle: 2026-11-14

- **Top bar.** A three-column grid (`1fr auto 1fr`) keeps Play, Mods and Settings in the exact middle whatever the account name is. The tabs sit in a pill with a blue active state. On the right: a `DEV` badge in Dev builds or `BETA` in 0.x and pre-release builds, the account pill and the window controls. Signed out, the pill shows a pixel silhouette and "Sign in" and opens the sign-in panel. Signed in, it shows the skin head and name and opens a menu with "Use another account" and "Sign out". The window controls are 46x32 px at the top-right edge; Close turns red on hover.
- **Hero.** The art stays unobstructed; a soft radial shade sits only behind the centre. One 268 px split button in the middle: "Launch Mako" (`#1688ff`, hover `#2594ff`) on top and the version bar ("Minecraft 1.8.9" with a cube and a caret) under it. The version bar is the only place on Play that shows the version; its list names 1.8.9 "Legacy PvP" and 1.21.11 "Modern SMP" (still "Coming soon", because the backend cannot launch it). Launch while signed out opens the sign-in panel and launches once the sign-in succeeds; Dev builds still launch offline. The label reads "Launching..." and "Running".
- **Hero corners.** Bottom right: "Client Log" (the log dialog reloads every second while open and follows the end) and "Instance Settings" (vertical sync and, in Dev builds, checker textures; there are no JVM or memory settings because the client is native). Bottom left: "Running • 1.8.9" with a stop button, only while the game runs. Exit errors show in the notice line above the page.
- **What's new.** The version number left the heading. Two identical cards with an arrow and a blue edge on hover: "Server browser and saved servers" opens a short Servers page (the browser lives in the game's Multiplayer screen), "Peakstone Mods" opens Mods. "Changelog" opens the changelog dialog.
- **Window lifecycle.** After a successful launch, `process::hide_until_exit` hides the main window and polls the child every 500 ms; when it exits (any exit code) the window is shown, restored and focused. Starting the launcher again while it is hidden also shows it. The minimum window size is 1024x640.

Validation: headless Edge screenshots of the browser preview at 1024x640 and 1920x1080 (signed out, signed in, running, Dev). `tools/test-launcher.py` was updated for the new exit notice but not run.

## Several accounts and a plain top bar

- The top bar has no pills: the tabs, the Dev badge and the account control are plain text on the background; hover only changes the text colour.
- Signed out, the account control shows the Microsoft logo and "Sign in". Signed in, it shows the player's own head (cut from their skin, fetched at runtime and cached by texture hash) and the name; without a skin it shows only the name.
- With at least one account the control opens a menu: every account (click to make it active, the cross removes it) and "Add account". Adding opens the usual sign-in panel; cancelling it returns to the active account.
- Each account has its own keychain item keyed by the Minecraft profile UUID. `accounts.json` next to `preferences.json` keeps only UUID, name and the active account. Launch uses the active account. Up to 8 accounts. The old single stored token is migrated on the next start, so an existing sign-in stays.

### Singleplayer in normal builds

The launcher button was removed on 2026-11-17 (see "Play block in the bottom-left corner" below); the in-game Singleplayer button and `--singleplayer` stay. Before that, the **Singleplayer** button was on the Play page in every build. It starts the client with `--singleplayer`, which opens the in-memory Rust overworld (no Java, no official server). In a normal build the button needs a signed-in Microsoft account that owns Minecraft: Java Edition, the same rule as Launch: signed out, it opens the sign-in panel and starts Singleplayer after the sign-in succeeds. The client only honours `--singleplayer` in a normal build when the launcher passed it a session on stdin. The Dev build still starts it offline.

## Animated night scene and Play button: 2026-11-15

The founder found the hero flat and the centre button plain.

- **More detail in the art.** `tools/render-launcher-art.mjs` now adds a dithered Milky Way band with extra stars, a hazy third mountain layer, a lighthouse on a rock at the left (lamp at art pixel 98,115) and a sailing boat on the horizon (x 214). The shark fin is no longer baked into `ocean.png`; the scene layer draws it.
- **Scene layer.** `launcher/scene.js` draws a transparent 480x270 canvas over the banner, on the same art-pixel grid (`app.js` sizes and moves it together with the background in `fitArt`). It animates twinkling stars, three drifting moonlit cloud streaks, a shooting star every 5–12 s, glints on the moon path, the lighthouse beam sweeping across the sea, the boat's blinking lamp and the shark fin swimming across with a wake. It draws at most 24 frames per second into one `ImageData`, stops while the Play page or the window is hidden, and shows one still frame with `prefers-reduced-motion`. The coordinates in `scene.js` must match the generator.
- **Play button.** "Launch Mako" became a 5 rem "PLAY" block with stepped pixel corners, a bevel, a slow glow and a light sweep, with the selected version under the label (`#launch-version`). Hover lifts it, press pushes it down. "Launching..." shows moving stripes; "Running" is dark. Singleplayer and the version picker sit side by side under it as smaller glass blocks with the same corners; the version list opens under the picker, right-aligned, 24 rem wide.

Validation: browser preview at 1024x640 and 1180x780 (idle, hover, version list open, launching, running; canvas content changes between frames). Native `tools/test-launcher.py --backend wayland` in a Dev build passes the Play, Mods, settings and launch steps; it then times out on the client-log screenshot while the window is hidden for the running game, which is the hide-while-running behaviour, not the new UI.

### Slower scene, the mako jump and no pills (2026-11-15)

- **Slower.** The scene draws 12 frames per second when only slow things move and 30 during a jump, splash or shooting star. Stars twinkle slowly (36 of them), clouds drift at 0.35–0.8 art pixels per second, shooting stars come every 25–60 s, the beam turns once in about 30 s and the fin swims at 2.5 art pixels per second. The PLAY glow pulses every 7 s and the light sweep runs every 11 s.
- **The mako jump.** Once in a while (first after 40–70 s, then every 70–140 s) the fin dives and a mako shark leaps out of the water in a 2.6 s arc, then lands with a splash and foam rings; the fin continues from where it landed. Clicking the water in the banner makes it jump at once. The shark is our own pixel sprite drawn from simple shapes in `scene.js`. Reduced motion turns the jump off.
- **No pills.** "Client Log", "Instance Settings" and the running status are plain text with an icon and a soft shadow; a dark fade along the banner's bottom edge keeps them readable over the water.
- **Back to the left (2026-11-15).** Testers preferred the old top-left placement, so the PLAY block, Singleplayer and the version picker sit at the top-left of the banner again (padding `clamp(1.5rem, 7vh, 4rem)` × `clamp(1.5rem, 4vw, 3.5rem)`), with the soft shade behind them. The art is framed on `240,116` and may lose up to 60 rows at the top, so the sea, the fin and the lighthouse stay visible at 1024x640.

## Play block in the bottom-left corner: 2026-11-17

- **Placement.** The Play block sits in the bottom-left corner of the banner (`place-items: end start`, padding `clamp(1.25rem, 4vh, 2.5rem)` x `clamp(1.25rem, 3vw, 2.5rem)`). The soft shade moved with it (`16% 82%`). The running status with Stop moved to the top-left corner so it does not cover the button.
- **Play button.** 3.5 rem high, 20 rem wide, the normal `--radius` corners and a flat `--accent` fill (`--accent-hover` on hover). The label "PLAY" uses the brand font (Tektur, 700, uppercase, 0.12 em tracking) like the wordmark and headings. The stepped corners, bevel, glow pulse, light sweep and the version line under the label are gone; `#launch-version` stays in the markup but is hidden, because the version picker right below shows the version.
- **Singleplayer and Benchmark removed.** Both buttons and their `launch_singleplayer` and `launch_benchmark` commands are gone; the launcher always starts the client for multiplayer. Singleplayer stays reachable from the game's title screen, and the benchmark runs with `--benchmark` from the command line.
- **Version picker (2026-11-19).** The separate version bar is gone. Play is a split button: the main part starts the game and shows the selected version under "PLAY"; an arrow segment on its right (`#game-version`) opens the version list above the button, as wide as the button. The arrow points up while closed and down while open.
- **Scales with the window (2026-11-19).** The Play block size follows the window: `--play-w: clamp(20rem, 26vw, 32rem)` and `--play-h: clamp(3.5rem, 7.5vh, 5.25rem)`; the icon, label, version line and arrow are sized from `--play-h`. At 1920x1080 the button is about 500x81 px instead of 300x56 px.
- **Calmer scene (2026-11-19).** `tools/render-launcher-art.mjs` no longer draws the Milky Way band or the baked meteor, and draws 150 instead of 340 stars; `ocean.png` is regenerated. `scene.js` twinkles 20 instead of 36 stars and keeps one drifting cloud instead of three. The moon, sea, lighthouse, boat and fin stay.

Validation: launcher built and run on Windows 11 at 1180x780; browser preview at the same size. `cargo clippy -p mako-launcher --all-targets -- -D warnings` and `cargo test -p mako-launcher` (43 passed, 1 ignored) pass. Not checked: narrow windows, the starting and running button states, and WebKitGTK on Linux.

## Saved servers, news cards and a fuller scene: 2026-11-19

- **Saved servers under Play.** Up to three servers from the game's `servers.json` appear as rows under the Play button: server icon (the favicon the game saved, or a generic server icon), name and live player count with a green dot, or "Offline" with a red dot. The latency is in the tooltip. Clicking a row starts the game with `--connect <address>` through the new `join_server` command (same sign-in rule as Play). Without saved servers one quiet row says "No saved servers yet" and opens the Servers page. New commands: `saved_servers`, `ping_server`, `join_server`; `mako-launcher` now depends on `mako-protocol` for the status ping.
- **News cards.** "What's new" shows three cards with our own pixel art (`breach`, `isle`, `dusk`), a small tag, a title and two lines of text: the current launcher release (opens the changelog), the in-game server browser (opens Servers) and Peakstone Mods (opens Mods). Only real, shipped or announced features.
- **Fuller scene.** The art has a soft Milky Way again (narrower, smoother, at half the old strength, 90 extra faint stars) and 230 stars; the scene layer twinkles 28 stars and drifts two clouds. This sits between the busy 2026-11-15 scene and the bare 2026-11-19 morning version.
- Also removed the stale `launch_singleplayer` and `launch_benchmark` entries from `build.rs` and `capabilities/main.json`.

Validation: `cargo clippy -p mako-launcher --all-targets -- -D warnings` and `cargo test -p mako-launcher` (45 passed, 1 ignored; new tests for address validation, the saved-server loader and `--connect` arguments). The real launcher on Windows 11 read a test `servers.json` (via `MAKO_CONFIG_DIR`) and showed a local status responder as "1,337 online" and an unreachable address as "Offline". Browser preview at 1180x780 and 1920x1080 with `?servers` (sample rows, preview only) and without (empty state); the news cards open the changelog and the Servers page; no console errors. Not checked: joining a real server from a row (needs sign-in and a running server), narrow windows below 1180 px, and WebKitGTK on Linux.

## Top tabs, hero card and panels: 2026-11-21

The icon-rail layout from earlier the same day was reverted (the founder found the rail odd). From three static concepts the founder picked the one with tabs at the top and asked for PLAY on the left and a better scene.

- **Top bar.** Mark and "MAKO" on the left; Play, Mods, Servers and Settings as one segmented control in the middle (the Servers tab is new); badge, account and window controls on the right. The wordmark had picked up a broken size (`calc(var(--play-h) * 0.32)` outside `.hero`); it is a fixed 1 rem again.
- **Hero card.** The ocean banner keeps its rounded card with no title on it. Bottom left: the PLAY split button: "PLAY" in the brand font with a small line under it, the Mako mark (white) and "Mako Client 1.8.9" (`#launch-version`, from the selected version), like the line on Lunar Client's launch button; the arrow segment opens the version list. The shade is lighter (bottom 70%, left 45%) and the art may lose at most 30 rows at the top (`data-top="30"`, focus `240,110`) so the moon is not cut off.
- **Panels.** `.play-row` holds two `.panel`s under the card: "Your servers" with the saved count (`#servers-note`) and rows with icon, name and live player count, and "What's new" with three cards (art on top, tag, title, one line of text).
- **Scene.** The sky gradient gets two lighter blues and a glow along the horizon, so the hills and the lighthouse stand out from the sky.

Validation: browser preview at 1180x780 and 1920x1080 with sample servers; real launcher on Windows 11. Not checked: the account menu when signed in, narrow windows, and WebKitGTK on Linux.

### Version cards and frameless tabs (2026-11-21)

- The arrow next to PLAY opens a centred dialog ("Choose a version", dark blurred backdrop, close button, Esc closes) with a grid of version cards that wraps for many versions (replaced the small panel above the button the same day). One card per version, like the version grid on Lunar Client: our own pixel art on top (1.8.9: `breach`, 1.21.11: `isle`, others `dusk`; Lunar's official Minecraft key art cannot be used), then "Mako <version>", the summary and a check (selected) or play icon. Versions that are not available yet are dimmed with a "Coming soon" tag. Art height follows the window (`clamp(7rem, 26vh, 12.5rem)`).
- The tabs in the top bar have no frame around them any more; only the active tab keeps its filled pill.
- PLAY and the version line inside the button are aligned to the left.
- The version dialog is a solid box (`--surface`, 18 px corners) over the dark backdrop.

### Three version lines and exact versions (2026-11-24)

- The catalogue lists 1.8.9, every 26.x and every 1.21.x release (18 in total), taken from Mojang's public version manifest. Only 1.8.9 is available. `protocol` is optional: releases without a verified number have none, and the earlier unverified numbers and summaries for 1.20.6, 1.16.5, 1.12.2 and 1.7.10 are gone.
- The dialog shows three cards: 1.8.9, 26.x and 1.21.x. A card opens its line: the picture on the left and, on the right, the game settings (1.8.9, which is selected at once) or the plain two-column list of exact versions under one "Coming soon" heading (26.x, 1.21.x; not selectable yet). No boxes or pills around rows; a value is plain text that opens a menu. The heading with Back and Close stays visible while scrolling.
- The dialog is up to 84 rem wide with cards that follow the window height (`--art-h: clamp(14rem, 56vh, 38rem)`). Checked at 1024x640, 1180x780 and 1920x1080 without scrolling.
- Cards use our own art only. Official Minecraft version art stays out of the launcher (no Mojang assets).

Validation: `cargo clippy -p mako-launcher --all-targets -- -D warnings`, `cargo test -p mako-launcher` (45 passed, 1 ignored), browser preview at 1280x800 and 1024x640 (both steps, arrow keys, Back, Close, unavailable versions stay unselected). `tools/test-launcher.py` follows the new markup but was not run (Linux only).

### Game settings in the version dialog (2026-11-24)

- **Start in** (`start_server`): the title screen or one of the saved servers; PLAY then adds `--connect`. **Graphics API** (`graphics_api`): Auto, or DirectX 12 and Vulkan on Windows, Vulkan and OpenGL on Linux (hidden on macOS); adds `--backend`. **Launcher while playing** (`keep_open`): hide or keep open. **Vertical sync** and the Dev-only checker textures moved here from the Instance settings dialog, which is gone; the Instance Settings link opens this page.
- Settings apply to the game, not to one version. FOV, render distance and the rest stay in the game's own options. Invalid saved values are dropped on load.
- `tools/test-launcher.py` expects the Servers tab (missing since 2026-11-21).

Validation: clippy and `cargo test -p mako-launcher` (46 passed, 1 ignored); browser preview at 1024x640 and 1180x780, all three choices saved and shown again; `mako-client --smoke --checker` with `--backend dx12` and `--backend vulkan`. Not checked: PLAY straight into a server and keeping the launcher open with a running game (needs a sign-in or a game window), and Linux.
