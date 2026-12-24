#!/usr/bin/env bash
set -euo pipefail
checkout="$(cd "$(dirname "$0")/.." && pwd)"
if [[ "${1:-}" == dev ]]; then
  exec tauri dev --config "$checkout/src-tauri/tauri.dev.conf.json" "${@:2}"
fi
exec tauri "$@"
