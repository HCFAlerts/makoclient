#!/bin/bash
# usage: oracle-ui-shots.sh OUT_DIR SERVER_ARGS... -- GRADLE_ARGS...
# Joins the real 1.8.9 client (tools/oracle-189) to tools/ui-fixture-server.py and saves screenshots.
set -u
out=$1; shift
server_args=()
while [ $# -gt 0 ] && [ "$1" != "--" ]; do server_args+=("$1"); shift; done
shift
root=$(cd "$(dirname "$0")/.." && pwd)
port=25581
mkdir -p "$out"
quiet=0
while [ $quiet -lt 2 ]; do
  if pgrep -f '[f]abric.dli' >/dev/null; then quiet=0; else quiet=$((quiet + 1)); fi
  sleep 8
done
python3 "$root/tools/ui-fixture-server.py" $port "${server_args[@]}" > "$out/server.log" 2>&1 &
server=$!
sleep 1
cd "$root/tools/oracle-189"
timeout 420 ./gradlew --offline runClient -PshotPort=$port "$@" > "$out/gradle.log" 2>&1
kill $server 2>/dev/null
./gradlew --stop > /dev/null 2>&1
echo finished
