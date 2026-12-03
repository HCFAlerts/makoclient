# Performance recording

Find out what makes the game slow while you play on a real server. Off by default. Costs nothing while off.

## Turn it on

- In the game: Options, Video Settings, `Record Performance: ON`. Turn it off the same way.
- Or start the client with the environment variable `MAKO_PERF_RECORD=1`.

It records only while you are in a world and the game window has focus. Menus and a minimized window are skipped. Benchmark runs never record.

## Where the file goes

- Windows: `%APPDATA%\mako-client\perf\<date>-<time>.jsonl`
- Linux: `~/.config/mako-client/perf/<date>-<time>.jsonl`

One file per run. The file stops growing at 64 MiB. The file stays on your computer and is never sent. See [data-we-send.md](data-we-send.md).

## What is in the file

One JSON object per line:

- `start`: client version, OS and the stage names.
- `spike`: a frame slower than 2 times the median of the last frames. It has the frame time, the cause, the top 3 slow stages, all stage times in ms, what was going on (GUI open, entities, players, chunks loaded, chunks waiting for meshing, render distance, FPS limit, VSync, fullscreen kind) and the counters of the current second (chunk meshes built, packets received, draw calls). At most 10 spike lines per second are written. All spikes are still counted.
- `minute`: every 60 s. Median and worst frame time, mean time per stage, chunk meshes, packets in total and the top 8 packet types, most entities, most draw calls.
- `summary`: written when you close the game or turn recording off. Frames, average FPS, median, 1% low, 0.1% low, worst frame, number of spikes and spikes by cause.

The server address is not written. Packet types are counted by name only.

Stage names: `game tick` (without `network`), `network` (reading server packets), `build: hud`, `build: ui`, `build: mesh`, `acquire`, `uploads`, `build: draw`, `submit`, `present`, `gpu wait`, `title`, `between frames` (window events and the FPS limiter), `finish`. A spike whose biggest stage is under 30% of the frame is blamed on `unmeasured`.

## Read it

```
python tools/perf-report.py <file.jsonl>
```

It prints the summary, the top causes of slow frames and the stages that cost the most in spikes. Give it the newest file in the folder when you pass a folder.

## Cost

When on: a few additions per frame into a fixed buffer, no allocation per frame, and one background thread that writes the file.
