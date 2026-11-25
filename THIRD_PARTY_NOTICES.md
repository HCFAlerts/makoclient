# Third-party notices

## Tauri

The launcher uses Tauri 2, tauri-build and tauri-plugin-single-instance, licensed under MIT OR Apache-2.0. Their license texts are retained in `launcher/licenses/TAURI-MIT.txt` and `launcher/licenses/TAURI-APACHE-2.0.txt`.

Source and license: https://github.com/tauri-apps/tauri

Rust dependency versions and transitive dependencies are recorded in `Cargo.lock`; `cargo deny` checks their licenses and advisories. No source code from Minecraft or other client projects is incorporated in the launcher.

## Audio libraries

`mako-audio` uses cpal (Apache-2.0) for audio output and lewton (MIT OR Apache-2.0) for Ogg Vorbis decoding, plus crossbeam-queue (MIT OR Apache-2.0). No sound files are shipped; all sounds are read at runtime from the player's own Minecraft install.

## Poppins

The self-hosted Poppins font files are distributed under the SIL Open Font License 1.1. The full notice is retained alongside the fonts in `launcher/assets/fonts/OFL.txt` and `web/assets/fonts/OFL.txt`.

## Tektur

The launcher brand font, Tektur (copyright 2023 The Tektur Project Authors, https://github.com/hyvyys/Tektur), is distributed under the SIL Open Font License 1.1 with no Reserved Font Name. The bundled file `launcher/assets/fonts/tektur-latin-variable.woff2` is the Latin subset of the variable font as packaged by Fontsource (`@fontsource-variable/tektur` 5.3.0). The full notice is retained in `launcher/assets/fonts/Tektur-OFL.txt`. The in-game wordmark uses `crates/mako-render/assets/fonts/Tektur-SemiBold.ttf`, a static instance of that file at weight 650 and width 100 made with fontTools; its notice is in `crates/mako-render/assets/fonts/Tektur-OFL.txt`.

The launcher artwork, logo and icons are our own.

## Teaser video pipeline

`tools/video/` (Python, build tooling only, not shipped) uses librosa (ISC), numpy (BSD-3-Clause), Pillow (HPND), PyYAML (MIT), requests (Apache-2.0) and soundfile (BSD-3-Clause), and calls ffmpeg as an external program. Captions use the Poppins SemiBold file already in `crates/mako-render/assets/fonts/` (SIL OFL 1.1). No source code from other video-editing projects is included.
