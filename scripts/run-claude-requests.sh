#!/usr/bin/env bash
set -euo pipefail

readonly USAGE=64
readonly ENDED=0
readonly NO_REPORT=1
readonly HUNG=2
readonly STILL_RUNNING=3
readonly SENDS_A_MODEL=20
readonly SECONDS_A_REQUEST=360
readonly TERM_GRACE_SECONDS=15

checkout="$(cd "$(dirname "$0")/.." && pwd -P)"
app="$checkout/target/release/bundle/macos/SAW Check.app"

refuse() {
  printf 'run-claude-requests: %s\n' "$*" >&2
  exit "$USAGE"
}

model_id() {
  case "$1" in
    opus-5.6) echo claude-opus-5-6 ;;
    opus-5.5) echo claude-opus-5-5 ;;
    sonnet-5.6) echo claude-sonnet-5-6 ;;
    sonnet-5.5) echo claude-sonnet-5-5 ;;
    haiku-5.5) echo claude-haiku-5-5 ;;
    *) return 1 ;;
  esac
}

typical_request() {
  case "$1" in
    opus-*) echo 0.27 ;;
    sonnet-*) echo 0.13 ;;
    haiku-*) echo 0.03 ;;
  esac
}

worst_call() {
  case "$1" in
    opus-*) echo 2.50 ;;
    sonnet-*) echo 1.25 ;;
    haiku-*) echo 0.31 ;;
  esac
}

sum() { awk -v a="$1" -v b="$2" 'BEGIN { printf "%.2f", a + b }'; }
times() { awk -v a="$1" -v b="$2" 'BEGIN { printf "%.2f", a * b }'; }
larger() { awk -v a="$1" -v b="$2" 'BEGIN { print (a > b) ? a : b }'; }

[[ $# -ge 3 && $# -le 4 ]] || refuse "usage: $0 /path/to/a/folder <limit in dollars> <models, such as sonnet-5.6,haiku-5.5> [effort: low, medium or high; medium if left out]"
folder="$1"
limit="$2"
effort="${4:-medium}"
[[ "$folder" == /* ]] || refuse "the folder is given by its absolute path"
[[ "$limit" =~ ^[0-9]+(\.[0-9]+)?$ ]] && awk -v l="$limit" 'BEGIN { exit !(l > 0) }' || refuse "the limit is a number of dollars above 0, such as 10"
[[ "$effort" =~ ^(low|medium|high)$ ]] || refuse "the effort is low, medium or high"

IFS=, read -ra models <<<"$3"
ids=()
expected=0
worst=0
breakdown=""
for model in "${models[@]}"; do
  id="$(model_id "$model")" || refuse "\"$model\" is not one of opus-5.6, opus-5.5, sonnet-5.6, sonnet-5.5, haiku-5.5"
  ids+=("\"$id\"")
  each="$(times "$(typical_request "$model")" "$SENDS_A_MODEL")"
  expected="$(sum "$expected" "$each")"
  worst="$(larger "$worst" "$(worst_call "$model")")"
  breakdown+="    $model: about \$$each"$'\n'
done
most="$(sum "$limit" "$worst")"

printf '\nThis sends the 20 requests to Claude, each on a fresh chat and a fresh copy of the same song,\n'
printf 'on %s, at effort %s. Request 9 is left for you: it needs a save panel.\n\n' "${models[*]}" "$effort"
printf 'Expected cost, from the pricing note'"'"'s typical request:\n%s' "$breakdown"
printf '  about $%s in all.\n' "$expected"
printf 'It sends no new request once this command has spent $%s. A call already under way then still finishes,\n' "$limit"
printf 'so the most this run can spend is about $%s.\n\n' "$most"
printf 'It first builds SAW Check from this checkout (a few minutes), then takes roughly 15 to 40 minutes a model.\n'
printf 'SAW Check never touches your songs, your settings or your keychain, and plays no sound.\n\n'

read -rs -p "Paste your Anthropic API key (it is not shown, and is kept only while this runs): " key
printf '\n'
[[ -n "$key" ]] || refuse "no key was given, so nothing was sent"
read -r -p "Type yes to start: " answer
if [[ "$answer" != yes ]]; then
  unset key
  printf 'Nothing was sent.\n'
  exit "$ENDED"
fi

"$checkout/scripts/build-saw-check.sh" || { unset key; refuse "SAW Check could not be built, so nothing was sent"; }

mkdir -p "$folder"
folder="$(cd "$folder" && pwd -P)"
pipe="$folder/key"
rm -f "$pipe" "$folder/report.html"
printf '{ "runId": "%s", "models": [%s], "effort": "%s", "limitDollars": %s }\n' "$(date +%Y%m%d-%H%M%S)" "$(IFS=,; echo "${ids[*]}")" "$effort" "$limit" >"$folder/requests-plan.json"

mkfifo -m 600 "$pipe"
(printf '%s' "$key" >"$pipe") &
writer=$!
pid=""

let_go_of_the_key() {
  kill -TERM "$writer" 2>/dev/null || true
  rm -f "$pipe"
}

running() { [[ -n "$pid" ]] && kill -0 "$pid" 2>/dev/null; }

ended_by_term() {
  kill -TERM "$pid" 2>/dev/null || true
  for _ in $(seq 1 "$TERM_GRACE_SECONDS"); do
    running || return 0
    sleep 1
  done
  printf 'SAW Check is still running %s s after it was asked to stop; it is left alone as process %s.\n' "$TERM_GRACE_SECONDS" "$pid"
  return 1
}

stopped() {
  local ending=$HUNG
  if running; then ended_by_term || ending=$STILL_RUNNING; fi
  let_go_of_the_key
  unset key
  printf '\nStopped. What finished is kept in %s: run the same command again to go on from there.\n' "$folder"
  exit "$ending"
}
trap stopped INT TERM

open -g -n "$app" --args --check-folder "$folder" --check-script requests
for _ in $(seq 1 50); do
  pid="$(ps -axo pid=,command= | grep -F -- "--check-folder $folder --check-script requests" | grep -v -F grep | awk '{print $1}' | head -n 1 || true)"
  [[ -n "$pid" ]] && break
  sleep 0.2
done
[[ -n "$pid" ]] || { let_go_of_the_key; unset key; refuse "SAW Check did not start"; }

seconds=$(( ${#ids[@]} * SENDS_A_MODEL * SECONDS_A_REQUEST + 600 ))
started="$(date +%s)"
while running && (( $(date +%s) - started < seconds )); do sleep 2; done
outcome=$ENDED
if running; then
  printf 'SAW Check had not finished after %s s, so it was asked to stop.\n' "$seconds"
  outcome=$HUNG
  ended_by_term || outcome=$STILL_RUNNING
fi
let_go_of_the_key

if grep -rlF -f <(printf '%s\n' "$key") "$folder" >/dev/null 2>&1; then
  printf 'WARNING: a file in %s holds your key. Delete the folder, and make a new key at console.anthropic.com.\n' "$folder"
fi
unset key

if [[ ! -e "$folder/report.html" ]]; then
  printf 'SAW Check ended without a report. What finished is kept in %s: run the same command again to go on.\n' "$folder"
  exit "$NO_REPORT"
fi
printf 'The report: %s\n' "$folder/report.html"
exit "$outcome"
