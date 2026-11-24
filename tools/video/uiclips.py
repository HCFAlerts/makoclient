import argparse
import math
import os
import subprocess
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

OUT_W, OUT_H, FPS = 1080, 1920, 60
STILL_W, STILL_H = 3840, 2160
GUI_SCALE = 4
DEFAULT_CLIENT = Path(os.environ.get("LOCALAPPDATA", "")) / "Mako Launcher Dev" / "mako-client.exe"
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)


def gui(x, y):
    return f"{int(x / GUI_SCALE)},{int(y / GUI_SCALE)}"


STILLS = {
    "title": ("title", None),
    "title-sakura": ("title-sakura", None),
    "mods-menu": ("mods-menu", None),
    "mods-hover-keystrokes": ("mods-menu-help", gui(916, 1000)),
    "mods-lock-coordinates": ("mods-server-help", gui(1360, 1450)),
    "mods-lock-freelook": ("mods-server-help", gui(3060, 1450)),
    "settings-mako": ("mods-general", None),
    "settings-sakura": ("mods-general-sakura", None),
    "hud-start": ("inventory-hud-editor", None),
    "hud-drag": ("hud-editor-sakura", None),
    "crosshair": ("crosshair-editor", None),
}


def ease(x):
    x = min(max(x, 0.0), 1.0)
    return x * x * x * (x * (x * 6 - 15) + 10)


def interp(keys, t):
    if t <= keys[0][0]:
        return keys[0][1:]
    for a, b in zip(keys, keys[1:]):
        if t <= b[0]:
            k = ease((t - a[0]) / max(b[0] - a[0], 1e-6))
            return tuple(a[i] + (b[i] - a[i]) * k for i in range(1, len(a)))
    return keys[-1][1:]


class Still:
    def __init__(self, path):
        im = Image.open(path).convert("RGB")
        if im.size != (STILL_W, STILL_H):
            im = im.resize((STILL_W, STILL_H), Image.LANCZOS)
        self.levels = [im.convert("RGBA")]
        for _ in range(3):
            prev = self.levels[-1]
            self.levels.append(prev.resize((prev.width // 2, prev.height // 2), Image.LANCZOS))
        small = im.resize((108, 192), Image.BOX).filter(ImageFilter.GaussianBlur(3))
        bg = small.resize((OUT_W, OUT_H), Image.BICUBIC)
        self.bg = Image.eval(bg, lambda v: int(v * 0.42)).convert("RGBA")

    def frame(self, cx, cy, s):
        k = 0
        while k < 3 and s * 2 ** (k + 1) <= 1.0:
            k += 1
        sk = s * 2**k
        half_w = OUT_W / 2 / s
        half_h = OUT_H / 2 / s
        if half_w * 2 <= STILL_W:
            cx = min(max(cx, half_w), STILL_W - half_w)
        if half_h * 2 <= STILL_H:
            cy = min(max(cy, half_h), STILL_H - half_h)
        f = 2**k
        a = 1 / sk
        data = (a, 0, cx / f - OUT_W / 2 * a, 0, a, cy / f - OUT_H / 2 * a)
        fg = self.levels[k].transform((OUT_W, OUT_H), Image.AFFINE, data, resample=Image.BICUBIC, fillcolor=(0, 0, 0, 0))
        out = self.bg.copy()
        out.alpha_composite(fg)
        return out, cx, cy


def cursor_overlay(frame, x, y, press):
    layer = Image.new("RGBA", frame.size, (0, 0, 0, 0))
    d = ImageDraw.Draw(layer)
    u = 4.2
    pts = [(0, 0), (0, 17), (4.2, 13.2), (7.2, 20), (10, 18.8), (7.1, 12.4), (12.6, 12.4)]
    scale = u * (0.9 if press > 0 else 1.0)
    shape = [(x + px * scale, y + py * scale) for px, py in pts]
    shadow = [(px + 4, py + 6) for px, py in shape]
    d.polygon(shadow, fill=(0, 0, 0, 90))
    d.polygon(shape, fill=(255, 255, 255, 255), outline=(15, 15, 20, 255))
    d.line(shape + [shape[0]], fill=(15, 15, 20, 255), width=3)
    frame.alpha_composite(layer)


def click_ring(frame, x, y, age):
    if not 0 <= age < 0.45:
        return
    p = age / 0.45
    r = 14 + 70 * (1 - (1 - p) ** 3)
    alpha = int(200 * (1 - p))
    layer = Image.new("RGBA", frame.size, (0, 0, 0, 0))
    ImageDraw.Draw(layer).ellipse((x - r, y - r, x + r, y + r), outline=(255, 255, 255, alpha), width=5)
    frame.alpha_composite(layer)


def render_clip(spec, stills, out_path, log=print):
    seconds = spec["seconds"]
    total = int(round(seconds * FPS))
    cam = spec["camera"]
    cur = spec.get("cursor", [])
    clicks = spec.get("clicks", [])
    scenes = spec["scenes"]
    enc = subprocess.Popen(
        [
            "ffmpeg", "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{OUT_W}x{OUT_H}", "-r", str(FPS), "-i", "-",
            "-c:v", "libx264", "-preset", "medium", "-crf", "13", "-pix_fmt", "yuv420p", "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709",
            "-an", str(out_path),
        ],
        stdin=subprocess.PIPE,
        creationflags=NO_WINDOW,
    )
    for f in range(total):
        t = f / FPS
        cx, cy, s = interp(cam, t)
        current = scenes[0][1]
        blend = None
        for i, (at, name, fade) in enumerate(scenes[1:], 1):
            if t >= at:
                if t < at + fade:
                    blend = (scenes[i - 1][1], name, ease((t - at) / fade))
                current = name
        if blend:
            a, _, _ = stills[blend[0]].frame(cx, cy, s)
            b, cx2, cy2 = stills[blend[1]].frame(cx, cy, s)
            frame = Image.blend(a, b, blend[2])
            cx, cy = cx2, cy2
        else:
            frame, cx, cy = stills[current].frame(cx, cy, s)
        if cur and t >= cur[0][0]:
            px, py = interp(cur, t)
            ox = OUT_W / 2 + (px - cx) * s
            oy = OUT_H / 2 + (py - cy) * s
            press = 0
            for ct in clicks:
                if 0 <= t - ct < 0.14:
                    press = 1
                click_ring(frame, ox, oy, t - ct)
            cursor_overlay(frame, ox, oy, press)
        enc.stdin.write(np.asarray(frame.convert("RGB")).tobytes())
    enc.stdin.close()
    enc.wait()
    log(f"{out_path} ({seconds:.1f}s)")


CLIPS = {
    "menu_tour": {
        "seconds": 11.0,
        "scenes": [(0, "mods-menu", 0), (3.3, "mods-hover-keystrokes", 0.18), (5.6, "mods-lock-coordinates", 0.35), (8.4, "mods-lock-freelook", 0.2)],
        "camera": [
            (0.0, 1920, 1080, 0.335),
            (1.4, 1920, 1080, 0.335),
            (3.0, 1250, 1080, 0.92),
            (5.4, 1500, 1080, 0.92),
            (8.0, 2700, 1080, 0.92),
            (11.0, 2800, 1080, 0.98),
        ],
        "cursor": [(0.8, 2800, 600), (3.0, 930, 1010), (5.0, 930, 1010), (5.55, 1370, 1450), (8.1, 1370, 1450), (8.35, 3050, 1450), (11.0, 3050, 1450)],
        "clicks": [],
    },
    "themes": {
        "seconds": 7.5,
        "scenes": [(0, "settings-mako", 0), (3.5, "settings-sakura", 0.55)],
        "camera": [
            (0.0, 1920, 1080, 0.34),
            (1.2, 2900, 1080, 0.92),
            (3.4, 2900, 1080, 0.92),
            (7.5, 2800, 1080, 0.98),
        ],
        "cursor": [(0.6, 2300, 1300), (2.8, 3235, 705), (3.45, 3235, 705), (5.4, 3200, 1040), (7.5, 3290, 1040)],
        "clicks": [3.3],
    },
    "title_theme": {
        "seconds": 6.0,
        "scenes": [(0, "title", 0), (2.6, "title-sakura", 0.7)],
        "camera": [(0.0, 1920, 1000, 0.9), (6.0, 1920, 1000, 1.12)],
    },
    "hud_editor": {
        "seconds": 7.0,
        "scenes": [(0, "hud-start", 0), (2.3, "hud-drag", 1.0)],
        "camera": [(0.0, 3200, 800, 0.92), (1.6, 3200, 800, 0.92), (3.4, 2000, 900, 0.92), (7.0, 2000, 1000, 1.05)],
        "cursor": [(0.4, 3150, 450), (1.5, 3752, 742), (3.4, 1920, 1090), (5.5, 1920, 1090), (7.0, 2300, 1300)],
        "clicks": [1.55],
    },
    "crosshair": {
        "seconds": 7.0,
        "scenes": [(0, "crosshair", 0)],
        "camera": [(0.0, 1920, 1080, 0.34), (1.6, 1500, 1080, 0.95), (4.5, 1500, 1080, 1.0), (7.0, 2500, 1080, 0.95)],
        "cursor": [(1.0, 2600, 500), (2.4, 1150, 900), (3.6, 1500, 1050), (4.6, 1800, 860), (7.0, 2300, 700)],
        "clicks": [3.6],
    },
    "fps_counter": {
        "seconds": 8.0,
        "scenes": [(0, "fps-counter", 0)],
        "camera": [(0.0, 2000, 1080, 0.92), (2.0, 1300, 900, 1.0), (3.8, 246, 417, 2.3), (8.0, 300, 480, 1.9)],
    },
}


def render_stills(client, shots):
    shots.mkdir(parents=True, exist_ok=True)
    for name, (scene, cursor) in STILLS.items():
        path = shots / f"{name}.png"
        if path.exists():
            continue
        cmd = [str(client), "--screenshot", str(path), "--size", f"{STILL_W}x{STILL_H}", "--scene", scene]
        if cursor:
            cmd += ["--cursor", cursor]
        subprocess.run(cmd, check=True, capture_output=True, creationflags=NO_WINDOW)


def main():
    parser = argparse.ArgumentParser(description="Build 1080x1920 UI clips from off-screen client renders")
    parser.add_argument("--out", type=Path, required=True, help="folder for the clips, for example <footage>/ui")
    parser.add_argument("--shots", type=Path, required=True, help="folder for the 3840x2160 stills (rendered when missing); fps-counter.png comes from the benchmark")
    parser.add_argument("--client", type=Path, default=DEFAULT_CLIENT)
    parser.add_argument("clips", nargs="*")
    args = parser.parse_args()
    render_stills(args.client, args.shots)
    args.out.mkdir(parents=True, exist_ok=True)
    names = args.clips or list(CLIPS)
    cache = {}
    for name in names:
        spec = CLIPS[name]
        for _, still, _ in spec["scenes"]:
            if still not in cache:
                path = args.shots / f"{still}.png"
                if not path.exists():
                    sys.exit(f"missing still: {path}")
                cache[still] = Still(path)
        render_clip(spec, cache, args.out / f"{name}.mp4")


if __name__ == "__main__":
    main()
