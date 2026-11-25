import argparse
import shutil
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from mako_video import elevenlabs
from mako_video.render import CACHE_DIR

DEFAULT_TEXT = "[scoffs] still on java? seriously. [laughs] mako has its own engine, written in rust. no java at all, no joke."


def main():
    parser = argparse.ArgumentParser(description="Render one short preview line per saved ElevenLabs voice")
    parser.add_argument("--list", action="store_true", help="list the saved voices from voices.yaml and exit (no API call)")
    parser.add_argument("--list-account", action="store_true", help="list all voices of the ElevenLabs account (one API call, no credits)")
    parser.add_argument("--voices", help="comma separated saved voice names or ids (default: the default voice)")
    parser.add_argument("--text", default=DEFAULT_TEXT, help="preview line, about 100 characters")
    parser.add_argument("--out", type=Path, default=Path("target") / "voice-samples")
    parser.add_argument("--model", default=elevenlabs.DEFAULT_MODEL)
    parser.add_argument("--dry-run", action="store_true", help="print the credit estimate and stop")
    args = parser.parse_args()

    default, table = elevenlabs.load_voices()
    if args.list:
        for name, voice_id in table.items():
            print(f"{voice_id}  {name}{'  (default)' if name == default else ''}")
        return
    key = elevenlabs.load_key()
    if key is None and not args.dry_run:
        sys.exit(f"no ElevenLabs key at {elevenlabs.KEY_FILE}")
    try:
        if args.list_account:
            for voice_id, name, category in elevenlabs.list_voices(key):
                print(f"{voice_id}  {name}  [{category}]")
            return
        wanted = [v.strip() for v in (args.voices or default).split(",") if v.strip()]
        chosen = [(want, elevenlabs.voice_by_name(want)) for want in wanted]
        cached = sum(1 for _, voice_id in chosen if elevenlabs.tts_cache_path(CACHE_DIR, args.text, voice_id, args.model).exists())
        cost = len(args.text) * (len(chosen) - cached)
        print(f"{len(args.text)} characters per voice, {len(chosen)} voice(s), {cached} cached: about {cost} credits will be used")
        if args.dry_run:
            return
        args.out.mkdir(parents=True, exist_ok=True)
        for name, voice_id in chosen:
            path, _, fresh = elevenlabs.speak(args.text, voice_id, key, CACHE_DIR, args.model)
            safe = "".join(c if c.isalnum() or c == "-" else "-" for c in name).strip("-") or "voice"
            target = args.out / f"{safe}.mp3"
            shutil.copyfile(path, target)
            print(f"{'generated' if fresh else 'cached   '} {target}")
    except elevenlabs.ElevenLabsError as exc:
        sys.exit(f"error: {exc}")


if __name__ == "__main__":
    main()
