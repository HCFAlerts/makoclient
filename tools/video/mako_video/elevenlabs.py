import base64
import hashlib
import json
import re
from pathlib import Path

API = "https://api.elevenlabs.io"
KEY_FILE = Path.home() / ".config" / "mako" / "elevenlabs-key"
VOICES_FILE = Path(__file__).resolve().parents[1] / "voices.yaml"
DEFAULT_MODEL = "eleven_v3"
OUTPUT_FORMAT = "mp3_44100_128"
DEFAULT_SETTINGS = {"stability": 0.5, "similarity_boost": 0.8}
TAG = re.compile(r"\[[^\]]*\]")


class ElevenLabsError(RuntimeError):
    pass


def load_key():
    try:
        return KEY_FILE.read_text(encoding="utf-8").strip() or None
    except OSError:
        return None


def load_voices(path=VOICES_FILE):
    import yaml

    data = yaml.safe_load(Path(path).read_text(encoding="utf-8")) or {}
    return str(data.get("default", "")), {str(k): str(v) for k, v in (data.get("voices") or {}).items()}


def voice_by_name(name, path=VOICES_FILE):
    default, table = load_voices(path)
    name = name or default
    if name in table:
        return table[name]
    if name in table.values():
        return name
    raise ElevenLabsError(f"unknown voice '{name}'; saved voices: {', '.join(table)}")


def load_voice_id(plan_voice):
    import os

    for candidate in (plan_voice.get("voice_id"), os.environ.get("MAKO_VOICE_ID")):
        if candidate:
            return str(candidate)
    return voice_by_name(plan_voice.get("name"))


def cache_key(*parts):
    return hashlib.sha256("\x1f".join(str(p) for p in parts).encode("utf-8")).hexdigest()[:32]


def strip_tags(text):
    return re.sub(r"\s+", " ", TAG.sub(" ", text)).strip()


def words_from_alignment(characters, starts, ends):
    words = []
    current = ""
    begin = None
    last_end = 0.0
    depth = 0
    for ch, s, e in zip(characters, starts, ends):
        if ch == "[":
            depth += 1
            continue
        if ch == "]":
            depth = max(depth - 1, 0)
            continue
        if depth:
            continue
        if ch.isspace():
            if current:
                words.append((current, begin, last_end))
                current, begin = "", None
            continue
        if begin is None:
            begin = s
        current += ch
        last_end = e
    if current:
        words.append((current, begin, last_end))
    return words


def words_from_forced(items):
    return [(w["text"].strip(), float(w["start"]), float(w["end"])) for w in items if w["text"].strip()]


def _post(path, key, payload=None, params=None, files=None, data=None):
    import requests

    try:
        response = requests.post(
            API + path,
            headers={"xi-api-key": key},
            params=params,
            json=payload,
            files=files,
            data=data,
            timeout=180,
        )
    except requests.RequestException as exc:
        raise ElevenLabsError(f"network error: {type(exc).__name__}") from None
    if response.status_code != 200:
        raise ElevenLabsError(f"ElevenLabs answered HTTP {response.status_code}")
    return response


def _get(path, key):
    import requests

    try:
        response = requests.get(API + path, headers={"xi-api-key": key}, timeout=60)
    except requests.RequestException as exc:
        raise ElevenLabsError(f"network error: {type(exc).__name__}") from None
    if response.status_code != 200:
        raise ElevenLabsError(f"ElevenLabs answered HTTP {response.status_code}")
    return response


def list_voices(key):
    data = _get("/v1/voices", key).json()
    return [(v["voice_id"], v.get("name", ""), v.get("category", "")) for v in data.get("voices", [])]


def tts_cache_path(cache_dir, text, voice_id, model=DEFAULT_MODEL, settings=None):
    settings = settings or DEFAULT_SETTINGS
    name = cache_key("tts", voice_id, model, text, json.dumps(settings, sort_keys=True))
    return Path(cache_dir) / f"tts-{name}.mp3"


def speak(text, voice_id, key, cache_dir, model=DEFAULT_MODEL, settings=None):
    settings = settings or DEFAULT_SETTINGS
    audio_path = tts_cache_path(cache_dir, text, voice_id, model, settings)
    name = audio_path.stem[4:]
    meta_path = Path(cache_dir) / f"tts-{name}.json"
    if audio_path.exists() and meta_path.exists():
        return audio_path, json.loads(meta_path.read_text(encoding="utf-8")), False
    body = {"text": text, "model_id": model, "voice_settings": settings}
    params = {"output_format": OUTPUT_FORMAT}
    audio_bytes = None
    words = []
    try:
        data = _post(f"/v1/text-to-speech/{voice_id}/with-timestamps", key, body, params).json()
        align = data.get("alignment") or data.get("normalized_alignment") or {}
        words = words_from_alignment(
            align.get("characters", []),
            align.get("character_start_times_seconds", []),
            align.get("character_end_times_seconds", []),
        )
        audio_bytes = base64.b64decode(data["audio_base64"])
    except (ElevenLabsError, KeyError):
        audio_bytes = None
    if audio_bytes is None:
        audio_bytes = _post(f"/v1/text-to-speech/{voice_id}", key, body, params).content
    if not words:
        words = forced_alignment(audio_bytes, strip_tags(text), key)
    Path(cache_dir).mkdir(parents=True, exist_ok=True)
    audio_path.write_bytes(audio_bytes)
    meta = {"words": words, "chars": len(text)}
    meta_path.write_text(json.dumps(meta), encoding="utf-8")
    return audio_path, meta, True


def forced_alignment(audio_bytes, text, key):
    response = _post("/v1/forced-alignment", key, files={"file": ("voice.mp3", audio_bytes, "audio/mpeg")}, data={"text": text})
    return words_from_forced(response.json().get("words", []))


def sound_effect(prompt, duration, key, cache_dir):
    name = cache_key("sfx", prompt, round(duration, 2))
    path = Path(cache_dir) / f"sfx-{name}.mp3"
    if path.exists():
        return path, False
    response = _post(
        "/v1/sound-generation",
        key,
        {"text": prompt, "duration_seconds": max(0.5, min(float(duration), 22.0)), "prompt_influence": 0.4},
        {"output_format": OUTPUT_FORMAT},
    )
    Path(cache_dir).mkdir(parents=True, exist_ok=True)
    path.write_bytes(response.content)
    return path, True
