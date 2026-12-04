#!/usr/bin/env python3
"""Builds the six hat cosmetics: geometry.json, texture.png, item.json and preview.png per hat.

Run: py -I brand/cosmetics/hats/make_hats.py   (needs Pillow)

Geometry is Bedrock format 1.12.0 in the Bedrock player's space: y up, feet at 0, head cube at y 24..32, front at -z.
Cubes use box UV (a texture region each) or per-face UV pointing at one-pixel colour swatches in the last row.
"""

import json
import math
import os
import random

from PIL import Image, ImageDraw

HERE = os.path.dirname(os.path.abspath(__file__))
FACES = ("north", "south", "west", "east", "up", "down")


def rgb(text):
    text = text.lstrip("#")
    return (int(text[0:2], 16), int(text[2:4], 16), int(text[4:6], 16), 255)


def mul(color, factor):
    return tuple(min(255, max(0, round(c * factor))) for c in color[:3]) + (255,)


def mix(a, b, t):
    return tuple(round(a[i] + (b[i] - a[i]) * t) for i in range(3)) + (255,)


def num(value):
    return int(value) if float(value).is_integer() else round(float(value), 4)


class Atlas:
    def __init__(self, width, height):
        self.w, self.h = width, height
        self.img = Image.new("RGBA", (width, height), (0, 0, 0, 0))
        self.x = self.y = self.row = 0
        self.swatches = {}

    def box(self, w, h, d):
        bw, bh = 2 * (d + w), d + h
        if self.x + bw > self.w:
            self.x, self.y, self.row = 0, self.y + self.row, 0
        if self.x + bw > self.w or self.y + bh > self.h - 1:
            raise ValueError("the texture is too small")
        pos = (self.x, self.y)
        self.x += bw
        self.row = max(self.row, bh)
        return pos

    def swatch(self, color):
        if color not in self.swatches:
            x = len(self.swatches)
            if x >= self.w:
                raise ValueError("too many swatches")
            self.img.putpixel((x, self.h - 1), color)
            self.swatches[color] = (x, self.h - 1)
        return self.swatches[color]


class Cube:
    def __init__(self, atlas, origin, size, inflate=0.0, faces=None, at=None):
        self.origin, self.size, self.inflate = origin, size, inflate
        self.atlas = atlas
        if faces is None:
            assert all(float(v).is_integer() for v in size), size
            w, h, d = (int(v) for v in size)
            self.uv = at if at is not None else atlas.box(w, h, d)
            self.swatches = None
        else:
            self.uv = None
            self.swatches = {face: atlas.swatch(faces[face]) for face in FACES}

    def region(self, face):
        if self.uv is None:
            x, y = self.swatches[face]
            return (x, y, 1, 1)
        u, v = self.uv
        w, h, d = (int(s) for s in self.size)
        return {
            "west": (u, v + d, d, h),
            "north": (u + d, v + d, w, h),
            "east": (u + d + w, v + d, d, h),
            "south": (u + 2 * d + w, v + d, w, h),
            "up": (u + d, v, w, d),
            "down": (u + d + w, v, w, d),
        }[face]

    def paint(self, fn, faces=FACES):
        for face in faces:
            x0, y0, w, h = self.region(face)
            for j in range(h):
                for i in range(w):
                    self.atlas.img.putpixel((x0 + i, y0 + j), fn(face, i, j, w, h))

    def json(self):
        out = {"origin": [num(v) for v in self.origin], "size": [num(v) for v in self.size]}
        if self.inflate:
            out["inflate"] = num(self.inflate)
        if self.uv is None:
            out["uv"] = {
                face: {"uv": list(self.swatches[face]), "uv_size": [1, 1]} for face in FACES
            }
        else:
            out["uv"] = list(self.uv)
        return out


def solid(atlas, origin, size, top, side, bottom=None, inflate=0.0):
    bottom = bottom or mul(side, 0.7)
    faces = {face: side for face in FACES}
    faces["up"], faces["down"] = top, bottom
    return Cube(atlas, origin, size, inflate, faces)


def speckle(base, rng, amount):
    return mul(base, 1.0 + rng.uniform(-amount, amount))


def facing(face, color):
    return mul(color, {"up": 1.1, "down": 0.65}.get(face, 1.0))


def knit(light, mid, dark):
    def fn(face, i, j, w, h):
        v = (i + 2 * (j % 2)) % 4
        color = light if v < 2 else mid
        if j % 2 == 1 and v == 3:
            color = dark
        return facing(face, color)

    return fn


def felt(base, highlight, seed):
    rng = random.Random(seed)

    def fn(face, i, j, w, h):
        color = speckle(base, rng, 0.07)
        edge = i in (0, w - 1) or j in (0, h - 1)
        if edge:
            color = mix(color, highlight, 0.35)
        return facing(face, color)

    return fn


def plate(light, mid, dark, seed):
    rng = random.Random(seed)

    def fn(face, i, j, w, h):
        t = j / max(1, h - 1)
        color = mix(light, dark, t) if face not in ("up", "down") else mid
        color = speckle(color, rng, 0.04)
        if j == 0 and face not in ("up", "down"):
            color = mix(color, light, 0.5)
        if face == "up":
            color = mix(light, mid, 0.3)
        return color

    return fn


def save_hat(folder, atlas, cubes, item, bone):
    os.makedirs(folder, exist_ok=True)
    atlas.img.save(os.path.join(folder, "texture.png"), optimize=True)
    geometry = {
        "format_version": "1.12.0",
        "minecraft:geometry": [
            {
                "description": {
                    "identifier": "geometry.mako." + item["item"],
                    "texture_width": atlas.w,
                    "texture_height": atlas.h,
                    "visible_bounds_width": 3,
                    "visible_bounds_height": 3,
                    "visible_bounds_offset": [0, 1.5, 0],
                },
                "bones": [
                    {"name": bone, "pivot": [0, 32, 0], "cubes": [c.json() for c in cubes]}
                ],
            }
        ],
    }
    with open(os.path.join(folder, "geometry.json"), "w", newline="\n") as f:
        json.dump(geometry, f, indent=2)
        f.write("\n")
    item = dict(item)
    item.update({"category": "hat", "attach": "head", "added": "2026-12-04"})
    with open(os.path.join(folder, "item.json"), "w", newline="\n") as f:
        json.dump(item, f, indent=2)
        f.write("\n")


def shark_beanie():
    atlas = Atlas(64, 32)
    blue, mid, dark = rgb("#58a8f0"), rgb("#2f80d4"), rgb("#1f5aa6")
    cuff = Cube(atlas, (-4, 29, -4), (8, 3, 8), 0.75)
    dome = Cube(atlas, (-4, 32, -4), (8, 2, 8), 0.6)
    knob = Cube(atlas, (-2, 34, -2), (4, 1, 4), 0.3)
    fins = [
        Cube(atlas, (-0.5, 34.5, -3), (1, 2, 6)),
        Cube(atlas, (-0.5, 36.5, -1), (1, 2, 4)),
        Cube(atlas, (-0.5, 38.5, 1), (1, 2, 2)),
        Cube(atlas, (-0.5, 40.5, 2), (1, 1, 1)),
    ]
    cuff.paint(knit(mul(blue, 1.08), blue, mid))
    white = rgb("#f2f8ff")

    def teeth(face, i, j, w, h):
        base = knit(mul(blue, 1.08), blue, mid)(face, i, j, w, h)
        if face not in ("up", "down") and j == h - 1 and i % 2 == 0:
            return white
        if face not in ("up", "down") and j == h - 2 and i % 2 == 0:
            return mix(white, blue, 0.35)
        return base

    cuff.paint(teeth)
    dome.paint(knit(blue, mid, dark))
    knob.paint(knit(mul(blue, 1.15), blue, mid))
    rng = random.Random(7)

    def fin(face, i, j, w, h):
        t = j / max(1, h - 1)
        color = mix(rgb("#8fc2f2"), rgb("#3c78bd"), t)
        if face in ("north", "south", "up", "down"):
            color = rgb("#2d66ac")
        if face in ("west", "east") and j == 0:
            color = rgb("#d9ecff")
        if face in ("west", "east") and i == w - 1:
            color = mul(color, 0.82)
        return speckle(color, rng, 0.04)

    for f in fins:
        f.paint(fin)
    item = {
        "item": "hat_shark_beanie",
        "label": "Shark Fin Beanie",
        "hint": "The Mako shark fin, on your head",
        "locked": "Buy it in the Store",
        "about": "A blue knit beanie with a white tooth edge and a shark fin on top. Mako is a shark, after all.",
        "order": 100,
        "tags": ["mako", "blue"],
        "source": "coins",
        "price_coins": 700,
    }
    return atlas, [cuff, dome, knob, *fins], item


def gold_crown():
    atlas = Atlas(32, 32)
    light, mid, dark = rgb("#ffe27a"), rgb("#f2b705"), rgb("#a86a00")
    front = Cube(atlas, (-4.5, 32, -4.5), (9, 3, 1))
    back = Cube(atlas, (-4.5, 32, 3.5), (9, 3, 1))
    left = Cube(atlas, (3.5, 32, -3.5), (1, 3, 7))
    right = Cube(atlas, (-4.5, 32, -3.5), (1, 3, 7))
    for cube, seed in ((front, 1), (back, 2), (left, 3), (right, 4)):
        cube.paint(plate(light, mid, dark, seed))
    tip, side = mul(light, 1.0), mid
    prongs = []

    def prong(x, z, height):
        prongs.append(solid(atlas, (x, 35, z), (1, height, 1), tip, side, dark))

    for z in (-4.5, 3.5):
        prong(-4.5, z, 2)
        prong(-0.5, z, 3)
        prong(3.5, z, 2)
    prong(3.5, -0.5, 2)
    prong(-4.5, -0.5, 2)
    ruby = (rgb("#ff7a86"), rgb("#d4202f"), rgb("#8f1020"))
    sapphire = (rgb("#8fc5ff"), rgb("#2f6fd0"), rgb("#1c3f8a"))
    gems = [
        solid(atlas, (-0.5, 33.2, -5), (1, 1, 0.5), *ruby),
        solid(atlas, (-0.5, 33.2, 4.5), (1, 1, 0.5), *ruby),
        solid(atlas, (4.5, 33.2, -0.5), (0.5, 1, 1), *sapphire),
        solid(atlas, (-5, 33.2, -0.5), (0.5, 1, 1), *sapphire),
    ]
    item = {
        "item": "hat_gold_crown",
        "label": "Gold Crown",
        "hint": "Small, shiny and very royal",
        "locked": "Buy it in the Store",
        "about": "A small gold crown with a ruby at the front and sapphires on the sides.",
        "order": 110,
        "tags": ["gold", "royal"],
        "source": "coins",
        "price_coins": 900,
    }
    return atlas, [front, back, left, right, *prongs, *gems], item


def top_hat():
    atlas = Atlas(64, 64)
    base, edge = rgb("#2a2a38"), rgb("#6a6a82")
    brim = Cube(atlas, (-6, 32.75, -6), (12, 1, 12))
    crown = Cube(atlas, (-4, 33.75, -4), (8, 7, 8))
    band = Cube(atlas, (-4, 33.75, -4), (8, 2, 8), 0.25)
    lip = Cube(atlas, (-4, 40.75, -4), (8, 1, 8), 0.25)
    brim.paint(felt(base, edge, 11))
    crown.paint(felt(base, edge, 12))
    lip.paint(felt(mul(base, 1.25), edge, 13))
    blue, blue_dark, blue_light = rgb("#2d6fd0"), rgb("#1c4a96"), rgb("#6fa8f0")
    gold, gold_dark = rgb("#f2b705"), rgb("#8a5a00")

    def ribbon(face, i, j, w, h):
        color = blue_light if j == 0 else (blue_dark if j == h - 1 else blue)
        if face == "north" and j in (0, 1) and 3 <= i <= 4:
            color = gold if (i in (3, 4) and j in (0, 1)) else color
            if i in (3, 4) and j in (0, 1) and (i, j) in ((3, 0), (4, 1)):
                color = gold_dark
        return facing(face, color)

    band.paint(ribbon)
    item = {
        "item": "hat_top_hat",
        "label": "Top Hat",
        "hint": "Very fancy. A blue band, of course",
        "locked": "Buy it in the Store",
        "about": "A tall black top hat with a blue band and a gold buckle.",
        "order": 120,
        "tags": ["fancy", "blue"],
        "source": "coins",
        "price_coins": 600,
    }
    return atlas, [brim, crown, band, lip], item


def halo():
    atlas = Atlas(16, 16)
    top, side, bottom = rgb("#fff9c4"), rgb("#ffd84a"), rgb("#e0a21a")
    y = 36
    cubes = [
        solid(atlas, (-3, y, -5), (6, 1, 1), top, side, bottom),
        solid(atlas, (-3, y, 4), (6, 1, 1), top, side, bottom),
        solid(atlas, (4, y, -3), (1, 1, 6), top, side, bottom),
        solid(atlas, (-5, y, -3), (1, 1, 6), top, side, bottom),
    ]
    for x in (-4, 3):
        for z in (-4, 3):
            cubes.append(solid(atlas, (x, y, z), (1, 1, 1), top, side, bottom))
    item = {
        "item": "hat_halo",
        "label": "Halo",
        "hint": "A glowing ring above your head",
        "locked": "Buy it in the Store",
        "about": "A golden ring that floats above your head. It does not fall off when you do.",
        "order": 130,
        "tags": ["gold", "glow", "floating"],
        "source": "coins",
        "price_coins": 800,
    }
    return atlas, cubes, item


def tricorn():
    atlas = Atlas(64, 64)
    felt_base, felt_edge = rgb("#2b221d"), rgb("#4d3f35")
    gold, gold_dark = rgb("#e0aa22"), rgb("#8a6410")
    crown = Cube(atlas, (-4, 32, -4), (8, 4, 8), 0.75)
    slabs = [
        Cube(atlas, (-6, 31.75, -3), (12, 1, 9)),
        Cube(atlas, (-3, 31.75, -5), (6, 1, 2)),
        Cube(atlas, (-1, 31.75, -7), (2, 1, 2)),
    ]
    flaps = [
        Cube(atlas, (5, 32.75, -3), (1, 3, 9)),
        Cube(atlas, (-6, 32.75, -3), (1, 3, 9)),
        Cube(atlas, (-5, 32.75, 5), (10, 3, 1)),
    ]
    crown.paint(felt(felt_base, felt_edge, 21))
    white, black = rgb("#f0ece0"), rgb("#15110f")
    skull = {
        0: {2, 3, 4, 5, 6},
        1: {2, 4, 6},
        2: {3, 4, 5},
        3: {2, 4, 6},
    }
    eyes = {(3, 1), (5, 1)}
    base_fn = felt(felt_base, felt_edge, 22)

    def emblem(face, i, j, w, h):
        if face == "north":
            if (i, j) in eyes:
                return black
            if i in skull.get(j, ()):
                return white
        return base_fn(face, i, j, w, h)

    crown.paint(emblem, faces=("north",))
    for n, slab in enumerate(slabs):
        slab.paint(felt(felt_base, felt_edge, 30 + n))

    def trimmed(face, i, j, w, h):
        if face == "up" and (i in (0, w - 1) or j in (0, h - 1)):
            return gold
        if face in ("north", "south", "west", "east") and j == 0:
            return gold
        if face == "down":
            return mul(felt_base, 0.6)
        return felt(felt_base, felt_edge, 40 + i + j)(face, i, j, w, h)

    for cube in flaps:
        cube.paint(trimmed)
    for slab in slabs:
        slab.paint(
            lambda face, i, j, w, h: gold_dark
            if face == "up" and (i in (0, w - 1) or j in (0, h - 1))
            else felt(felt_base, felt_edge, 50 + i * 3 + j)(face, i, j, w, h),
            faces=("up",),
        )
    item = {
        "item": "hat_tricorn",
        "label": "Pirate Tricorn",
        "hint": "Three corners, one skull",
        "locked": "Buy it in the Store",
        "about": "A black tricorn with gold trim and a skull on the front. Parrot not included.",
        "order": 140,
        "tags": ["pirate"],
        "source": "coins",
        "price_coins": 700,
    }
    return atlas, [crown, *slabs, *flaps], item


def winter_hat():
    atlas = Atlas(64, 64)
    red, red_light, red_dark = rgb("#c0303a"), rgb("#e0505a"), rgb("#8a1f28")
    cream, cream_dark = rgb("#f4ead2"), rgb("#cdbf9c")
    cuff = Cube(atlas, (-4, 29, -4), (8, 3, 8), 0.75)
    body = Cube(atlas, (-4, 32, -4), (8, 4, 8), 0.65)
    top = Cube(atlas, (-3, 36, -3), (6, 1, 6), 0.3)
    pom = Cube(atlas, (-2, 37.3, -2), (4, 4, 4))
    flaps = [
        Cube(atlas, (4, 26, -2), (1, 4, 4)),
        Cube(atlas, (-5, 26, -2), (1, 4, 4)),
    ]
    strings = [
        solid(atlas, (4.4, 23.5, -0.5), (1, 2.5, 1), red_light, red, red_dark),
        solid(atlas, (-5.4, 23.5, -0.5), (1, 2.5, 1), red_light, red, red_dark),
    ]
    diamond = {0: {3, 4}, 1: {2, 5}, 2: {3, 4}}

    def cuff_fn(face, i, j, w, h):
        color = knit(mul(cream, 1.05), cream, cream_dark)(face, i, j, w, h)
        if face not in ("up", "down") and (i % 4) in diamond.get(j, ()):
            color = facing(face, red)
        return color

    cuff.paint(cuff_fn)

    def body_fn(face, i, j, w, h):
        color = knit(red_light, red, red_dark)(face, i, j, w, h)
        if face not in ("up", "down") and j == 1 and i % 2 == 0:
            color = facing(face, cream)
        return color

    body.paint(body_fn)
    top.paint(knit(red_light, red, red_dark))
    rng = random.Random(5)
    pom.paint(lambda face, i, j, w, h: facing(face, speckle(cream, rng, 0.1)))
    for flap in flaps:
        flap.paint(knit(mul(red, 1.1), red, red_dark))
    item = {
        "item": "hat_winter",
        "label": "Cozy Winter Hat",
        "hint": "Warm ears, big pompom",
        "locked": "Buy it in the Store",
        "about": "A red knit hat with ear flaps, a cream pattern and a fluffy pompom.",
        "order": 150,
        "tags": ["winter", "cozy"],
        "source": "coins",
        "price_coins": 500,
    }
    return atlas, [cuff, body, top, pom, *flaps, *strings], item


SHADE = {"up": 1.0, "down": 0.55, "north": 0.88, "south": 0.78, "west": 0.7, "east": 0.74}
NORMALS = {
    "north": (0, 0, -1),
    "south": (0, 0, 1),
    "west": (-1, 0, 0),
    "east": (1, 0, 0),
    "up": (0, 1, 0),
    "down": (0, -1, 0),
}


def face_point(cube, face, a, b):
    x0, y0, z0 = (v - cube.inflate for v in cube.origin)
    x1, y1, z1 = (o + s + cube.inflate for o, s in zip(cube.origin, cube.size))
    w, h, d = x1 - x0, y1 - y0, z1 - z0
    if face == "north":
        return (x0 + a * w, y1 - b * h, z0)
    if face == "south":
        return (x1 - a * w, y1 - b * h, z1)
    if face == "west":
        return (x0, y1 - b * h, z1 - a * d)
    if face == "east":
        return (x1, y1 - b * h, z0 + a * d)
    if face == "up":
        return (x0 + a * w, y1, z1 - b * d)
    return (x0 + a * w, y0, z0 + b * d)


def turn(p, yaw, pitch):
    x, y, z = p
    cy, sy, cp, sp = math.cos(yaw), math.sin(yaw), math.cos(pitch), math.sin(pitch)
    xr = x * cy + z * sy
    zr = -x * sy + z * cy
    return xr, y * cp + zr * sp, zr * cp - y * sp


def quads_of(models, yaw, pitch):
    out = []
    for cubes, img in models:
        for cube in cubes:
            for face in FACES:
                n = NORMALS[face]
                if turn(n, yaw, pitch)[2] >= 0:
                    continue
                x0, y0, w, h = cube.region(face)
                for j in range(h):
                    for i in range(w):
                        color = img.getpixel((x0 + i, y0 + j))
                        if color[3] == 0:
                            continue
                        pts = [
                            turn(face_point(cube, face, a / w, b / h), yaw, pitch)
                            for a, b in ((i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1))
                        ]
                        depth = sum(p[2] for p in pts) / 4
                        out.append((depth, pts, mul(color, SHADE[face])))
    out.sort(key=lambda q: -q[0])
    return out


def mannequin():
    atlas = Atlas(64, 64)
    head = Cube(atlas, (-4, 24, -4), (8, 8, 8), at=(0, 0))
    body = Cube(atlas, (-4, 12, -2), (8, 12, 4), at=(16, 16))
    skin, hair, shirt = rgb("#c98f6b"), rgb("#3b2a1a"), rgb("#2a8fb0")

    def head_fn(face, i, j, w, h):
        if face == "up":
            return hair
        if face == "down":
            return mul(skin, 0.7)
        if face == "south":
            return hair if j < 6 else skin
        if face in ("west", "east"):
            return hair if (j < 3 or i >= w // 2) and j < 6 else mul(skin, 0.9)
        if j < 2:
            return hair
        if j == 4 and i in (1, 6):
            return rgb("#ffffff")
        if j == 4 and i in (2, 5):
            return rgb("#3a4fa0")
        if j == 6 and i in (3, 4):
            return rgb("#8a4a3a")
        return skin

    head.paint(head_fn)
    body.paint(lambda face, i, j, w, h: mul(shirt, 1.0 if j < 11 else 0.8))
    return [head, body], atlas.img


def render_preview(path, atlas, cubes):
    views = ((0, 14), (35, 14), (90, 14), (180, 14))
    width, height, scale, sup = 240, 320, 11, 2
    dummy = mannequin()
    models = [(dummy[0], dummy[1]), (cubes, atlas.img)]
    sheet = Image.new("RGBA", (width * len(views), height))
    for index, (yaw, pitch) in enumerate(views):
        img = Image.new("RGBA", (width * sup, height * sup))
        draw = ImageDraw.Draw(img)
        for y in range(img.height):
            t = y / img.height
            draw.line([(0, y), (img.width, y)], fill=tuple(mix(rgb("#16213a"), rgb("#2d4570"), t)))
        for _, pts, color in quads_of(models, math.radians(yaw), math.radians(pitch)):
            poly = [
                (width * sup / 2 + x * scale * sup, height * sup / 2 - (y - 30) * scale * sup)
                for x, y, _ in pts
            ]
            draw.polygon(poly, fill=color, outline=color)
        sheet.paste(img.resize((width, height), Image.BOX), (width * index, 0))
    sheet.convert("RGB").save(path, optimize=True)


def main():
    for build in (shark_beanie, gold_crown, top_hat, halo, tricorn, winter_hat):
        atlas, cubes, item = build()
        folder = os.path.join(HERE, item["item"])
        save_hat(folder, atlas, cubes, item, "hat")
        render_preview(os.path.join(folder, "preview.png"), atlas, cubes)
        print(item["item"], len(cubes), "cubes", atlas.w, "x", atlas.h)


if __name__ == "__main__":
    main()
