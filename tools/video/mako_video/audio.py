import json
import re
import subprocess
from pathlib import Path

import numpy as np
import soundfile as sf

SR = 48000
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)


def run(cmd, **kw):
    return subprocess.run(cmd, creationflags=NO_WINDOW, **kw)


def decode(path, start=0.0, dur=None, sr=SR, channels=2):
    cmd = ["ffmpeg", "-v", "error", "-ss", f"{start:.4f}", "-i", str(path)]
    if dur is not None:
        cmd += ["-t", f"{dur:.4f}"]
    cmd += ["-vn", "-f", "f32le", "-ac", str(channels), "-ar", str(sr), "-"]
    out = run(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    if out.returncode != 0 or not out.stdout:
        return np.zeros((0, channels), np.float32)
    return np.frombuffer(out.stdout, np.float32).reshape(-1, channels)


def db(x):
    return 10 ** (x / 20.0)


def place(track, signal, at, gain=1.0, sr=SR):
    i = int(round(at * sr))
    if i >= len(track) or len(signal) == 0:
        return
    if i < 0:
        signal = signal[-i:]
        i = 0
    n = min(len(signal), len(track) - i)
    track[i : i + n] += signal[:n] * gain


def music_track(path, start, seconds, gain_db, fade_out=0.6, sr=SR):
    y = decode(path, start, seconds, sr)
    track = np.zeros((int(seconds * sr), 2), np.float32)
    place(track, y, 0.0, db(gain_db))
    n = int(fade_out * sr)
    if n and len(track) > n:
        track[-n:] *= np.linspace(1, 0, n)[:, None] ** 1.5
    return track


def game_track(timeline, plan, root, seconds, sr=SR):
    track = np.zeros((int(seconds * sr), 2), np.float32)
    for item in timeline.clips:
        gain = item.clip.game_audio
        if gain <= 0:
            continue
        span = float(item.offsets[-1] + (item.offsets[-1] - item.offsets[-2] if len(item.offsets) > 1 else 0.0))
        y = decode(Path(root) / item.clip.src, item.clip.start, span + 0.3, sr)
        if len(y) == 0:
            continue
        n = int(item.frames / timeline.fps * sr)
        t = np.arange(n) / sr
        src_idx = np.interp(t, np.arange(item.frames) / timeline.fps, item.offsets) * sr
        src_idx = np.clip(src_idx, 0, len(y) - 2)
        lo = src_idx.astype(int)
        frac = (src_idx - lo)[:, None]
        sig = y[lo] * (1 - frac) + y[lo + 1] * frac
        place(track, sig.astype(np.float32), item.f0 / timeline.fps, gain)
    return track


def write_wav(path, data, sr=SR):
    sf.write(str(path), np.clip(data, -1.0, 1.0), sr, subtype="FLOAT")


def mix(workdir, music, voice, sfx, game, has_voice, target_lufs=-14.0):
    workdir = Path(workdir)
    paths = {}
    for name, data in (("music", music), ("voice", voice), ("sfx", sfx), ("game", game)):
        paths[name] = workdir / f"{name}.wav"
        write_wav(paths[name], data)
    inputs = []
    for name in ("music", "voice", "sfx", "game"):
        inputs += ["-i", str(paths[name])]
    if has_voice:
        graph = (
            "[1:a]asplit=2[vsc][vmix];"
            "[0:a][vsc]sidechaincompress=threshold=0.03:ratio=9:attack=15:release=380:makeup=1[duck];"
            "[duck][vmix][2:a][3:a]amix=inputs=4:normalize=0:duration=longest,acompressor=threshold=0.1:ratio=3:attack=5:release=90:makeup=1.5,alimiter=limit=0.85:level=false[mix]"
        )
    else:
        graph = "[0:a][1:a][2:a][3:a]amix=inputs=4:normalize=0:duration=longest,acompressor=threshold=0.1:ratio=3:attack=5:release=90:makeup=1.5,alimiter=limit=0.85:level=false[mix]"
    pre = workdir / "premix.wav"
    result = run(
        ["ffmpeg", "-v", "error", "-y", *inputs, "-filter_complex", graph, "-map", "[mix]", "-ar", str(SR), str(pre)],
        capture_output=True,
        text=True,
    )
    if result.returncode != 0:
        raise RuntimeError("audio mix failed: " + result.stderr[-400:])
    final = workdir / "final.wav"
    return normalise(pre, final, target_lufs)


def parse_loudnorm(stderr):
    blocks = re.findall(r"\{[^{}]*\}", stderr)
    return json.loads(blocks[-1]) if blocks else None


def normalise(src, dst, target=-14.0, true_peak=-1.5, lra=11.0):
    base = f"loudnorm=I={target}:TP={true_peak}:LRA={lra}"
    first = run(
        ["ffmpeg", "-hide_banner", "-nostats", "-i", str(src), "-af", base + ":print_format=json", "-f", "null", "-"],
        capture_output=True,
        text=True,
    )
    stats = parse_loudnorm(first.stderr)
    if stats and stats.get("input_i") not in ("-inf", None):
        filt = (
            f"{base}:measured_I={stats['input_i']}:measured_TP={stats['input_tp']}:"
            f"measured_LRA={stats['input_lra']}:measured_thresh={stats['input_thresh']}:"
            f"offset={stats['target_offset']}:linear=true"
        )
    else:
        filt = base
    second = run(
        ["ffmpeg", "-v", "error", "-y", "-i", str(src), "-af", filt + ",aresample=48000", "-ar", str(SR), str(dst)],
        capture_output=True,
        text=True,
    )
    if second.returncode != 0:
        raise RuntimeError("loudnorm failed: " + second.stderr[-400:])
    got = measure_lufs(dst)
    base = measure_lufs(src)
    gain = (target - base) if base is not None else 0.0
    for _ in range(4):
        if got is None or abs(got - target) <= 0.5:
            break
        third = run(
            ["ffmpeg", "-v", "error", "-y", "-i", str(src), "-af", f"volume={gain:.2f}dB,alimiter=limit=0.84:level=false", "-ar", str(SR), str(dst)],
            capture_output=True,
            text=True,
        )
        if third.returncode != 0:
            raise RuntimeError("loudness gain failed: " + third.stderr[-400:])
        got = measure_lufs(dst)
        if got is not None:
            gain += target - got
    return dst


def measure_lufs(path):
    out = run(
        ["ffmpeg", "-hide_banner", "-nostats", "-i", str(path), "-af", "loudnorm=I=-14:print_format=json", "-f", "null", "-"],
        capture_output=True,
        text=True,
    )
    stats = parse_loudnorm(out.stderr)
    return float(stats["input_i"]) if stats else None
