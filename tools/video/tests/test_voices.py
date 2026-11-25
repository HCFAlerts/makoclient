import numpy as np
import pytest
from PIL import Image

from mako_video import elevenlabs
from mako_video.captions import Watermark, find_font

SAVED = {
    "mako-teasing": "riRbOoiF5kcxDG8ybBRi",
    "italian-guy": "goqPoCxaecvXUsEvWaLB",
    "swedish-guy": "iIB5uzlE0lfHAy00qYDI",
    "swedish-girl": "5QcZLOb0ZVo6IIvGYd4N",
}


def test_saved_voices_table():
    default, table = elevenlabs.load_voices()
    assert default == "mako-teasing"
    assert table == SAVED


def test_voice_name_resolves_and_defaults(monkeypatch):
    monkeypatch.delenv("MAKO_VOICE_ID", raising=False)
    assert elevenlabs.load_voice_id({}) == SAVED["mako-teasing"]
    assert elevenlabs.load_voice_id({"name": "swedish-girl"}) == SAVED["swedish-girl"]
    assert elevenlabs.load_voice_id({"voice_id": "abc"}) == "abc"
    assert elevenlabs.voice_by_name(SAVED["italian-guy"]) == SAVED["italian-guy"]


def test_unknown_voice_name_lists_saved_voices():
    with pytest.raises(elevenlabs.ElevenLabsError, match="mako-teasing"):
        elevenlabs.voice_by_name("nobody")


def test_watermark_draws_one_copy_per_frame():
    w, h = 540, 960
    mark = Watermark("discord.gg/nRaSdfs26F", w, h, find_font(None))
    seen = set()
    for i in range(0, 600, 7):
        img = Image.new("RGB", (w, h), (0, 0, 0))
        mark.draw(img, i / 60)
        lit = np.argwhere(np.asarray(img).max(axis=2) > 0)
        assert len(lit)
        rows = lit[:, 0]
        assert rows.max() - rows.min() < mark.sprite.height + 4
        seen.add(int(rows.min() // 120))
    assert len(seen) >= 4
