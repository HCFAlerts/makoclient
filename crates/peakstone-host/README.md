<!-- SPDX-License-Identifier: MIT OR Apache-2.0 -->

# peakstone-host

Run Peakstone Rust Minecraft mods in any Rust launcher, exactly as the standard `peakstone:mods@1.0.0` says. Mako
Client uses this library too, so a mod behaves the same in every launcher that embeds it.

Status: 0.1.0, not on crates.io yet. Licence: MIT OR Apache-2.0.

## Example

```rust
use peakstone_host::{Event, Runtime};

let runtime = Runtime::default(); // one per launcher, at the recommended limits
let mut m = runtime.load(&wasm, &manifest.permissions, MyHost::for_mod(&manifest.id))?;
m.init()?;                        // err: show it to the player, drop the mod
m.on_event(Event::WorldJoined)?;

// In the game loop:
m.tick()?;                        // 20 times a second while in a world
m.render()?;                      // every frame the HUD is drawn
```

Every call returns `Err(CallError::Stopped(..))` once the mod traps or hits a limit. The launcher keeps running.
Show the message (`"tick stopped the mod: out-of-fuel: ..."`) and drop the `Mod`.

## You implement `Host`

One trait, one value per loaded mod. The library calls it only for the permissions the mod declared.

| Permission | Methods |
| --- | --- |
| `hud` | `area`, `request_size`, `fill_rect`, `draw_text`, `text_width`, `line_height`, `draw_item` |
| `input` | `is_down`, `text_field_focused`, `bind_registered` |
| `player_state` | `fps`, `cps`, `armor`, `effects`, `position`, `facing` |
| `config` | `config_get`, `config_set`, `config_remove`, `config_keys` |

A complete headless `Host` is in the docs of [`src/host.rs`](src/host.rs); a fixture-driven one is
`peakstone_conformance::ReferenceHost`.

What stays your job: draw with a scissor at the area's edge (text and items may reach past it), clamp
`request_size`, save settings per mod, return `None` from `position` under reduced debug info, report text-field
focus, and let a server turn mods off.

## What the library does for you

At load, before any mod code runs (`spec/host-rules.md`, rules 3 to 8), it refuses a mod with a stable code:

| Code | Why |
| --- | --- |
| `permission-unknown` | The manifest declares a permission the standard does not define. |
| `wasm-too-large`, `wasm-invalid` | Not a valid core module, or larger than `Limits::module_bytes`. |
| `wasm-component` | A component; v1 mods are core modules. |
| `wasm-import` | An import outside the standard: WASI, `env`, an unknown function, a memory. |
| `wasm-signature` | An import or export with another core signature. |
| `wasm-permission` | An import whose permission the manifest does not declare. |
| `wasm-export` | `memory`, `init`, `tick`, `render`, `on-event` or `cabi_realloc` is missing. |
| `wasm-start` | A start function. |
| `wasm-limit`, `wasm-instantiate` | Memory or tables start larger than allowed, or instantiation failed. |

The codes match `mako-pack validate`. You still verify the package signature and `manifest.json` first (rules 1
and 2).

While the mod runs:

- It links only the functions of the declared permissions. Nothing else exists for the mod.
- Draw calls reach you only during `render`, at most 1000 per frame. Text is cut to 256 characters. Rectangles are
  clipped to the area; text and items wholly outside it are dropped.
- `register-bind` works only in `init`, checks names and labels, and allows 16 binds.
- Config keys, value sizes and the 256-key / 64 KiB totals are checked before you see them. `keys` is sorted.
- While a text field is focused, every button reads as up and button and bind events are dropped. Input events
  need `input`, `area-resized` needs `hud`.
- Every pointer, length, alignment and UTF-8 string from the mod is checked. A bad one stops the mod with `abi`.

## Limits

`Limits::default()` follows the recommendations of `spec/lifecycle.md`. Publish the values your launcher uses.

| Limit | Default | Over it |
| --- | --- | --- |
| Memory | 32 MiB | Refused at load, or stopped with `memory-limit` |
| `init` | 30 000 000 fuel | Stopped with `out-of-fuel` |
| `tick`, `render` | 1 500 000 fuel each call | Stopped with `out-of-fuel` |
| `on-event` | 750 000 fuel each call | Stopped with `out-of-fuel` |
| Call depth | 1000 | Stopped with `stack-overflow` |
| Interpreter stack | 1 MiB | Stopped with `stack-overflow` |
| Draw calls per render | 1000 | Dropped |
| `mod.wasm` size | 16 MiB | Refused at load |

Fuel counts WebAssembly instructions, so a mod stops at the same place on every machine. On a 2026 cloud CPU the
interpreter runs about 800 000 fuel per millisecond: 1 500 000 fuel is under the recommended 2 ms. Measure on your
slowest machine. `Mod::last_fuel_used` shows what a call cost; `stats-hud` uses about 190 000 fuel per render.

## Runtime: why wasmi

The library runs mods in [wasmi](https://github.com/wasmi-labs/wasmi) 2, an interpreter in pure Rust.

- **Licence.** MIT OR Apache-2.0, the same as this library. `cargo deny check` passes.
- **Small.** Eight crates in total, no code generator, no `unsafe` JIT memory. It builds wherever the launcher builds,
  including targets without a JIT.
- **Deterministic limits.** Fuel stops a loop at the same instruction on every machine, which makes the conformance
  suite exact. Memory and table caps come from its store limiter.
- **Fast enough.** HUD mods do little work per frame: `stats-hud`, which calls every import, uses about 190 000 fuel
  per render, roughly a quarter of a millisecond. Loading is instant because wasmi compiles lazily.

Wasmtime (Apache-2.0 WITH LLVM-exception) is faster for heavy work, but it adds a JIT, tens of crates and several
megabytes to every launcher, and its epoch limits depend on wall time. The public API of this library does not
expose wasmi, so the runtime can change later without breaking launchers.

wasmi is built with its `auto-dispatch` feature: without it a debug build of the launcher dispatches by recursion,
and one long loop in a mod overflows the native stack.

## Check your host

Run the conformance suite against your `Host` (see [`../../conformance`](../../conformance)):

```rust
#[test]
fn works_with_peakstone() {
    let report = peakstone_conformance::run(|fixture| MyHost::from_fixture(fixture));
    assert!(report.is_ok(), "{report}");
}
```

This library's own tests run the same suite against the reference host: `cargo test -p peakstone-host`.
