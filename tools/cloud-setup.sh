#!/usr/bin/env bash
set -euo pipefail

if [ "${CLAUDE_CODE_REMOTE:-}" != "true" ]; then
  exit 0
fi

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

export PATH="$HOME/.cargo/bin:$HOME/.local/node22/bin:$PATH"

LOG="$(mktemp)"
TMP="$(mktemp -d)"
trap 'rm -f "$LOG"; rm -rf "$TMP"' EXIT

SUDO=()
if [ "$(id -u)" -ne 0 ]; then
  SUDO=(sudo)
fi

run() {
  if ! "$@" >>"$LOG" 2>&1; then
    cat "$LOG" >&2
    echo "cloud-setup: failed: $*" >&2
    exit 1
  fi
}

persist_env() {
  [ -n "${CLAUDE_ENV_FILE:-}" ] || return 0
  grep -qxF -- "$1" "$CLAUDE_ENV_FILE" 2>/dev/null || printf '%s\n' "$1" >>"$CLAUDE_ENV_FILE"
}

java_major() {
  java -version 2>&1 | sed -n 's/.*version "\([0-9]*\).*/\1/p' | head -n 1
}

node_major() {
  node -v | sed 's/^v\([0-9]*\).*/\1/'
}

APT_PKGS=(
  build-essential pkg-config clang curl ca-certificates xz-utils
  libxkbcommon-dev libwayland-dev libasound2-dev
  libgtk-3-dev libwebkit2gtk-4.1-dev libssl-dev
  libayatana-appindicator3-dev librsvg2-dev libxdo-dev
)

MISSING=()
for pkg in "${APT_PKGS[@]}"; do
  dpkg -s "$pkg" >/dev/null 2>&1 || MISSING+=("$pkg")
done

if ! command -v java >/dev/null 2>&1 || [ "$(java_major)" -lt 17 ]; then
  MISSING+=(openjdk-21-jdk-headless)
fi

APT_OPTS=()
UBUNTU_HTTP='http://\(archive\|security\|ports\)\.ubuntu\.com'
if grep -rqs "$UBUNTU_HTTP" /etc/apt/sources.list /etc/apt/sources.list.d; then
  mkdir -p "$TMP/apt"
  [ -f /etc/apt/sources.list ] && sed "s#$UBUNTU_HTTP#https://\1.ubuntu.com#g" /etc/apt/sources.list >"$TMP/apt/00-sources.list"
  for f in /etc/apt/sources.list.d/*.list /etc/apt/sources.list.d/*.sources; do
    [ -f "$f" ] && sed "s#$UBUNTU_HTTP#https://\1.ubuntu.com#g" "$f" >"$TMP/apt/$(basename "$f")"
  done
  APT_OPTS+=(-o "Dir::Etc::SourceParts=$TMP/apt" -o "Dir::Etc::SourceList=/dev/null")
fi
APT_PROXY="${HTTPS_PROXY:-${https_proxy:-}}"
if [ -n "$APT_PROXY" ]; then
  APT_OPTS+=(-o "Acquire::https::Proxy=$APT_PROXY")
fi

if [ "${#MISSING[@]}" -gt 0 ]; then
  export DEBIAN_FRONTEND=noninteractive
  run "${SUDO[@]}" apt-get "${APT_OPTS[@]}" update
  run "${SUDO[@]}" apt-get "${APT_OPTS[@]}" install -y --no-install-recommends "${MISSING[@]}"
fi

if ! command -v rustup >/dev/null 2>&1; then
  run bash -c 'curl -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal'
fi
export PATH="$HOME/.cargo/bin:$PATH"
persist_env 'export PATH="$HOME/.cargo/bin:$PATH"'
run rustup update stable --no-self-update
run rustup component add rustfmt clippy

if ! command -v node >/dev/null 2>&1 || [ "$(node_major)" -lt 22 ]; then
  case "$(uname -m)" in
    x86_64) NODE_ARCH=x64 ;;
    aarch64) NODE_ARCH=arm64 ;;
    *) echo "cloud-setup: unsupported CPU for Node: $(uname -m)" >&2; exit 1 ;;
  esac
  NODE_BASE=https://nodejs.org/dist/latest-v22.x
  NODE_FILE="$(curl -fsSL "$NODE_BASE/SHASUMS256.txt" | awk -v s="-linux-${NODE_ARCH}.tar.xz" 'substr($2, length($2) - length(s) + 1) == s { print $2; exit }')"
  run curl -fsSL "$NODE_BASE/$NODE_FILE" -o "$TMP/node.tar.xz"
  mkdir -p "$HOME/.local/node22"
  run tar -xJf "$TMP/node.tar.xz" -C "$HOME/.local/node22" --strip-components=1
  persist_env 'export PATH="$HOME/.local/node22/bin:$PATH"'
fi

if ! command -v cargo-binstall >/dev/null 2>&1; then
  case "$(uname -m)" in
    x86_64) BINSTALL_TARGET=x86_64-unknown-linux-musl ;;
    aarch64) BINSTALL_TARGET=aarch64-unknown-linux-musl ;;
    *) echo "cloud-setup: unsupported CPU for cargo-binstall: $(uname -m)" >&2; exit 1 ;;
  esac
  run bash -c "curl -fsSL https://github.com/cargo-bins/cargo-binstall/releases/latest/download/cargo-binstall-${BINSTALL_TARGET}.tgz | tar -xz -C \"\$HOME/.cargo/bin\""
fi

CARGO_TOOLS=()
for tool in cargo-nextest cargo-deny cargo-machete; do
  command -v "$tool" >/dev/null 2>&1 || CARGO_TOOLS+=("$tool")
done
if [ "${#CARGO_TOOLS[@]}" -gt 0 ]; then
  run cargo binstall -y --locked "${CARGO_TOOLS[@]}"
fi

run cargo fetch --locked

persist_env 'export CARGO_PROFILE_DEV_DEBUG=0'

echo "cloud-setup: ready (rust $(rustc -V | cut -d' ' -f2), node $(node -v), java $(java_major), nextest, deny, machete)"
