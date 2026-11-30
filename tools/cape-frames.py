#!/usr/bin/env python3
"""Turn an animated cape preview (GIF, front face only, 10:16) into the client's frame strip.

    python3 tools/cape-frames.py IN.gif OUT.png [--scale 12] [--step 1]

The output is a grid of the front face of every kept frame, row by row, each
cell 10*scale x 16*scale pixels; the frame count must fill the grid, so pick
--step to suit. The frame time is written into the PNG as the text chunk
"frame_ms".
"""
import argparse

from PIL import Image, ImageSequence
from PIL.PngImagePlugin import PngInfo


def main():
    cli = argparse.ArgumentParser()
    cli.add_argument("gif")
    cli.add_argument("out")
    cli.add_argument("--scale", type=int, default=12)
    cli.add_argument("--step", type=int, default=1)
    args = cli.parse_args()
    source = Image.open(args.gif)
    size = (10 * args.scale, 16 * args.scale)
    frames = []
    durations = []
    for frame in ImageSequence.Iterator(source):
        frames.append(frame.convert("RGBA").resize(size, Image.LANCZOS))
        durations.append(frame.info.get("duration", 100))
    kept = frames[:: args.step]
    frame_ms = round(sum(durations) / len(kept))
    count = len(kept)
    columns = min(
        (c for c in range(1, count + 1) if count % c == 0),
        key=lambda c: max(c * size[0], count // c * size[1]),
    )
    rows = count // columns
    strip = Image.new("RGBA", (size[0] * columns, size[1] * rows))
    for i, frame in enumerate(kept):
        strip.paste(frame, (i % columns * size[0], i // columns * size[1]))
    info = PngInfo()
    info.add_text("frame_ms", str(frame_ms))
    strip.save(args.out, pnginfo=info, optimize=True)
    print(f"{count} frames of {size[0]}x{size[1]} in {columns}x{rows}, {frame_ms} ms each")


if __name__ == "__main__":
    main()
