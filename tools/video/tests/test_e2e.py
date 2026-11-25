import json
import shutil
import subprocess

import numpy as np
import pytest

from mako_video import audio, effects
from mako_video.beats import analyze_music, detect_hits
from mako_video.render import render
from mako_video.synth import make_footage, make_music

pytestmark = pytest.mark.skipif(shutil.which("ffmpeg") is None, reason="ffmpeg not installed")

PLAN = """
name: e2e
seed: 4
footage_root: .
music: {file: music.wav, gain_db: -6}
spec_line: "Test PC - 1920x1080 - 12 chunks"
clips:
  - {id: a, src: take1.mp4, in: 0.5, beats: 4, game_audio: 0.5, focus: [[0, 0.4, 0.5, 1.0], [1.5, 0.6, 0.5, 1.15]]}
  - {id: b, src: take2.mp4, in: 1.0, beats: 4, cut: whip, game_audio: 0.5}
  - {id: c, src: take3.mp4, in: 2.0, beats: 4, cut: flash, ramp: auto, game_audio: 0.5}
  - {id: d, src: take1.mp4, in: 4.0, beats: 4, cut: punch}
captions:
  - {text: "who made this?", at: 0, dur: 1.4}
  - {text: "own engine", at: "b+0.2", dur: 1.2}
end_card: {logo: brand/logo/mako-shark-on-dark.png, text: waitlist on discord, url: makoclient.com, dur: 1.0}
"""


@pytest.fixture(scope="module")
def assets(tmp_path_factory):
    folder = tmp_path_factory.mktemp("assets")
    make_music(folder / "music.wav")
    hits = (1.0, 2.5, 4.0, 5.5, 7.0)
    for i, hue in enumerate((0, 90, 200)):
        make_footage(folder / f"take{i + 1}.mp4", 10.0, hits, hue)
    (folder / "plan.yaml").write_text(PLAN, encoding="utf-8")
    return folder


def test_music_analysis_finds_beats_and_drop(assets):
    info = analyze_music(assets / "music.wav")
    assert 110 < info.tempo < 130
    assert len(info.beats) > 20
    assert info.drops and abs(info.drops[0] - 6.0) < 1.0


def test_hit_detection_on_fake_game_audio(assets):
    y = audio.decode(assets / "take1.mp4", 0.0, 10.0, 22050, 1)[:, 0]
    hits = detect_hits(y, 22050)
    for expected in (1.0, 2.5, 4.0, 5.5, 7.0):
        assert any(abs(h - expected) < 0.08 for h in hits)


def test_full_size_render_meets_output_spec(assets, tmp_path):
    out = tmp_path / "out.mp4"
    messages = []
    result = render(assets / "plan.yaml", out, scale=1.0, max_seconds=1.5, use_tts=False, idle=False, log=messages.append)
    probe = json.loads(
        subprocess.run(
            ["ffprobe", "-v", "error", "-select_streams", "v:0", "-show_entries", "stream=width,height,avg_frame_rate,profile,pix_fmt,nb_frames", "-of", "json", str(out)],
            capture_output=True,
            text=True,
        ).stdout
    )["streams"][0]
    assert (probe["width"], probe["height"]) == (1080, 1920)
    assert probe["avg_frame_rate"] == "60/1"
    assert probe["profile"] == "High"
    assert probe["pix_fmt"] == "yuv420p"
    assert int(probe["nb_frames"]) == 90
    frame = subprocess.run(
        ["ffmpeg", "-v", "error", "-i", str(out), "-frames:v", "1", "-f", "rawvideo", "-pix_fmt", "rgb24", "-"],
        capture_output=True,
    ).stdout
    first = np.frombuffer(frame, np.uint8).reshape(1920, 1080, 3)
    assert effects.luma(first) > 100
    assert result["lufs"] is not None and -17.0 < result["lufs"] < -11.0


def test_missing_footage_is_reported(assets, tmp_path):
    from mako_video.plan import PlanError

    (tmp_path / "plan.yaml").write_text(PLAN, encoding="utf-8")
    with pytest.raises(PlanError, match="missing files"):
        render(tmp_path / "plan.yaml", tmp_path / "o.mp4", draft=True, use_tts=False, idle=False, log=lambda m: None)


def test_reference_mode_has_no_music_and_writes_note(assets, tmp_path, monkeypatch):
    peaks = []
    real_mix = audio.mix

    def spy(workdir, music, *rest, **kw):
        peaks.append(float(np.abs(music).max()))
        return real_mix(workdir, music, *rest, **kw)

    monkeypatch.setattr(audio, "mix", spy)
    with_music = tmp_path / "with.mp4"
    reference = tmp_path / "ref.mp4"
    render(assets / "plan.yaml", with_music, draft=True, max_seconds=2.0, use_tts=False, idle=False, log=lambda m: None)
    render(assets / "plan.yaml", reference, draft=True, max_seconds=2.0, use_tts=False, idle=False, music_mode="reference", log=lambda m: None)
    note = reference.with_suffix(".txt").read_text(encoding="utf-8")
    assert "Track: music" in note and "Start in TikTok at:" in note and "BPM:" in note
    text = with_music.with_suffix(".txt").read_text(encoding="utf-8")
    assert "Source:" in text and "Start in TikTok" not in text
    assert peaks[0] > 0.01 and peaks[1] == 0.0


def test_bad_music_mode_is_rejected(assets, tmp_path):
    from mako_video.plan import PlanError

    with pytest.raises(PlanError, match="music mode"):
        render(assets / "plan.yaml", tmp_path / "o.mp4", draft=True, use_tts=False, idle=False, music_mode="loud", log=lambda m: None)
