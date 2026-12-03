#!/usr/bin/env bash
# Download the Minecraft 1.8.9 files the client needs to run a benchmark (jar, asset index, sounds.json) from Mojang.
# Usage: tools/fetch-minecraft-files.sh DIR   Never commit what it downloads. Needs curl, jq and sha1sum.
set -euo pipefail

dir="${1:?usage: fetch-minecraft-files.sh DIR}"
version="${MAKO_GAME_VERSION:-1.8.9}"
version_dir="$dir/versions/$version"
mkdir -p "$version_dir" "$dir/assets/indexes"
# jq on Windows (Git Bash) ends lines with CRLF; strip the CR so URLs and checksums stay clean.
jqr() { jq -r "$@" | tr -d '\r'; }
meta="$(curl -fsSL https://piston-meta.mojang.com/mc/game/version_manifest_v2.json | jqr --arg id "$version" '.versions[] | select(.id == $id) | .url')"
curl -fsSL "$meta" -o "$version_dir/$version.json"
read -r jar_url jar_sha < <(jqr '.downloads.client | "\(.url) \(.sha1)"' "$version_dir/$version.json")
curl -fsSL "$jar_url" -o "$version_dir/$version.jar"
echo "$jar_sha  $version_dir/$version.jar" | sha1sum -c -
read -r index_url index_id < <(jqr '.assetIndex | "\(.url) \(.id)"' "$version_dir/$version.json")
curl -fsSL "$index_url" -o "$dir/assets/indexes/$index_id.json"
sounds="$(jqr '.objects["minecraft/sounds.json"].hash' "$dir/assets/indexes/$index_id.json")"
mkdir -p "$dir/assets/objects/${sounds:0:2}"
curl -fsSL "https://resources.download.minecraft.net/${sounds:0:2}/$sounds" -o "$dir/assets/objects/${sounds:0:2}/$sounds"
