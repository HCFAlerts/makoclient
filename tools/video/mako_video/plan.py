import re
from dataclasses import dataclass, field
from pathlib import Path

import yaml

FORBIDDEN_CLAIMS = [
    (r"\bfastest\b", "unproven speed claim"),
    (r"#\s*1\b|\bnumber\s*one\b|\bno\.?\s*1\b", "ranking claim"),
    (r"beats?\s+(every|all|any)", "unproven comparison"),
    (r"\b(lunar|badlion|feather|optifine|labymod)\b", "competitor name"),
    (r"never\s+steal|cannot\s+steal|can.t\s+steal", "unproven sandbox claim"),
    (r"signed\s+installer", "no code-signing certificate yet"),
]
FPS_NUMBER = re.compile(r"\d+\s*fps", re.I)
CUT_KINDS = {"hard", "flash", "whip", "whip_left", "whip_right", "punch"}


class PlanError(ValueError):
    pass


@dataclass
class Ref:
    clip: str | None
    offset: float

    @staticmethod
    def parse(value):
        if isinstance(value, (int, float)):
            return Ref(None, float(value))
        match = re.fullmatch(r"\s*([A-Za-z_][\w-]*)\s*([+-]\s*\d+(?:\.\d+)?)?\s*", str(value))
        if not match:
            raise PlanError(f"bad time reference: {value!r}")
        return Ref(match.group(1), float(match.group(2).replace(" ", "")) if match.group(2) else 0.0)


@dataclass
class Clip:
    id: str
    src: str
    start: float
    end: float | None = None
    beats: int | None = None
    dur: float | None = None
    focus: list = field(default_factory=lambda: [(0.0, 0.5, 0.5, 1.0)])
    speed: float | None = None
    ramp: object = None
    cut: str = "hard"
    punch: bool = True
    shake: object = "auto"
    marks: list = field(default_factory=list)
    game_audio: float = 0.0


@dataclass
class Caption:
    text: str
    at: Ref
    dur: float | None = None
    voice: str | None = None
    style: str = "pop"
    y: float = 0.42
    color: str | None = None
    size: int | None = None


@dataclass
class VoiceLine:
    id: str
    text: str
    at: Ref


@dataclass
class Sfx:
    prompt: str
    at: Ref
    dur: float = 1.0
    gain_db: float = -6.0
    id: str | None = None


@dataclass
class Plan:
    name: str
    path: Path
    fps: int = 60
    seed: int = 1
    music: dict = field(default_factory=dict)
    beats: dict = field(default_factory=dict)
    clips: list = field(default_factory=list)
    captions: list = field(default_factory=list)
    voice: dict = field(default_factory=dict)
    voice_lines: list = field(default_factory=list)
    sfx: list = field(default_factory=list)
    watermark: str = "discord.gg/nRaSdfs26F"
    spec_line: str | None = None
    grade: dict = field(default_factory=dict)
    end_card: dict | None = None
    footage_root: Path = Path(".")


def _focus(raw):
    if raw is None:
        return [(0.0, 0.5, 0.5, 1.0)]
    if isinstance(raw, dict):
        raw = [raw]
    out = []
    for item in raw:
        if isinstance(item, dict):
            out.append((float(item.get("t", 0)), float(item.get("x", 0.5)), float(item.get("y", 0.5)), float(item.get("zoom", 1.0))))
        else:
            vals = [float(v) for v in item]
            out.append(tuple(vals + [1.0] * (4 - len(vals))) if len(vals) < 4 else tuple(vals[:4]))
    return sorted(out)


def _ramp(raw):
    if raw is None or isinstance(raw, str):
        return raw
    keys = sorted((float(a), float(b)) for a, b in raw)
    if any(s <= 0 for _, s in keys):
        raise PlanError("ramp speeds must be positive")
    return keys


def parse_plan(data, path="plan.yaml"):
    path = Path(path)
    if not isinstance(data, dict) or "clips" not in data:
        raise PlanError("plan needs a 'clips' list")
    plan = Plan(
        name=str(data.get("name", path.stem)),
        path=path,
        fps=int(data.get("fps", 60)),
        seed=int(data.get("seed", 1)),
        music=dict(data.get("music") or {}),
        beats=dict(data.get("beats") or {}),
        voice=dict(data.get("voice") or {}),
        watermark=data.get("watermark", "discord.gg/nRaSdfs26F"),
        spec_line=data.get("spec_line"),
        grade=dict(data.get("grade") or {}),
        end_card=dict(data["end_card"]) if data.get("end_card") else None,
        footage_root=Path(data.get("footage_root", ".")),
    )
    seen = set()
    for raw in data["clips"]:
        cid = str(raw.get("id") or f"clip{len(plan.clips) + 1}")
        if cid in seen:
            raise PlanError(f"duplicate clip id: {cid}")
        seen.add(cid)
        cut = raw.get("cut", "hard")
        if cut not in CUT_KINDS:
            raise PlanError(f"clip {cid}: unknown cut '{cut}'")
        if "src" not in raw or "in" not in raw:
            raise PlanError(f"clip {cid}: needs 'src' and 'in'")
        end = raw.get("out")
        if raw.get("beats") is None and raw.get("dur") is None and end is None:
            raise PlanError(f"clip {cid}: needs one of 'beats', 'dur' or 'out'")
        if end is not None and float(end) <= float(raw["in"]):
            raise PlanError(f"clip {cid}: 'out' must be after 'in'")
        plan.clips.append(
            Clip(
                id=cid,
                src=str(raw["src"]),
                start=float(raw["in"]),
                end=None if end is None else float(end),
                beats=None if raw.get("beats") is None else int(raw["beats"]),
                dur=None if raw.get("dur") is None else float(raw["dur"]),
                focus=_focus(raw.get("focus")),
                speed=None if raw.get("speed") is None else float(raw["speed"]),
                ramp=_ramp(raw.get("ramp")),
                cut=cut,
                punch=bool(raw.get("punch", True)),
                shake=raw.get("shake", "auto"),
                marks=[float(m) for m in raw.get("marks", [])],
                game_audio=float(raw.get("game_audio", 0.0)),
            )
        )
    for raw in data.get("captions", []):
        plan.captions.append(
            Caption(
                text=str(raw["text"]),
                at=Ref.parse(raw.get("at", 0)),
                dur=None if raw.get("dur") is None else float(raw["dur"]),
                voice=raw.get("voice"),
                style=raw.get("style", "pop"),
                y=float(raw.get("y", 0.42)),
                color=raw.get("color"),
                size=raw.get("size"),
            )
        )
    for raw in data.get("voice_lines", []):
        plan.voice_lines.append(VoiceLine(id=str(raw["id"]), text=str(raw["text"]), at=Ref.parse(raw.get("at", 0))))
    for raw in data.get("sfx", []):
        plan.sfx.append(
            Sfx(
                prompt=str(raw["prompt"]),
                at=Ref.parse(raw.get("at", 0)),
                dur=float(raw.get("dur", 1.0)),
                gain_db=float(raw.get("gain_db", -6.0)),
                id=raw.get("id"),
            )
        )
    ids = {c.id for c in plan.clips}
    voice_ids = {v.id for v in plan.voice_lines}
    for ref in [c.at for c in plan.captions] + [v.at for v in plan.voice_lines] + [s.at for s in plan.sfx]:
        if ref.clip and ref.clip not in ids:
            raise PlanError(f"time reference to unknown clip: {ref.clip}")
    for cap in plan.captions:
        if cap.voice and cap.voice not in voice_ids:
            raise PlanError(f"caption references unknown voice line: {cap.voice}")
    return plan


def load_plan(path):
    path = Path(path)
    with open(path, encoding="utf-8") as handle:
        return parse_plan(yaml.safe_load(handle), path)


def lint_claims(plan, allow_placeholder=False):
    problems = []
    texts = [c.text for c in plan.captions] + [v.text for v in plan.voice_lines]
    for text in texts:
        for pattern, why in FORBIDDEN_CLAIMS:
            if re.search(pattern, text, re.I):
                problems.append(f"'{text}': {why}")
    if any(FPS_NUMBER.search(t) for t in texts) and not plan.spec_line:
        problems.append("an FPS number needs spec_line (PC, resolution, render distance)")
    if plan.spec_line and not allow_placeholder and "<" in plan.spec_line:
        problems.append("spec_line still has a placeholder")
    return problems
