#!/usr/bin/env bash
set -euo pipefail

readonly APP=SAW.app
readonly IDENTIFIER=com.saw.app
readonly POLL_SECONDS="${SAW_STABLE_POLL_SECONDS:-5}"
readonly GIVE_UP_AFTER_SECONDS="${SAW_STABLE_GIVE_UP_AFTER_SECONDS:-0}"
readonly LOCK_TRIES=600
readonly SIGNING_VARIABLES=(APPLE_SIGNING_IDENTITY APPLE_CERTIFICATE APPLE_CERTIFICATE_PASSWORD APPLE_ID APPLE_PASSWORD APPLE_TEAM_ID APPLE_API_KEY APPLE_API_KEY_PATH APPLE_API_ISSUER)

checkout="$(cd "$(dirname "$0")/.." && pwd -P)"
script="$checkout/scripts/$(basename "$0")"

say() { printf '%s\n' "$*"; }
refuse() {
  printf 'build-stable-saw: %s\n' "$*" >&2
  exit 1
}

mode=build
if [[ "${1:-}" == --swap-when-quit ]]; then
  mode=wait
  shift
fi
[[ $# -eq 1 && "$1" == /* ]] || refuse "give the folder to put $APP in, as one absolute path: $0 /path/to/folder"
mkdir -p "$1"
dest="$(cd "$1" && pwd -P)"
installed="$dest/$APP"
state="$dest/.saw-stable"
incoming="$state/incoming/$APP"
installed_marker="$state/installed.built-from"
incoming_marker="$state/incoming.built-from"
previous="$state/previous/$APP"

commit_in() { sed -n 1p "$1" 2>/dev/null || true; }
inode_in() { sed -n 2p "$1" 2>/dev/null || true; }
inode_of() { stat -f %i "$1"; }
info_of() { plutil -extract "$2" raw -o - "$1/Contents/Info.plist" 2>/dev/null || true; }
mark() {
  local inode
  inode="$(inode_of "$1")" || return 1
  printf '%s\n%s\n' "$2" "$inode" >"$3"
}

is_ours() {
  [[ -f "$2" && "$(info_of "$1" CFBundleIdentifier)" == "$IDENTIFIER" && "$(inode_in "$2")" == "$(inode_of "$1")" ]]
}

refuse_unless_ours() {
  if [[ -e "$1" || -L "$1" ]] && ! is_ours "$1" "$2"; then
    refuse "$1 was not put there by this script, so it is left as it is"
  fi
}

runs() {
  [[ -d "$1" ]] || return 1
  local program
  program="$1/Contents/MacOS/$(info_of "$1" CFBundleExecutable)"
  ps -axww -o command= | PROGRAM="$program" awk '$0 == ENVIRON["PROGRAM"] || index($0, ENVIRON["PROGRAM"] " ") == 1 { found = 1 } END { exit !found }'
}

holding_the_lock() {
  local tries=0
  until shlock -f "$state/lock" -p $$; do
    ((++tries < LOCK_TRIES)) && [[ -d "$state" ]] || return "$FAILED"
    sleep 0.2
  done
  local status=0
  "$@" || status=$?
  rm -f "$state/lock"
  return "$status"
}

readonly SWAPPED=0 STILL_OPEN=1 FAILED=2 NOT_OURS=3

nothing_runs() {
  ! runs "$installed" && ! runs "$previous"
}

swap_in() {
  [[ -d "$incoming" ]] || return "$SWAPPED"
  nothing_runs || return "$STILL_OPEN"
  is_ours "$incoming" "$incoming_marker" || return "$NOT_OURS"
  if [[ -e "$installed" || -L "$installed" ]]; then is_ours "$installed" "$installed_marker" || return "$NOT_OURS"; fi
  rm -rf "$state/previous" && mkdir -p "$state/previous" || return "$FAILED"
  if [[ -e "$installed" ]]; then mv "$installed" "$previous" || return "$FAILED"; fi
  if ! mv "$incoming" "$installed"; then
    [[ ! -e "$previous" ]] || mv "$previous" "$installed"
    return "$FAILED"
  fi
  mark "$installed" "$(commit_in "$incoming_marker")" "$installed_marker" && rm -f "$incoming_marker" && rmdir "$state/incoming" || return "$FAILED"
  say "SAW built from commit $(commit_in "$installed_marker") is now $installed."
}

swapped_unless_open() {
  local status=0
  holding_the_lock swap_in || status=$?
  ((status != NOT_OURS)) || refuse "$installed was not put there by this script, so it is left as it is"
  ((status != FAILED)) || refuse "a build waiting in $state could not be moved in; $installed is as it was"
  return "$status"
}

take_in() {
  rm -rf "$state/incoming" && mv "$2" "$state/incoming" && mark "$incoming" "$1" "$incoming_marker"
}

start_the_waiter() {
  nohup "$script" --swap-when-quit "$dest" </dev/null >>"$state/waiter.log" 2>&1 &
}

wait_and_swap() {
  shlock -f "$state/waiter" -p $$ || exit 0
  trap 'rm -f "$state/waiter"' EXIT
  local started=$SECONDS
  until swapped_unless_open; do
    if ((GIVE_UP_AFTER_SECONDS > 0 && SECONDS - started >= GIVE_UP_AFTER_SECONDS)); then exit 0; fi
    sleep "$POLL_SECONDS"
  done
}

build() {
  local unset_signing=() variable
  for variable in "${SIGNING_VARIABLES[@]}"; do unset_signing+=(-u "$variable"); done
  (cd "$checkout" && env "${unset_signing[@]}" VITE_SAW_COMMIT="$1" ./node_modules/.bin/tauri build --bundles app)
}

build_a_copy_into() {
  build "$commit" || refuse "the build failed, so $installed is left as it was"
  local built="$checkout/target/release/bundle/macos/$APP"
  [[ "$(info_of "$built" CFBundleIdentifier)" == "$IDENTIFIER" ]] || refuse "the build is not $IDENTIFIER, so $installed is left as it was"
  rm -rf "$1"
  mkdir -p "$1"
  ditto "$built" "$1/$APP" || { rm -rf "$1"; refuse "the build could not be copied, so $installed is left as it was"; }
}

mkdir -p "$state"
if [[ "$mode" == wait ]]; then
  wait_and_swap
  exit 0
fi

refuse_unless_ours "$installed" "$installed_marker"
refuse_unless_ours "$incoming" "$incoming_marker"
[[ -z "$(git -C "$checkout" status --porcelain --untracked-files=no)" ]] || refuse "$checkout has changes that are not committed, so a build would not match any commit"
commit="$(git -C "$checkout" rev-parse --short HEAD)"

swapped_unless_open || true
if [[ -d "$installed" && "$(commit_in "$installed_marker")" == "$commit" ]]; then
  say "$installed is already built from commit $commit."
  exit 0
fi
if [[ -d "$incoming" && "$(commit_in "$incoming_marker")" == "$commit" ]]; then
  start_the_waiter
  say "SAW is open, and the build from commit $commit already waits to go in when it quits."
  exit 0
fi

partial="$state/incoming.partial.$$"
build_a_copy_into "$partial"
holding_the_lock take_in "$commit" "$partial" || refuse "the build could not be put beside $installed, which is left as it was"

if ! swapped_unless_open; then
  start_the_waiter
  say "SAW is open, so nothing was replaced. The build from commit $commit waits in $state and goes in when SAW quits; the next launch is the new one."
fi
