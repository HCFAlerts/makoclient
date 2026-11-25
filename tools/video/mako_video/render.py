import json
import subprocess
import tempfile
from pathlib import Path

import numpy as np
from PIL import Image

from . import audio, effects, elevenlabs
from .elevenlabs import strip_tags
from .beats import analyze_music, detect_hits, first_beat_at_or_after, shift_music
from .captions import ACCENT, CaptionRenderer, EndCard, SpecLine, Watermark, find_font, parse_color, spread_words
from .footage import FrameReader, probe
from .plan import PlanError, lint_claims, load_plan
from .timeline import build_timeline, punch_zoom, resolve_time, shake_offset

CACHE_DIR = Path(__file__).resolve().parents[1] / ".cache"
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
IDLE_PRIORITY = 0x40
REF_W, REF_H = 1080, 1920


def set_idle_priority():
    try:
        import ctypes

        ctypes.windll.kernel32.SetPriorityClass(ctypes.windll.kernel32.GetCurrentProcess(), IDLE_PRIORITY)
    except (AttributeError, OSError):
        pass


def resolve_path(root, plan, value):
    p = Path(value)
    if p.is_absolute():
        return p
    for base in (root, plan.path.parent):
        if (base / p).exists():
            return base / p
    return root / p


def missing_footage(plan, root):
    missing = []
    for clip in plan.clips:
        path = resolve_path(root, plan, clip.src)
        if not path.exists():
            missing.append((clip.id, str(path)))
    music = plan.music.get("file")
    if music and not resolve_path(root, plan, music).exists():
        missing.append(("music", str(resolve_path(root, plan, music))))
    return missing


def estimate_voice_duration(text):
    return max(0.6, len(text) / 14.0)


def decode_voice(path):
    return audio.decode(path, 0.0, None, audio.SR, 2)


def build_captions(plan, timeline, voice_words, renderer, log):
    phrases = []
    for cap in plan.captions:
        t0 = resolve_time(cap.at, timeline)
        words = cap.text.split()
        if cap.voice and cap.voice in voice_words:
            line_start, aligned = voice_words[cap.voice]
            if len(aligned) == len(words):
                timed = [(w, line_start + a[1], line_start + a[2]) for w, a in zip(words, aligned)]
            else:
                begin = line_start + (aligned[0][1] if aligned else 0.0)
                end = line_start + aligned[-1][2] if aligned else begin + estimate_voice_duration(cap.text)
                timed = spread_words(cap.text, begin, end - begin)
        else:
            dur = cap.dur if cap.dur else max(0.5, 0.32 * len(words))
            timed = spread_words(cap.text, t0, dur)
        phrases.append(renderer.phrase(cap.text, timed, cap.style, cap.y, cap.size, parse_color(cap.color, ACCENT)))
    return phrases


def prepare_voice(plan, timeline, seconds, cache_dir, use_tts, log):
    track = np.zeros((int(seconds * audio.SR), 2), np.float32)
    words = {}
    if not plan.voice_lines:
        return track, words, False
    key = elevenlabs.load_key() if use_tts else None
    voice_id = elevenlabs.load_voice_id(plan.voice) if key else None
    if voice_id:
        log(f"voice: {plan.voice.get('name') or elevenlabs.load_voices()[0]} ({voice_id})")
    if not use_tts:
        log("voice-over skipped (--no-tts); captions use estimated timing")
    elif key is None:
        log(f"voice-over skipped: no key at {elevenlabs.KEY_FILE}; captions use estimated timing")
    for line in plan.voice_lines:
        at = resolve_time(line.at, timeline)
        if key and voice_id:
            path, meta, fresh = elevenlabs.speak(line.text, voice_id, key, cache_dir, plan.voice.get("model", elevenlabs.DEFAULT_MODEL))
            data = decode_voice(path)
            audio.place(track, data, at, audio.db(float(plan.voice.get("gain_db", 0.0))))
            rel = [(w, s, e) for w, s, e in meta["words"]]
            words[line.id] = (at, rel)
            log(f"voice '{line.id}': {len(data) / audio.SR:.2f}s, {meta['chars']} chars{' (generated)' if fresh else ' (cached)'}")
        else:
            clean = strip_tags(line.text)
            dur = estimate_voice_duration(clean)
            rel = [(w, s - at, e - at) for w, s, e in spread_words(clean, at, dur)]
            words[line.id] = (at, rel)
    return track, words, bool(key and voice_id)


def prepare_sfx(plan, timeline, seconds, cache_dir, use_tts, log):
    track = np.zeros((int(seconds * audio.SR), 2), np.float32)
    if not plan.sfx:
        return track
    key = elevenlabs.load_key() if use_tts else None
    if key is None:
        log("sound effects skipped (no ElevenLabs key or --no-tts)")
        return track
    for s in plan.sfx:
        path, fresh = elevenlabs.sound_effect(s.prompt, s.dur, key, cache_dir)
        audio.place(track, audio.decode(path), resolve_time(s.at, timeline), audio.db(s.gain_db))
        log(f"sfx '{s.prompt[:30]}': {'generated' if fresh else 'cached'}")
    return track


def clip_hits(plan, root, log):
    hits = {}
    for clip in plan.clips:
        if clip.shake is False:
            continue
        path = resolve_path(root, plan, clip.src)
        if not path.exists():
            continue
        span = (clip.end - clip.start) if clip.end else 12.0
        y = audio.decode(path, clip.start, span, 22050, 1)
        if len(y):
            hits[clip.id] = detect_hits(y[:, 0], 22050, clip.start)
    return hits


def format_offset(seconds):
    minutes, rest = divmod(seconds, 60)
    return f"{int(minutes)}:{rest:04.1f}"


def write_music_note(out, mode, plan, music_path, music_start, tempo):
    title = str(plan.music.get("title") or music_path.stem)
    lines = [f"Track: {title}"]
    if mode == "reference":
        lines.append(f"Start in TikTok at: {format_offset(music_start)} ({music_start:.2f} s into the track)")
        lines.append(f"BPM: {tempo:.1f}")
        lines.append("Music: none in this file. Add the track in the TikTok app.")
    else:
        lines.append(f"Source: {plan.music.get('source') or 'not recorded'}")
        lines.append(f"Start in track: {music_start:.2f} s")
        lines.append(f"BPM: {tempo:.1f}")
    note = Path(out).with_suffix(".txt")
    note.write_text("\n".join(lines) + "\n", encoding="utf-8")
    return note


def render(plan_path, out, draft=False, scale=None, max_seconds=None, use_tts=True, root=None, cache_dir=None, idle=True, music_mode=None, log=print):
    plan = load_plan(plan_path)
    music_mode = music_mode or plan.music.get("mode", "with")
    if music_mode not in ("with", "reference"):
        raise PlanError(f"music mode must be 'with' or 'reference', not {music_mode!r}")
    if music_mode == "reference" and not plan.music.get("file"):
        raise PlanError("reference mode needs music.file (the local reference track)")
    problems = lint_claims(plan, allow_placeholder=draft)
    if problems:
        raise PlanError("claim check failed:\n  " + "\n  ".join(problems))
    root = Path(root) if root else (plan.path.parent / plan.footage_root).resolve()
    missing = missing_footage(plan, root)
    if missing:
        raise PlanError("missing files:\n  " + "\n  ".join(f"{i}: {p}" for i, p in missing))
    if idle:
        set_idle_priority()
    cache_dir = Path(cache_dir) if cache_dir else CACHE_DIR
    scale = scale if scale else (0.5 if draft else 1.0)
    w, h = int(round(REF_W * scale / 2) * 2), int(round(REF_H * scale / 2) * 2)
    k = w / REF_W
    fps = plan.fps
    rng = np.random.default_rng(plan.seed)

    info = None
    music_start = 0.0
    music_path = None
    if plan.music.get("file"):
        music_path = resolve_path(root, plan, plan.music["file"])
        full = analyze_music(music_path, plan.music.get("bpm"), float(plan.music.get("offset", 0.0)))
        music_start = float(plan.music.get("start", 0.0))
        if plan.music.get("start_on_beat", True):
            music_start = first_beat_at_or_after(full, music_start)
        info = shift_music(full, music_start)
        log(f"music: {full.tempo:.1f} bpm, {len(info.beats)} beats, drops at {[round(d, 2) for d in info.drops]}")

    hits = clip_hits(plan, root, log)
    timeline = build_timeline(plan, info, rng, hits)
    total = timeline.total
    if max_seconds:
        total = min(total, int(max_seconds * fps))
    seconds = total / fps
    log(f"timeline: {len(timeline.clips)} clips, {seconds:.2f}s, {len(timeline.punches)} punches, {len(timeline.shakes)} shakes")

    cache_dir.mkdir(parents=True, exist_ok=True)
    voice, voice_words, has_voice = prepare_voice(plan, timeline, seconds, cache_dir, use_tts, log)
    sfx = prepare_sfx(plan, timeline, seconds, cache_dir, use_tts, log)
    if music_path and music_mode == "with":
        music = audio.music_track(music_path, music_start, seconds, float(plan.music.get("gain_db", -8.0)))
    else:
        music = np.zeros((int(seconds * audio.SR), 2), np.float32)
    game = audio.game_track(timeline, plan, root, seconds)

    font = find_font(plan.grade.get("font") or plan.voice.get("font"))
    renderer = CaptionRenderer(w, h, font)
    phrases = build_captions(plan, timeline, voice_words, renderer, log)
    watermark = Watermark(plan.watermark, w, h, font)
    spec = SpecLine(plan.spec_line, w, h, font)
    end_card = EndCard(plan.end_card, w, h, font, seconds) if plan.end_card else None

    grade = plan.grade
    lut = effects.build_grade(contrast=float(grade.get("contrast", 1.08)))
    saturation = float(grade.get("saturation", 1.12))
    grain = effects.grain_pool(w, h, rng, sigma=float(grade.get("grain", 3.5))) if float(grade.get("grain", 3.5)) > 0 else None

    out = Path(out)
    out.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as work:
        work = Path(work)
        silent = work / "video.mp4"
        preset = ["-preset", "ultrafast", "-crf", "22"] if draft else ["-preset", "slow", "-crf", "15", "-maxrate", "28M", "-bufsize", "56M"]
        enc = subprocess.Popen(
            [
                "ffmpeg", "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{w}x{h}", "-r", str(fps), "-i", "-",
                "-c:v", "libx264", "-profile:v", "high", *preset, "-g", str(fps * 2), "-bf", "2",
                "-vf", "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p",
                "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709", "-movflags", "+faststart", str(silent),
            ],
            stdin=subprocess.PIPE,
            creationflags=NO_WINDOW,
        )
        render_frames(timeline, plan, root, enc, total, w, h, k, fps, lut, saturation, grain, phrases, renderer, watermark, spec, end_card, log)
        enc.stdin.close()
        if enc.wait() != 0:
            raise RuntimeError("video encode failed")
        final = audio.mix(work, music, voice, sfx, game, has_voice)
        done = subprocess.run(
            ["ffmpeg", "-v", "error", "-y", "-i", str(silent), "-i", str(final), "-map", "0:v", "-map", "1:a", "-c:v", "copy", "-c:a", "aac", "-b:a", "256k", "-shortest", "-movflags", "+faststart", str(out)],
            capture_output=True,
            text=True,
            creationflags=NO_WINDOW,
        )
        if done.returncode != 0:
            raise RuntimeError("mux failed: " + done.stderr[-300:])
    lufs = audio.measure_lufs(out)
    if music_path:
        note = write_music_note(out, music_mode, plan, music_path, music_start, info.tempo)
        log(f"music note: {note}")
    log(f"done: {out} ({seconds:.2f}s, loudness {lufs} LUFS)")
    return {"seconds": seconds, "frames": total, "lufs": lufs, "size": [w, h]}


def render_frames(timeline, plan, root, enc, total, w, h, k, fps, lut, saturation, grain, phrases, renderer, watermark, spec, end_card, log):
    reader = None
    current = -1
    prev_out = None
    last_src = None
    for f in range(total):
        while current + 1 < len(timeline.clips) and timeline.clips[current + 1].f0 <= f:
            current += 1
            if reader:
                reader.close()
            item = timeline.clips[current]
            path = resolve_path(root, plan, item.clip.src)
            reader = FrameReader(path, probe(path), item.clip.start, float(item.offsets[-1]) + 1.0, fps)
        item = timeline.clips[current]
        lf = f - item.f0
        t = f / fps
        src = reader.sample(float(item.offsets[lf]) * fps)
        if src is None:
            src = last_src
        last_src = src
        focus_x, focus_y, focus_zoom = effects.focus_at(item.clip.focus, lf / fps)
        dx, dy, rot = shake_offset(timeline.shakes, f, fps)
        dx, dy = dx * k, dy * k
        kind, side = item.fx_in
        left = item.frames - 1 - lf
        blur_px = 0.0
        flash_amt = 0.0
        if kind == "whip" and lf < 4:
            e = effects.ease_in_out(lf / 4)
            dx += side * (1 - e) * 240 * k
            blur_px = 1 - e
        out_kind, out_side = item.fx_out
        if out_kind == "whip" and left < 3:
            dx += -out_side * (3 - left) * 90 * k
            blur_px = max(blur_px, (3 - left) / 3)
        if kind == "flash" and lf < 5:
            flash_amt = 0.8 * (1 - lf / 5) ** 2
        pz = punch_zoom(timeline.punches, f, fps)
        frame = effects.warp(src, w, h, (focus_x, focus_y), effects.BASE_ZOOM * focus_zoom * pz, dx, dy, rot)
        arr = np.asarray(frame)
        chroma_px = 0.0
        for d in timeline.drop_frames:
            if 0 <= f - d < 12:
                chroma_px = max(chroma_px, 14 * k * (1 - (f - d) / 12))
                flash_amt = max(flash_amt, 0.4 * (1 - (f - d) / 6) if f - d < 6 else 0.0)
        if blur_px > 0:
            arr = effects.whip(arr, blur_px, side if kind == "whip" and lf < 4 else out_side)
        if chroma_px >= 1:
            arr = effects.chroma(arr, chroma_px)
        speed = (item.offsets[min(lf + 1, len(item.offsets) - 1)] - item.offsets[lf]) * fps if lf + 1 < len(item.offsets) else 1.0
        mb = 0.35 if speed > 1.6 else (0.22 if pz > 1.04 else 0.0)
        raw = arr
        arr = effects.motion_blur(arr, prev_out, mb)
        prev_out = raw
        arr = effects.flash(arr, flash_amt)
        arr = effects.apply_grade(arr, lut, saturation)
        if grain:
            arr = effects.apply_grain(arr, grain[f % len(grain)])
        if end_card:
            d = end_card.darken(t)
            if d > 0:
                arr = (arr.astype(np.float32) * (1 - d)).astype(np.uint8)
        if f == 0:
            arr = effects.brighten_first_frame(arr)
        img = Image.fromarray(arr)
        spec.draw(img)
        for ph in phrases:
            if end_card and t >= end_card.start:
                break
            renderer.draw(img, ph, t, instant_first=True)
        if end_card:
            end_card.draw(img, t)
        watermark.draw(img, t)
        enc.stdin.write(img.tobytes())
        if f % 120 == 0:
            log(f"  frame {f}/{total}")
    if reader:
        reader.close()
