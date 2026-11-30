#!/usr/bin/env python3
"""Turn an animated cape preview (GIF, front face only, 10:16) into the client's frame strip.

    python3 tools/cape-frames.py IN.gif OUT.png [--scale 12] [--step 1]
        [--label TEXT --label-color RRGGBB --label-y 0.72]

The output is a grid of the front face of every kept frame, row by row, each
cell 10*scale x 16*scale pixels; the frame count must fill the grid, so pick
--step to suit. The frame time is written into the PNG as the text chunk
"frame_ms". --label draws a letter-spaced caption into every frame at the target
resolution, so it stays sharp (Poppins SemiBold, bundled with the client under the OFL).
"""
import argparse

from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont, ImageSequence
from PIL.PngImagePlugin import PngInfo

FONT = Path(__file__).resolve().parent.parent / "crates/mako-render/assets/fonts/Poppins-SemiBold.ttf"


def caption(frame, text, color, y_share):
    width, height = frame.size
    size = max(7, round(width * 0.082))
    tracking = max(2, round(size * 0.2))
    font = ImageFont.truetype(str(FONT), size)
    advances = [font.getlength(ch) for ch in text]
    total = sum(advances) + tracking * (len(text) - 1)
    x = round((width - total) / 2)
    y = round(height * y_share)
    layer = Image.new("RGBA", frame.size, (0, 0, 0, 0))
    draw = ImageDraw.Draw(layer)
    for ch, advance in zip(text, advances):
        draw.text((x, y), ch, font=font, fill=color, anchor="ls")
        x += advance + tracking
    return Image.alpha_composite(frame, layer)


def main():
    cli = argparse.ArgumentParser()
    cli.add_argument("gif")
    cli.add_argument("out")
    cli.add_argument("--scale", type=int, default=15)
    cli.add_argument("--step", type=int, default=1)
    cli.add_argument("--label")
    cli.add_argument("--label-color", default="e8eef7")
    cli.add_argument("--label-y", type=float, default=0.72)
    args = cli.parse_args()
    source = Image.open(args.gif)
    size = (10 * args.scale, 16 * args.scale)
    frames = []
    durations = []
    for frame in ImageSequence.Iterator(source):
        frame = frame.convert("RGBA").resize(size, Image.LANCZOS)
        frame = frame.filter(ImageFilter.UnsharpMask(radius=1.0, percent=60, threshold=2))
        if args.label:
            color = tuple(int(args.label_color[i : i + 2], 16) for i in (0, 2, 4)) + (255,)
            frame = caption(frame, args.label, color, args.label_y)
        frames.append(frame)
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
