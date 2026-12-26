#!/usr/bin/env bash
set -euo pipefail

readonly APP=SAW.app
readonly IDENTIFIER=com.saw.app
readonly POLL_SECONDS="${SAW_STABLE_POLL_SECONDS:-5}"
readonly GIVE_UP_AFTER_SECONDS="${SAW_STABLE_GIVE_UP_AFTER_SECONDS:-0}"
readonly LOCK_TRIES=600
readonly MILESTONE_SCRIPT=smoke

checkout="$(cd "$(dirname "$0")/.." && pwd -P)"
script="$checkout/scripts/$(basename "$0")"
source "$checkout/scripts/release-build.sh"

say() { printf '%s\n' "$*"; }
refuse() {
  printf 'build-stable-saw: %s\n' "$*" >&2
  exit 1
}

mode=build
case "${1:-}" in
  --swap-when-quit) mode=wait ;;
  --hold) mode=hold ;;
  --passed) mode=passed ;;
esac
[[ "$mode" == build ]] || shift
if [[ "$mode" == passed ]]; then
  [[ $# -eq 2 && "$1" == /* ]] || refuse "give the check's folder and the folder $APP is in, as absolute paths: $0 --passed /path/to/the/check/folder /path/to/folder"
  checked_in="$1"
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
held="$state/held/$APP"
held_marker="$state/held.built-from"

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

readonly SWAPPED=0 STILL_OPEN=1 FAILED=2 NOT_OURS=3 ANOTHER_COMMIT=4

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

put() {
  rm -rf "$3" && mv "$2" "$3" && mark "$3/$APP" "$1" "$4"
}

take_in() {
  put "$1" "$2" "$state/incoming" "$incoming_marker"
}

hold() {
  put "$1" "$2" "$state/held" "$held_marker"
}

let_in() {
  is_ours "$held" "$held_marker" || return "$NOT_OURS"
  [[ "$(commit_in "$held_marker")" == "$1" ]] || return "$ANOTHER_COMMIT"
  take_in "$1" "$state/held" && rm -f "$held_marker"
}

swapped_or_waiting() {
  if ! swapped_unless_open; then
    start_the_waiter
    say "SAW is open, so nothing was replaced. The build from commit $1 waits in $state and goes in when SAW quits; the next launch is the new one."
  fi
}

clean_commit() {
  ! uncommitted_changes_in "$checkout" || refuse "$checkout has changes that are not committed, so a build would not match any commit"
  commit_of "$checkout"
}

report_says() {
  plutil -extract "$1" raw -o - "$checked_in/report.json" 2>/dev/null || true
}

hold_a_build() {
  refuse_unless_ours "$held" "$held_marker"
  commit="$(clean_commit)"
  if [[ -d "$held" && "$(commit_in "$held_marker")" == "$commit" ]]; then
    say "The build from commit $commit is already held in $state/held."
    return
  fi
  local partial="$state/held.partial.$$"
  build_a_copy_into "$commit" "$partial"
  holding_the_lock hold "$commit" "$partial" || { rm -rf "$partial"; refuse "the build could not be held beside $installed, which is left as it was"; }
  say "SAW built from commit $commit is held in $state/held, and $installed is as it was. It goes in only once a check of commit $commit has passed: $script --passed /path/to/the/check/folder $dest"
}

let_in_what_passed() {
  local keep="so $installed is left as it was and the held build stays held"
  [[ "$(report_says passed)" == true && ! -e "$checked_in/hung.json" ]] || refuse "the check in $checked_in did not pass, $keep"
  [[ "$(report_says script)" == "$MILESTONE_SCRIPT" ]] || refuse "the check in $checked_in did not play the $MILESTONE_SCRIPT script, $keep"
  local checked
  checked="$(report_says builtFrom)"
  [[ -n "$checked" ]] || refuse "the report in $checked_in does not say which commit it checked, $keep"
  [[ -d "$held" ]] || refuse "no build is held in $state/held, so $installed is left as it was"
  refuse_unless_ours "$held" "$held_marker"
  local commit
  commit="$(commit_in "$held_marker")"
  [[ "$checked" == "$commit" ]] || refuse "the check in $checked_in was of commit $checked, not $commit, the held build's, $keep"
  refuse_unless_ours "$installed" "$installed_marker"
  refuse_unless_ours "$incoming" "$incoming_marker"
  local status=0
  holding_the_lock let_in "$checked" || status=$?
  ((status != NOT_OURS)) || refuse "$held was not put there by this script, so it is left as it is"
  ((status != ANOTHER_COMMIT)) || refuse "the held build changed to another commit than $checked while this ran, $keep"
  ((status == 0)) || refuse "the held build could not be moved beside $installed, which is left as it was"
  swapped_or_waiting "$commit"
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

build_a_copy_into() {
  local built="$checkout/target/release/bundle/macos/$APP"
  rm -rf "$built"
  release_build "$checkout" "$1" || refuse "the build failed, or the checkout changed while it ran, so $installed is left as it was"
  [[ "$(info_of "$built" CFBundleIdentifier)" == "$IDENTIFIER" ]] || refuse "the build is not $IDENTIFIER, so $installed is left as it was"
  rm -rf "$2"
  mkdir -p "$2"
  ditto "$built" "$2/$APP" || { rm -rf "$2"; refuse "the build could not be copied, so $installed is left as it was"; }
}

mkdir -p "$state"
if [[ "$mode" == wait ]]; then
  wait_and_swap
  exit 0
fi
if [[ "$mode" == hold ]]; then
  hold_a_build
  exit 0
fi
if [[ "$mode" == passed ]]; then
  let_in_what_passed
  exit 0
fi

refuse_unless_ours "$installed" "$installed_marker"
refuse_unless_ours "$incoming" "$incoming_marker"
commit="$(clean_commit)"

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
build_a_copy_into "$commit" "$partial"
holding_the_lock take_in "$commit" "$partial" || refuse "the build could not be put beside $installed, which is left as it was"
swapped_or_waiting "$commit"
