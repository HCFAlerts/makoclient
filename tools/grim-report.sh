#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
log="$root/.local/grim-server/logs/latest.log"
from_line=0
since=""
player=""
first=10

while [[ $# -gt 0 ]]; do
  case "$1" in
    --log) log="$2"; shift 2 ;;
    --from-line) from_line="$2"; shift 2 ;;
    --since) since="$2"; shift 2 ;;
    --player) player="$2"; shift 2 ;;
    --first) first="$2"; shift 2 ;;
    *) echo "usage: grim-report.sh [--log FILE] [--from-line N] [--since HH:MM:SS] [--player NAME] [--first N]" >&2; exit 2 ;;
  esac
done

if [[ ! -f "$log" ]]; then
  echo "log file not found: $log" >&2
  exit 2
fi

echo "log: $log"
[[ "$from_line" -gt 0 ]] && echo "from line: $from_line"
[[ -n "$since" ]] && echo "since: $since"

tail -n +"$((from_line + 1))" "$log" | LC_ALL=C awk -v since="$since" -v player="$player" -v first="$first" '
function secs(t,   p) { split(t, p, ":"); return p[1] * 3600 + p[2] * 60 + p[3] }
BEGIN { since_s = (since == "") ? -1 : secs(since) }
{
  if (!match($0, /^\[[0-9][0-9]:[0-9][0-9]:[0-9][0-9]\] \[[^]]*\]: .* failed [^ ]+ \(x[0-9]+\)/)) next
  line = $0
  time = substr(line, 2, 8)
  if (since_s >= 0 && secs(time) < since_s) next
  idx = index(line, " failed ")
  head = substr(line, 1, idx - 1)
  n = split(head, hw, " ")
  who = hw[n]
  if (player != "" && who != player) next
  tail_part = substr(line, idx + 8)
  split(tail_part, tw, " ")
  check = tw[1]
  total++
  count[check]++
  if (check == "Simulation") {
    verbose = tail_part
    sub(/^[^ ]+ \(x[0-9]+\) */, "", verbose)
    if (verbose ~ /^-?[0-9]*\.?[0-9]+([eE][-+]?[0-9]+)?/) {
      split(verbose, vw, " ")
      off = vw[1] + 0
      sum += off; samples++
      if (samples == 1 || off > maxoff) maxoff = off
    }
  }
  if (check == "AntiKB" && match(tail_part, /o: -?[0-9]*\.?[0-9]+/)) {
    kbv = substr(tail_part, RSTART + 3, RLENGTH - 3) + 0
    if (kb_n == 0 || kbv > kb_max) kb_max = kbv
    kb_n++
  }
  if (total <= first) { gsub(/[^\x20-\x7E]+/, ">", line); firstlines[total] = line }
}
END {
  if (total == 0) { print "flags: 0"; exit 0 }
  print "flags: " total
  print ""
  print "flags per check:"
  cmd = "sort -k2,2nr"
  for (c in count) printf "  %-28s %6d\n", c, count[c] | cmd
  close(cmd)
  print ""
  if (samples > 0) printf "simulation offset: max %.6f, avg %.6f (%d samples)\n", maxoff, sum / samples, samples
  else print "simulation offset: no Simulation flags"
  if (kb_n > 0) printf "antikb offset: max %.6f (%d samples)\n", kb_max, kb_n
  print ""
  print "first " first " flag lines:"
  for (i = 1; i <= total && i <= first; i++) print "  " firstlines[i]
  exit 1
}'
