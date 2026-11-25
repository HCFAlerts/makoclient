from dataclasses import dataclass, field

import numpy as np

HOP = 512


@dataclass
class MusicInfo:
    beats: np.ndarray
    strengths: np.ndarray
    downbeats: np.ndarray
    drops: list = field(default_factory=list)
    duration: float = 0.0
    tempo: float = 0.0


def beat_grid(bpm, offset, duration):
    step = 60.0 / bpm
    return np.arange(offset, duration, step)


def extend_back(beats):
    if len(beats) < 2:
        return beats
    period = float(np.median(np.diff(beats)))
    count = int(beats[0] // period)
    if count <= 0:
        return beats
    head = beats[0] - period * np.arange(count, 0, -1)
    return np.concatenate([head, beats])


def snap_to_beat(t, beats, tolerance):
    if len(beats) == 0:
        return t
    i = int(np.argmin(np.abs(beats - t)))
    return float(beats[i]) if abs(beats[i] - t) <= tolerance else t


def pick_downbeats(beats, strengths, per_bar=4):
    if len(beats) == 0:
        return np.array([], dtype=int)
    phase = max(range(per_bar), key=lambda p: strengths[p::per_bar].sum() if len(strengths[p::per_bar]) else -1)
    return np.arange(phase, len(beats), per_bar)


def find_drops(rms, rms_rate, beats, window=2.0, min_ratio=1.6, limit=3):
    n = int(window * rms_rate)
    found = []
    for b in beats:
        i = int(b * rms_rate)
        if i - n < 0 or i + n > len(rms):
            continue
        before = rms[i - n : i].mean() + 1e-6
        after = rms[i : i + n].mean()
        ratio = after / before
        if ratio >= min_ratio:
            found.append((ratio, float(b)))
    found.sort(reverse=True)
    picked = []
    for ratio, t in found:
        if all(abs(t - p) > window for p in picked):
            picked.append(t)
        if len(picked) >= limit:
            break
    return sorted(picked)


def analyze_music(path, bpm=None, offset=0.0):
    import librosa

    y, sr = librosa.load(str(path), sr=22050, mono=True)
    duration = len(y) / sr
    env = librosa.onset.onset_strength(y=y, sr=sr, hop_length=HOP)
    if bpm:
        beats = beat_grid(float(bpm), float(offset), duration)
        tempo = float(bpm)
    else:
        tempo_est, frames = librosa.beat.beat_track(onset_envelope=env, sr=sr, hop_length=HOP, units="frames")
        beats = librosa.frames_to_time(frames, sr=sr, hop_length=HOP)
        tempo = float(np.atleast_1d(tempo_est)[0])
    beats = extend_back(beats)
    frame_idx = np.clip((beats * sr / HOP).astype(int), 0, len(env) - 1)
    raw = env[frame_idx] if len(beats) else np.array([])
    top = np.percentile(env, 98) + 1e-9
    strengths = np.clip(raw / top, 0.0, 1.0)
    rms = librosa.feature.rms(y=y, hop_length=HOP)[0]
    kernel = np.ones(8) / 8
    rms = np.convolve(rms, kernel, mode="same")
    drops = find_drops(rms, sr / HOP, beats)
    return MusicInfo(beats, strengths, pick_downbeats(beats, strengths), drops, duration, tempo)


def shift_music(info, start):
    keep = info.beats >= start - 1e-6
    beats = info.beats[keep] - start
    strengths = info.strengths[keep]
    first = int(np.argmax(keep)) if keep.any() else 0
    downs = np.array([i - first for i in info.downbeats if i >= first], dtype=int)
    drops = [d - start for d in info.drops if d >= start]
    return MusicInfo(beats, strengths, downs, drops, max(info.duration - start, 0.0), info.tempo)


def first_beat_at_or_after(info, t):
    for b in info.beats:
        if b >= t - 1e-6:
            return float(b)
    return t


def detect_hits(y, sr, t0=0.0, quiet=0.35):
    import librosa

    if len(y) < sr // 4:
        return []
    onsets = librosa.onset.onset_detect(y=y, sr=sr, hop_length=HOP, units="samples", delta=0.15, backtrack=False)
    if len(onsets) == 0:
        return []
    peaks = np.array([np.abs(y[o : o + int(0.06 * sr)]).max() for o in onsets])
    limit = peaks.max() * quiet
    return [float(t0 + o / sr) for o, p in zip(onsets, peaks) if p >= limit]
