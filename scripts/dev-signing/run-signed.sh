#!/bin/sh
# Cargo runs every built binary through this (see .cargo/config.toml).
#
# For the app itself, it first signs the binary with the local "SAW Dev"
# identity, if that exists, so every dev build has the same signature and
# macOS keeps the "Always Allow" given for the app's Keychain item. Without
# a valid (trusted) identity (see setup.sh), or for test binaries, it just
# runs the binary.

IDENTITY="SAW Dev"

if [ "$(basename "$1")" = "saw" ] && security find-identity -v -p codesigning 2>/dev/null | grep -q "\"$IDENTITY\""; then
  codesign --force --sign "$IDENTITY" "$1" 2>/dev/null || echo "run-signed: could not sign $1; running it unsigned" >&2
fi

exec "$@"
