#!/usr/bin/env bash
set -u

jobs="${MAKO_VERIFY_JOBS:-4}"
min_fps="${MAKO_VERIFY_MIN_FPS:-1000}"

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"

for name in $(env | sed -n 's/^\(MAKO_[A-Za-z0-9_]*\)=.*/\1/p'); do
    unset "$name"
done

seconds=5

cargo build --release -j "$jobs" -p mako-client --features mako-client/dev || { echo "FAIL build"; exit 1; }

exe="${CARGO_TARGET_DIR:-$root/target}/release/mako-client"
[ -x "$exe" ] || { echo "FAIL missing $exe"; exit 1; }

config="${XDG_CONFIG_HOME:-$HOME/.config}/mako-client"
results="$config/benchmark/results"
marker="$(mktemp)"
sleep 1

"$exe" --benchmark --seconds "$seconds" --warmup 3 --size 1280x720
code=$?

json=""
if [ -d "$results" ]; then
    json="$(find "$results" -name 'benchmark-*.json' -newer "$marker" | sort | tail -n 1)"
fi
rm -f "$marker"

failed=0
check() {
    if [ "$2" = 1 ]; then echo "PASS $1 ($3)"; else echo "FAIL $1 ($3)"; failed=1; fi
}
num() {
    sed -n "s/^ *\"$1\": *\"\{0,1\}\([0-9.]*\).*/\1/p" "$json" | head -n 1
}
ge() { awk -v a="$1" -v b="$2" 'BEGIN { print (a >= b) ? 1 : 0 }'; }
gt() { awk -v a="$1" -v b="$2" 'BEGIN { print (a > b) ? 1 : 0 }'; }

check "client exit code" "$([ "$code" = 0 ] && echo 1 || echo 0)" "exit $code"
if [ -z "$json" ]; then
    check "result json written" 0 "no new file in the results folder"
    exit 1
fi
error="$(sed -n 's/^ *"error": *"\(.*\)",\{0,1\}$/\1/p' "$json" | head -n 1)"
if [ -n "$error" ]; then
    check "benchmark ran" 0 "$error"
    exit 1
fi

visible="$(num visible_sections)"
occluded="$(num occluded_sections)"
quads="$(num drawn_quads)"
draws="$(sed -n '/^ *"world": *{/,/^ *}/s/^ *"draw_calls": *\([0-9]*\).*/\1/p' "$json" | head -n 1)"
fps="$(num fps)"
varied="$(num screenshot_varied_percent)"
shot="$(sed -n 's/^ *"screenshot": *"\(.*\)",\{0,1\}$/\1/p' "$json" | head -n 1)"
visible="${visible:-0}"; occluded="${occluded:-0}"; quads="${quads:-0}"
draws="${draws:-0}"; fps="${fps:-0}"; varied="${varied:-0}"

check "terrain sections visible >= 50" "$(ge "$visible" 50)" "$visible"
check "terrain quads > 10000" "$(gt "$quads" 10000)" "$quads"
check "draw calls >= 1" "$(ge "$draws" 1)" "$draws"
check "FPS >= $min_fps" "$(ge "$fps" "$min_fps")" "$(printf '%.0f' "$fps")"
check "screenshot saved" "$([ -n "$shot" ] && [ -f "$shot" ] && echo 1 || echo 0)" "$shot"
check "screenshot is not one flat colour (>= 5 % differ)" "$(ge "$varied" 5)" "$varied %"

if [ "$failed" != 0 ]; then
    echo "result: $json"
    exit 1
fi

echo "Verified: benchmark $seconds s, $visible sections ($occluded occluded), $((quads / 1000))k quads, $draws draw calls, $(printf '%.0f' "$fps") FPS, screenshot ok"
