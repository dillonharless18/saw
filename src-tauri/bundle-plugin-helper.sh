#!/usr/bin/env bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
release="${1:-$here/../target/release}"
bundle="$release/SAW Plugin Helper.app"

sign() {
  codesign --force --sign "${APPLE_SIGNING_IDENTITY:--}" "$@"
}

rm -rf "$bundle"
mkdir -p "$bundle/Contents/MacOS"
cp "$release/saw-plugin-helper" "$bundle/Contents/MacOS/saw-plugin-helper"
cp "$here/helper/Info.plist" "$bundle/Contents/Info.plist"
sign "$bundle"
