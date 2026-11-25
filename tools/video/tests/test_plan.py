from pathlib import Path

import pytest

from mako_video import elevenlabs
from mako_video.plan import PlanError, lint_claims, load_plan, parse_plan

BASE = {"clips": [{"id": "a", "src": "a.mp4", "in": 1.0, "beats": 4}]}


def plan_with(**extra):
    return parse_plan({**BASE, **extra})


def test_minimal_plan_defaults():
    plan = plan_with()
    assert plan.fps == 60
    assert plan.clips[0].cut == "hard"
    assert plan.clips[0].focus == [(0.0, 0.5, 0.5, 1.0)]
    assert plan.watermark == "discord.gg/nRaSdfs26F"


def test_clip_needs_length():
    with pytest.raises(PlanError):
        parse_plan({"clips": [{"id": "a", "src": "a.mp4", "in": 1}]})


def test_out_before_in_rejected():
    with pytest.raises(PlanError):
        parse_plan({"clips": [{"id": "a", "src": "a.mp4", "in": 3, "out": 2}]})


def test_unknown_cut_and_duplicate_ids():
    with pytest.raises(PlanError):
        parse_plan({"clips": [{"id": "a", "src": "a", "in": 0, "beats": 1, "cut": "spin"}]})
    with pytest.raises(PlanError):
        parse_plan({"clips": [{"id": "a", "src": "a", "in": 0, "beats": 1}, {"id": "a", "src": "b", "in": 0, "beats": 1}]})


def test_time_reference_forms():
    plan = plan_with(captions=[{"text": "x", "at": "a+0.5"}, {"text": "y", "at": 2}])
    assert plan.captions[0].at.clip == "a" and plan.captions[0].at.offset == 0.5
    assert plan.captions[1].at.clip is None and plan.captions[1].at.offset == 2.0


def test_unknown_clip_reference():
    with pytest.raises(PlanError):
        plan_with(captions=[{"text": "x", "at": "zzz+1"}])


def test_forbidden_claims_flagged():
    plan = plan_with(
        captions=[
            {"text": "the fastest client", "at": 0},
            {"text": "beats every client", "at": 1},
            {"text": "better than Lunar", "at": 2},
        ]
    )
    assert len(lint_claims(plan)) == 3


def test_allowed_claims_pass():
    plan = plan_with(
        captions=[{"text": "own engine. rust. no java.", "at": 0}],
        voice_lines=[{"id": "v", "text": "[laughs] waitlist is on discord", "at": 0}],
    )
    assert lint_claims(plan) == []


def test_fps_number_needs_spec_line():
    plan = plan_with(captions=[{"text": "240fps", "at": 0}])
    assert lint_claims(plan)
    plan = plan_with(captions=[{"text": "240fps", "at": 0}], spec_line="PC: x - 1920x1080 - 12 chunks")
    assert lint_claims(plan) == []


def test_spec_placeholder_blocks_final_render_only():
    plan = plan_with(spec_line="PC: <fill in> - 1920x1080")
    assert lint_claims(plan)
    assert lint_claims(plan, allow_placeholder=True) == []


def test_shipped_plans_load():
    folder = Path(__file__).resolve().parents[1] / "plans"
    files = sorted(folder.glob("*.yaml"))
    assert len(files) >= 3
    for path in files:
        plan = load_plan(path)
        assert lint_claims(plan, allow_placeholder=True) == []
        assert plan.voice["name"] == "mako-teasing"
        assert plan.voice["model"] == "eleven_v3"
        assert plan.end_card["logo"] == "brand/logo/mako-shark-on-dark.png"


def test_alignment_words_skip_audio_tags():
    text = "[laughs] java? seriously"
    starts = [i * 0.1 for i in range(len(text))]
    ends = [s + 0.1 for s in starts]
    words = elevenlabs.words_from_alignment(list(text), starts, ends)
    assert [w[0] for w in words] == ["java?", "seriously"]
    assert words[0][1] == pytest.approx(0.9)


def test_strip_tags_and_forced_words():
    assert elevenlabs.strip_tags("[scoffs] java? [pause] seriously") == "java? seriously"
    items = [{"text": " hi ", "start": 0.1, "end": 0.3}, {"text": " ", "start": 0.3, "end": 0.4}]
    assert elevenlabs.words_from_forced(items) == [("hi", 0.1, 0.3)]


def test_cache_key_is_stable_and_sensitive():
    a = elevenlabs.cache_key("tts", "v1", "m", "hello")
    assert a == elevenlabs.cache_key("tts", "v1", "m", "hello")
    assert a != elevenlabs.cache_key("tts", "v2", "m", "hello")
