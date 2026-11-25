import argparse
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from mako_video.plan import PlanError, lint_claims, load_plan
from mako_video.render import missing_footage, render


def main():
    parser = argparse.ArgumentParser(description="Render a Mako teaser from an edit plan")
    parser.add_argument("plan", type=Path)
    parser.add_argument("-o", "--out", type=Path)
    parser.add_argument("--root", type=Path, help="folder holding footage and music (default: footage_root of the plan)")
    parser.add_argument("--draft", action="store_true", help="half size, fast encode, placeholders allowed")
    parser.add_argument("--scale", type=float, help="render scale, 1.0 = 1080x1920")
    parser.add_argument("--max-seconds", type=float)
    parser.add_argument("--no-tts", action="store_true", help="never call ElevenLabs")
    parser.add_argument("--music-mode", choices=("with", "reference"), help="with: mix the track in (YouTube). reference: no music in the file, cuts still follow the track (TikTok)")
    parser.add_argument("--check", action="store_true", help="only list missing footage and claim problems")
    parser.add_argument("--normal-priority", action="store_true", help="do not lower the process priority")
    args = parser.parse_args()
    try:
        if args.check:
            plan = load_plan(args.plan)
            root = args.root or (plan.path.parent / plan.footage_root).resolve()
            for clip_id, path in missing_footage(plan, root):
                print(f"missing {clip_id}: {path}")
            for problem in lint_claims(plan, allow_placeholder=True):
                print(f"claim: {problem}")
            return
        out = args.out or Path("target") / "video" / (Path(args.plan).stem + ".mp4")
        render(args.plan, out, draft=args.draft, scale=args.scale, max_seconds=args.max_seconds, use_tts=not args.no_tts, root=args.root, idle=not args.normal_priority, music_mode=args.music_mode)
    except PlanError as exc:
        sys.exit(f"error: {exc}")


if __name__ == "__main__":
    main()
