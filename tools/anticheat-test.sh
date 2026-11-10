#!/usr/bin/env bash
set -euo pipefail

scenarios=(idle walk sprint sprint-jump strafe-circle sneak-edge stairs jump-spam)
port=25571
seconds=20
name=Bot
keep_running=0

while [[ $# -gt 0 ]]; do
  case "$1" in
    --scenarios) IFS=',' read -r -a scenarios <<< "$2"; shift 2 ;;
    --port) port="$2"; shift 2 ;;
    --seconds) seconds="$2"; shift 2 ;;
    --name) name="$2"; shift 2 ;;
    --keep-running) keep_running=1; shift ;;
    *) echo "usage: anticheat-test.sh [--scenarios a,b,c] [--port N] [--seconds N] [--name NAME] [--keep-running]" >&2; exit 2 ;;
  esac
done

root="$(cd "$(dirname "$0")/.." && pwd)"
dir="$root/.local/grim-server"
log="$dir/logs/latest.log"
pid_file="$dir/server.pid"
runs="$dir/runs"
mkdir -p "$runs"

server_running() {
  [[ -f "$pid_file" ]] || return 1
  local id
  id="$(cat "$pid_file")"
  kill -0 "$id" 2>/dev/null && grep -qa java "/proc/$id/comm" 2>/dev/null
}

started_here=0
if ! server_running; then
  "$root/tools/grim-server.sh" --background --port "$port"
  started_here=1
fi

cleanup() {
  if [[ "$started_here" == 1 && "$keep_running" == 0 ]]; then
    "$root/tools/grim-server.sh" --stop
  elif [[ "$keep_running" == 1 ]]; then
    echo "server left running; stop it with: tools/grim-server.sh --stop"
  fi
}
trap cleanup EXIT

echo "waiting for the server to finish loading"
for ((i = 0; i < 240; i++)); do
  if [[ -f "$log" ]] && grep -q "Done (" "$log"; then break; fi
  server_running || { echo "server stopped while starting; see $log" >&2; exit 1; }
  sleep 1
done
grep -q "Done (" "$log" 2>/dev/null || { echo "timed out waiting for 'Done' in $log" >&2; exit 1; }

cd "$root"
cargo build -q -p mako-client

if grep -qs '"--bot"' crates/mako-client/src/*.rs; then
  plan=()
  for s in "${scenarios[@]}"; do plan+=("$s|--bot $s --seconds $seconds"); done
else
  echo "client has no --bot yet: running a plain join instead"
  plan=("plain|--seconds 15")
fi

exit_code=0
rows=()
for entry in "${plan[@]}"; do
  scenario="${entry%%|*}"
  extra="${entry#*|}"
  echo "scenario: $scenario"
  marker="$(wc -l < "$log")"
  client_exit=0
  # shellcheck disable=SC2086
  cargo run -q -p mako-client -- --connect "localhost:$port" --name "$name" --headless $extra > "$runs/$scenario.client.log" 2>&1 || client_exit=$?
  sleep 3

  report_exit=0
  "$root/tools/grim-report.sh" --from-line "$marker" --player "$name" > "$runs/$scenario.report.txt" 2>&1 || report_exit=$?

  flags="$(sed -n 's/^flags: \([0-9][0-9]*\)$/\1/p' "$runs/$scenario.report.txt" | head -1)"
  max_offset="$(sed -n 's/.*max \([0-9.]*\),.*/\1/p' "$runs/$scenario.report.txt" | head -1)"
  checks="$(sed -n 's/^  \([A-Za-z0-9]*\) *\([0-9][0-9]*\)$/\1=\2/p' "$runs/$scenario.report.txt" | head -3 | tr '\n' ' ')"

  if [[ "$client_exit" != 0 ]]; then
    status="CLIENT ERROR"; exit_code=2
  elif [[ "$report_exit" != 0 ]]; then
    status="FLAGGED"; [[ "$exit_code" -lt 1 ]] && exit_code=1
  else
    status="clean"
  fi
  rows+=("$scenario|$status|${flags:-0}|${max_offset:--}|$checks")
done

echo
{
  echo "SCENARIO|STATUS|FLAGS|MAX_OFFSET|CHECKS"
  printf '%s\n' "${rows[@]}"
} | column -t -s '|'
echo
echo "per-scenario client logs and reports: $runs"
exit "$exit_code"
