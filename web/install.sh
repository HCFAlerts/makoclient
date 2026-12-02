#!/bin/sh
# Installs or updates Mako Client on Linux for the current user (no root):
#   curl -fsSL https://makoclient.com/install.sh | sh
# Downloads the newest AppImage from https://github.com/makoclient/makoclient/releases, checks its
# SHA-256, keeps it as ~/.local/share/mako-client/MakoClient.AppImage (one file, so the launcher can
# update itself) and adds Mako Launcher to the application menu. Without FUSE the AppImage runs by
# unpacking itself to a temporary folder on each start. Run this again to reinstall.
# Remove: rm -rf ~/.local/share/mako-client ~/.local/bin/mako-launcher
# ~/.local/share/applications/eu.makomc.launcher.desktop
set -eu

repo="makoclient/makoclient"
home_dir="${XDG_DATA_HOME:-$HOME/.local/share}"
dest="$home_dir/mako-client"
bin="$HOME/.local/bin"
apps="$home_dir/applications"

say() { printf '%s\n' "$*"; }
fail() { say "mako: $*" >&2; exit 1; }

[ "$(uname -s)" = Linux ] || fail "this installer is for Linux. Windows: https://makoclient.com/download"
case "$(uname -m)" in
  x86_64 | amd64) arch=x86_64; sums=SHA256SUMS-linux ;;
  aarch64 | arm64) arch=aarch64; sums=SHA256SUMS-linux-aarch64 ;;
  *) fail "Mako Client has Linux builds for x86_64 and ARM64 only ($(uname -m) is not supported)." ;;
esac

if command -v curl >/dev/null 2>&1; then
  get() { curl -fsSL --proto '=https' --tlsv1.2 "$1"; }
  save() { curl -fL --proto '=https' --tlsv1.2 --progress-bar -o "$2" "$1"; }
elif command -v wget >/dev/null 2>&1; then
  get() { wget -qO- --https-only "$1"; }
  save() { wget -q --show-progress --https-only -O "$2" "$1"; }
else
  fail "curl or wget is needed."
fi
command -v sha256sum >/dev/null 2>&1 || fail "sha256sum is needed (coreutils)."

say "Looking for the newest Mako Client release..."
releases="$(get "https://api.github.com/repos/$repo/releases?per_page=20")" || fail "cannot reach GitHub."
appimage_url="$(printf '%s\n' "$releases" | grep -o "\"browser_download_url\": *\"https://github.com/$repo/releases/download/[^\"]*-linux-$arch\.AppImage\"" | head -n1 | sed 's/.*"\(https[^"]*\)"/\1/')"
[ -n "$appimage_url" ] || fail "no Linux $arch build found. A new version may be building right now: try again in a few minutes. Releases: https://github.com/$repo/releases"
sums_url="${appimage_url%/*}/$sums"
file="${appimage_url##*/}"

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT INT TERM
say "Downloading $file"
save "$appimage_url" "$tmp/$file"
get "$sums_url" > "$tmp/$sums" || fail "cannot download the checksum file."
(cd "$tmp" && grep " $file\$" "$sums" | sha256sum -c --status -) || fail "checksum mismatch, the download is broken or was changed. Nothing was installed."
say "Checksum OK."

chmod +x "$tmp/$file"
# Unpack once only to take the icon out; the launcher runs from the AppImage file itself.
(cd "$tmp" && "./$file" --appimage-extract >/dev/null) || fail "cannot unpack the AppImage."
[ -x "$tmp/squashfs-root/AppRun" ] || fail "the AppImage has no AppRun."

mkdir -p "$home_dir" "$bin" "$apps"
rm -rf "$dest.new"
mkdir -p "$dest.new"
mv "$tmp/$file" "$dest.new/MakoClient.AppImage"
icon_src="$tmp/squashfs-root/.DirIcon"
[ -e "$icon_src" ] || icon_src="$(find "$tmp/squashfs-root" -maxdepth 1 -name '*.png' | head -n1)"
if [ -n "$icon_src" ]; then cp -L "$icon_src" "$dest.new/icon.png" 2>/dev/null || true; fi
rm -rf "$dest"
mv "$dest.new" "$dest"

cat > "$bin/mako-launcher" <<EOF
#!/bin/sh
# Runs Mako Launcher from its AppImage. Without FUSE the AppImage unpacks itself for each start.
if [ ! -e /dev/fuse ] || ! { command -v fusermount3 >/dev/null 2>&1 || command -v fusermount >/dev/null 2>&1; }; then
  export APPIMAGE_EXTRACT_AND_RUN=1
fi
# The launcher replaces this file when it updates; set the path in case the runtime does not.
export APPIMAGE="$dest/MakoClient.AppImage"
exec "$dest/MakoClient.AppImage" "\$@"
EOF
chmod +x "$bin/mako-launcher"

icon="$dest/icon.png"
cat > "$apps/eu.makomc.launcher.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Mako Launcher
Comment=Free, open-source Minecraft 1.8.9 PvP client
Exec=$bin/mako-launcher
Icon=$icon
Terminal=false
Categories=Game;
StartupWMClass=mako-launcher
EOF
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$apps" >/dev/null 2>&1 || true

say ""
say "Mako Client is installed. Open Mako Launcher from your application menu, or run: mako-launcher"
case ":$PATH:" in *":$bin:"*) ;; *) say "(Add $bin to your PATH to start it from a terminal.)" ;; esac
say "The launcher updates itself from now on."
