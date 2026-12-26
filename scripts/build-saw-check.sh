#!/usr/bin/env bash
set -euo pipefail

readonly APP="SAW Check.app"
readonly IDENTIFIER=com.saw.app.check
readonly CONFIG=src-tauri/tauri.check.conf.json

checkout="$(cd "$(dirname "$0")/.." && pwd -P)"
source "$checkout/scripts/release-build.sh"
built="$checkout/target/release/bundle/macos/$APP"

refuse() {
  printf 'build-saw-check: %s\n' "$*" >&2
  exit 1
}

[[ $# -eq 0 ]] || refuse "it takes nothing: it builds SAW Check from this checkout's HEAD, $0"
! uncommitted_changes_in "$checkout" || refuse "$checkout has changes that are not committed, so a build would not match any commit"
commit="$(commit_of "$checkout")"

rm -rf "$built"
release_build "$checkout" "$commit" --config "$CONFIG" || { rm -rf "$built"; refuse "the build failed, or the checkout changed while it ran"; }
[[ "$(plutil -extract CFBundleIdentifier raw -o - "$built/Contents/Info.plist" 2>/dev/null || true)" == "$IDENTIFIER" ]] || refuse "the build is not $IDENTIFIER"
printf 'SAW Check built from commit %s: %s\n' "$commit" "$built"
