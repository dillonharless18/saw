#!/usr/bin/env bash
set -euo pipefail

readonly PASSED=0
readonly FAILED=1
readonly HUNG=2
readonly STILL_RUNNING=3
readonly TERM_GRACE_SECONDS=15
readonly USAGE=64

checkout="$(cd "$(dirname "$0")/.." && pwd -P)"
fixtures="$checkout/crates/saw-core/tests/fixtures"

refuse() {
  printf 'run-saw-check: %s\n' "$*" >&2
  exit "$USAGE"
}

[[ $# -ge 2 && $# -le 4 ]] || refuse "usage: $0 '/path/to/SAW Check.app' /path/to/a/new/folder [script, default smoke] [seconds, default 300]"
app="$1"
folder="$2"
script="${3:-smoke}"
seconds="${4:-300}"
[[ "$app" == /* && -x "$app/Contents/MacOS/saw" ]] || refuse "the first argument is SAW Check.app, by its absolute path"
[[ "$folder" == /* ]] || refuse "the folder is given by its absolute path"
[[ "$seconds" =~ ^[0-9]+$ ]] || refuse "the seconds are a whole number"
[[ "$script" =~ ^[A-Za-z0-9_-]+$ ]] || refuse "a script's name is letters, digits, - and _"
[[ ! -e "$folder" ]] || [[ -z "$(ls -A "$folder")" ]] || refuse "the folder must be new or empty: $folder"

mkdir -p "$folder/songs"
folder="$(cd "$folder" && pwd -P)"
for fixture in "$fixtures"/project-version-*.json "$fixtures/project.json"; do
  name="$(basename "$fixture" .json)"
  [[ "$name" == project ]] && name=project-unversioned
  mkdir "$folder/songs/old-$name.saw"
  cp "$fixture" "$folder/songs/old-$name.saw/project.json"
done

started="$(date +%s)"
open -g -n "$app" --args --check-folder "$folder" --check-script "$script"

check_pid() { ps -axo pid=,command= | grep -F -- "--check-folder $folder --check-script" | grep -v -F grep | awk '{print $1}' | head -n 1 || true; }
failed_report() { printf '{\n  "script": "%s",\n  "passed": false,\n  "failure": "%s",\n  "steps": []\n}\n' "$script" "$1"; }
pid=""
for _ in $(seq 1 50); do
  pid="$(check_pid)"
  [[ -n "$pid" ]] && break
  sleep 0.2
done
[[ -n "$pid" ]] || refuse "SAW Check did not start"

elapsed() { echo $(($(date +%s) - started)); }
running() { kill -0 "$pid" 2>/dev/null; }

while running && (($(elapsed) < seconds)); do sleep 1; done

if running; then
  kill -TERM "$pid" 2>/dev/null || true
  for _ in $(seq 1 "$TERM_GRACE_SECONDS"); do
    running || break
    sleep 1
  done
  ended="ended with SIGTERM"
  outcome=$HUNG
  if running; then
    ended="still running $TERM_GRACE_SECONDS s after SIGTERM, left alone as process $pid"
    outcome=$STILL_RUNNING
  fi
  failed_report "hung: not ended within $seconds s; $ended" >"$folder/hung.json"
  [[ -e "$folder/report.json" ]] || cp "$folder/hung.json" "$folder/report.json"
  printf 'SAW Check %s: hung after %s s, %s. %s\n' "$script" "$seconds" "$ended" "$folder/report.json"
  exit "$outcome"
fi

if [[ ! -e "$folder/report.json" ]]; then
  failed_report "ended after $(elapsed) s without writing a report" >"$folder/report.json"
fi
if [[ "$(plutil -extract passed raw -o - "$folder/report.json" 2>/dev/null)" == true ]]; then
  rm -rf "$folder/songs" "$folder/exports"
  printf 'SAW Check %s: passed in %s s. %s\n' "$script" "$(elapsed)" "$folder/report.json"
  exit "$PASSED"
fi
printf 'SAW Check %s: failed in %s s. %s\n' "$script" "$(elapsed)" "$folder/report.json"
exit "$FAILED"
