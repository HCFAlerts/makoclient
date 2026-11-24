import argparse
import shutil
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from mako_video import elevenlabs
from mako_video.render import CACHE_DIR

DEFAULT_TEXT = "[scoffs] still on java? seriously. [laughs] own engine. rust. no java."


def main():
    parser = argparse.ArgumentParser(description="List ElevenLabs voices and render one short line with chosen voices")
    parser.add_argument("--list", action="store_true", help="list available voices and exit")
    parser.add_argument("--voices", help="comma separated voice ids or names (case-insensitive)")
    parser.add_argument("--text", default=DEFAULT_TEXT)
    parser.add_argument("--out", type=Path, default=Path("target") / "voice-samples")
    parser.add_argument("--model", default=elevenlabs.DEFAULT_MODEL)
    parser.add_argument("--dry-run", action="store_true", help="print the character cost and stop")
    args = parser.parse_args()

    key = elevenlabs.load_key()
    if key is None:
        sys.exit(f"no ElevenLabs key at {elevenlabs.KEY_FILE}")
    try:
        voices = elevenlabs.list_voices(key)
        if args.list or not args.voices:
            for voice_id, name, category in voices:
                print(f"{voice_id}  {name}  [{category}]")
            return
        wanted = [v.strip() for v in args.voices.split(",") if v.strip()]
        chosen = []
        for want in wanted:
            match = next((v for v in voices if v[0] == want or v[1].lower() == want.lower()), None)
            if match is None:
                sys.exit(f"voice not found: {want}")
            chosen.append(match)
        cached = 0
        for voice_id, _, _ in chosen:
            if elevenlabs.tts_cache_path(CACHE_DIR, args.text, voice_id, args.model).exists():
                cached += 1
        cost = len(args.text) * (len(chosen) - cached)
        print(f"{len(args.text)} characters per voice, {len(chosen)} voices, {cached} cached: about {cost} credits will be used")
        if args.dry_run:
            return
        args.out.mkdir(parents=True, exist_ok=True)
        for voice_id, name, _ in chosen:
            path, _, fresh = elevenlabs.speak(args.text, voice_id, key, CACHE_DIR, args.model)
            safe = "".join(c if c.isalnum() else "-" for c in name).strip("-") or "voice"
            target = args.out / f"{safe}-{voice_id[:6]}.mp3"
            shutil.copyfile(path, target)
            print(f"{'generated' if fresh else 'cached   '} {target}")
    except elevenlabs.ElevenLabsError as exc:
        sys.exit(f"error: {exc}")


if __name__ == "__main__":
    main()
