#!/usr/bin/env bash
set -euo pipefail

scenarios=()
port=25571
seconds=20
name=Bot
target_name=Target
keep_running=0
skip_world=0
grim_channel=release

while [[ $# -gt 0 ]]; do
  case "$1" in
    --scenarios) IFS=',' read -r -a scenarios <<< "$2"; shift 2 ;;
    --port) port="$2"; shift 2 ;;
    --seconds) seconds="$2"; shift 2 ;;
    --name) name="$2"; shift 2 ;;
    --target-name) target_name="$2"; shift 2 ;;
    --keep-running) keep_running=1; shift ;;
    --skip-world) skip_world=1; shift ;;
    --grim-channel) grim_channel="$2"; shift 2 ;;
    *) echo "usage: anticheat-test.sh [--scenarios a,b,c] [--port N] [--seconds N] [--name NAME] [--target-name NAME] [--keep-running] [--skip-world] [--grim-channel release|alpha]" >&2; exit 2 ;;
  esac
done

root="$(cd "$(dirname "$0")/.." && pwd)"
dir="$root/.local/grim-server"
log="$dir/logs/latest.log"
pid_file="$dir/server.pid"
runs="$dir/runs"
routes="$root/tools/anticheat"
mkdir -p "$runs"

if [[ ${#scenarios[@]} -eq 0 ]]; then
  scenarios=(idle walk sprint sprint-jump strafe-circle sneak-edge stairs jump-spam swing)
  for f in "$routes"/scenarios/*.route; do scenarios+=("$(basename "$f" .route)"); done
fi

server_running() {
  [[ -f "$pid_file" ]] || return 1
  local id
  id="$(cat "$pid_file")"
  kill -0 "$id" 2>/dev/null && grep -qaxE 'java|nohup|setsid|nice' "/proc/$id/comm" 2>/dev/null
}

started_here=0
if ! server_running; then
  "$root/tools/grim-server.sh" --background --port "$port" --grim-channel "$grim_channel"
  started_here=1
fi

target_pid=""
second_pid=""
cleanup() {
  if [[ -n "$target_pid" ]]; then kill "$target_pid" 2>/dev/null || true; fi
  if [[ -n "$second_pid" ]]; then kill "$second_pid" 2>/dev/null || true; fi
  if [[ "$started_here" == 1 && "$keep_running" == 0 ]]; then
    "$root/tools/grim-server.sh" --stop
  elif [[ "$keep_running" == 1 ]]; then
    echo "server left running; stop it with: tools/grim-server.sh --stop"
  fi
}
trap cleanup EXIT

echo "waiting for the server to finish loading"
restarts=0
for ((i = 0; i < 240; i++)); do
  if [[ -f "$log" ]] && grep -q "Done (" "$log"; then break; fi
  if ! server_running; then
    echo "server stopped while starting; console:" >&2
    tail -n 30 "$root/.local/grim-server/console.log" >&2 2>/dev/null || true
    if [[ "$started_here" == 1 && "$restarts" -lt 1 ]]; then
      restarts=$((restarts + 1))
      echo "starting it once more" >&2
      sleep 5
      "$root/tools/grim-server.sh" --background --port "$port" --grim-channel "$grim_channel"
      continue
    fi
    echo "see $log" >&2
    exit 1
  fi
  sleep 1
done
grep -q "Done (" "$log" 2>/dev/null || { echo "timed out waiting for 'Done' in $log" >&2; exit 1; }

cd "$root"
cargo build -q -p mako-client
exe="${CARGO_TARGET_DIR:-$root/target}/debug/mako-client"

if [[ "$skip_world" == 0 ]]; then
  echo "building the test world"
  "$exe" --connect "localhost:$port" --name "$name" --headless --bot-route "$routes/world.route" > "$runs/world.client.log" 2>&1 \
    || { echo "world builder client failed; see $runs/world.client.log" >&2; exit 1; }
  sleep 2
fi

report_of() {
  local marker="$1" player="$2" out="$3" code=0
  "$root/tools/grim-report.sh" --from-line "$marker" --player "$player" > "$out" 2>&1 || code=$?
  local flags checks
  flags="$(sed -n 's/^flags: \([0-9][0-9]*\)$/\1/p' "$out" | head -1)"
  checks="$(sed -n 's/^  \([A-Za-z0-9]*\) *\([0-9][0-9]*\)$/\1=\2/p' "$out" | tr '\n' ' ')"
  echo "${flags:-0}|$checks"
}

known_false_positive() {
  local scenario="$1" bot_flags="$2" tgt_flags="$3" checks="$4" report="$5" item name count sim=0 kb=0
  [[ "$scenario" == kb-web && "$tgt_flags" == 0 && "$bot_flags" -gt 0 ]] || return 1
  for item in $checks; do
    name="${item%%=*}"; count="${item#*=}"
    case "$name" in
      Simulation) sim="$count" ;;
      AntiKB) kb="$count" ;;
      *) return 1 ;;
    esac
  done
  (( sim <= 12 && kb <= 6 && sim + kb == bot_flags )) || return 1
  awk '/^(simulation|antikb) offset: max / { if ($4 + 0 > 0.03) bad = 1 } END { exit bad }' "$report"
}

exit_code=0
rows=()
for scenario in "${scenarios[@]}"; do
  echo "scenario: $scenario"
  route_file="$routes/scenarios/$scenario.route"
  target_route=""
  second_route=""
  if [[ -f "$route_file" ]]; then
    target_key="$(sed -n 's/^#[[:space:]]*target:[[:space:]]*\([^[:space:]]*\).*/\1/p' "$route_file" | head -1)"
    [[ -n "$target_key" ]] && target_route="$routes/targets/$target_key.route"
    second_key="$(sed -n 's/^#[[:space:]]*target2:[[:space:]]*\([^[:space:]]*\).*/\1/p' "$route_file" | head -1)"
    [[ -n "$second_key" ]] && second_route="$routes/targets/$second_key.route"
  fi
  marker="$(wc -l < "$log")"
  if [[ -n "$target_route" ]]; then
    "$exe" --connect "localhost:$port" --name "$target_name" --headless --bot-route "$target_route" --seconds 120 > "$runs/$scenario.target.log" 2>&1 &
    target_pid=$!
    sleep 6
  fi
  if [[ -n "$second_route" ]]; then
    "$exe" --connect "localhost:$port" --name "${target_name}2" --headless --bot-route "$second_route" --seconds 120 > "$runs/$scenario.target2.log" 2>&1 &
    second_pid=$!
    sleep 6
  fi
  client_exit=0
  if [[ -f "$route_file" ]]; then
    "$exe" --connect "localhost:$port" --name "$name" --headless --bot-route "$route_file" > "$runs/$scenario.client.log" 2>&1 || client_exit=$?
  else
    "$exe" --connect "localhost:$port" --name "$name" --headless --bot "$scenario" --seconds "$seconds" > "$runs/$scenario.client.log" 2>&1 || client_exit=$?
  fi
  if [[ -n "$target_pid" ]]; then
    kill "$target_pid" 2>/dev/null || true
    wait "$target_pid" 2>/dev/null || true
    target_pid=""
  fi
  if [[ -n "$second_pid" ]]; then
    kill "$second_pid" 2>/dev/null || true
    wait "$second_pid" 2>/dev/null || true
    second_pid=""
  fi
  sleep 3

  bot="$(report_of "$marker" "$name" "$runs/$scenario.report.txt")"
  tgt="0|"
  [[ -n "$target_route" ]] && tgt="$(report_of "$marker" "$target_name" "$runs/$scenario.target-report.txt")"
  bot_flags="${bot%%|*}"; bot_checks="${bot#*|}"
  tgt_flags="${tgt%%|*}"; tgt_checks="${tgt#*|}"
  if [[ -n "$second_route" ]]; then
    second="$(report_of "$marker" "${target_name}2" "$runs/$scenario.target2-report.txt")"
    tgt_flags=$((tgt_flags + ${second%%|*}))
    for item in ${second#*|}; do tgt_checks="$tgt_checks ${target_name}2:$item"; done
  fi
  actions="$(sed -n 's/^route actions: //p' "$runs/$scenario.client.log" | head -1)"

  if [[ "$client_exit" != 0 ]]; then
    status="CLIENT_ERROR"; exit_code=2
  elif (( bot_flags + tgt_flags > 0 )); then
    if known_false_positive "$scenario" "$bot_flags" "$tgt_flags" "$bot_checks" "$runs/$scenario.report.txt"; then
      status="KNOWN (Grim #522)"
    else
      status="FLAGGED"; [[ "$exit_code" -lt 1 ]] && exit_code=1
    fi
  else
    status="clean"
  fi
  rows+=("$scenario|$status|$bot_flags|${bot_checks:--}|$tgt_flags|${tgt_checks:--}|${actions:--}")
  if [[ -n "${MAKO_TICK_TRACE:-}" && "$status" == FLAGGED ]]; then
    echo "== $scenario tick trace"
    tail -n +"$((marker + 1))" "$log" | grep -aE " ($name|$target_name) failed " || true
    trace_of="s/^\\[[^T]*T([0-9:]+)Z[^]]*\\] tick trace/\\1 tick trace/"
    grep -a 'tick trace' "$runs/$scenario.client.log" | sed -E "$trace_of" || true
    if [[ "$tgt_flags" != 0 && -f "$runs/$scenario.target.log" ]]; then
      echo "== $scenario target tick trace"
      grep -a 'tick trace' "$runs/$scenario.target.log" | sed -E "$trace_of" || true
    fi
  fi
done

echo
{
  echo "SCENARIO|STATUS|BOT_FLAGS|BOT_CHECKS|TARGET_FLAGS|TARGET_CHECKS|ACTIONS"
  printf '%s\n' "${rows[@]}"
} | column -t -s '|'
echo
for row in "${rows[@]}"; do
  IFS='|' read -r scenario status _ <<< "$row"
  [[ "$status" == FLAGGED || "$status" == KNOWN* ]] || continue
  for report in "$runs/$scenario.report.txt" "$runs/$scenario.target-report.txt" "$runs/$scenario.target2-report.txt"; do
    if [[ -f "$report" ]] && grep -q '^flags: [1-9]' "$report"; then
      echo "== $(basename "$report")"
      cat "$report"
      echo
    fi
  done
  if [[ -f "$runs/$scenario.client.log" ]]; then
    echo "== $scenario.client.log, knockback lines"
    grep -a 'knockback at route tick' "$runs/$scenario.client.log" | head -n 300 || true
    echo
  fi
done
echo "per-scenario client logs and reports: $runs"
exit "$exit_code"
