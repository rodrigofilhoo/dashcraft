#!/usr/bin/env bash
# Regenerates the app icons in app/src-tauri/icons/ from app-icon.png.
#
#   scripts/make-app-icon.sh        # needs `npm ci` in app/ (uses the pinned @tauri-apps/cli)
#
# 1. Runs `tauri icon` on app-icon.png: PNG sizes, Windows Square*Logo/StoreLogo, icon.ico, icon.icns.
# 2. Drops the Android/iOS sets (desktop-only app).
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
icons="$root/app/src-tauri/icons"

cd "$root/app"
npx --no-install tauri icon "$icons/app-icon.png" -o "$icons"
rm -rf "$icons/android" "$icons/ios"
echo "Icons written to $icons (from $icons/app-icon.png)"
