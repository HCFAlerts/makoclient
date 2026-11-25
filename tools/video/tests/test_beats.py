import numpy as np
import pytest

from mako_video.beats import MusicInfo, beat_grid, extend_back, find_drops, pick_downbeats, shift_music, snap_to_beat
from mako_video.plan import parse_plan
from mako_video.timeline import build_timeline, punch_zoom, resolve_time, shake_offset, speed_curve


def info_120(seconds=20.0):
    beats = beat_grid(120, 0.0, seconds)
    strengths = np.where(np.arange(len(beats)) % 4 == 0, 1.0, 0.3)
    return MusicInfo(beats, strengths, np.arange(0, len(beats), 4), [], seconds, 120.0)


def make_plan(clips, **extra):
    return parse_plan({"clips": clips, **extra})


def four_clips():
    return make_plan([{"id": c, "src": "x", "in": 0, "beats": 4} for c in "abcd"])


def test_grid_and_snap():
    grid = beat_grid(120, 0.25, 3.0)
    assert grid[0] == 0.25 and grid[1] == pytest.approx(0.75)
    assert snap_to_beat(0.8, grid, 0.1) == pytest.approx(0.75)
    assert snap_to_beat(1.0, grid, 0.05) == 1.0


def test_extend_back_fills_quiet_intro():
    out = extend_back(np.array([2.0, 2.5, 3.0]))
    assert out[0] == pytest.approx(0.0) and len(out) == 7


def test_downbeats_follow_strongest_phase():
    strengths = np.array([0.2, 1.0, 0.2, 0.3, 0.2, 1.0, 0.2, 0.3])
    assert list(pick_downbeats(np.arange(8) * 0.5, strengths)) == [1, 5]


def test_drop_found_where_energy_jumps():
    rms = np.concatenate([np.full(80, 0.1), np.full(80, 0.8)])
    drops = find_drops(rms, 10, np.arange(0, 16, 0.5))
    assert drops and drops[0] == pytest.approx(8.0)


def test_shift_music_moves_grid_and_drops():
    info = info_120()
    info.drops = [6.0]
    moved = shift_music(info, 1.0)
    assert moved.beats[0] == pytest.approx(0.0)
    assert moved.drops == [5.0]


def test_cuts_land_on_beats_within_jitter():
    tl = build_timeline(four_clips(), info_120(), np.random.default_rng(1))
    for item in tl.clips[:-1]:
        assert abs(item.f1 - round(item.f1 / 120) * 120) <= 2
    assert tl.clips[0].f0 == 0
    assert tl.clips[-1].f1 == 480


def test_timeline_is_deterministic_per_seed_and_varies_across_seeds():
    plan = four_clips()
    a = [i.f1 for i in build_timeline(plan, info_120(), np.random.default_rng(5)).clips]
    b = [i.f1 for i in build_timeline(plan, info_120(), np.random.default_rng(5)).clips]
    assert a == b
    seen = {tuple(i.f1 for i in build_timeline(plan, info_120(), np.random.default_rng(s)).clips) for s in range(12)}
    assert len(seen) > 1


def test_dur_clips_snap_to_nearby_beat():
    plan = make_plan([{"id": "a", "src": "x", "in": 0, "dur": 1.02}, {"id": "b", "src": "x", "in": 0, "dur": 1.0}])
    tl = build_timeline(plan, info_120(), np.random.default_rng(2))
    assert abs(tl.clips[0].f1 - 60) <= 2


def test_no_music_uses_plain_durations():
    plan = make_plan([{"id": "a", "src": "x", "in": 0, "dur": 1.0}, {"id": "b", "src": "x", "in": 0, "dur": 0.5}])
    tl = build_timeline(plan, None, np.random.default_rng(1))
    assert tl.total == 90 and tl.punches


def test_speed_ramp_keeps_in_out_points():
    offsets = speed_curve(120, 60, [(0.0, 1.0), (0.4, 0.3), (0.7, 0.3), (1.0, 2.0)], span=3.0)
    step = np.diff(offsets)
    assert offsets[0] == 0.0
    assert np.all(step > 0)
    assert step.min() < step.max() * 0.4
    assert offsets[-1] + step[-1] == pytest.approx(3.0, rel=0.02)


def test_auto_ramp_slows_before_drop():
    info = info_120()
    info.drops = [2.0]
    plan = make_plan([{"id": "a", "src": "x", "in": 0, "beats": 8, "ramp": "auto"}])
    tl = build_timeline(plan, info, np.random.default_rng(1))
    speeds = np.diff(tl.clips[0].offsets) * 60
    assert speeds.min() < 0.6 and speeds.max() > 1.5


def test_marks_become_shakes_at_source_time():
    plan = make_plan([{"id": "a", "src": "x", "in": 10.0, "beats": 4, "marks": [11.0]}])
    tl = build_timeline(plan, info_120(), np.random.default_rng(1))
    assert len(tl.shakes) == 1 and abs(tl.shakes[0].frame - 60) <= 1
    assert shake_offset(tl.shakes, tl.shakes[0].frame + 20, 60) != (0.0, 0.0, 0.0)


def test_shake_disabled_and_punch_decay():
    plan = make_plan([{"id": "a", "src": "x", "in": 10.0, "beats": 4, "marks": [11.0], "shake": False}])
    tl = build_timeline(plan, info_120(), np.random.default_rng(1))
    assert tl.shakes == []
    first = tl.punches[0].frame
    assert punch_zoom(tl.punches, first, 60) > 1.03
    assert punch_zoom(tl.punches, first + 20, 60) < punch_zoom(tl.punches, first, 60)


def test_reference_resolution():
    plan = make_plan(
        [{"id": "a", "src": "x", "in": 0, "beats": 4}, {"id": "b", "src": "x", "in": 0, "beats": 4}],
        captions=[{"text": "t", "at": "b+0.5"}],
    )
    tl = build_timeline(plan, info_120(), np.random.default_rng(1))
    assert resolve_time(plan.captions[0].at, tl) == pytest.approx(tl.clips[1].f0 / 60 + 0.5)
