# Mako Client

PvP client for Minecraft: Java Edition. Written in Rust. Closed source.

Status: engine base. Renders 1.8.9 chunks with the player's own textures and joins 1.8.9 servers: offline mode, and online mode with a Microsoft account (waiting for Mojang to approve our app).

```
cargo run -p mako-client                                   # title screen
cargo run -p mako-client -- --connect localhost:25565 --name Steve
cargo run -p mako-client -- --connect localhost --headless --seconds 20
cargo run -p mako-protocol --example ping -- mc.hypixel.net
cargo bench -p mako-render                                 # mesher speed
```

Flags: `--smoke` (hidden window, 120 frames), `--checker` (no Minecraft textures), `--no-vsync`.

Launcher: `cargo build -p mako-client -p mako-launcher`, then `cargo run -p mako-launcher`. See [launcher setup and features](launcher/README.md).

Tests: `cargo test --workspace`. The `mako-difftest` math comparisons require a Java 17+ JDK on `PATH`.

- Plan and docs: [docs/](docs/README.md)
- Website: [web/](web/)
- Rules for AI agents: [AGENTS.md](AGENTS.md)
