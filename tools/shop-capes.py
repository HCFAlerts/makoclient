#!/usr/bin/env python3
"""Draw the Store capes (own art): Sakura, Storm, Abyss and Supporter.

    python3 tools/shop-capes.py [OUT_DIR]          # default brand/capes/shop

For each cape it writes `<name>/cape.gif` (600 x 960 animated preview, 36 frames of 125 ms, a seamless 4.5 s loop),
`<name>/cape.png` (the first frame) and `<name>/texture.png` (the 64 x 32 game texture: the front face scaled down to
10 x 16, a darker back and edges). Turn a preview into the client's frame grid with
`tools/cape-frames.py <name>/cape.gif crates/mako-client/assets/capes/<key>-hd.png --label <LABEL> --label-color <hex>`.

Everything is drawn here from shapes and the Mako shark (brand/logo/mako-shark.svg); no Minecraft art.
"""
import math
import random
import subprocess
import sys
import tempfile
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parent.parent
W, H = 600, 960
FRAMES = 36
FRAME_MS = 125


def gradient(top, bottom):
    img = Image.new("RGBA", (W, H))
    draw = ImageDraw.Draw(img)
    for y in range(H):
        t = y / (H - 1)
        draw.line([(0, y), (W, y)], fill=tuple(round(a + (b - a) * t) for a, b in zip(top, bottom)) + (255,))
    return img


def vignette(img, strength=0.55):
    mask = Image.new("L", (W, H), 0)
    ImageDraw.Draw(mask).ellipse([-W * 0.35, -H * 0.2, W * 1.35, H * 1.2], fill=255)
    mask = mask.filter(ImageFilter.GaussianBlur(120))
    dark = Image.new("RGBA", (W, H), (0, 0, 0, 255))
    shade = Image.composite(img, Image.blend(img, dark, strength), mask)
    return shade


def glow(layer, radius, boost=1.0):
    blurred = layer.filter(ImageFilter.GaussianBlur(radius))
    if boost != 1.0:
        r, g, b, a = blurred.split()
        a = a.point(lambda v: min(255, int(v * boost)))
        blurred = Image.merge("RGBA", (r, g, b, a))
    return blurred


def shark(width):
    with tempfile.TemporaryDirectory() as tmp:
        out = Path(tmp) / "shark.png"
        subprocess.run(
            ["magick", "-background", "none", "-density", "600", str(ROOT / "brand/logo/mako-shark.svg"),
             "-resize", f"{width}x", str(out)],
            check=True,
        )
        return Image.open(out).convert("RGBA")


def tint(img, color):
    alpha = img.getchannel("A")
    solid = Image.new("RGBA", img.size, color + (255,))
    solid.putalpha(alpha)
    return solid


def petal(size, angle, color):
    s = size * 4
    img = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    for k in range(5):
        a = angle + k * 2 * math.pi / 5
        cx, cy = s / 2 + math.cos(a) * s * 0.18, s / 2 + math.sin(a) * s * 0.18
        r = s * 0.17
        d.ellipse([cx - r, cy - r, cx + r, cy + r], fill=color)
    d.ellipse([s / 2 - s * 0.07, s / 2 - s * 0.07, s / 2 + s * 0.07, s / 2 + s * 0.07], fill=(255, 236, 160, 255))
    return img.resize((size, size), Image.LANCZOS)


def sakura(t, rng_seed=7):
    img = vignette(gradient((92, 30, 62), (24, 7, 16)), 0.45)
    rng = random.Random(rng_seed)
    # the branch along the top
    branch = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    d = ImageDraw.Draw(branch)
    pts = [(-20, 140), (120, 110), (230, 150), (340, 95), (470, 130), (620, 60)]
    d.line(pts, fill=(48, 20, 26, 255), width=16, joint="curve")
    d.line([(230, 150), (260, 230)], fill=(48, 20, 26, 255), width=9)
    d.line([(470, 130), (500, 210)], fill=(48, 20, 26, 255), width=9)
    blossoms = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    for _ in range(26):
        x = rng.uniform(0, W)
        y = rng.uniform(60, 250)
        sway = math.sin(2 * math.pi * (t + x / W)) * 3
        p = petal(rng.randint(34, 58), rng.uniform(0, 6.28), (255, rng.randint(170, 205), rng.randint(200, 225), 255))
        blossoms.alpha_composite(p, (int(x + sway - p.width / 2), int(y - p.height / 2)))
    img.alpha_composite(glow(blossoms, 18, 0.7))
    img.alpha_composite(branch)
    img.alpha_composite(blossoms)
    # falling petals, each loops a whole number of times per 4.5 s
    falling = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    for i in range(34):
        x0 = rng.uniform(0, W)
        y0 = rng.uniform(0, H)
        laps = rng.choice([1, 1, 2])
        y = (y0 + t * laps * (H + 80)) % (H + 80) - 40
        x = x0 + math.sin(2 * math.pi * (t * laps + i * 0.37)) * 30
        size = rng.randint(14, 28)
        p = petal(size, 2 * math.pi * (t * laps + i * 0.13), (255, 196, 214, 235))
        falling.alpha_composite(p, (int(x - size / 2), int(y - size / 2)))
    img.alpha_composite(glow(falling, 8, 0.6))
    img.alpha_composite(falling)
    return img


def bolt(rng):
    pts = [(rng.uniform(230, 370), -10)]
    while pts[-1][1] < 560:
        x, y = pts[-1]
        pts.append((x + rng.uniform(-60, 60), y + rng.uniform(50, 90)))
    return pts


def storm(t, logo, rng_seed=11):
    rng = random.Random(rng_seed)
    img = vignette(gradient((34, 44, 58), (6, 8, 12)), 0.5)
    clouds = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    d = ImageDraw.Draw(clouds)
    for _ in range(40):
        x = rng.uniform(-80, W + 80) + math.sin(2 * math.pi * (t + rng.random())) * 12
        y = rng.uniform(-40, 260)
        r = rng.uniform(60, 140)
        g = rng.randint(70, 105)
        d.ellipse([x - r, y - r * 0.6, x + r, y + r * 0.6], fill=(g, g + 8, g + 22, 120))
    img.alpha_composite(clouds.filter(ImageFilter.GaussianBlur(28)))
    rain = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    d = ImageDraw.Draw(rain)
    for i in range(160):
        x0 = rng.uniform(-200, W)
        y0 = rng.uniform(0, H)
        laps = rng.choice([2, 3])
        y = (y0 + t * laps * (H + 200)) % (H + 200) - 100
        x = (x0 + 200 + (y - y0) * 0.18) % (W + 100) - 50
        length = rng.uniform(26, 48)
        d.line([(x, y), (x + length * 0.18, y + length)], fill=(170, 190, 215, rng.randint(60, 130)), width=3)
    img.alpha_composite(rain)
    # two lightning strikes per loop
    for strike_at, seed in ((0.22, 3), (0.71, 9)):
        age = (t - strike_at) % 1.0
        if age < 0.09:
            power = 1.0 - age / 0.09
            path = bolt(random.Random(seed))
            layer = Image.new("RGBA", (W, H), (0, 0, 0, 0))
            ld = ImageDraw.Draw(layer)
            ld.line(path, fill=(235, 242, 255, int(255 * power)), width=16, joint="curve")
            fork = random.Random(seed + 1)
            for start in path[2:5]:
                branch = [start]
                for _ in range(3):
                    x, y = branch[-1]
                    branch.append((x + fork.uniform(-70, 70), y + fork.uniform(40, 70)))
                ld.line(branch, fill=(225, 235, 255, int(200 * power)), width=7, joint="curve")
            img.alpha_composite(glow(layer, 26, 1.6))
            img.alpha_composite(layer)
            flash = Image.new("RGBA", (W, H), (210, 225, 255, int(70 * power)))
            img.alpha_composite(flash)
    # the shark (in front of the bolt) waits in the dark and shows only in the lightning
    lit = 0.0
    for strike_at in (0.22, 0.71):
        age = (t - strike_at) % 1.0
        if age < 0.14:
            lit = max(lit, 1.0 - age / 0.14)
    mark = tint(logo, (150, 170, 200))
    mark.putalpha(mark.getchannel("A").point(lambda v: int(v * (0.12 + 0.75 * lit))))
    img.alpha_composite(mark, ((W - mark.width) // 2, 330))
    return img


def abyss(t, logo, rng_seed=5):
    rng = random.Random(rng_seed)
    img = vignette(gradient((3, 22, 44), (0, 2, 8)), 0.55)
    rays = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    d = ImageDraw.Draw(rays)
    for k in range(5):
        x = 60 + k * 130 + math.sin(2 * math.pi * (t + k * 0.2)) * 20
        d.polygon([(x - 20, 0), (x + 20, 0), (x + 120, H * 0.7), (x + 40, H * 0.7)], fill=(60, 160, 200, 26))
    img.alpha_composite(rays.filter(ImageFilter.GaussianBlur(24)))
    pulse = 0.55 + 0.45 * (0.5 + 0.5 * math.sin(2 * math.pi * t))
    mark = tint(logo, (40, 200, 230))
    mark.putalpha(mark.getchannel("A").point(lambda v: int(v * 0.85)))
    layer = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    layer.alpha_composite(mark, ((W - mark.width) // 2, 300))
    halo = glow(layer, 30, 1.4 * pulse)
    img.alpha_composite(halo)
    real = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    real.alpha_composite(logo, ((W - logo.width) // 2, 300))
    real = ImageChops.multiply(real, Image.new("RGBA", (W, H), (150, 210, 235, 255)))
    img.alpha_composite(real)
    dots = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    d = ImageDraw.Draw(dots)
    for i in range(70):
        x = rng.uniform(0, W)
        y0 = rng.uniform(0, H)
        laps = rng.choice([1, 1, 2])
        y = (y0 - t * laps * (H + 40)) % (H + 40) - 20
        x += math.sin(2 * math.pi * (t * laps + i * 0.29)) * 10
        r = rng.uniform(2.5, 6)
        twinkle = 0.5 + 0.5 * math.sin(2 * math.pi * (t * 2 + i * 0.41))
        d.ellipse([x - r, y - r, x + r, y + r], fill=(110, 240, 255, int(120 + 135 * twinkle)))
    img.alpha_composite(glow(dots, 10, 1.8))
    img.alpha_composite(dots)
    return img


def supporter(t, logo):
    img = vignette(gradient((30, 23, 9), (5, 4, 2)), 0.5)
    frame = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    d = ImageDraw.Draw(frame)
    for inset, alpha in ((26, 200), (40, 90)):
        d.rectangle([inset, inset, W - inset, H - inset], outline=(214, 172, 82, alpha), width=4)
    img.alpha_composite(frame)
    gold = Image.new("RGBA", logo.size)
    gd = ImageDraw.Draw(gold)
    for y in range(logo.height):
        s = y / max(1, logo.height - 1)
        gd.line([(0, y), (logo.width, y)], fill=(round(255 - 40 * s), round(214 - 70 * s), round(120 - 80 * s), 255))
    gold.putalpha(logo.getchannel("A"))
    layer = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    layer.alpha_composite(gold, ((W - gold.width) // 2, 290))
    img.alpha_composite(glow(layer, 26, 0.9))
    img.alpha_composite(layer)
    # a shine that sweeps across the shark once per loop
    sweep = Image.new("L", (W, H), 0)
    sd = ImageDraw.Draw(sweep)
    x = -300 + t * (W + 600)
    sd.polygon([(x, 0), (x + 90, 0), (x - 210, H), (x - 300, H)], fill=210)
    sweep = sweep.filter(ImageFilter.GaussianBlur(26))
    shine = Image.new("RGBA", (W, H), (255, 246, 210, 255))
    shine.putalpha(ImageChops.multiply(sweep, layer.getchannel("A")))
    img.alpha_composite(shine)
    sparkle = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    sp = ImageDraw.Draw(sparkle)
    rng = random.Random(21)
    for i in range(18):
        sx, sy = rng.uniform(70, W - 70), rng.uniform(80, H - 200)
        on = max(0.0, math.sin(2 * math.pi * (t * 2 + i / 18)))
        r = 3 + 6 * on
        sp.line([(sx - r * 2, sy), (sx + r * 2, sy)], fill=(255, 230, 150, int(220 * on)), width=3)
        sp.line([(sx, sy - r * 2), (sx, sy + r * 2)], fill=(255, 230, 150, int(220 * on)), width=3)
    img.alpha_composite(glow(sparkle, 6, 1.5))
    img.alpha_composite(sparkle)
    return img


def texture(front, back_color, edge_color):
    tex = Image.new("RGBA", (64, 32), (0, 0, 0, 0))
    face = front.convert("RGBA").resize((10, 16), Image.LANCZOS)
    tex.paste(face, (1, 1))
    back = Image.new("RGBA", (10, 16), back_color + (255,))
    tex.paste(back, (12, 1))
    edge = Image.new("RGBA", (1, 16), edge_color + (255,))
    tex.paste(edge, (0, 1))
    tex.paste(edge, (11, 1))
    top = Image.new("RGBA", (10, 1), edge_color + (255,))
    tex.paste(top, (1, 0))
    tex.paste(top, (11, 0))
    return tex


def main():
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "brand/capes/shop"
    logo = shark(420)
    capes = {
        "sakura": (sakura, ((58, 16, 32), (40, 12, 22))),
        "storm": (lambda t: storm(t, logo), ((14, 18, 24), (22, 28, 36))),
        "abyss": (lambda t: abyss(t, logo), ((2, 10, 20), (4, 18, 34))),
        "supporter": (lambda t: supporter(t, logo), ((16, 12, 5), (120, 92, 40))),
    }
    for name, (draw, (back, edge)) in capes.items():
        folder = out / name
        folder.mkdir(parents=True, exist_ok=True)
        frames = [draw(i / FRAMES).convert("RGB") for i in range(FRAMES)]
        frames[0].save(folder / "cape.png")
        frames[0].save(folder / "cape.gif", save_all=True, append_images=frames[1:], duration=FRAME_MS, loop=0)
        texture(frames[0], back, edge).save(folder / "texture.png")
        print(f"{name}: {FRAMES} frames -> {folder}")


if __name__ == "__main__":
    main()
