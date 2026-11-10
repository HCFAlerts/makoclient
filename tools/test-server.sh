#!/usr/bin/env bash
set -euo pipefail

version="${1:-1.8.9}"
port="${2:-25570}"
root="$(cd "$(dirname "$0")/.." && pwd)"
dir="$root/.local/test-server/$version"
mkdir -p "$dir"
cd "$dir"

if [[ ! -f server.jar ]]; then
  local_meta="$HOME/.minecraft/versions/$version/$version.json"
  if [[ -f "$local_meta" ]]; then
    meta="$(cat "$local_meta")"
  else
    manifest="$(curl -fsSL https://piston-meta.mojang.com/mc/game/version_manifest_v2.json)"
    meta_url="$(printf '%s' "$manifest" | jq -r --arg v "$version" '.versions[] | select(.id == $v) | .url')"
    meta="$(curl -fsSL "$meta_url")"
  fi
  url="$(printf '%s' "$meta" | jq -r '.downloads.server.url')"
  sha1="$(printf '%s' "$meta" | jq -r '.downloads.server.sha1')"
  curl -fsSL "$url" -o server.jar
  echo "$sha1  server.jar" | sha1sum -c -
fi

if ! grep -q "eula=true" eula.txt 2>/dev/null; then
  if [[ "${MAKO_ACCEPT_EULA:-}" != "1" ]]; then
    echo "Running a server requires accepting the Minecraft EULA (https://aka.ms/MinecraftEULA)." >&2
    echo "Re-run with MAKO_ACCEPT_EULA=1 if you accept it." >&2
    exit 1
  fi
  echo "eula=true" > eula.txt
fi

if [[ ! -f server.properties ]]; then
  cat > server.properties <<EOF
server-port=$port
online-mode=false
allow-flight=true
spawn-protection=0
level-type=FLAT
generate-structures=false
view-distance=6
spawn-monsters=false
motd=Mako test server
use-native-transport=false
EOF
fi

exec nice -n 10 java -Xms512M -Xmx1G -jar server.jar nogui
