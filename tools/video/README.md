# Teaser video pipeline

Turns raw OBS footage, a music track and an edit plan into a vertical 1080x1920, 60 fps short for TikTok and YouTube Shorts. Cuts land on the beat, strong beats punch in, drops get speed ramps, hits shake the camera, captions pop word by word, voice-over comes from ElevenLabs. Tracked in #487.

## Install

Needs Python 3.11+ and `ffmpeg` and `ffprobe` on `PATH`.

```powershell
python -m venv tools/video/.venv
tools/video/.venv/Scripts/python.exe -m pip install -r tools/video/requirements.txt
```

Linux: `tools/video/.venv/bin/python`. Rendering runs at idle priority by default.

## Render

```powershell
$py = "tools/video/.venv/Scripts/python.exe"
& $py tools/video/render.py tools/video/plans/01-who-made-this.yaml --check
& $py tools/video/render.py tools/video/plans/01-who-made-this.yaml --draft --max-seconds 8
& $py tools/video/render.py tools/video/plans/01-who-made-this.yaml -o target/video/01.mp4
```

- `--check`: lists missing footage and claim problems, renders nothing.
- `--draft`: half size, fast encode, unfilled placeholders allowed.
- `--no-tts`: never call ElevenLabs (captions then use estimated timing).
- `--root DIR`: take footage and music from another folder.
- Output default: `target/video/<plan>.mp4`. Final encode: H.264 High, CRF 15, yuv420p, BT.709, loudness about -14 LUFS, frame 0 is already bright and finished.

Footage goes into `tools/video/footage/` (ignored by git, never commit footage or music). Plans reference it as `ui/...`, `hypixel/...` and `music/...`.

Tests: `tools/video/.venv/Scripts/python.exe -m pytest tools/video/tests -q` (about 30 s, uses synthetic footage and a synthetic beat track, no network).

## Edit plan format

See `plans/*.yaml`. Main keys:

- `music: {file, gain_db, start, bpm}`: beats and drops come from librosa. Set `bpm` and `offset` to force a grid.
- `clips`: `src`, `in` (source seconds), length as `beats: N` (cut lands on a beat, 0 to 2 frames early or late, random per seed), `dur` (snaps to a near beat) or `out`. Optional: `cut` (`hard`, `flash`, `whip`, `whip_left`, `whip_right`, `punch`), `ramp` (`auto` slows into a music drop, or a list `[[0, 1.0], [0.4, 0.3], [1.0, 2.0]]` of position and speed, or `burst`, `slowmo`, `push`), `focus` (keyframes `[t, x, y, zoom]` of the 9:16 crop; keep the crosshair near the middle), `marks` (source seconds of hits), `shake: false`, `game_audio` (gain of the footage sound), `punch: false`. Hits are also found automatically from the footage audio.
- `captions`: `text`, `at` (seconds, or `clip_id+offset`), `dur` or `voice: <line id>` (word timing from the voice), `style: pop|single`, `y`.
- `voice_lines` and `voice`: see below.
- `sfx`: ElevenLabs sound effects (`prompt`, `at`, `dur`, `gain_db`).
- `end_card`: Mako logo from `brand/logo/`, "waitlist on discord", makoclient.com.
- `spec_line`: PC, resolution and render distance, shown the whole video. Required when a caption names an FPS number. Replace the `<...>` placeholders before a final render.
- `seed`: change it for a different but repeatable set of jitter, punches and shakes.

A claim check runs before every render. It rejects "fastest", rankings, "beats every client", competitor names, "never steal", "signed installer" and FPS numbers without a spec line (rules from #487).

The moving `discord.gg/nRaSdfs26F` watermark is always drawn: one copy per frame that sweeps over the whole picture, so a crop cannot remove it.

## Voice-over

- Key: `~/.config/mako/elevenlabs-key` (Windows: `%USERPROFILE%\.config\mako\elevenlabs-key`). Never printed or logged. Missing key: voice and SFX are skipped with a message and captions use estimated timing.
- Voices are saved in `voices.yaml` (IDs are not secrets): `mako-teasing` (default), `italian-guy`, `swedish-guy`, `swedish-girl`. A plan picks one with `voice: {name: mako-teasing}`. `voice.voice_id` or `MAKO_VOICE_ID` overrides it. `voice.model` is `eleven_v3`.
- Write lines casual and lowercase, like a friend on a Discord call, with audio tags such as `[scoffs]`, `[laughs]`, `[sighs]`. Tags are removed from the captions.
- Word timing: the timestamps endpoint first; if it fails or returns no words, the pipeline generates plain audio and uses `/v1/forced-alignment`.
- Everything is cached by text, voice and model in `tools/video/.cache/`, so a re-render costs no credits. A render prints each line's length and characters; move `at` in the plan if a line runs into the next.
- The music ducks under the voice (sidechain).

Voice samples: one preview per voice, one line of about 100 characters (the Voice Design minimum). The credit estimate is printed before any call; cached lines cost nothing.

```powershell
& $py tools/video/voice_samples.py --list
& $py tools/video/voice_samples.py --voices "italian-guy,swedish-girl" --dry-run
& $py tools/video/voice_samples.py --voices "italian-guy"
```

Without `--voices` it renders only the default voice. `--list-account` lists every voice of the account (no credits).

## Music modes

- TikTok (`--music-mode reference`): the file has no music (voice and game sound only). Cuts and drops still follow the local reference track in `music.file`. The founder adds the phonk in the TikTok app. Next to the video the render writes `<video>.txt` with the track name, the start offset to choose in TikTok and the BPM.
- YouTube (`--music-mode with`, the default, or `music.mode` in the plan): the track is mixed in. Use a licensed track (for example from Pixabay) and set `music.source` (URL or licence) and `music.title` in the plan. They are written into `<video>.txt` next to the video.

```powershell
& $py tools/video/render.py tools/video/plans/01-who-made-this.yaml --music-mode reference -o target/video/01-tiktok.mp4
& $py tools/video/render.py tools/video/plans/01-who-made-this.yaml -o target/video/01-youtube.mp4
```

## Footage

The three teasers use only things vanilla Minecraft does not have: mod menu, HUD editor, crosshair editor, themes, a server locking a mod, and a real FPS counter. No gameplay, no server joins.

UI footage is not recorded from a live window. `uiclips.py` asks the Dev build to render the menus off-screen (`mako-client --screenshot ... --scene <name> --size 3840x2160`, no window opens), then builds smooth 1080x1920 60 fps clips from those stills: eased camera pans and zooms, crossfades between real UI states (Mako to Sakura, mods menu to a server lock, HUD editor to a resized FPS widget) and an eased cursor with click rings.

```powershell
$f = "C:\Users\jan1k\Videos\mako-footage"
& $py tools/video/uiclips.py --out "$f\ui" --shots "$f\shots"
& $py tools/video/uiclips.py --out "$f\ui" --shots "$f\shots" themes
```

- Clips: `menu_tour`, `themes`, `title_theme`, `hud_editor`, `crosshair`, `fps_counter`.
- Stills are rendered on first use and kept in `--shots`. Hover states use `--cursor X,Y` in GUI units (pixels divided by 4 at 3840x2160).
- `shots/fps-counter.png` is the last frame of a real benchmark run on the render PC, with the client's own FPS counter:

```powershell
mako-client --benchmark --seconds 15 --warmup 5 --size 1920x1080 --render-distance 12 --graphics fancy --smooth-lighting max --view "0,0,20,14,9" --result bench.json
```

  The run writes `bench.png` (copy it to `shots/fps-counter.png`) and `bench.json` with the average FPS, the GPU and the real resolution. Only numbers from that file may appear in captions, together with `spec_line`.
- The footage folder holds `ui/` and `music/`. Render with `--root`:

```powershell
& $py tools/video/render.py tools/video/plans/03-fps.yaml --root $f --music-mode reference -o "C:\Users\jan1k\Videos\mako-videos\03-fps-tiktok.mp4"
```

- The reference beat (about 140 bpm, own synthesis) is made with `mako_video.synth.make_music(path, bpm=140.0, seconds=40.0, drop_at=60/140*8)` and saved as `music/teaser-ref.wav`. It is the grid the cuts follow in TikTok mode and the placeholder track in the YouTube version.

Never commit footage, stills, renders or music.

## Licenses

Runtime libraries: librosa (ISC), numpy (BSD), Pillow (HPND), PyYAML (MIT), requests (Apache-2.0), soundfile (BSD). ffmpeg is called as an external program. No code was copied from other editing projects. Caption font: Poppins SemiBold (OFL) from the repo. See `THIRD_PARTY_NOTICES.md`.
