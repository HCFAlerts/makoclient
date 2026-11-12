# In-game Quick Menu Implementation Plan

Open a small Mako menu over the world with Right Shift. Use the existing options, screenshot and HUD visibility actions so players can reach them with the mouse or keyboard.

1. Add the layout, pointer hit testing and keyboard navigation in `crates/mako-client/src/quick_menu.rs`. Use the same rectangles for drawing and hit testing. Test that the layout fits the minimum GUI size and that keyboard focus cycles in both directions.
2. Connect the menu to the in-game screen and input dispatch in `crates/mako-client/src/hud.rs` and `app.rs`. Right Shift opens it during play. Escape or Right Shift returns to play. Options return to the menu, screenshots capture the game after closing it, and the HUD switch applies immediately. Cover hotkey repeat, existing modal precedence, and closing the menu before restoring input.
3. Exercise mouse and keyboard navigation against a local game scene. Run `cargo fmt --all`, `cargo clippy --all-targets -- -D warnings`, `cargo test` and build the client before pushing the feature branch.
