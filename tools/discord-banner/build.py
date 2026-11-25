"""Draws the looping banner of the Discord waitlist panel from the website scene and our logo.

Usage: python3 tools/discord-banner/build.py <chrome-headless-shell> <out.gif>
Needs ImageMagick and ffmpeg.
"""
import base64
import pathlib
import re
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[2]
W, H, SCALE, FRAMES, FPS, COLUMNS = 240, 90, 4, 80, 10, 5
SWAPS = [
    (r"time \* 2\.4\b", "time * 2 * W1"),
    (r"const speed = \(0\.8 \+ ln\.depth \* 2\.5\) \* ln\.drift;", "const speed = Math.max(1, Math.round((0.8 + ln.depth * 2.5) * 0.8)) * Math.sign(ln.drift) * W1;"),
    (r"time \* speed \* 0\.7", "time * Math.sign(speed) * W1"),
    (r"time \* 1\.6\b", "time * W1"),
    (r"const rowSpeed = 1\.5 \+ \(rowPhase % 1\.7\);", "const rowSpeed = (1 + Math.floor(rowPhase % 2)) * W1;"),
    (r"time \* rowSpeed \* 0\.6", "time * W1"),
    (r"time \* sp\.speed", "time * Math.max(1, Math.round(sp.speed)) * W1"),
    (r"time \* st\.speed", "time * Math.max(1, Math.round(st.speed)) * W1"),
    (r"time \* 1\.7\b", "time * W1"),
    (r"time \* 6\)", "time * 4)"),
    (r"time \* s\.fin\.speed", "time * (travel / LOOP)"),
]


def b64(path):
    return base64.b64encode(path.read_bytes()).decode()


def main(chrome, out):
    scene = (ROOT / "web/scene.js").read_text(encoding="utf-8")
    for pattern, text in SWAPS:
        scene, count = re.subn(pattern, lambda _: text, scene)
        if count != 1:
            sys.exit(f"the scene changed: {pattern} matched {count} times")
    fonts = "".join(
        f'@font-face{{font-family:P;font-weight:{weight};src:url(data:font/woff2;base64,{b64(ROOT / f"web/assets/fonts/poppins-latin-{weight}-normal.woff2")})}}'
        for weight in (400, 600)
    )
    logo = b64(ROOT / "web/assets/mako-logo-on-dark.svg")
    page = f"""<!doctype html><meta charset=utf-8><style>{fonts}
*{{margin:0;box-sizing:border-box}}body{{width:{W * SCALE * COLUMNS}px;display:flex;flex-wrap:wrap;background:#02060f}}
.f{{position:relative;width:{W * SCALE}px;height:{H * SCALE}px;overflow:hidden;font-family:P}}
canvas{{width:100%;height:100%;image-rendering:pixelated;display:block}}
.t{{position:absolute;left:56px;top:34px}}.l{{display:flex;align-items:center;gap:15px;color:#0772fe;font-weight:600;font-size:63px;line-height:1}}
.l img{{height:88px}}.l b{{font-weight:600;position:relative;top:1px}}
.k{{margin-top:22px;color:#eef4fa;font-weight:600;font-size:30px;line-height:1.2}}
.s{{margin-top:6px;color:#9fb7d6;font-size:20px;display:flex;align-items:center;gap:12px}}
.s i{{width:10px;height:10px;background:#5aa2ff}}</style><body><script>
const LOOP = {FRAMES / FPS}, W1 = 2 * Math.PI / LOOP;
{scene}
const s = MakoScene.build({W}, {H}, 11, {{ horizon: 0.64, moonX: 0.86, moonY: 0.24, finX: 0.1 }});
s.stars = s.stars.filter((st) => st.x > 142 || st.y < 8 || st.y > 54);
for (let i = 0; i < {FRAMES}; i++) {{
  const f = document.createElement("div"); f.className = "f";
  const c = document.createElement("canvas"); c.width = {W}; c.height = {H}; f.append(c);
  MakoScene.draw(c.getContext("2d"), s, i / {FPS});
  f.insertAdjacentHTML("beforeend", `<div class=t><div class=l><img src="data:image/svg+xml;base64,{logo}"><b>client</b></div><div class=k>Closed beta waitlist</div><div class=s><i style="opacity:${{(0.55 + 0.45 * Math.sin(i / {FPS} * 2 * W1)).toFixed(2)}}"></i>Minecraft 1.8.9 PvP</div></div>`);
  document.body.append(f);
}}
</script>"""
    with tempfile.TemporaryDirectory() as name:
        work = pathlib.Path(name)
        (work / "page.html").write_text(page, encoding="utf-8")
        rows = -(-FRAMES // COLUMNS)
        subprocess.run([chrome, "--no-sandbox", "--disable-gpu", "--hide-scrollbars", f"--user-data-dir={work}", "--virtual-time-budget=20000",
                        f"--window-size={W * SCALE * COLUMNS},{H * SCALE * rows}", f"--screenshot={work / 'sheet.png'}", (work / "page.html").as_uri()],
                       check=True, capture_output=True, timeout=90)
        subprocess.run(["magick", work / "sheet.png", "-crop", f"{W * SCALE}x{H * SCALE}", "+repage", work / "f%03d.png"], check=True)
        subprocess.run(["ffmpeg", "-v", "error", "-y", "-framerate", str(FPS), "-i", work / "f%03d.png", "-vf",
                        "split[a][b];[a]palettegen=max_colors=96:stats_mode=full[p];[b][p]paletteuse=dither=none:diff_mode=rectangle",
                        "-frames:v", str(FRAMES), out], check=True)


main(sys.argv[1], sys.argv[2])
