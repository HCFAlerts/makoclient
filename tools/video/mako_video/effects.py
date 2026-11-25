import math

import numpy as np
from PIL import Image

BASE_ZOOM = 1.03


def ease_out_cubic(x):
    x = min(max(x, 0.0), 1.0)
    return 1 - (1 - x) ** 3


def ease_out_back(x, s=1.9):
    x = min(max(x, 0.0), 1.0)
    return 1 + (s + 1) * (x - 1) ** 3 + s * (x - 1) ** 2


def ease_in_out(x):
    x = min(max(x, 0.0), 1.0)
    return x * x * (3 - 2 * x)


def focus_at(keys, t):
    if t <= keys[0][0] or len(keys) == 1:
        return keys[0][1:]
    for a, b in zip(keys, keys[1:]):
        if t <= b[0]:
            k = ease_in_out((t - a[0]) / max(b[0] - a[0], 1e-6))
            return tuple(a[i] + (b[i] - a[i]) * k for i in (1, 2, 3))
    return keys[-1][1:]


def warp(src, out_w, out_h, focus, zoom, dx=0.0, dy=0.0, rot=0.0):
    sh, sw = src.shape[:2]
    win_h = min(sh, sw * out_h / out_w)
    win_w = win_h * out_w / out_h
    z = max(zoom, 1.0)
    ww, wh = win_w / z, win_h / z
    cx = focus[0] * sw + dx * wh / out_h
    cy = focus[1] * sh + dy * wh / out_h
    cx = min(max(cx, ww / 2), sw - ww / 2)
    cy = min(max(cy, wh / 2), sh - wh / 2)
    s = wh / out_h
    c, n = math.cos(math.radians(rot)), math.sin(math.radians(rot))
    a, b = s * c, -s * n
    d, e = s * n, s * c
    ox, oy = out_w / 2, out_h / 2
    cc = cx - a * ox - b * oy
    ff = cy - d * ox - e * oy
    img = Image.fromarray(src)
    return img.transform((out_w, out_h), Image.AFFINE, (a, b, cc, d, e, ff), resample=Image.BILINEAR)


def horizontal_blur(arr, px, direction):
    if px < 2:
        return arr
    k = int(min(px, 40))
    steps = np.linspace(0, k, 7).astype(int)
    acc = np.zeros(arr.shape, np.uint16)
    for s in steps:
        acc += np.roll(arr, s * direction, axis=1)
    return (acc // len(steps)).astype(np.uint8)


def whip(arr, strength, direction):
    return horizontal_blur(arr, int(arr.shape[1] * 0.09 * strength), direction)


def flash(arr, amount):
    if amount <= 0:
        return arr
    return (arr.astype(np.float32) * (1 - amount) + 255 * amount).astype(np.uint8)


def chroma(arr, px):
    px = int(px)
    if px < 1:
        return arr
    out = arr.copy()
    out[:, px:, 0] = arr[:, :-px, 0]
    out[:, :-px, 2] = arr[:, px:, 2]
    return out


def motion_blur(cur, prev, weight):
    if prev is None or weight <= 0:
        return cur
    return (cur.astype(np.float32) * (1 - weight) + prev.astype(np.float32) * weight).astype(np.uint8)


def build_grade(contrast=1.08, gain=(1.0, 1.0, 1.02), lift=(0.0, 0.0, 0.008), gamma=1.0):
    x = np.arange(256) / 255.0
    luts = []
    for c in range(3):
        y = ((x - 0.5) * contrast + 0.5) * gain[c] + lift[c]
        y = np.clip(y, 0, 1) ** (1 / gamma)
        luts.append((y * 255 + 0.5).astype(np.uint8))
    return np.stack(luts, axis=1)


def apply_grade(arr, lut, saturation=1.1):
    out = np.empty_like(arr)
    for c in range(3):
        out[..., c] = lut[:, c][arr[..., c]]
    if abs(saturation - 1.0) > 0.01:
        grey = out.mean(axis=2, keepdims=True, dtype=np.float32)
        out = np.clip(grey + (out.astype(np.float32) - grey) * saturation, 0, 255).astype(np.uint8)
    return out


def grain_pool(w, h, rng, count=10, sigma=4.0):
    return [rng.normal(0, sigma, (h, w, 1)).astype(np.int8) for _ in range(count)]


def apply_grain(arr, noise):
    return np.clip(arr.astype(np.int16) + noise, 0, 255).astype(np.uint8)


def luma(arr):
    return float((arr[..., 0] * 0.2126 + arr[..., 1] * 0.7152 + arr[..., 2] * 0.0722).mean())


def brighten_first_frame(arr, target=118.0):
    cur = luma(arr)
    if cur >= target:
        return arr
    gamma = min(max(math.log(max(target, 1) / 255) / math.log(max(cur, 1) / 255), 0.4), 1.0)
    lut = ((np.arange(256) / 255.0) ** gamma * 255).astype(np.uint8)
    return lut[arr]
