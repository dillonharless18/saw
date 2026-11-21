#!/bin/sh
# Undo setup.sh: removes every "SAW Dev" certificate and private key from
# your login keychain. Run by you; macOS may ask for your password.
#
# Usage: sh scripts/dev-signing/remove.sh

IDENTITY="SAW Dev"
KEYCHAIN="$HOME/Library/Keychains/login.keychain-db"

removed=0
while security find-certificate -c "$IDENTITY" "$KEYCHAIN" >/dev/null 2>&1; do
  # Drop any trust setting first, then the certificate with its private key.
  security find-certificate -c "$IDENTITY" -p "$KEYCHAIN" > /tmp/saw-dev-cert.$$.pem
  security remove-trusted-cert /tmp/saw-dev-cert.$$.pem >/dev/null 2>&1
  rm -f /tmp/saw-dev-cert.$$.pem
  if ! security delete-identity -c "$IDENTITY" "$KEYCHAIN" >/dev/null 2>&1; then
    echo "Could not remove \"$IDENTITY\". Delete it by hand in Keychain Access > login." >&2
    exit 1
  fi
  removed=$((removed + 1))
done

echo "Removed $removed \"$IDENTITY\" identit$([ "$removed" = 1 ] && echo y || echo ies)."
