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

- Native Tauri launcher with Play, Servers and Settings screens, original wide ocean artwork, local Poppins fonts and original SVG icons.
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
- The installed desktop entry passes `desktop-file-validate`; GIO discovers and launches Mako Client, the icon theme resolves its icon, and the launched process registers the expected GTK application ID.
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

- Installs per user into `%LOCALAPPDATA%\Mako Client` without administrator rights.
- Creates the "Mako Client" Start Menu shortcut and, on the finish page or in silent mode, the desktop shortcut.
- The launcher exe, the shortcuts, the installer, the uninstaller and the Apps list entry use the Mako icon. Publisher "Mako Client".
- The launcher exe carries version info: product and description "Mako Client", company "Mako Client", file and product version from `tauri.conf.json`, copyright.
- The uninstaller removes the program files, both shortcuts, the Apps list entry and the remembered install folder (`windows/installer-hooks.nsh`). Player settings (`%APPDATA%\eu.makomc.launcher`) and logs and WebView data (`%LOCALAPPDATA%\eu.makomc.launcher`) stay unless the player ticks "Delete the application data".
- Silent install: `MakoClient-<version>-windows-x64-setup.exe /S /D=<folder>`. Silent uninstall: `"<folder>\uninstall.exe" /S`.

Notes:

- Works with the MSVC or GNU toolchain, also from a checkout path that contains a space. GNU `windres` passes include folders to its preprocessor without quotes, so the launcher build script reruns itself with `OUT_DIR` relative to the crate and maps the printed paths back. This needs a target folder whose path relative to the crate has no spaces, which holds for the default `target/`.
- The script fails if a binary imports a DLL that is neither in Windows nor in the package. GNU release builds only need `WebView2Loader.dll` beyond system DLLs; the UCRT is part of Windows 10 and 11.
- The launcher is a GUI-subsystem program in release builds. It starts the console-subsystem game with `CREATE_NO_WINDOW`, so no console window appears; game output goes to `%LOCALAPPDATA%\eu.makomc.launcher\logs\client.log`.
- WebView2 is part of Windows 11. The installer bootstraps it on systems without it; the portable zip does not.

Validation on Windows 11 with the GNU toolchain: the portable zip, extracted to a fresh folder, opens the launcher window with the full UI. Launch starts `mako-client.exe` from the same folder with no console window, the game window renders, and Stop ends it. The silent NSIS install (`/S /D=<dir>`) installs both binaries side by side; the installed launcher starts and stops the game, and the uninstaller removes them.

## Windows app on `main`: 2026-11-10

PR #1 is merged into `main`. The zip and the installer were rebuilt from a checkout path with a space and the default `target/` folder. Workspace formatting, Clippy and 253 tests pass there (two intentional skips).

Installer check (silent install to a scratch folder, Windows 11, GNU toolchain): Start Menu and desktop shortcuts named "Mako Client" point to the installed launcher. The Apps entry shows publisher "Mako Client", version 0.1.0 and the Mako icon. The launcher exe is a Windows GUI program with the version info above; the launcher, setup, uninstaller and shortcut icons are the Mako icon. The installed launcher opened its "Mako Client" window. Launch started `mako-client.exe` from the install folder as its child, the game window rendered, no console window appeared, and Stop ended the game. The silent uninstall removed the install folder, both shortcuts, the Apps entry and the registry key with the install folder.