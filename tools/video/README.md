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

The moving `discord.gg/nRaSdfs26F` watermark is always drawn (two drifting copies, so a crop cannot remove both).

## Voice-over

- Key: `~/.config/mako/elevenlabs-key` (Windows: `%USERPROFILE%\.config\mako\elevenlabs-key`). Never printed or logged. Missing key: voice and SFX are skipped with a message and captions use estimated timing.
- `voice.voice_id` in the plan is empty on purpose: set it to the custom designed voice (Voice Design) once it exists. `voice.model` is `eleven_v3`.
- Write lines casual and lowercase, like a friend on a Discord call, with audio tags such as `[scoffs]`, `[laughs]`, `[sighs]`. Tags are removed from the captions.
- Word timing: the timestamps endpoint first; if it fails or returns no words, the pipeline generates plain audio and uses `/v1/forced-alignment`.
- Everything is cached by text, voice and model in `tools/video/.cache/`, so a re-render costs no credits. A render prints each line's length and characters; move `at` in the plan if a line runs into the next.
- The music ducks under the voice (sidechain).

Voice samples (prints the credit cost before it calls):

```powershell
& $py tools/video/voice_samples.py --list
& $py tools/video/voice_samples.py --voices "NameA,NameB" --dry-run
& $py tools/video/voice_samples.py --voices "NameA,NameB" --text "[scoffs] java? seriously."
```

## Footage to record

OBS, 1920x1080, 60 fps, NVENC or AMF, CQP 16, game capture, Dev build from `main`, maxFps 260, VSync off. Keep HUD and crosshair near the middle. Hide names, chat and server addresses (Nick hider). Name files exactly as below and put them in `tools/video/footage/`. Longer is fine; the plan picks the part.

### UI takes (recorded by the team)

| File | What | Length |
|---|---|---|
| `ui/join_server.mp4` | Server list, click a server, loading, lobby | 8 s |
| `ui/menu_open.mp4` | Open the mod menu, close it | 4 s |
| `ui/themes.mp4` | Switch Mako theme to Sakura and back, change accent color | 10 s |
| `ui/hud_rightshift.mp4` | Press Right Shift in game, HUD editor opens | 5 s |
| `ui/hud_drag_keystrokes.mp4` | Drag the keystrokes mod to a new place | 6 s |
| `ui/hud_scale_fps.mp4` | Scale the FPS mod up and down | 6 s |
| `ui/hud_crosshair.mp4` | Open the crosshair editor, draw a crosshair, apply | 10 s |
| `ui/title_screen.mp4` | Title screen, slow idle | 6 s |
| `ui/fps_slider.mp4` | Max Framerate slider: 60, 120, 240, Unlimited, FPS counter visible, about 1.5 s each | 10 s |
| `ui/fps_counter_world.mp4` | FPS counter in a world at Unlimited, camera looking around | 12 s |

For `fps_slider` and `fps_counter_world` write down the PC (CPU and GPU), resolution and render distance and put them in `spec_line` of `plans/03-fps.yaml`.

### Hypixel takes (recorded by the founder)

| File | What | Length |
|---|---|---|
| `hypixel/fight_a.mp4` | Close fight, clean hits, crosshair near the middle | 20 s |
| `hypixel/fight_b.mp4` | Fight with a big comeback or a kill at the end (gets the speed ramp) | 25 s |
| `hypixel/fight_c.mp4` | Third fight, different map or moment | 20 s |
| `hypixel/fight_hud.mp4` | Fight with the edited HUD visible (keystrokes, FPS, own crosshair); needs a calm part and a hit part | 30 s |
| `hypixel/fight_fps.mp4` | Fast fight with the FPS counter visible at Unlimited | 25 s |

### Music

`music/teaser-01.wav`, `teaser-02.wav`, `teaser-03.wav` (or change the names in the plans): a track with a licence for TikTok and YouTube, about 120 to 150 bpm, with a clear drop 5 to 8 seconds in. Write the source next to each file in a `.txt`.

## Licenses

Runtime libraries: librosa (ISC), numpy (BSD), Pillow (HPND), PyYAML (MIT), requests (Apache-2.0), soundfile (BSD). ffmpeg is called as an external program. No code was copied from other editing projects. Caption font: Poppins SemiBold (OFL) from the repo. See `THIRD_PARTY_NOTICES.md`.
