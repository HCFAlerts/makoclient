import math
from dataclasses import dataclass
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont

from .effects import ease_out_back, ease_out_cubic

REPO = Path(__file__).resolve().parents[3]
FONT_CANDIDATES = [
    REPO / "crates" / "mako-render" / "assets" / "fonts" / "Poppins-SemiBold.ttf",
    Path("C:/Windows/Fonts/arialbd.ttf"),
    Path("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf"),
]
WHITE = (255, 255, 255)
ACCENT = (90, 162, 255)
SAFE_LEFT, SAFE_RIGHT, SAFE_TOP, SAFE_BOTTOM = 64 / 1080, 1 - 150 / 1080, 0.12, 0.74


def find_font(custom=None):
    for cand in ([Path(custom)] if custom else []) + FONT_CANDIDATES:
        if cand.exists():
            return str(cand)
    raise FileNotFoundError("no bold font found; set 'font' in the plan")


def parse_color(value, default):
    if value is None:
        return default
    if isinstance(value, (list, tuple)):
        return tuple(int(v) for v in value)
    value = str(value).lstrip("#")
    return tuple(int(value[i : i + 2], 16) for i in (0, 2, 4))


def text_sprite(text, font_path, size, color=WHITE, stroke=None, shadow=True):
    font = ImageFont.truetype(font_path, max(int(size), 8))
    stroke = max(2, int(size * 0.07)) if stroke is None else stroke
    pad = stroke * 2 + (int(size * 0.12) if shadow else 0) + 6
    box = font.getbbox(text, stroke_width=stroke)
    w, h = box[2] - box[0] + pad * 2, box[3] - box[1] + pad * 2
    layer = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    pos = (pad - box[0], pad - box[1])
    if shadow:
        sh = Image.new("RGBA", (w, h), (0, 0, 0, 0))
        ImageDraw.Draw(sh).text((pos[0], pos[1] + size * 0.07), text, font=font, fill=(0, 0, 0, 170), stroke_width=stroke, stroke_fill=(0, 0, 0, 170))
        layer = Image.alpha_composite(layer, sh.filter(ImageFilter.GaussianBlur(max(size * 0.03, 1))))
    ImageDraw.Draw(layer).text(pos, text, font=font, fill=(*color, 255), stroke_width=stroke, stroke_fill=(6, 10, 20, 255))
    return layer


def blit(img, sprite, cx, cy, scale=1.0, alpha=1.0):
    if alpha <= 0 or scale <= 0:
        return
    if abs(scale - 1.0) > 0.005:
        sprite = sprite.resize((max(1, int(sprite.width * scale)), max(1, int(sprite.height * scale))), Image.BICUBIC)
    if alpha < 0.999:
        sprite = sprite.copy()
        sprite.putalpha(sprite.getchannel("A").point(lambda a: int(a * alpha)))
    img.paste(sprite, (int(cx - sprite.width / 2), int(cy - sprite.height / 2)), sprite)


@dataclass
class Phrase:
    words: list
    start: float
    end: float
    style: str
    y: float
    size: int
    color: tuple


def spread_words(text, start, dur):
    words = text.split()
    weights = [max(len(w), 2) + (2 if w[-1] in ".,?!" else 0) for w in words]
    total = sum(weights)
    out, t = [], start
    for w, wt in zip(words, weights):
        d = dur * wt / total
        out.append((w, t, t + d))
        t += d
    return out


def auto_size(text, k):
    n = len(text)
    base = 168 if n <= 10 else 140 if n <= 20 else 112 if n <= 34 else 92
    return int(base * k)


class CaptionRenderer:
    def __init__(self, w, h, font_path, accent=ACCENT):
        self.w, self.h, self.k = w, h, w / 1080
        self.font = font_path
        self.accent = accent
        self.cache = {}

    def sprite(self, word, size, color):
        key = (word, size, color)
        if key not in self.cache:
            self.cache[key] = text_sprite(word, self.font, size, color)
        return self.cache[key]

    def phrase(self, text, words, style, y, size, color):
        size = int(size * self.k) if size else auto_size(text, self.k)
        return Phrase(words, words[0][1], words[-1][2], style, y, size, color)

    def layout(self, ph):
        width = (SAFE_RIGHT - SAFE_LEFT) * self.w * 0.96
        size = ph.size
        gap = size * 0.28
        while True:
            lines, line, cur = [], [], 0
            for i, (word, _, _) in enumerate(ph.words):
                sp = self.sprite(word, size, WHITE)
                inner = sp.width * 0.9
                if line and cur + inner + gap > width:
                    lines.append(line)
                    line, cur = [], 0
                line.append((i, inner))
                cur += inner + gap
            lines.append(line)
            if len(lines) <= 3 or size < 40 * self.k:
                break
            size = int(size * 0.88)
        cx = (SAFE_LEFT + SAFE_RIGHT) / 2 * self.w
        lh = size * 1.25
        cy = min(max(ph.y, SAFE_TOP + 0.05), SAFE_BOTTOM - 0.05) * self.h
        top = cy - lh * (len(lines) - 1) / 2
        pos = {}
        for li, line in enumerate(lines):
            total = sum(w for _, w in line) + gap * (len(line) - 1)
            x = cx - total / 2
            for i, w in line:
                pos[i] = (x + w / 2, top + li * lh)
                x += w + gap
        return size, pos

    def draw(self, img, ph, t, instant_first=False):
        if t < ph.start or t > ph.end + 0.5:
            return
        if not hasattr(ph, "_layout"):
            ph._layout = self.layout(ph)
        size, pos = ph._layout
        fade = 1.0 if t <= ph.end + 0.35 else max(0.0, 1 - (t - ph.end - 0.35) / 0.15)
        shown = [i for i, (_, s, _) in enumerate(ph.words) if s <= t]
        if not shown:
            return
        current = shown[-1]
        for i in shown if ph.style != "single" else [current]:
            word, s, _ = ph.words[i]
            age = t - s + (0.3 if instant_first and i == 0 and ph.start == 0 else 0.0)
            scale = 0.55 + 0.45 * ease_out_back(age / 0.2)
            alpha = min(age / 0.05, 1.0) * fade
            color = ph.color if i == current else WHITE
            sp = self.sprite(word, size if ph.style != "single" else int(size * 1.25), color)
            x, y = pos[i] if ph.style != "single" else ((SAFE_LEFT + SAFE_RIGHT) / 2 * self.w, ph.y * self.h)
            blit(img, sp, x, y, scale, alpha)


class Watermark:
    def __init__(self, text, w, h, font_path):
        self.w, self.h = w, h
        self.sprite = text_sprite(text, font_path, 34 * w / 1080, WHITE, shadow=True) if text else None

    def draw(self, img, t):
        if self.sprite is None:
            return
        x = self.w * (0.5 + 0.34 * math.sin(t * 0.83))
        y = self.h * (0.5 + 0.36 * math.sin(t * 0.57 + 1.1))
        blit(img, self.sprite, x, y, 1.0, 0.42)


class SpecLine:
    def __init__(self, text, w, h, font_path):
        self.w, self.h = w, h
        self.k = w / 1080
        self.sprites = [text_sprite(line, font_path, 30 * self.k, WHITE) for line in text.split(chr(10)) if line.strip()] if text else []

    def draw(self, img):
        for i, sprite in enumerate(self.sprites):
            blit(img, sprite, (SAFE_LEFT + SAFE_RIGHT) / 2 * self.w, self.h * 0.145 + i * 42 * self.k, 1.0, 0.9)


class EndCard:
    def __init__(self, cfg, w, h, font_path, total_seconds):
        self.w, self.h = w, h
        self.dur = float(cfg.get("dur", 1.6))
        self.start = float(cfg["at"]) if cfg.get("at") is not None else total_seconds - self.dur
        k = w / 1080
        logo = None
        if cfg.get("logo"):
            src = Path(cfg["logo"])
            if not src.is_absolute():
                src = REPO / src
            logo = Image.open(src).convert("RGBA")
            width = int(w * float(cfg.get("logo_width", 0.52)))
            logo = logo.resize((width, max(1, int(logo.height * width / logo.width))), Image.LANCZOS)
        self.logo = logo
        self.title = text_sprite(cfg.get("text", "waitlist on discord"), font_path, 88 * k, WHITE) if cfg.get("text", "waitlist on discord") else None
        self.url = text_sprite(cfg["url"], font_path, 54 * k, ACCENT) if cfg.get("url") else None

    def darken(self, t):
        return 0.72 * ease_out_cubic((t - self.start) / 0.25) if t >= self.start else 0.0

    def draw(self, img, t):
        if t < self.start:
            return
        age = t - self.start
        if self.logo is not None:
            blit(img, self.logo, self.w / 2, self.h * 0.34, 0.6 + 0.4 * ease_out_back((age - 0.1) / 0.35), min(max(age - 0.1, 0) / 0.1, 1.0))
        if self.title is not None:
            blit(img, self.title, self.w / 2, self.h * 0.54 + (1 - ease_out_cubic((age - 0.35) / 0.3)) * 40, 1.0, min(max(age - 0.35, 0) / 0.15, 1.0))
        if self.url is not None:
            blit(img, self.url, self.w / 2, self.h * 0.61, 1.0, min(max(age - 0.6, 0) / 0.2, 1.0))
