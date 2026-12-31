#!/usr/bin/env bash
set -euo pipefail

checkout="$(cd "$(dirname "$0")/.." && pwd -P)"
icons="$checkout/src-tauri/icons"
source_drawing="$icons/icon.svg"

refuse() {
  printf 'make-app-icons: %s\n' "$*" >&2
  exit 1
}

[[ $# -eq 0 ]] || refuse "it takes nothing: it makes every app icon size in $icons from $source_drawing"

made="$(mktemp -d)"
trap 'rm -rf "$made"' EXIT

(cd "$checkout" && npx --no-install tauri icon "$source_drawing" --output "$made" > /dev/null) || refuse "tauri icon failed"
find "$made" -maxdepth 1 -type f -exec cp {} "$icons/" \;
printf 'Made every app icon size in %s from %s\n' "$icons" "$source_drawing"
