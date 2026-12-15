#!/usr/bin/env bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
release="${1:-$here/../target/release}"
bundle="$release/SAW Plugin Helper.app"
identity="${APPLE_SIGNING_IDENTITY:-}"

sign() {
  if [ -n "$identity" ]; then
    codesign --force --sign "$identity" --options runtime --timestamp "$@"
  else
    codesign --force --sign - "$@"
  fi
}

rm -rf "$bundle"
mkdir -p "$bundle/Contents/MacOS"
cp "$release/saw-plugin-helper" "$bundle/Contents/MacOS/saw-plugin-helper"
cp "$here/helper/Info.plist" "$bundle/Contents/Info.plist"
sign --entitlements "$here/helper/Entitlements.plist" "$bundle"
if [ -n "$identity" ]; then
  sign "$release/saw-mcp-helper"
fi
