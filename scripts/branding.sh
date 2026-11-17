#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
#
# Regenerate the raster branding renditions from assets/branding/*.svg.
#
# Sources of truth:
#   smutje-app-icon.svg  -> application icon (navy tile, avatar bust)
#   smutje-emblem.svg    -> circular avatar used by the client and the web shell
#   smutje-artboard.svg  -> full artboard used by the README
#
# Requires rsvg-convert (librsvg) and ImageMagick. The .icns container is
# assembled here from PNG payloads, so it no longer needs macOS `iconutil`.
# The outputs are committed so that normal builds and CI need none of these
# tools.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
branding="$root/assets/branding"
icon="$branding/smutje-app-icon.svg"
emblem="$branding/smutje-emblem.svg"

need() {
  command -v "$1" >/dev/null 2>&1 || {
    echo "branding.sh: missing required tool: $1" >&2
    exit 1
  }
}
need rsvg-convert
need magick

render() { # render <source> <size> <output>
  rsvg-convert -w "$2" -h "$2" "$1" -o "$3"
}

echo "==> application icon renditions"
render "$icon" 1024 "$branding/smutje-app-icon.png"
# Embedded in the desktop binary as the window icon.
render "$icon" 256 "$branding/smutje-app-icon-256.png"
# Documentation-sized icon and the web tab icon.
render "$icon" 128 "$branding/smutje-icon.png"
render "$icon" 64 "$branding/favicon.png"
# iOS/Android home-screen icon; opaque because those platforms mask it anyway.
render "$icon" 180 "$branding/apple-touch-icon.png"

echo "==> emblem"
render "$emblem" 320 "$branding/smutje-emblem.png"

echo "==> artboard"
rsvg-convert -w 2080 -h 720 "$branding/smutje-artboard.svg" \
  -o "$branding/smutje-artboard.png"

echo "==> macOS icon set"

# Writes a big-endian unsigned 32-bit value to stdout. Done as text escapes
# rather than via a command substitution so that NUL bytes survive.
be32() {
  local v=$1
  printf "\\x$(printf '%02x' $(((v >> 24) & 255)))\\x$(printf '%02x' $(((v >> 16) & 255)))\\x$(printf '%02x' $(((v >> 8) & 255)))\\x$(printf '%02x' $((v & 255)))"
}

# PNG-payload icon types: 16, 32, 64, 128, 256, 512, 1024, then the @2x set.
tags=(icp4 icp5 icp6 ic07 ic08 ic09 ic10 ic11 ic12 ic13 ic14)
sizes=(16 32 64 128 256 512 1024 32 64 256 512)

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

total=8
for i in "${!tags[@]}"; do
  px="${sizes[$i]}"
  # macOS insets the artwork inside the icon grid; 824/1024 matches the Big Sur
  # icon template so the tile lines up with the system apps.
  inner=$((px * 824 / 1024))
  render "$icon" "$inner" "$work/$i.png"
  magick "$work/$i.png" -background none -gravity center \
    -define png:exclude-chunks=date,time \
    -extent "${px}x${px}" "PNG32:$work/$i.png"
  total=$((total + 8 + $(wc -c < "$work/$i.png" | tr -d ' ')))
done

{
  printf 'icns'
  be32 "$total"
  for i in "${!tags[@]}"; do
    size=$(wc -c < "$work/$i.png" | tr -d ' ')
    printf '%s' "${tags[$i]}"
    be32 $((8 + size))
    cat "$work/$i.png"
  done
} > "$branding/smutje.icns"

echo "==> done"
