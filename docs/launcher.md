# Launcher foundation

## Goal

Ship a polished first Tauri desktop launcher on `codex/launcher`, with real client launching and local preferences. Microsoft sign-in, online-mode servers, downloads, updates, mods and cosmetics remain separate milestones.

## Plan

1. Add the Tauri workspace binary and a local-only command surface.
2. Build the Play, Servers and Settings screens using the Mako palette, local Poppins fonts and our own ocean artwork.
3. Persist player name, display preferences and server entries. Validate inputs in Rust.
4. Launch the sibling `mako-client` executable without a shell, prevent duplicate launches, track exits and support stopping the client.
5. Test preference validation/persistence and the child-process lifecycle. Verify the rendered UI and native launch flow, then run workspace checks and push the branch.
