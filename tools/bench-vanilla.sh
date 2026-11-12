#!/usr/bin/env bash
# Compares Mako Client with vanilla 1.8.9 on the same benchmark server.
#
#   tools/bench-vanilla.sh [options]
#     --scene hills|caves      terrain (default hills)
#     --views "8 12"           render distances (default "8 12")
#     --pairs N                interleaved pairs per setting (default 3)
#     --warmup S               seconds after the chunks were sent (default 20)
#     --seconds S              measurement window (default 30)
#     --display x11|wayland    display backend for our client (default x11; vanilla is always X11)
#     --kinds "vanilla ours"   what to run (also: vanilla-default, ours-before)
#     --before-client PATH     client binary for the kind ours-before (a build to compare the one under test with)
#     --out DIR                results directory (default .local/bench-vanilla/<timestamp>)
#     --no-wait                do not wait for a quiet machine (the run is still logged as busy)
#     --check-quiet            only print whether the machine is quiet right now
#
# Build first: cargo build --release -p mako-bench && cargo build --release -p mako-client --features frame-log,dev
# Summary table: python3 tools/bench-vanilla-stats.py summary <out>/results.jsonl
# The 1.8.9 client jar for our textures is read from the Loom cache (override with MAKO_BENCH_JAR).
# Raw frame logs and results stay in .local/ (never committed). Needs: cargo, a desktop
# session, the Gradle cache of tools/oracle-189 (offline run), java.
# The machine must be quiet: 1-minute load below 1.5 and no cargo, rustc, gradle or Minecraft
# processes other than the ones started here. Every run logs the load it started with.
set -uo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
scene=hills
views="8 12"
pairs=3
warmup=20
seconds=30
display=x11
kinds="vanilla ours"
before_client=""
wait_quiet=1
check_only=0
out="$root/.local/bench-vanilla/$(date +%Y%m%d-%H%M%S)"
port=25599

while [[ $# -gt 0 ]]; do
  case "$1" in
    --scene) scene="$2"; shift 2 ;;
    --views) views="$2"; shift 2 ;;
    --pairs) pairs="$2"; shift 2 ;;
    --warmup) warmup="$2"; shift 2 ;;
    --seconds) seconds="$2"; shift 2 ;;
    --display) display="$2"; shift 2 ;;
    --kinds) kinds="$2"; shift 2 ;;
    --before-client) before_client="$2"; shift 2 ;;
    --out) out="$2"; shift 2 ;;
    --no-wait) wait_quiet=0; shift ;;
    --check-quiet) check_only=1; shift ;;
    *) echo "unknown option $1" >&2; exit 2 ;;
  esac
done

out="$(realpath -m "$out")"
mkdir -p "$out"
oracle="$root/tools/oracle-189"
mc_dir="$root/.local/minecraft"
mc_jar="${MAKO_BENCH_JAR:-$HOME/.gradle/caches/fabric-loom/1.8.9/minecraft-client.jar}"
if [[ ! -f "$mc_jar" ]]; then
  echo "Minecraft 1.8.9 client jar not found at $mc_jar (run tools/oracle-189 once or set MAKO_BENCH_JAR)" >&2
  exit 2
fi
mkdir -p "$mc_dir/versions/1.8.9"
ln -sf "$mc_jar" "$mc_dir/versions/1.8.9/1.8.9.jar"
bench="$root/target/release/mako-bench"
client="$root/target/release/mako-client"
if [[ " $kinds " == *" ours-before "* && ! -x "$before_client" ]]; then
  echo "the kind ours-before needs --before-client PATH to an executable client" >&2
  exit 2
fi
results="$out/results.jsonl"
server_pid=""
game_pid=""

busy_processes() {
  top -b -n 2 -d 1 -w 200 | awk -v skip="${game_pid:-0}" '
    /^top - /{n++}
    n==2 && $1 ~ /^[0-9]+$/ && $9+0 > 3 && $12 ~ /^(cargo|rustc|gradle|java|cc1|ld|lld|mold|clippy-driver|cargo-clippy|cc|c\+\+)$/ && $1 != skip {printf "%s(%s) ", $12, $1}'
}

quiet() {
  local load busy
  load=$(cut -d' ' -f1 /proc/loadavg)
  busy=$(busy_processes)
  if awk "BEGIN{exit !($load < 1.5)}" && [[ -z "$busy" ]]; then
    echo "quiet load=$load"
    return 0
  fi
  echo "busy load=$load procs=$busy"
  return 1
}

wait_for_quiet() {
  local waited=0
  while ! quiet >/dev/null; do
    [[ $wait_quiet -eq 0 ]] && return 0
    if [[ $waited -ge 1800 ]]; then
      echo "machine not quiet for 30 minutes: stopping" >&2
      return 2
    fi
    sleep 10
    waited=$((waited + 10))
  done
  return 0
}

vanilla_pids() { pgrep -f "fabric.dli.config=$oracle" | tr '\n' ' '; }

stop_all() {
  [[ -n "$game_pid" ]] && kill -- "-$game_pid" 2>/dev/null
  [[ -n "$game_pid" ]] && kill "$game_pid" 2>/dev/null
  local pids
  pids=$(vanilla_pids)
  [[ -n "$pids" ]] && kill $pids 2>/dev/null
  [[ -n "$server_pid" ]] && kill "$server_pid" 2>/dev/null
  sleep 3
  pids=$(vanilla_pids)
  [[ -n "$pids" ]] && kill -9 $pids 2>/dev/null
  game_pid=""
  server_pid=""
}
trap 'stop_all' EXIT INT TERM

write_options() {
  local view="$1" kind="$2"
  mkdir -p "$oracle/run"
  if [[ "$kind" == "vanilla-default" ]]; then
    printf 'pauseOnLostFocus:false\nsnooperEnabled:false\nuseNativeTransport:false\nlang:en_US\n' > "$oracle/run/options.txt"
    return
  fi
  cat > "$oracle/run/options.txt" <<EOF
renderDistance:$view
enableVsync:false
maxFps:260
fancyGraphics:true
ao:0
clouds:false
useVbo:true
particles:2
fboEnable:true
pauseOnLostFocus:false
snooperEnabled:false
useNativeTransport:false
guiScale:2
lang:en_US
EOF
}

run_one() {
  local kind="$1" view="$2" idx="$3"
  local tag="$kind-v$view-$scene-$idx"
  local dir="$out/$tag"
  mkdir -p "$dir/mh"
  local state
  state=$(quiet)
  local quiet_ok=true
  [[ "$state" == busy* ]] && quiet_ok=false
  echo "[$tag] start: $state"

  "$bench" serve --scene "$scene" --view "$view" --port "$port" > "$dir/server.log" 2>&1 &
  server_pid=$!
  for _ in $(seq 120); do grep -q '(ready)' "$dir/server.log" 2>/dev/null && break; sleep 1; done

  local session_x11=1
  local frames="$dir/frames.txt"
  if [[ "$kind" == ours || "$kind" == ours-before ]]; then
    local game="$client"
    [[ "$kind" == ours-before ]] && game="$before_client"
    local chunks=$(((2 * view + 1) * (2 * view + 1)))
    local envs=(env MAKO_MINECRAFT_DIR="$mc_dir" MAKO_BENCH_OUT="$frames" MAKO_BENCH_WARMUP="$warmup" MAKO_BENCH_SECONDS="$seconds" MAKO_BENCH_CHUNKS="$chunks" RUST_LOG=info,wgpu_hal=off,wgpu_core=warn)
    if [[ "$display" == "x11" ]]; then
      envs=(env -u WAYLAND_DISPLAY WINIT_UNIX_BACKEND=x11 "${envs[@]:1}")
    else
      session_x11=0
    fi
    setsid "${envs[@]}" "$game" --connect "127.0.0.1:$port" --name Bench --no-vsync > "$dir/client.log" 2>&1 &
    game_pid=$!
  else
    write_options "$view" "$kind"
    (cd "$oracle" && exec setsid ./gradlew --offline --no-daemon runClient -PbenchPort="$port" -PbenchInfo="$dir/bench-info.txt" -PbenchOut="$frames" -PbenchWarmup="$warmup" -PbenchSeconds="$seconds" > "$dir/client.log" 2>&1) &
    game_pid=$!
  fi

  local load_start load_end
  load_start=$(cut -d' ' -f1 /proc/loadavg)
  local limit=$((warmup + seconds + 300))
  for _ in $(seq "$limit"); do [[ -s "$frames" ]] && break; sleep 1; done
  load_end=$(cut -d' ' -f1 /proc/loadavg)
  if [[ ! -s "$frames" ]]; then
    echo "[$tag] no frame log was written" >&2
    stop_all
    return 1
  fi
  sleep 1

  python3 "$root/tools/bench-vanilla-stats.py" \
    --tag "$tag" --kind "$kind" --view "$view" --scene "$scene" --display "$([[ $session_x11 -eq 1 ]] && echo x11 || echo wayland)" \
    --dir "$dir" --load-start "$load_start" --load-end "$load_end" --quiet "$quiet_ok" >> "$results"
  tail -1 "$results"
  stop_all
}

if [[ $check_only -eq 1 ]]; then
  quiet
  exit $?
fi

for view in $views; do
  for idx in $(seq "$pairs"); do
    for kind in $kinds; do
      wait_for_quiet || { echo "not quiet: ready to measure, rerun the same command"; exit 3; }
      run_one "$kind" "$view" "$idx"
    done
  done
done
echo "results: $results"
