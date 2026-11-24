import subprocess
from pathlib import Path

import numpy as np
import soundfile as sf

SR = 44100


def _thump(length, f0=160.0, f1=45.0, decay=9.0):
    t = np.arange(int(length * SR)) / SR
    phase = 2 * np.pi * (f1 * t + (f0 - f1) * (1 - np.exp(-t * 30)) / 30)
    return np.sin(phase) * np.exp(-t * decay)


def _noise_burst(length, decay, rng):
    t = np.arange(int(length * SR)) / SR
    return rng.normal(0, 1, len(t)) * np.exp(-t * decay)


def _add(buf, at, sig, gain=1.0):
    i = int(at * SR)
    if i >= len(buf):
        return
    n = min(len(sig), len(buf) - i)
    buf[i : i + n] += sig[:n] * gain


def make_music(path, bpm=120.0, seconds=16.0, drop_at=6.0, offset=0.0):
    rng = np.random.default_rng(3)
    buf = np.zeros(int(seconds * SR))
    step = 60.0 / bpm
    kick = _thump(0.35)
    hat = _noise_burst(0.05, 70, rng)
    snare = _noise_burst(0.16, 22, rng)
    n = 0
    t = offset
    while t < seconds:
        loud = t >= drop_at - 1e-6
        _add(buf, t, kick, 0.9 if loud else 0.25)
        if loud:
            _add(buf, t + step / 2, hat, 0.25)
            if n % 2 == 1:
                _add(buf, t, snare, 0.5)
            note = [55.0, 55.0, 65.4, 49.0][(n // 2) % 4]
            tt = np.arange(int(step * SR)) / SR
            _add(buf, t, np.sin(2 * np.pi * note * tt) * np.exp(-tt * 2.5), 0.4)
            _add(buf, t, np.sin(2 * np.pi * note * 4 * tt) * np.exp(-tt * 4), 0.12)
        n += 1
        t += step
    peak = np.abs(buf).max()
    sf.write(str(path), (buf / peak * 0.9).astype(np.float32), SR)
    return Path(path)


def make_footage(path, seconds=12.0, hit_times=(), hue=0, work=None):
    path = Path(path)
    rng = np.random.default_rng(int(hue) + 11)
    buf = rng.normal(0, 0.01, int(seconds * SR))
    thump = _thump(0.3, 220, 60, 12)
    for t in hit_times:
        _add(buf, t, thump, 0.9)
        _add(buf, t, _noise_burst(0.05, 80, rng), 0.5)
    wav = path.with_suffix(".wav")
    sf.write(str(wav), buf.astype(np.float32), SR)
    cmd = [
        "ffmpeg", "-v", "error", "-y", "-f", "lavfi", "-i", f"testsrc2=size=1920x1080:rate=60:duration={seconds}",
        "-i", str(wav), "-vf", f"hue=h={hue}", "-c:v", "libx264", "-preset", "ultrafast", "-crf", "20", "-pix_fmt", "yuv420p",
        "-c:a", "aac", "-shortest", str(path),
    ]
    subprocess.run(cmd, check=True)
    wav.unlink()
    return path


def make_test_assets(folder):
    folder = Path(folder)
    folder.mkdir(parents=True, exist_ok=True)
    make_music(folder / "music.wav")
    hits = (1.0, 2.5, 4.0, 5.5, 7.0)
    for i, hue in enumerate((0, 90, 200)):
        make_footage(folder / f"take{i + 1}.mp4", 10.0, hits, hue)
    return folder
