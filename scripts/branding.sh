#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
#
# Regenerate the raster branding renditions from assets/branding/*.svg.
#
# Sources of truth:
#   smutje-app-icon.svg  -> application icon (navy tile, avatar bust)
#   smutje-artboard.svg  -> full artboard used by the README
#
# Requires rsvg-convert (librsvg) and ImageMagick. `iconutil` is macOS-only and
# the .icns step is skipped elsewhere; the committed .icns stays as it is then.
# The outputs are committed so that normal builds and CI need none of these
# tools.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
branding="$root/assets/branding"
icon="$branding/smutje-app-icon.svg"

need() {
  command -v "$1" >/dev/null 2>&1 || {
    echo "branding.sh: missing required tool: $1" >&2
    exit 1
  }
}
need rsvg-convert
need magick

render() { # render <size> <output>
  rsvg-convert -w "$1" -h "$1" "$icon" -o "$2"
}

echo "==> application icon renditions"
render 1024 "$branding/smutje-app-icon.png"
# Embedded in the desktop binary as the window icon.
render 256 "$branding/smutje-app-icon-256.png"
# Documentation-sized icon and the web tab icon.
render 128 "$branding/smutje-icon.png"
render 64 "$branding/favicon.png"
# iOS/Android home-screen icon; opaque because those platforms mask it anyway.
render 180 "$branding/apple-touch-icon.png"

echo "==> macOS icon set"
if command -v iconutil >/dev/null 2>&1; then
  work="$(mktemp -d)"
  trap 'rm -rf "$work"' EXIT
  set="$work/smutje.iconset"
  mkdir -p "$set"
  # macOS insets the artwork inside the 1024 grid; 824/1024 matches the
  # Big Sur icon template so the tile lines up with the system apps.
  for pair in "16 16x16" "32 16x16@2x" "32 32x32" "64 32x32@2x" \
    "128 128x128" "256 128x128@2x" "256 256x256" "512 256x256@2x" \
    "512 512x512" "1024 512x512@2x"; do
    px="${pair%% *}"
    name="${pair##* }"
    inner=$((px * 824 / 1024))
    rsvg-convert -w "$inner" -h "$inner" "$icon" -o "$work/inner.png"
    magick "$work/inner.png" -background none -gravity center \
      -extent "${px}x${px}" "$set/icon_${name}.png"
  done
  iconutil -c icns "$set" -o "$branding/smutje.icns"
else
  echo "    iconutil not available; leaving smutje.icns untouched"
fi

echo "==> done"
