import json
import math
import subprocess
from dataclasses import dataclass

import numpy as np

NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)


@dataclass
class Probe:
    width: int
    height: int
    fps: float
    duration: float


def probe(path):
    out = subprocess.run(
        ["ffprobe", "-v", "error", "-select_streams", "v:0", "-show_entries", "stream=width,height,avg_frame_rate:format=duration", "-of", "json", str(path)],
        capture_output=True,
        text=True,
        creationflags=NO_WINDOW,
    )
    if out.returncode != 0:
        raise RuntimeError(f"cannot read {path}")
    data = json.loads(out.stdout)
    stream = data["streams"][0]
    num, _, den = stream["avg_frame_rate"].partition("/")
    fps = float(num) / float(den or 1) if float(den or 1) else 0.0
    return Probe(int(stream["width"]), int(stream["height"]), fps, float(data["format"].get("duration", 0)))


class FrameReader:
    def __init__(self, path, info, start, seconds, fps):
        self.w, self.h, self.fps = info.width, info.height, fps
        self.size = self.w * self.h * 3
        count = int(math.ceil(seconds * fps)) + 4
        cmd = [
            "ffmpeg", "-v", "error", "-ss", f"{start:.4f}", "-i", str(path),
            "-vf", f"fps={fps}", "-frames:v", str(count), "-f", "rawvideo", "-pix_fmt", "rgb24", "-",
        ]
        self.proc = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, creationflags=NO_WINDOW, bufsize=self.size * 2)
        self.index = -1
        self.cur = None
        self.prev = None

    def _advance(self):
        raw = self.proc.stdout.read(self.size)
        if len(raw) < self.size:
            return False
        self.prev, self.cur = self.cur, np.frombuffer(raw, np.uint8).reshape(self.h, self.w, 3)
        self.index += 1
        return True

    def frame(self, i):
        while self.index < i:
            if not self._advance():
                break
        return self.cur

    def sample(self, pos, blend=True):
        base = int(math.floor(pos))
        frac = pos - base
        a = self.frame(base)
        if a is None:
            return None
        if not blend or frac < 0.08:
            return a
        b = self.frame(base + 1)
        if self.index != base + 1 or self.prev is None:
            return a if self.index == base else b
        a = self.prev
        mixed = a.astype(np.float32) * (1 - frac) + b.astype(np.float32) * frac
        return mixed.astype(np.uint8)

    def close(self):
        try:
            self.proc.stdout.close()
        except OSError:
            pass
        self.proc.kill()
        self.proc.wait()
