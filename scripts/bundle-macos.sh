#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
#
# Build the desktop client and wrap it in a macOS application bundle.
#
# winit ignores the window icon on macOS, so the Dock and Finder icon can only
# come from a bundle's CFBundleIconFile. Running the bare `smutje-client`
# binary from a terminal therefore shows the generic Rust/terminal icon; run
# the bundle instead:
#
#   scripts/bundle-macos.sh
#   open target/macos/Smutje.app
#
# Pass --debug to bundle the debug binary (faster to iterate on).
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
profile="release"
[[ "${1:-}" == "--debug" ]] && profile="debug"

if [[ "$(uname -s)" != "Darwin" ]]; then
  echo "bundle-macos.sh: only runs on macOS" >&2
  exit 1
fi

echo "==> building smutje-client ($profile)"
if [[ "$profile" == "release" ]]; then
  cargo build -p smutje-client --release
else
  cargo build -p smutje-client
fi

version="$(sed -n 's/^version = "\(.*\)"$/\1/p' "$root/Cargo.toml" | head -n1)"
app="$root/target/macos/Smutje.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"

cp "$root/target/$profile/smutje-client" "$app/Contents/MacOS/Smutje"
cp "$root/assets/branding/smutje.icns" "$app/Contents/Resources/smutje.icns"

cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Smutje</string>
  <key>CFBundleDisplayName</key><string>Smutje</string>
  <key>CFBundleIdentifier</key><string>dev.smutje.client</string>
  <key>CFBundleExecutable</key><string>Smutje</string>
  <key>CFBundleIconFile</key><string>smutje</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST

# Ad-hoc signature: unsigned bundles are quarantined when copied between
# machines, and the Dock caches the icon of an unsigned bundle inconsistently.
codesign --force --sign - "$app" >/dev/null 2>&1 ||
  echo "    codesign unavailable; bundle left unsigned"

# The Dock caches icons per bundle path; touching the bundle invalidates it.
touch "$app"

echo "==> $app"
