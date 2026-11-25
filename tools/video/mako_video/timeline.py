from dataclasses import dataclass, field

import numpy as np

PRESET_RAMPS = {
    "burst": [(0.0, 1.0), (0.25, 0.4), (0.55, 0.4), (0.75, 2.4), (1.0, 1.2)],
    "slowmo": [(0.0, 0.5), (1.0, 0.5)],
    "push": [(0.0, 0.6), (0.6, 0.6), (1.0, 2.0)],
}
JITTER_FRAMES = [-2, -1, -1, 0, 0, 0, 1]
EASE_POWERS = [2.0, 2.5, 3.0, 4.0]


@dataclass
class Punch:
    frame: int
    amp: float
    tau: float
    power: float


@dataclass
class Shake:
    frame: int
    amp: float
    tau: float
    rot: float
    seed: float


@dataclass
class Scheduled:
    clip: object
    f0: int
    f1: int
    offsets: np.ndarray
    fx_in: tuple = ("hard", 1)
    fx_out: tuple = ("hard", 1)
    shake_frames: list = field(default_factory=list)

    @property
    def frames(self):
        return self.f1 - self.f0


@dataclass
class Timeline:
    clips: list
    total: int
    fps: int
    punches: list
    shakes: list
    drop_frames: list


def smoothstep(x):
    x = np.clip(x, 0.0, 1.0)
    return x * x * (3 - 2 * x)


def speed_curve(frames, fps, ramp, span=None):
    u = (np.arange(frames) + 0.5) / frames
    if ramp is None:
        speed = np.ones(frames)
    else:
        keys = list(ramp)
        if keys[0][0] > 0:
            keys.insert(0, (0.0, keys[0][1]))
        if keys[-1][0] < 1:
            keys.append((1.0, keys[-1][1]))
        speed = np.empty(frames)
        pos = np.array([k[0] for k in keys])
        val = np.array([k[1] for k in keys])
        idx = np.clip(np.searchsorted(pos, u, side="right") - 1, 0, len(keys) - 2)
        span_u = np.maximum(pos[idx + 1] - pos[idx], 1e-9)
        blend = smoothstep((u - pos[idx]) / span_u)
        speed = val[idx] + (val[idx + 1] - val[idx]) * blend
    offsets = np.concatenate([[0.0], np.cumsum(speed / fps)])[:frames]
    total = offsets[-1] + speed[-1] / fps
    if span is not None and total > 0:
        offsets = offsets * (span / total)
    return offsets


def drop_ramp(position):
    p = float(np.clip(position, 0.3, 0.85))
    return [(0.0, 1.0), (p * 0.55, 0.4), (p, 0.4), (min(p + 0.12, 0.98), 2.2), (1.0, 1.2)]


def resolve_ramp(clip, drop_fraction):
    if clip.ramp == "auto":
        return drop_ramp(drop_fraction) if drop_fraction is not None else None
    if isinstance(clip.ramp, str):
        return PRESET_RAMPS[clip.ramp]
    return clip.ramp


def period_of(beats):
    return float(np.median(np.diff(beats))) if len(beats) > 1 else 0.5


def beat_time(beats, i, period):
    if i < len(beats):
        return float(beats[i])
    return float(beats[-1] + (i - len(beats) + 1) * period) if len(beats) else i * period


def src_to_local_frame(offsets, src_rel):
    return int(np.clip(np.searchsorted(offsets, src_rel), 0, len(offsets) - 1))


def build_timeline(plan, info, rng, hits=None):
    fps = plan.fps
    hits = hits or {}
    beats = info.beats if info is not None else np.array([])
    period = period_of(beats)
    tol = period * 0.25
    idx = 0
    cursor = 0
    bounds = []
    for n, clip in enumerate(plan.clips):
        last = n == len(plan.clips) - 1
        if clip.beats is not None and len(beats):
            idx += clip.beats
            target = beat_time(beats, idx, period)
        else:
            if clip.dur is not None:
                length = clip.dur
            else:
                length = (clip.end - clip.start) / (clip.speed or 1.0)
            target = cursor / fps + length
            if len(beats):
                near = int(np.argmin(np.abs(beats - target)))
                if abs(beats[near] - target) <= tol:
                    target = float(beats[near])
                    idx = near
        end = int(round(target * fps))
        if not last and len(beats):
            end += int(rng.choice(JITTER_FRAMES))
        end = max(end, cursor + 6)
        bounds.append((cursor, end))
        cursor = end
    total = cursor

    drop_frames = [int(round(d * fps)) for d in (info.drops if info is not None else []) if d * fps < total]
    scheduled = []
    for (f0, f1), clip in zip(bounds, plan.clips):
        frames = f1 - f0
        drop_fraction = None
        for d in drop_frames:
            if f0 < d < f1:
                drop_fraction = (d - f0) / frames
        ramp = resolve_ramp(clip, drop_fraction)
        if clip.end is not None:
            span = clip.end - clip.start
        elif clip.speed:
            span = clip.speed * frames / fps
        else:
            span = None
        if clip.speed and ramp is None and clip.end is None:
            offsets = np.arange(frames) * clip.speed / fps
        else:
            offsets = speed_curve(frames, fps, ramp, span)
        scheduled.append(Scheduled(clip, f0, f1, offsets))

    side = 1
    for i, item in enumerate(scheduled):
        kind = item.clip.cut
        if kind.startswith("whip"):
            side = 1 if kind == "whip_right" else -1 if kind == "whip_left" else -side
            item.fx_in = ("whip", side)
            if i > 0:
                scheduled[i - 1].fx_out = ("whip", side)
        elif kind in ("flash", "punch"):
            item.fx_in = (kind, 1)

    shakes = []
    for item in scheduled:
        clip = item.clip
        if clip.shake is False:
            continue
        times = list(clip.marks) + list(hits.get(clip.id, []))
        seen = []
        for t in sorted(times):
            rel = t - clip.start
            if rel < 0 or rel > item.offsets[-1] + 0.05:
                continue
            local = src_to_local_frame(item.offsets, rel)
            frame = item.f0 + local
            if any(abs(frame - s) < 4 for s in seen):
                continue
            seen.append(frame)
            item.shake_frames.append(local)
            shakes.append(
                Shake(
                    frame=frame,
                    amp=float(rng.uniform(10, 22)),
                    tau=float(rng.uniform(0.16, 0.28)),
                    rot=float(rng.uniform(-0.6, 0.6)),
                    seed=float(rng.uniform(0, 100)),
                )
            )

    punches = []
    starts = {s.f0 for s in scheduled}
    if info is not None:
        downs = set(int(d) for d in info.downbeats)
        for i, b in enumerate(beats):
            f = int(round(b * fps))
            if f >= total:
                break
            if f in starts:
                continue
            s = float(info.strengths[i])
            if s >= 0.55 or (i in downs and s >= 0.3):
                f -= int(rng.choice([0, 0, 1]))
                punches.append(Punch(max(f, 0), (0.03 + 0.06 * s) * float(rng.uniform(0.85, 1.15)), float(rng.uniform(0.10, 0.20)), float(rng.choice(EASE_POWERS))))
    for item in scheduled:
        if item.clip.punch:
            strong = item.fx_in[0] == "punch"
            amp = 0.09 if strong else 0.05
            punches.append(Punch(item.f0, amp * float(rng.uniform(0.85, 1.15)), float(rng.uniform(0.12, 0.2)), float(rng.choice(EASE_POWERS))))
    punches.sort(key=lambda p: p.frame)
    return Timeline(scheduled, total, fps, punches, sorted(shakes, key=lambda s: s.frame), drop_frames)


def resolve_time(ref, timeline):
    if ref.clip is None:
        return ref.offset
    for item in timeline.clips:
        if item.clip.id == ref.clip:
            return item.f0 / timeline.fps + ref.offset
    raise KeyError(ref.clip)


def punch_zoom(punches, frame, fps):
    z = 0.0
    for p in punches:
        dt = (frame - p.frame) / fps
        if dt < 0 or dt > p.tau * 1.5:
            continue
        x = min(dt / p.tau, 1.0)
        z = max(z, p.amp * (1 - x) ** p.power)
    return 1.0 + z


def shake_offset(shakes, frame, fps):
    dx = dy = rot = 0.0
    for s in shakes:
        dt = (frame - s.frame) / fps
        if dt < 0 or dt > s.tau * 4:
            continue
        env = np.exp(-dt / s.tau)
        dx += s.amp * env * np.sin(dt * 71 + s.seed)
        dy += s.amp * env * 0.8 * np.sin(dt * 59 + s.seed * 1.7)
        rot += s.rot * env * np.sin(dt * 47 + s.seed * 0.6)
    return dx, dy, rot
