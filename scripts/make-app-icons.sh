#!/usr/bin/env bash
set -euo pipefail

readonly ICONS=src-tauri/icons
readonly SOURCE="$ICONS/icon.svg"

cd "$(dirname "$0")/.."
made="$(mktemp -d)"
trap 'rm -rf "$made"' EXIT

npx --no-install tauri icon "$SOURCE" --output "$made" > /dev/null
find "$made" -maxdepth 1 -type f -exec cp {} "$ICONS/" \;
echo "Made every app icon size in $ICONS from $SOURCE"
